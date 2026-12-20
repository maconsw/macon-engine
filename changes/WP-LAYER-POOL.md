# WP-LAYER-POOL: tái dùng target trong khung, pool qua `ResourceLedger`, QĐ-15 đầy đủ (kế hoạch, BƯỚC 0)

Nguồn: issue #174 (tái dùng target sau V1), #179 (pool qua `ResourceLedger`, C-L4), #178 (QĐ-15 đầy đủ);
`changes/WP-LAYER.md` (C-L1, C-L2, C-L4, 3.5, 3.8, 3.11, 3.12 bảng R-L, 8.4, N-4, Q-L1, Q-L2, ghi chú thực thi b3);
`changes/WP-BLUR.md` (C-B8, C-B9, 3.5, 3.8, 3.10 S-B, `bl4`, `bl10`, `bl11`, 8.4 N-4, N-9); ADR 0015 (QĐ-3, QĐ-4, QĐ-5,
QĐ-7, QĐ-14, QĐ-15), ADR 0019 (mục 6, 8.2), ADR 0017 QĐ-8; nhánh `fix/render-device-lost` (issue #128, chưa merge, đọc
`changes/fix128-device-lost.md` trên nhánh đó). Nhánh `docs/wp-layer-pool-plan` từ `origin/main` `2518887`.

**Trạng thái: kế hoạch, chưa có mã sản phẩm; mọi câu hỏi ở 8.2 CHƯA quyết.** Ba phần A (#174), B (#179), C (#178) độc
lập về mã, chung một tệp kế hoạch vì cùng chạm pool, sổ và bản ghi khung. Chưa chạy cargo nào cho kế hoạch này (máy dev
không chạy cargo; mọi số cần GPU ghi "chưa đo: cần home1"). Phần nào đổi hành vi nhìn thấy được hay API công khai đều
là câu hỏi cho chủ dự án (8.2), kế hoạch **không** tự quyết.

**Nhãn nguồn.** "suy ra từ mã" = đọc mã, chưa chạy. "tính" = mô hình Python cục bộ `changes/WP-LAYER-POOL-model/`
(lệnh và kết quả ở phụ lục A). "đọc mã wgpu" = mã nguồn `wgpu-31.0.1` trong `~/.cargo/registry`. "chưa đo: cần home1" =
bước đo ghi ở 7. Mọi `tệp:dòng` dưới `crates/macon-engine/src/` đọc ở `2518887`.

## 0. Quyết định đã có, không đổi trong WP này

- Q-L1 (chủ dự án, 2026-12-20): V1 của WP-LAYER dùng một pass mỗi lớp, tiêu chí bộ nhớ = đỉnh Σ target sống cùng lúc;
  chênh 20 lần ở S20 (21.600.000 B so 1.080.000 B) được ghi nhận; tối ưu sau V1 là #174. WP này là "sau V1": không bước
  nào của nó merge trước WP-LAYER b8 nếu chạm đường vẽ lớp (mục 5).
- Q-L2 (a): QĐ-15 **tối thiểu** (bảng R-L, một lịch cho cả tập) thuộc WP-LAYER b9. #178 là phần đầy đủ, xây trên `gpu/retry.rs`
  của b9, không thay b9.
- Q-B11 (WP-BLUR): giữ nguyên trần cứng `ResourceBudget` của ứng dụng; `B_eff` sống ở `FramePlan` (bước 0 của `kiểm`,
  WP-LAYER 3.8, 3.11). WP này không đổi `max_gpu_bytes`, không kiểm `B_eff` trong `try_reserve` (ba điều cấm `0019:831`).
- ADR 0015 QĐ-7 đã cho phép đúng điều #174 cần: "Mục tạm cùng khoá được tái dùng **trong khung** và giữa các khung"
  (`0015:261`), và ghép "là một lượt vẽ trong pass `Draw` của cha … hoặc một pass `Composite` riêng, do bộ dựng kế hoạch
  chọn" (`0015:289`). QĐ-4: "Kế toán dùng **tổng vật lý** đang giữ (mục rảnh trong pool, …, mục chờ trả đều tính), không
  dùng đỉnh lý thuyết" (`0015:187`). QĐ-3: lớp nhóm opacity thuộc loại `EffectTransient` (`0015:133`), mục rảnh của pool
  thuộc nhóm Giữ lại bất kể loại (`0015:141`). WP này cài các câu đó, **không** sửa ADR 0015.
- Không đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`, `rust-toolchain.toml`, `.github`, ADR. Không thêm phụ thuộc. PRNG
  trong test tự viết, seed cố định. Không đổi shader có sẵn.
- Test GPU mới là unit test của crate (`src/offscreen/*_tests.rs`, như WP-LAYER mục 0): không thêm dòng `GPU_TESTS`.

## 1. Mâu thuẫn và chỗ chưa rõ (nêu, không chặn)

| # | Nguồn | Vấn đề | Cách xử lý |
|---|---|---|---|
| P-C1 | #174, hướng đề xuất (A) "tính lần dùng cuối trong `FramePlan`, tái dùng target tương thích sau khi hết vòng đời"; số "20,6 MiB → 1,03 MiB" của S20 | Với thứ tự pass hôm nay, cha vẽ **một** pass sau mọi con và đọc **mọi** con trong pass đó (`FramePlan::tree`, `gpu/plan.rs:464-484`: `reads[parent].push(target)`, rồi `node()` thêm một pass; `encode_plan` ghép theo cha, `gpu/draw.rs:1146-1151`). 20 lớp anh em của S20 vì vậy có cùng lần dùng cuối (pass gốc): mọi khoảng sống chồng nhau ở pass đó, nên **không** phép tô màu khoảng nào xuống dưới Σ. Mô hình (tính, A.1): S20 giữ một pass mỗi cha cho 21.600.000 B cả trước lẫn sau khi tái dùng theo khoảng sống (giảm 0 %). Số 1.080.000 B (1,03 MiB) chỉ đạt khi **tách pass cha** (C-L1 (B) của WP-LAYER): mỗi con ghép ngay sau cây con của nó, pass cha thành 20 đoạn `Load`/`Store`, khung có 40 pass thay 21 | (A) **bác bỏ như một lời giải cho S20**, **giữ** như cơ chế chung (3.2 A1: lợi ở cây lồng, A.1: S10x2 6.000.000 → 4.920.000 B). S20 cần thêm A2 (tách pass), đổi `passes` công khai ⇒ Q-P1 |
| P-C2 | `gpu/plan.rs:350-352` (K12 `SlotShared`), `gpu/targets/book.rs:538-541` (`acquire` chỉ lấy ô `Idle`) | Hôm nay không có tái dùng trong khung: mọi ô cấp trong khung bị pin tới `end_frame`, và kế hoạch cấm hai `TargetId` cùng một ô. Byte vật lý trong khung = Σ ô đã cấp, còn `transient_peak_bytes` (`profile.rs:347-351`) là đỉnh **khoảng sống** (`gpu/plan.rs:763-779`). Hai số đã có thể khác nhau hôm nay: hai viewport cỡ khác nhau đều có path ở `Msaa::Auto` cho hai attachment (một mỗi cỡ, `gpu/draw.rs:721`) mà khoảng sống không chồng, nên đỉnh khoảng sống < vật lý (suy ra từ mã) | Giữ nghĩa công khai của `transient_peak_bytes`; thêm số vật lý `pub(crate)` cho test và bộ đo (3.2.5). Đổi nghĩa công khai là Q-P3 |
| P-C3 | K13 (`gpu/plan.rs:677-685`) | Pass 4 mẫu vẽ vào attachment `Clear` + `Discard` + resolve, không `Load` được, nên **không tách** được. S20 mà lớp chính có path (`Msaa::Auto`) giữ 54.777.600 B (21.600.000 B target + attachment 1920 × 1080 × 4 × 4 = 33.177.600 B; tính, A.1) | A2 chỉ tách cha 1 mẫu. Tách cha 4 mẫu (attachment `Store` giữa đoạn, bỏ `TRANSIENT`, đổi K13) là nợ, không làm (8.4) |
| P-C4 | `profile.rs:250-252` (`passes`: "một pass chính cộng một pass mỗi viewport"), `gpu/draw.rs:1296`; `gpu/frame_timer.rs:22` `MAX_TIMED_PASSES = 16` | A2 thêm pass: S20 40 pass. Bộ đếm công khai `passes` đổi; 24 pass không có timestamp (`gpu_passes_untimed`), như C-B9 của WP-BLUR | Q-P1 (đổi hành vi thấy được). Cảnh đo GPU giữ ≤ 16 pass hoặc chờ nợ N-9 của WP-BLUR |
| P-C5 | ADR 0015 QĐ-4 "một sổ"; `gpu/textures.rs:79`, `:108`; `gpu/context.rs:684-719` | Sổ `ResourceLedger` hôm nay chỉ thuộc kho texture của ứng dụng, với ngân sách = tổng − phần cố định − **mọi** byte pool (`texture_budget`, `:712-719`). Pool tự giữ byte (`PoolBook`), hạn mức mềm qua `CacheLink`, trần cứng qua `Demand`/`Admit` (`gpu/draw.rs:1591-1621`). Dồn về **một** sổ chung thì thang từ chối của sổ (bước 1 "mục rảnh của pool", `resource/ledger.rs:22-28`) có thể thả ô rảnh của pool để tạo texture ứng dụng: kết quả `create_texture` dưới ngân sách sát đổi | #179 làm sổ của pool + bất biến (B1–B3); một sổ chung với texture là Q-P4 |
| P-C6 | `resource/ledger.rs:252-261`, `:363-370`; `gpu/targets/book.rs:982-1010`, `:638-650` | Nhóm (`Retention`) của một mục sổ cố định lúc `try_reserve`. Ô pool đổi nhóm: dùng trong khung (Khung, chỉ trần cứng) ↔ rảnh (Giữ lại, cộng hạn mức `GpuLayer` lúc `retire_where`); ô `Idle` được lấy lại vẫn giữ đặt trước (`reserved`); `unreserve_msaa` trả hạn mức của attachment đang dùng. Sổ chưa có thao tác đổi nhóm cho mục sống | Thêm hai thao tác sổ (B0, 3.3.2) và mở rộng mô hình độc lập `graphics/texture/ownership_model.rs` |
| P-C7 | `gpu/targets/book.rs:767-775`; `resource/ledger.rs:5-7`, `:83-84`; `gpu/textures.rs:396-400`; đọc mã wgpu `wgpu-31.0.1/src/api/queue.rs:328` | Sổ pool trừ byte ngay khi thả ô; texture thả mà GPU chưa dùng xong (tới 3 bản) nằm **ngoài** sổ. `ResourceLedger` giữ chúng ở `pending_release` tới khi GPU xong, và `used` gồm phần đó. Kho texture chỉ báo "GPU xong" ở các mốc chờ GPU rảnh; pool cần mốc theo submit (`Queue::on_submitted_work_done`, có trong wgpu 31). Tính `pending_release` vào trần cứng (đúng chữ QĐ-4) làm phép nhận chỗ chặt hơn: lớp/viewport có thể bị từ chối ở ngân sách sát mà hôm nay vừa | B1 chỉ đối chiếu (bóng), không đổi quyết định; tính vào trần là Q-P5 |
| P-C8 | ADR 0015 QĐ-15 (`0015:431-450`); WP-LAYER 3.12 (R-L, "một lịch cho cả tập", "đơn giản hoá ghi trong mô tả PR") | QĐ-15 đòi lịch **theo phần tử**, "vùng hỏng chỉ gồm các phần tử đến hạn", điều kiện (a) gồm "ước tính chi phí `Full` vừa `headroom`", và thử lại do bảo trì trả VRAM. R-L không có ba điều đó | Phần C (3.4) |
| P-C9 | `gpu/retained/policy.rs:53` `RETRY_AFTER_FRAMES = 8`; `gpu/samples.rs:128-172` `AttachmentRetry` | Hai cơ chế thử lại **theo số khung** đang có (cấp lại `R` sau lỗi; 4 mẫu sau OOM attachment), trái chữ QĐ-15 "theo đồng hồ thật, không theo số khung". Pass hạ 1 mẫu đếm `effects_degraded`, tức là phần tử `deficient` theo QĐ-3 hàng `MsaaAttachment` | Gộp vào lịch QĐ-15 đổi thời điểm phục hồi thấy được ⇒ Q-P7, bước riêng có điều kiện (C3) |
| P-C10 | ADR 0019 8.2 `U_k` (`0019:767`: "target bị pin cả khung … nên lúc submit khung giữ đúng đỉnh của nó"); WP-LAYER 3.11 | Sau A1, nhiều target logic dùng chung một ô: "byte đang dùng" phải là byte **vật lý** (Σ ô phân biệt loại `Layer`/`EffectTransient` bị pin lúc submit), không là Σ target logic. Hôm nay hai số bằng nhau (chưa có tái dùng trong khung) | Đề nghị WP-LAYER b10 định nghĩa `U_k` theo ô phân biệt ngay (cùng giá trị hôm nay), để A1 không phải sửa `B_eff` (mục 9) |
| P-C11 | Nhánh `fix/render-device-lost` (#128) | Sau mất device, `render` trả `Error::Device` **trước** mọi việc chạm pool (`render_attempt` gọi `check_device`); ô pool vẫn sống trong sổ, texture vẫn bị giữ tới khi bỏ bộ vẽ. Bất biến "byte sổ = byte pool" phải đúng ở trạng thái đó | B1 có test riêng cho đường này; B1 merge sau #128 (mục 5) |

## 2. Hiện trạng thật của mã (`2518887`, suy ra từ mã)

| Hạng mục | Có gì | Liên quan |
|---|---|---|
| Sổ pool | `PoolBook` (`gpu/targets/book.rs:431-1061`): ô `InUse{reserved}`/`Idle{idle, since, reserved}`/`Persistent`; `acquire` lấy ô `Idle` cùng khoá đầy đủ, không có thì tạo (`:519-569`); `end_frame` chuyển `InUse` → `Idle`, `try_reserve` hạn mức (`:688-713`, `:982-1010`); `free` là nơi duy nhất bỏ ô (`:913-923`); `TargetKind{Viewport, Scene, MsaaAttachment, Layer}` (`:184-194`, `Layer` thêm ở WP-LAYER b3, chưa cấp) | A1, B |
| Pool GPU | `TargetPool::{acquire (:196), ensure_scene, release_idle, release_next_idle, end_frame (:415), fit_to_quota, bytes, bytes_transient (:477), created (:487)}` (`gpu/targets.rs`) | A1, B |
| Kế hoạch | `FramePlan::{declare (:337, K12 :350), node (:402), tree (:433-498), root (:527), validate (:580-780; K3 :616-625; đỉnh :763-779)}`, `Lifetimes::span` (`:299`, "Người nhận: WP-BLUR", chỉ test dùng) | A1, A2 |
| Dựng và encode | Nhánh viewport của `add_list`: `Demand { gpu: desc.bytes() }` (không trừ ô rảnh), thang thả attachment rồi viewport rảnh, `admit` bỏ `R`, rồi `acquire` (`gpu/draw.rs:1583-1640`); `msaa_attachments` một attachment mỗi **cỡ** cho cả khung (`:688-756`, `distinct` `:721`); `frame_plan` (`:995-1074`); `encode_plan` lấy ô của con từ `ChildLayer.slot` (`:1146-1151`) và tiêu thụ `BuiltLayer` một lần mỗi lớp (`:1191`); `encode_pass` một render pass, `passes += 1` (`:1274`, `:1296`) | A1, A2 |
| Byte của bộ vẽ | `gpu_bytes_held` = cố định + `targets.bytes()` + `textures.bytes()`; `held_without_scene` (`gpu/context.rs:684-700`); `texture_budget` (`:712-719`) | B |
| Sổ `ResourceLedger` | `resource/ledger.rs`: `ResourceKind` 8 loại (`:145-162`), `ladder_step` (`:208-217`), `Retention{Frame, Explicit, Retained}` (`:252-261`), `try_reserve` → `ResourceGrant` → `HeldGrant` → `commit`/`begin_release` → `confirm_released` → `maintain` (`:1074-1158`), `touch` (`:1104`), `device_lost` (`:1198`), `snapshot`; chỉ kho texture dùng (`gpu/textures.rs:79`); mô hình độc lập `graphics/texture/ownership_model.rs` | B |
| Thử lại | Chưa có QĐ-15 (`RedrawReason`, `quality_used`, `budget_generation` không có trong `src/`; WP-LAYER C-L2). `gpu/retry.rs` và R-L đến ở WP-LAYER b9. Có `Clock`, `ManualClock` (`time.rs:23`, `:40`), hạn đánh thức của vòng lặp (`platform/mod.rs:427`, `runtime/scheduler.rs:78`). Hai thử lại theo số khung (P-C9) | C |
| Bộ đếm công khai | `FrameStats::passes`, `targets_created`, `transient_peak_bytes` (`profile.rs:250-351`); `ResourceStats::viewport_textures`, `viewport_textures_created` (`resource/mod.rs:178-180`) | A, B |

Mô hình (tính, A.1) cho thấy độ lớn, **không** phải số đo; cây ngẫu nhiên của mô hình là phân bố tự đặt, không đại diện
giao diện thật.

| Cảnh (A.1) | Hôm nay (Σ ô) | A1 (một pass mỗi cha) | A1 + A2 (tách) | Pass (một / tách) |
|---|---|---|---|---|
| S20 (20 lớp anh em 600 × 450 px, gốc 1 mẫu) | 21.600.000 | 21.600.000 | 1.080.000 | 21 / 40 |
| S20, gốc 4 mẫu (path ở lớp chính) | 54.777.600 | 54.777.600 | 54.777.600 (không tách, P-C3) | 21 / 21 |
| S10x2 (10 lớp 400 × 300 px, mỗi lớp một con 200 × 150 px) | 6.000.000 | 4.920.000 | 600.000 | 21 / 30 |
| 16.687 cây ngẫu nhiên: byte so hôm nay, trung bình (p50) | 1 | 0,834 (0,845) | 0,775 (0,777) | pass ×1,414 (p50 ×1,471, lớn nhất ×1,781) |
| Như trên, chính sách SP (3.2.4: tách chỉ khi giảm byte) | 1 | — | 0,772 (p50 0,772); chọn tách ở 67,3 % ca | pass ×1,350 |

## 3. Thiết kế

### 3.1 Phạm vi và những gì KHÔNG làm

Làm: (A) cấp ô vật lý theo khoảng sống trong khung (A1) và tách pass cha 1 mẫu khi giảm byte (A2, nếu Q-P1 duyệt);
(B) sổ `ResourceLedger` cho pool, bất biến byte sổ = byte pool ở mọi trạng thái (B0–B2, B4), một sổ chung với texture chỉ
khi Q-P4 duyệt (B3); (C) lịch QĐ-15 theo phần tử (bảng R-E), bản ghi `quality_used`, (a) có phép kiểm `headroom`, thử lại
do bảo trì, hạn đánh thức đúng (C0–C2, C4), gộp hai thử lại theo số khung chỉ khi Q-P7 duyệt (C3).

KHÔNG làm: tách pass cha 4 mẫu (P-C3); dùng ô **to hơn** mô tả (khoá tái dùng QĐ-7 là khoá đầy đủ; mô hình A.1 cho thêm
khoảng 7 điểm % nhưng đổi uv ghép và khoá: Q-P10, nợ); nhận thêm lớp nhờ đỉnh vật lý thấp hơn (Q-P11; quyết định ngân
sách giữ y hôm nay); cache lớp `LayerKey`/`quality` trong khoá (WP-FXCACHE); đổi `max_gpu_bytes`; `B_eff` (WP-LAYER b10);
Blur/Glass ngoài phần target `EffectTransient` tự hưởng A1.

### 3.2 Phần A (#174): cấp ô theo khoảng sống, tách pass cha

#### 3.2.1 Vì sao cấp ô hai pha (bác cách "nhả ô ngay trong lúc dựng")

Cách thẳng là trả ô của con về một "danh sách rảnh trong khung" ngay khi lượt ghép con được ghi trong lúc dựng (thứ tự
dựng là tiền tố, thứ tự pass là hậu tố). Đọc mã cho thấy cách đó sai ở ba chỗ, nên **bác**:

1. Cha cấp target **sau** khi dựng nội dung (WP-LAYER 3.6 (iii)/(iv): cỡ `V` hay `V'` chỉ chốt sau dựng), tức sau khi
   con đã ghép. Nếu ô của con đã rảnh, cha có thể lấy đúng ô đó, mà pass đầu của cha đọc con: vi phạm K3.
2. Cha lùi sau dựng (D-L L8, L10) thì lượt ghép của con phát lại vào **ông**; ông có thể là pass 4 mẫu không tách được
   (P-C3), nên hai con mà ta đã cho dùng chung ô lại bị đọc trong **cùng** một pass.
3. Số mẫu của lớp chính chỉ biết **sau** khi dựng xong (`msaa_attachments` đọc `root.plan.has_path()`, `gpu/draw.rs:699`),
   nên lúc dựng không biết pass gốc có tách được không.

Vì vậy: **pha 1 (dựng)** chỉ *giữ chỗ logic*; **pha 2 (sau khi kế hoạch chốt)** gán ô vật lý bằng quét tuyến tính trên
khoảng sống của kế hoạch thật.

#### 3.2.2 A1: giữ chỗ logic, gán ô sau kế hoạch

- **Giữ chỗ (pha 1).** `TargetPool::claim(desc, kind) -> ClaimId` thay `acquire` ở nhánh viewport (`gpu/draw.rs:1628`) và
  ở chỗ cấp target lớp của WP-LAYER (3.6 (iii)/(iv)), **cùng** phép nhận chỗ đứng trước như hôm nay. Byte: có ô `Idle`
  cùng khoá thì giữ ô đó (chuyển `Claimed`, không thêm byte, đúng như `acquire` hôm nay chuyển `Idle` → `InUse`); không có
  thì thêm một "ô ảo" `desc.bytes()` vào `bytes_transient()`. Vì vậy `held_without_scene` tại **mọi** thời điểm dựng bằng
  đúng giá trị hôm nay, và mọi quyết định (`Demand`, thang thả, `admit` bỏ `R`, D-L `pre_ok`/`fin_ok`, `B_eff` bước 0)
  không đổi (I-P1). Không tạo texture ở pha 1.
- **Kế hoạch logic.** `FramePlan::declare` nhận `ClaimId` thay `PoolSlot`; `TransientDecl.slot` thành `Option<PoolSlot>`
  tới khi gán. Hàm thuần mới `FramePlan::spans() -> Vec<(usize, usize)>` (chỉ cấu trúc, K1; dùng lại vòng `first`/`last` của
  `validate`, `gpu/plan.rs:592-746`).
- **Gán (pha 2).** Module thuần mới `gpu/targets/alias.rs` (không `wgpu`): đầu vào là `(desc, đầu, cuối, ô đã giữ)` của
  từng target logic, đầu ra là ô cho mỗi target. Thuật toán: duyệt target theo pass đầu tăng dần; trước pass `p`, mọi target
  có pass cuối `< p` trả ô về danh sách rảnh trong khung; target mới lấy ô rảnh **cùng khoá đầy đủ** (chỉ số nhỏ nhất), không
  có thì dùng ô đã giữ của chính nó (ô `Claimed` hoặc ô ảo). Ô đã giữ mà không ai dùng thì trả về `Idle` (không đổi tuổi,
  như chưa từng bị lấy) hoặc bỏ (ô ảo). Chỉ ô ảo còn dùng mới được tạo texture (`TargetPool::acquire` cũ, tách phần tạo).
  Theo lớp mô tả, quét tuyến tính theo điểm đầu là **tối ưu** (đồ thị khoảng là đồ thị hoàn hảo): số ô của một khoá = độ
  chồng lớn nhất của khoá đó. Mô hình A.1 `assert` điều này ở 16.687 cây × 2 thứ tự (`check_assignment`).
- **Kiểm (K12 → K14).** `declare` thôi trả `SlotShared`. `validate` thêm K14 `AliasOverlap`: hai `TargetId` cùng một ô thì
  khoảng sống rời nhau. K2/K4 theo id vẫn giữ (id sau phải được ghi trước khi đọc; `Load` trên id chưa có nội dung là K4),
  K3 theo ô vật lý giữ (một pass không đọc và ghi cùng ô). Gán lỗi ⇒ K14 đỏ ⇒ đường lùi có sẵn của `sealed_plan`
  (`gpu/draw.rs:864-970`); bản debug `debug_assert`.
- **Encode.** `encode_plan` lấy ô của lượt ghép con từ `TargetId` của kế hoạch (`plan.transients()[id].slot`), không từ
  `ChildLayer.slot` (`:1146-1151`), vì hai con có thể dùng chung ô ở hai thời điểm. Mọi ô dùng trong khung bị pin tới
  `end_frame` như hôm nay (QĐ-14): wgpu chèn rào giữa các pass ghi rồi lấy mẫu cùng texture trong một encoder.
- **Attachment.** Đã dùng chung một ô mỗi cỡ cho cả khung (`gpu/draw.rs:721`); A1 không đổi gì thêm cho attachment
  (khoá đầy đủ khác cỡ không dùng chung).
- **Bộ đếm (Q-P12).** `targets_created` giảm (ít texture tạo hơn), `ResourceStats::viewport_textures` có thể giảm (ít ô hơn),
  `transient_peak_bytes` **không** đổi (đỉnh khoảng sống của cùng kế hoạch). Thêm `pub(crate)`
  `FrameWork::transient_physical_bytes` = Σ byte ô phân biệt dùng trong lần thử (cho test, bộ đo, và `U_k`).

#### 3.2.3 A2: tách pass cha 1 mẫu (chờ Q-P1)

- Cha 1 mẫu có `k ≥ 2` con có target thì pass của nó thành `k` **đoạn**: cây con thứ `i`, rồi đoạn `i` ghép con `i` cùng
  nội dung của cha tới trước lượt ghép con `i + 1` (đoạn 1 gồm cả nội dung đứng trước con 1; đoạn cuối gồm nội dung sau
  con cuối). Đoạn 1 `Load::Clear` (nền của cha), các đoạn sau `Load::Load`; mọi đoạn `Store`. Đích gốc: D (`Surface`),
  F (`R`, `Clear`), P (`R`, `Load` + vùng) đều nhận được `Load` ở đoạn sau (K4: đích đã có nội dung từ đoạn trước).
- Cha 4 mẫu (P-C3) và cha có ≤ 1 con: một pass như hôm nay.
- `PassWork::Draw(LayerIndex)` mang thêm khoảng batch `Range<u32>` của lớp (chỉ số trong `BatchPlan`). `encode_pass` tách
  hai phần: tải buffer instance một lần mỗi lớp (`BuiltLayer` hôm nay bị tiêu thụ một lần, `:1191`), rồi encode một khoảng
  batch mỗi pass; `passes += 1` mỗi đoạn. Ranh giới đoạn = chỉ số batch `BatchKind::Viewport`/ghép lớp của con thứ 2..k
  (batch ghép không bao giờ gộp, `gpu/batch.rs:75`).
- **Ảnh không đổi (lý thuyết, phải kiểm):** đích 8 bit lưu cùng định dạng giữa hai đoạn; blend trong một pass cũng đọc giá
  trị đã lưu của attachment, nên `Store` rồi `Load` cho cùng byte. Điều này là giả định về phần cứng (bộ nhớ tile có thể giữ
  độ chính xác khác) và **chưa kiểm**; A/B từng byte trên llvmpipe (6.3) là cổng, RTX là số đo khi có (#116).

#### 3.2.4 Chính sách tách SP (đề xuất, chờ Q-P1/Q-P2)

Mỗi lần thử lập **hai** kế hoạch logic (không tách, tách mọi cha 1 mẫu đủ điều kiện), gán ô cho cả hai bằng 3.2.2 (thuần
CPU, không tạo texture), chọn kế hoạch tách **chỉ khi** byte vật lý nhỏ hơn hẳn; bằng nhau thì giữ kế hoạch không tách (ít
pass hơn). Tất định theo cảnh và trạng thái pool. Hệ quả: cảnh không có lợi (vd. viewport cỡ khác nhau) giữ đúng số pass
và bộ đếm hôm nay (A/B 82/82 cả bộ đếm, I-P3). Mô hình A.1: chọn tách ở 67,3 % cây ngẫu nhiên, byte trung bình 0,772,
pass ×1,350. Phương án khác (để chủ dự án chọn ở Q-P1): luôn tách (pass ×1,414, byte 0,775); chỉ tách khi `kiểm` thiếu chỗ
(ít pass nhất nhưng bộ đếm phụ thuộc ngân sách và phải lập lại kế hoạch giữa dựng, phức tạp hơn nhiều; không khuyến nghị).

#### 3.2.5 Bất biến của A

- **I-P1** Mọi quyết định trong lúc dựng (bản ghi `admit_log`, `layer_denials`, kết cục D-L, `viewports_skipped`,
  `over_budget`, bỏ `R`) bằng hôm nay từng mục, ở mọi cảnh và mọi ngân sách (A1 chỉ đổi pha 2).
- **I-P2** Hai target logic cùng ô ⇒ cùng khoá đầy đủ và khoảng sống rời nhau; số ô mỗi khoá = độ chồng lớn nhất của khoá
  đó trong kế hoạch được chọn (tối ưu); `transient_physical_bytes` = mô hình CPU độc lập của cây (tính lại từ cây, không
  gọi `alias.rs`).
- **I-P3** Ảnh từng byte bằng hôm nay (A1 và A2), mọi golden và 82 ca `rt1_ab`; bộ đếm bằng hôm nay trừ
  `targets_created`, `viewport_textures`, `transient_physical_bytes` (A1) và `passes`, `transient_peak_bytes`,
  `gpu_passes_untimed` (A2, chỉ khi SP chọn tách), mỗi số bằng mô hình.
- **I-P4** Không pass nào đọc một ô mà pass sau trong cùng khung ghi lại trước khi lần đọc đó được encode (K3 + K14).

### 3.3 Phần B (#179): pool qua `ResourceLedger`

#### 3.3.1 Ánh xạ loại và nhóm

| `TargetKind` | `ResourceKind` | Nhóm khi dùng trong khung | Nhóm khi rảnh |
|---|---|---|---|
| `Viewport` | `ViewportTarget` | Khung | Giữ lại (`macon.viewport_pool`) |
| `Layer` | `EffectTransient` (ADR 0015 `0015:133`: "lớp nhóm opacity") | Khung | Giữ lại (cùng cache) |
| `EffectTransient` (WP-BLUR `bl4`) | `EffectTransient` | Khung | Giữ lại (cùng cache) |
| `MsaaAttachment` | `MsaaAttachment` | Khung | Giữ lại (cùng cache) |
| `Scene` (`R`) | `SceneTarget` | Bền, cache `macon.scene_target` riêng (như hôm nay) | — |

Một ô của sổ pool = **một** mục của sổ `ResourceLedger`, tính đúng một lần, dù ô đổi loại giữa các lần cấp
(`book.rs:552` gán lại `kind`): loại của mục là loại lúc **tạo** (byte theo loại không đổi khi ô được dùng lại cho loại
khác; ghi trong `//!`, câu hỏi phụ của Q-P4 nếu chủ dự án muốn byte theo loại lần cấp gần nhất).

#### 3.3.2 Thay đổi sổ (B0, thuần CPU)

- `ResourceLedger::retain(id, cache) -> bool`: mục sống nhóm Khung đổi sang Giữ lại; tầng 3 `try_reserve` trên `cache`;
  từ chối thì không đổi gì (người gọi thả ô như `retire_where` hôm nay). `ResourceLedger::unretain(id)`: tầng 3 `release`,
  về nhóm Khung (cho `unreserve_msaa`). Tầng 1 không đổi ở cả hai. Đẳng thức L2c (`0015` QĐ-4) mở rộng: `held` của cache =
  Σ tầng 3 của mục sống **đang** Giữ lại + grant mở.
- `graphics/texture/ownership_model.rs` (mô hình độc lập) thêm hai thao tác và phép kiểm L2c tương ứng; bộ ngẫu nhiên có
  sẵn của mô hình chạy thêm chúng.

#### 3.3.3 Sổ của pool, chế độ bóng (B1)

- `TargetPool` giữ một `ResourceLedger` riêng (ngân sách ∞ ở B1: không từ chối gì, chỉ hạch toán). Mỗi thao tác của sổ pool
  có một thao tác sổ tương ứng, ở **đúng một** chỗ: `PoolBook::create` ⇒ `try_reserve(kind, Frame)`, rồi `object_created`
  ngay khi `create_texture` trả về, rồi `commit` ở cuối lần thử khi có kết quả scope, **với mọi kết quả** (`ledger.rs:72-77`;
  giữa hai mốc byte ở `reserved`, I-L1 cộng cả `reserved`); `retire_where` giữ ⇒ `retain`; `unreserve_msaa` ⇒ `unretain`; `free` ⇒ `begin_release(last_submit)` rồi
  `confirm_released` ngay (pool thả handle ngay); `ensure_persistent` ⇒ như `create`.
- **Tiến độ GPU theo submit.** `Gpu` đếm submit; mỗi ô dùng trong khung `touch(id, submit)`; sau submit đăng ký
  `queue.on_submitted_work_done` (đọc mã wgpu: có trong wgpu 31; callback chạy khi `poll`/`maintain`) để báo
  `complete_up_to(epoch, submit)`. Trên `wasm32` callback cùng API (WebGPU `onSubmittedWorkDone`): chưa kiểm.
- **Mất device.** Dùng `GpuHealth` của #128: lần thử thấy mất device gọi `ledger.device_lost()` một lần (khoản chờ GPU trả
  hết); ô sống vẫn sống tới khi bộ vẽ bị bỏ (khớp #128: `render` trả `Error::Device` trước khi chạm pool).
- **OOM.** Lần thử có lỗi scope: ô vừa tạo vẫn là mục sống (`HeldGrant::commit` với mọi kết quả, `ledger.rs:72-77`); pool
  thả chúng theo luật có sẵn (attachment: `finish_attachments`, `gpu/context.rs:661-666`) ⇒ `begin_release`.
- Bản debug và mọi test: sau mỗi thao tác pool, `debug_assert` I-L1..I-L3 (3.3.5). Quyết định nhận chỗ không đổi.

#### 3.3.4 Đọc byte từ sổ (B2) và một sổ chung (B3)

- **B2.** `held_without_scene` và `gpu_bytes_held` đọc byte pool từ sổ (`held + reserved` theo loại pool) thay vì
  `targets.bytes()`. Bằng nhau theo I-L1, nên A/B 82/82 và bộ đếm không đổi. Nếu Q-P5 = có: cộng thêm `pending_release` của
  sổ pool (đổi quyết định ở ngân sách sát; bộ đếm nào đổi được liệt kê bằng mô hình trước khi đo).
- **B3 (chỉ khi Q-P4 = có).** Chuyển `ResourceLedger` lên `Gpu`, kho texture và pool cùng mượn; bỏ `texture_budget`; thang
  từ chối của sổ (bước 1–4) thay phần thang rời trong `draw.rs`. Đây là bước L, sẽ tách nhỏ và lập kế hoạch chi tiết sau khi
  Q-P4 quyết; không mô tả thêm ở đây.

#### 3.3.5 Bất biến của B (kiểm sau **mọi** thao tác pool, kể cả OOM và mất device)

- **I-L1** Với mỗi loại pool `k`: `ledger.held(k) + reserved(k)` = Σ `desc.bytes()` của ô sống có loại tạo `k` trong sổ pool.
- **I-L2** `ledger.held_cache(macon.viewport_pool)` = `PoolBook::held()` (ô `reserved`), và `MemoryLedger` báo cùng số.
- **I-L3** `ledger.pending_release()` = Σ byte ô đã thả mà submit cuối của chúng chưa xong (mô hình); sau `device_lost` = 0.
- **I-L4** Không mục nào của ô bị pin (`FramePins`) ở Releasing/AwaitingGpu; không thao tác sổ nào thả ô bị pin.
- **I-L5** Quyết định nhận chỗ và ảnh bằng hôm nay khi Q-P5 = không (B1, B2).

### 3.4 Phần C (#178): QĐ-15 đầy đủ, lịch theo phần tử (bảng R-E)

#### 3.4.1 Phần tử, chất lượng, trạng thái

- **Phần tử** = danh tính `LayerOrdinal` của WP-LAYER 3.12 (ổn định qua đổi target ↔ lùi, có `OVERFLOW`). WP-BLUR thêm
  bậc của lớp hiệu ứng (S-B, `changes/WP-BLUR.md` 3.10). Theo dõi tối đa `SEEN_MAX = 64` phần tử; phần tử thứ 65 trở đi vào
  nhóm chung `OVERFLOW` (một lịch), như `seen` của R-L.
- **Chất lượng ghi trong bản ghi khung** (`quality_used`, QĐ-15): `Full` | `Reduced(k)` (WP-BLUR) | `Fallback(nguyên nhân)`
  | `Skipped`; nguyên nhân ∈ {`Demand`, `B_eff`, `TooLarge`, `Oom`}. Bản ghi giữ thêm `cost_full` (byte target ở `Full`, từ
  lượt biên: `V`, attachment, `EffectTransient` theo mô hình byte của WP-BLUR) và biên damage của phần tử.
- **Máy trạng thái của một phần tử** (yêu cầu của #178: Full → Reduced → Fallback → Chờ thử → Kiểm ngân sách):

| Trạng thái | Vào khi | Ra khi |
|---|---|---|
| `Ok` | khung ghi `Full` | khung ghi khác `Full` vì ngân sách ⇒ `Chờ{n = 0, d}` |
| `Chờ{n, d}` (`Reduced`/`Fallback`, `n < N_RETRY_MAX`) | phần tử mới thiếu (K2 của R-E) hoặc thử theo hạn thất bại | tới `d` (cửa sổ hiện) ⇒ `Thử(hạn)`; thế hệ ngân sách đổi và `cost_full ≤ headroom` ⇒ `Thử(a)` |
| `Thử(hạn)` / `Thử(a)` | khung `QualityRetry` gồm biên phần tử vào damage | kết quả `Full` ⇒ `Ok`; còn thiếu ⇒ `Chờ{n + 1}` (hạn) hoặc `Chờ{n}` với `d ≥ t + T_MIN` (a) |
| `Hết lượt{n = N_RETRY_MAX}` | lần thử theo hạn thứ 6 thất bại | chỉ (a) |
| `TooLarge` | nguyên nhân `TooLarge` (tất định theo device, WP-BLUR S-B) | đổi cỡ đích/scale (thế hệ đổi); không thử theo hạn |

#### 3.4.2 Bảng R-E (nguồn duy nhất; mở rộng R-L, mô hình A.2)

Trạng thái toàn cục: `last` (lần thử gần nhất, mọi loại), `gs` (thế hệ đã xét); mỗi phần tử `(n, d, cost_full, biên)`.
`T(k) = min(0,5 s × 2^(k−1), 8 s)`, `T_MIN = 0,5 s`, `N_RETRY_MAX = 6`. `t` = `Clock::now()` đọc **một lần** lúc lập kế hoạch.

| Dòng | Sự kiện | Điều kiện | Chuyển |
|---|---|---|---|
| P1 | Lập khung tại `t`, thế hệ `g`, `headroom` | (`H ≠ ∅` hoặc `A ≠ ∅`) và (`last = None` hoặc `t ≥ last + T_MIN`); với `H = {e : d_e ≠ None, d_e ≤ t}` khi cửa sổ hiện, `H = ∅` khi ẩn (E4); `A = {e : cost_e ≤ headroom}` khi `g ≠ gs`, `A = ∅` khi `g = gs` | khung `QualityRetry`: damage ∪= biên của `H ∪ A` (chỉ phần tử đến hạn, QĐ-15); `last = t`, `gs = g` |
| P2 | 〃 | không P1; `A ≠ ∅` (nên `t < last + T_MIN`) | khung thường; `gs` giữ (chờ tới `last + T_MIN`) |
| P3 | 〃 | không P1, P2 | khung thường; `gs = g` (thế hệ đã xét) |
| K1 | Kết quả khung | phần tử `Full` hoặc không còn trong list | xoá phần tử |
| K2 | 〃 | phần tử thiếu, chưa theo dõi | `n = 0`, `d = max(t + T(1), last + T_MIN)` (bỏ vế sau khi `last = None`); quá `SEEN_MAX` ⇒ `OVERFLOW` |
| K3 | 〃 | phần tử thiếu, thuộc `H` | `n += 1`; `d = t + T(n + 1)` nếu `n < N_RETRY_MAX`, `None` nếu bằng |
| K4 | 〃 | phần tử thiếu, thuộc `A ∖ H` | `n` giữ; `d = max(d, t + T_MIN)` nếu `d ≠ None` |
| K5 | 〃 | phần tử thiếu, không thử | giữ |
| E1 | Thế hệ tăng: `set_budget`, `R` về/đi, đổi cỡ, **bảo trì trả byte** (`maintain` trả > 0, sổ của phần B), `B_eff` **không** tính (`0019:832`) | — | máy không đổi; vòng lặp xin **một** khung nếu P1 sẽ đúng, không thì hạn `last + T_MIN` |
| E2 | Khung không kết quả (validation, bỏ trước submit) | — | như K với tập của khung trước (R-L E3) |
| E3 | Mất device | — | xoá mọi phần tử, `last` giữ |
| E4 | Cửa sổ ẩn/thu nhỏ | — | không thử theo hạn (QĐ-15); `H` không vào hạn đánh thức |

**Hạn đánh thức** báo cho vòng lặp (cửa sổ hiện): `min` của `max(d_e, last + T_MIN)` qua mọi phần tử có hạn, và
`last + T_MIN` khi P2 đang chờ. Cửa sổ ẩn: chỉ vế P2. **Kẹp `max(·, last + T_MIN)` là bắt buộc:** phần tử có `d_e` cũ hơn
`last + T_MIN` (vd. không vừa `headroom` ở một lần thử (a) vừa xong) cho hạn nằm trong quá khứ; vòng lặp đánh thức ở hạn đó,
P1 sai vì chưa đủ `T_MIN`, hạn không đổi ⇒ đánh thức lặp không ngủ. Mô hình A.2 `assert` "hạn đánh thức > `t`" sau mọi khung
hiện. Lần chạy đầu của mô hình (hạn đánh thức không phân biệt ẩn/hiện) bắt ca cửa sổ ẩn: hạn đã qua mà không thử ⇒ hạn
đánh thức nằm trong quá khứ; vì vậy E4 loại `H` khỏi hạn đánh thức khi ẩn. Mô hình **chưa** mô hình hoá hạn đánh thức
khi ẩn (chỉ bỏ phép kiểm sau khung ẩn): C2 kiểm điều này bằng test headless (6.4).

#### 3.4.3 Bất biến của C (mô hình A.2: 100.000 chuỗi, 0 vi phạm)

- **I-R1** `0 ≤ n ≤ N_RETRY_MAX`; `d ≠ None ⇒ n < N_RETRY_MAX`; số phần tử theo dõi ≤ `SEEN_MAX + 1`.
- **I-R2** Hai khung thử bất kỳ cách nhau ≥ `T_MIN` (≤ 2 khung thử mỗi giây, mọi nguồn: hạn, (a), bảo trì): không livelock.
- **I-R3** Trong một đợt của một phần tử (từ K2 tới K1/E3), số lần thử theo hạn ≤ `N_RETRY_MAX`.
- **I-R4** Sau mọi khung hiện, hạn đánh thức là `None` hoặc `> t`: không đánh thức lặp. Không khung nào do lịch sinh ra
  ngoài hạn đánh thức hay khung E1 xin (nội dung tĩnh, lỗi kéo dài: số khung `QualityRetry` trong 120 s ≤
  `N_RETRY_MAX × số phần tử + số lần thế hệ tăng`).
- **I-R5** Một phần tử: đúng lịch của R-L (A.2: 500; 1.500; 3.500; 7.500; 15.500; 23.500 ms, khớp I-L10 của WP-LAYER).
- **I-R6** Phần tử mới không đặt lại `n` của phần tử khác (khác R-L; A.2 ca hai phần tử lệch pha).
- **I-R7** Damage của khung thử chỉ gồm biên của phần tử trong `H ∪ A`.

**Giá của lịch theo phần tử (Q-P6).** Hai phần tử lỗi kéo dài lệch pha cho 12 khung thử trong 25 s (A.2: A ở 500 … 23.500,
B ở 2.000; 3.000; 5.000; 9.000; 17.000; 25.000), vì mỗi phần tử có `N_RETRY_MAX` lượt riêng; R-L (một lịch) gộp B vào lịch
của A. Đúng chữ QĐ-15 nhưng nhiều khung hơn; I-R2 vẫn chặn tần suất.

## 4. Bất biến (tổng hợp)

I-P1..I-P4 (3.2.5), I-L1..I-L5 (3.3.5), I-R1..I-R7 (3.4.3). Cộng: **I-X1** không mục `pub` mới nào ngoài các mục chủ dự
án duyệt ở 8.2; **I-X2** `check_boundaries.py` xanh mỗi bước (`runtime/` không import `gpu`: hạn đánh thức của C đi qua
kiểu trung tính của WP-LAYER b9); **I-X3** biên dịch `wasm32` mỗi bước (callback `on_submitted_work_done`, `Clock`).

## 5. Các bước (PR nhỏ, tuần tự trong mỗi phần)

Cỡ gồm test: S < 300 dòng, M 300–700. **Cổng chung mỗi bước** như WP-LAYER mục 5 (lệnh CI trên home1 qua
`remote-check.sh`, `cargo doc -D warnings`, `generate_codemap --check`, `check_boundaries.py`, `cargo check --target
wasm32-unknown-unknown`, GPU tuần tự `MACON_REQUIRE_GPU=1`).

| Bước | Nội dung và tệp | Test đỏ trước | Cần | Cỡ |
|---|---|---|---|---|
| **pa0** | Đo baseline trên home1, không đổi sản phẩm: S20, S20 gốc 4 mẫu, S10x2 (cần lớp lồng của WP-LAYER b6) trên `main`: `transient_peak_bytes`, Σ ô (`TargetPool::book`), `targets_created`, `passes`, `encode_ns`/`render` ABBA; 82 sha256 + bộ đếm `rt1_ab`. Đăng ký ngân sách 7 **trước** khi đo | — | WP-LAYER b8 | S |
| **pa1** | `gpu/targets/alias.rs` (thuần), `FramePlan::spans`, K12 → K14 trong `gpu/plan.rs`; chưa nối vào bộ vẽ | `alias_matches_interval_model` (≥ 10.000 kế hoạch ngẫu nhiên; oracle: độ chồng lớn nhất theo khoá, viết riêng trong test), `alias_never_same_pass`, `alias_keeps_full_key`, `k14_rejects_overlap`, `k14_accepts_disjoint`, `declare_allows_shared_slot` | WP-LAYER b3 | M |
| **pa2a** | `TargetPool::claim` + ô ảo, `bytes_transient` gồm ô ảo; bộ vẽ gọi `claim` rồi gán **một-một** (chưa dùng chung): tái cấu trúc thuần | A/B 82/82 ảnh **và** mọi bộ đếm bằng pa0; `claim_bytes_equal_acquire` (bản ghi `admit_log` từng mục bằng `main` trên bộ cảnh WP-LAYER); `claim_reuses_idle_like_acquire` | pa1, WP-LAYER b7 | M |
| **pa2b** | Bật gán theo khoảng sống (A1); `encode_plan` lấy ô theo `TargetId`; `transient_physical_bytes` | `alias_cousins_share_slot` (S10x2: 4.920.000 B), `alias_s20_single_pass_no_gain` (21.600.000 B), `alias_decisions_unchanged` (I-P1), `alias_images_unchanged` (I-P3), `alias_child_fallback_into_msaa_parent` (P-C3 ca 2 của 3.2.1) | pa2a | M |
| **pa3a** | (Q-P1) Kế hoạch tách: `PassWork::Draw` mang khoảng batch, `FramePlan::tree` tách cha 1 mẫu, chính sách SP (CPU) | `split_plan_matches_model` (≥ 10.000 cây: pass, đỉnh, byte vật lý = A.1), `split_never_on_four_samples`, `sp_ties_keep_single_pass`, `split_segments_cover_batches_once` | pa2b | M |
| **pa3b** | Encode theo đoạn (`encode_pass` tách tải/encode), SP trong bộ vẽ | `split_s20_one_target` (1.080.000 B, 40 pass), `split_images_equal_unsplit` (A/B từng byte mọi golden lớp + 82 ca, tách bật/tắt), `split_root_partial_and_direct`, `split_post_multiplied_surface` | pa3a | M |
| **pa4** | Ngẫu nhiên GPU ≥ 2.000 cảnh (byte vật lý = mô hình, ảnh tách = không tách), kit đột biến phần A (6.5), bộ đo và số đo 7 | — | pa3b | M |
| **pb0** | `ResourceLedger::{retain, unretain}`, L2c mở rộng; `ownership_model.rs` thêm hai thao tác | `retain_charges_soft_quota_once`, `retain_refused_changes_nothing`, `unretain_returns_tier3`, bộ ngẫu nhiên của mô hình độc lập chạy thêm hai thao tác | — | M |
| **pb1** | Sổ bóng của pool (3.3.3), tiến độ theo submit, mất device, OOM | `pool_ledger_matches_book_random` (CPU, ≥ 100.000 thao tác: `acquire`/`end_frame`/`release_idle`/`fit_to_quota`/`attach`/`detach`/`ensure_scene`/`drop_scene`/lỗi scope/mất device, kiểm I-L1..I-L4 sau mỗi thao tác), `pool_ledger_pending_until_submit_done`, `pool_ledger_device_lost_frees_pending` (cùng mẫu device thật của #128), `pool_ledger_oom_attempt` (cờ lỗi tiêm) | pb0, #128 | M |
| **pb2** | Byte pool đọc từ sổ (3.3.4); Q-P5 quyết phần `pending_release` | A/B 82/82 + bộ đếm (Q-P5 = không); nếu có: `pending_counts_toward_hard_cap` và danh sách bộ đếm đổi theo mô hình | pb1 | S |
| **pb3** | (Chỉ khi Q-P4 = có) một sổ chung; lập kế hoạch chi tiết riêng trước khi làm | — | pb2 | (L, tách sau) |
| **pb4** | Kit đột biến phần B, A/B cuối | — | pb2 | S |
| **pc0** | `gpu/retry.rs` (của WP-LAYER b9) thêm `RetryBook` theo phần tử, bảng R-E (thuần, đồng hồ ms) | bản Rust của A.2: ca một phần tử (I-R5), hai phần tử lệch pha (I-R6), `retry_wake_clamped_to_spacing` (I-R4), `retry_too_large_not_timed`, `retry_overflow_group`, ngẫu nhiên 100.000 chuỗi với cài đặt thứ hai viết theo bảng (I-R1..I-R4) | WP-LAYER b9 | M |
| **pc1** | Bản ghi khung: `quality_used`, `cost_full`, biên; damage chỉ phần tử đến hạn; (a) với `headroom`; E1 do bảo trì | `retry_damage_only_due_elements`, `retry_generation_needs_headroom`, `retry_maintenance_requests_one_frame`, `retry_beff_change_not_generation` | pc0, WP-BLUR `bl10` (bậc `Reduced`), pb1 (bảo trì của sổ pool) | M |
| **pc2** | Hạn đánh thức theo phần tử, cửa sổ ẩn, headless đồng hồ ảo | `retry_headless_frames_only_at_wake` (`ManualClock`, đếm submit 120 s), `retry_hidden_window_no_timed_wake`, `retry_window_wake_merges_app_deadline` | pc1 | M |
| **pc3** | (Chỉ khi Q-P7 = có) `RETRY_AFTER_FRAMES` của `R` và `AttachmentRetry` thành phần tử QĐ-15 | test có sẵn của `R`/MSAA đổi từ "8 khung" sang hạn đồng hồ (mỗi test một dòng R-E) | pc2 | M |
| **pc4** | Kit đột biến phần C, số đo 7 | — | pc2 | S |

**Tổng: 17 bước** (pa0–pa4: 7; pb0–pb4: 5; pc0–pc4: 5), trong đó pb3 và pc3 có điều kiện (Q-P4, Q-P7), pa3a/pa3b chờ
Q-P1. Không bước nào quá M trừ pb3 (sẽ tách khi lập kế hoạch riêng).

**Thứ tự merge và phụ thuộc.**
- Phần A: WP-LAYER b8 (lớp vẽ được, lồng b6, thang b7) → pa0 → pa1 (chỉ cần b3; có thể sớm hơn) → pa2a → pa2b → [Q-P1]
  pa3a → pa3b → pa4.
- Phần B: pb0 (độc lập) → #128 merge → pb1 → pb2 → pb4 → [Q-P4] pb3.
- Phần C: WP-LAYER b9 → WP-BLUR `bl10` → pc0 (có thể trước `bl10`, chỉ cần b9) → pc1 (cần pb1 cho E1 bảo trì; nếu pb1 chưa
  có thì E1 bảo trì để sau, ghi trong PR) → pc2 → [Q-P7] pc3 → pc4.
- Ba phần không chạm cùng hàm ngoài: `gpu/targets.rs` (A: `claim`; B: sổ bóng) và `gpu/context.rs` (B: byte; C: hạn). Merge A
  trước B ở hai tệp đó, mỗi PR rebase lên PR trước.

### 5.1 Điều kiện bắt đầu từng bước

| Bước | Chờ mã | Chờ quyết định (8.2) |
|---|---|---|
| pa0 | WP-LAYER b8 merge | ngân sách mục 7 đã commit (tệp này) |
| pa1 | WP-LAYER b3 (`TargetKind::Layer` đã có) | — |
| pa2a | pa1, WP-LAYER b7 | — |
| pa2b | pa2a | Q-P12 (giá trị bộ đếm công khai giảm) |
| pa3a, pa3b | pa2b | Q-P1, Q-P2 |
| pb0 | — | — |
| pb1 | pb0, #128 merge | — |
| pb2 | pb1 | Q-P5 (không quyết thì làm nhánh "không") |
| pb3 | pb2 | Q-P4, kế hoạch chi tiết riêng |
| pc0 | WP-LAYER b9 merge | Q-P6, Q-P8 |
| pc1 | pc0; `bl10` cho bậc `Reduced` (không có thì chỉ `Full`/`Fallback`, ghi trong PR); pb1 cho E1 bảo trì | — |
| pc3 | pc2 | Q-P7 |

Q-P3 không chặn bước mã nào (pa2b dùng số vật lý `pub(crate)`); Q-P9 chỉ đổi thứ tự với WP-BLUR.

## 6. Kiểm chứng

### 6.1 Mô hình tham chiếu (CPU, độc lập với mã sản phẩm)

- **A:** bản Rust của `pool_model.py` trong test (`gpu/targets/alias/tests.rs`): tính byte vật lý từ **cây** (không từ
  `FramePlan`), bằng độ chồng lớn nhất theo khoá; so với `alias.rs` trên kế hoạch thật. Cùng phân bố cây với A.1 (seed cố
  định) để số khớp phụ lục.
- **B:** mô hình sổ: mảng ô `{desc, loại tạo, trạng thái, submit cuối}` và tập khoản chờ; tính I-L1..I-L3 từ mảng, so với
  `ResourceLedger::snapshot()` sau mỗi thao tác.
- **C:** cài đặt thứ hai của R-E viết thẳng từ bảng 3.4.2 (như A.8 của WP-LAYER), so trạng thái sau mọi sự kiện với
  `RetryBook`.

### 6.2 Golden

Không golden mới: mọi phần đòi ảnh **không đổi** (I-P3). Không chạy `MACON_UPDATE_GOLDEN`.

### 6.3 A/B từng byte

`rt1_ab` 82 ca + mọi golden lớp của WP-LAYER, ảnh và bộ đếm, ở pa2a (mọi bộ đếm), pa2b, pa3b (tách bật/tắt qua móc
`#[cfg(test)]`), pb2. Bộ đếm được phép đổi và giá trị mới: I-P3.

### 6.4 Ngẫu nhiên có oracle

pa4 (GPU ≥ 2.000 cảnh: lớp lồng ≤ 4 tầng, viewport, path; byte vật lý = mô hình 6.1, ảnh tách = không tách từng byte),
pb1 (CPU ≥ 100.000 thao tác), pc0 (CPU 100.000 chuỗi), pc2 (headless: vòng lặp mô phỏng chỉ sinh khung ở hạn đánh thức hoặc
khi được xin, như `retry_schedule_wake_only_after_p3` của WP-LAYER).

### 6.5 Kit đột biến (≥ 15; dự kiến 20)

| # | Đột biến | Test bắt |
|---|---|---|
| PP-1 | Trả ô **trước** pass dùng cuối (cùng pass dùng lại) | `alias_never_same_pass`, K14/K3 |
| PP-2 | Gán ô khác khoá (chỉ so cỡ) | `alias_keeps_full_key`, K11 |
| PP-3 | `claim` cộng byte cả khi giữ ô `Idle` | `claim_bytes_equal_acquire` |
| PP-4 | Cha dùng lại ô của chính con nó | `alias_matches_interval_model`, K3 |
| PP-5 | `encode_plan` lấy ô từ `ChildLayer.slot` | `alias_images_unchanged` |
| PP-6 | Tách cha 4 mẫu | `split_never_on_four_samples`, K13 |
| PP-7 | Ranh giới đoạn lệch một batch | `split_images_equal_unsplit`, `split_segments_cover_batches_once` |
| PP-8 | SP chọn tách khi bằng byte | `sp_ties_keep_single_pass` |
| PP-9 | `free` không `begin_release` | `pool_ledger_matches_book_random` |
| PP-10 | `retain` không tầng 3 | `retain_charges_soft_quota_once`, I-L2 |
| PP-11 | Báo xong theo submit bỏ qua thế hệ device | `pool_ledger_device_lost_frees_pending` |
| PP-12 | Ô tạo trong lần thử lỗi không `commit` | `pool_ledger_oom_attempt` |
| PP-13 | Hạn đánh thức không kẹp `last + T_MIN` | `retry_wake_clamped_to_spacing` |
| PP-14 | Cửa sổ ẩn vẫn đưa `H` vào hạn đánh thức | `retry_hidden_window_no_timed_wake` |
| PP-15 | Phần tử mới đặt lại `n` của phần tử khác | ca hai phần tử lệch pha |
| PP-16 | Thử (a) tăng `n` | ngẫu nhiên pc0 (cài đặt thứ hai) |
| PP-17 | `TooLarge` thử theo hạn | `retry_too_large_not_timed` |
| PP-18 | Damage gồm phần tử chưa đến hạn | `retry_damage_only_due_elements` |
| PP-19 | E1 do bảo trì bỏ khoảng `T_MIN` | `retry_maintenance_requests_one_frame` |
| PP-20 | `B_eff` đổi tính là thế hệ | `retry_beff_change_not_generation` |

### 6.6 Adapter

Như WP-LAYER 6.6: llvmpipe home1 là cổng; số ms GPU thật chỉ trên RTX (#116), không nghiệm thu trên home1.

### 6.7 Điều kiện đóng issue

| Issue | Đòi hỏi của issue | Đóng khi |
|---|---|---|
| #174 | lớp anh em không chồng dùng chung target theo thời gian sống, "ngân sách đo được"; không sang Blur/Glass | pa2b (và pa3b nếu Q-P1 = có) merge; N-P1, N-P2 bằng mô hình trên home1; N-P3 82/82; N-P4, N-P5 trong ngân sách; pa4 xanh; PP-1..PP-8 bị bắt. Q-P1 = không thì S20 giữ 21.600.000 B: đóng chỉ khi chủ dự án chấp nhận điều đó trong câu trả lời Q-P1 |
| #179 | "tổng byte ledger = byte pool (bất biến), không đổi kết quả vẽ (A/B)" | pb1, pb2 merge; N-L1 (I-L1..I-L4 gồm OOM tiêm và mất device thật), I-L5 qua A/B 82/82; N-L2; PP-9..PP-12 bị bắt. pb3 theo Q-P4: giữ #179 mở hoặc issue mới (8.4) |
| #178 | QĐ-15 đầy đủ, "ngân sách đo được và mô hình tham chiếu/bảng trạng thái" | pc0–pc2 (và pc3 nếu Q-P7 = có) merge; bảng R-E là nguồn duy nhất, cài đặt thứ hai khớp trên 100.000 chuỗi; N-R1, N-R2 qua `ManualClock`; PP-13..PP-20 bị bắt |

## 7. Ngân sách đo (ĐĂNG KÝ TRƯỚC khi đo; quy tắc đo của WP-LAYER 7.3, ABBA 24 vòng, ba kết luận)

| # | Hạng mục | Ngân sách đề xuất | Loại | Đo ở |
|---|---|---|---|---|
| N-P1 | Byte vật lý S20 / S20 gốc 4 mẫu / S10x2 | Sau pa2b: 21.600.000 / 54.777.600 / 4.920.000 B; sau pa3b (SP): 1.080.000 / 54.777.600 / 600.000 B; mỗi số **bằng** mô hình A.1 | tất định, CI | bộ đếm `transient_physical_bytes`, `TargetPool::book` |
| N-P2 | Pass S20 / S10x2 sau pa3b | 40 / 30 (bằng A.1); cảnh không có lợi: số pass hôm nay | tất định, CI | `passes` |
| N-P3 | Ảnh | 82/82 + mọi golden lớp, từng byte (pa2a, pa2b, pa3b, pb2) | tất định | `rt1_ab --ignored` |
| N-P4 | CPU khung không lớp (`encode_ns`, `render`, cảnh S0 của WP-LAYER 7.2) | ≤ +2 % trung vị vòng sạch so `main` (như N-1 của WP-LAYER) | đo | home1, chưa đo |
| N-P5 | CPU lập kế hoạch S20 (SP lập hai kế hoạch, gán hai lần) | ≤ +10 % `encode_ns` so pa0; đề xuất, chưa có cơ sở: chốt sau pa2b, **trước** pa4 (như Q-L8) | đo | home1, chưa đo |
| N-P6 | GPU S20 tách so không tách | Chỉ báo (llvmpipe không đại diện băng thông `Load`/`Store` của GPU tile); RTX khi có (#116). Cảnh đo GPU ≤ 16 pass (P-C4) | đo, không cổng | RTX, chưa đo |
| N-L1 | I-L1..I-L4 | 0 vi phạm trên ≥ 100.000 thao tác CPU và mọi test GPU | tất định | test |
| N-L2 | CPU khung không lớp sau pb1 (sổ bóng) | ≤ +2 % (như N-P4) | đo | home1, chưa đo |
| N-R1 | Số khung `QualityRetry` trong 120 s đồng hồ ảo, nội dung tĩnh, lỗi kéo dài | 1 phần tử: đúng 6 (500 … 23.500 ms); 2 phần tử lệch pha: đúng 12 (A.2); cửa sổ ẩn: 0 khung theo hạn | tất định | test headless |
| N-R2 | Khoảng cách hai khung thử | ≥ 500 ms ở mọi chuỗi (I-R2) | tất định | test |

Đổi quy tắc sau khi thấy số ⇒ lượt đo vô hiệu, đăng ký lại (WP-LAYER 7.3).

## 8. Rủi ro, câu hỏi, chưa kiểm

### 8.1 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| RP-1 | Tách pass làm chậm GPU tile (mỗi đoạn `Load`/`Store` cả vùng của cha) | SP chỉ tách khi giảm byte; N-P6 đo RTX; có thể giới hạn số đoạn (tham số, mặc định không giới hạn) |
| RP-2 | `Store`/`Load` giữa đoạn khác byte so một pass trên một backend nào đó | A/B từng byte là cổng (llvmpipe); RTX chỉ đo được qua `gpu-run`; nếu lệch: tắt tách trên backend đó (câu hỏi lúc đó) |
| RP-3 | Tái cấu trúc `claim` đổi quyết định ngân sách ngầm | pa2a tách riêng, bản ghi `admit_log` từng mục và A/B mọi bộ đếm |
| RP-4 | `on_submitted_work_done` không gọi nếu không `poll` (cửa sổ đứng yên) ⇒ `pending_release` treo | B1 chỉ bóng; bảo trì ở `fit_memory`/đầu khung; Q-P5 chỉ quyết sau khi đo phân bố `pending_release` |
| RP-5 | Lịch theo phần tử sinh nhiều khung thử hơn R-L | I-R2 chặn ≤ 2 khung/giây; Q-P6 |
| RP-6 | Ba phần chạm `gpu/targets.rs`, `gpu/context.rs` cùng WP-BLUR `bl4`–`bl11` | Thứ tự merge mục 5; mỗi PR một ý; Q-P9 |
| RP-7 | Dùng chung ô làm mất ô dự phòng của khung sau (ít ô `Idle` hơn ⇒ khung sau tạo lại) | Cùng cảnh: khung sau cùng kế hoạch nên cùng số ô; đo `targets_created` khung 2 (bằng 0) trong `alias_cousins_share_slot` |

### 8.2 Câu hỏi cho chủ dự án (chưa quyết; kế hoạch không tự quyết)

| # | Câu hỏi | Đổi hành vi thấy được / API | Khuyến nghị |
|---|---|---|---|
| Q-P1 | Cho phép **tách pass cha** (A2) để S20 đạt 1.080.000 B? Không tách thì #174 chỉ có A1 (S20 giảm 0 %, cây lồng giảm) | Có: `FrameStats::passes` (doc `profile.rs:250` phải sửa), `transient_peak_bytes`, `gpu_passes_untimed` đổi ở cảnh SP chọn tách; ảnh không đổi (phải A/B) | Có, với chính sách SP (3.2.4) |
| Q-P2 | Phạm vi tách: lớp **và** viewport, hay chỉ lớp | Như Q-P1; chỉ lớp thì cảnh viewport giữ nguyên mọi bộ đếm | Lớp và viewport (SP đã giữ nguyên cảnh không có lợi) |
| Q-P3 | Tiêu chí bộ nhớ sau #174 cho ADR 0019 mục 6 (PR tài liệu riêng): "byte vật lý = mô hình cấp ô theo khoá đầy đủ trên kế hoạch SP", S20 = 1.080.000 B. Giữ `transient_peak_bytes` là đỉnh khoảng sống (doc công khai giữ) và số vật lý chỉ `pub(crate)`, hay công khai số vật lý (trường mới) / đổi nghĩa | Công khai số vật lý = API mới; đổi nghĩa = đổi doc công khai | Giữ nghĩa cũ; số vật lý `pub(crate)`; công khai sau nếu `macon-ui` cần |
| Q-P4 | **Một sổ chung** cho texture ứng dụng và pool (QĐ-4 đầy đủ, B3) | Có: `create_texture` dưới ngân sách sát có thể thành công nhờ thả ô rảnh của pool (hôm nay `Error::Budget`) | Có về lâu dài, nhưng WP riêng sau pb2; #179 đóng bằng sổ của pool + I-L1..I-L5 |
| Q-P5 | Tính byte **chờ GPU** của pool vào trần cứng (chữ QĐ-4 "mục chờ trả đều tính") | Có: từ chối lớp/viewport nhiều hơn ở ngân sách sát | Có, nhưng quyết sau khi pb1 đo phân bố `pending_release` |
| Q-P6 | Lịch QĐ-15 **theo phần tử** thay lịch chung của R-L | Có: số khung `QualityRetry`, `effects_retried` khác (vd. 12 thay ~7 khung với hai phần tử lệch pha) | Có (đúng ADR), không gom phần tử |
| Q-P7 | Đổi hai thử lại **theo số khung** (`R`, attachment MSAA) sang lịch đồng hồ QĐ-15 | Có: thời điểm `R`/4 mẫu phục hồi đổi (8 khung → 0,5 s, 1 s, …) | Có, bước riêng pc3, sau khi E-D4 chốt số tạm của `R` |
| Q-P8 | Thử theo hạn (b) có cần kiểm `headroom` không (ADR không đòi) | Có: ít khung thử vô ích hơn, nhưng lệch ADR | Không: giữ ADR, chỉ (a) kiểm |
| Q-P9 (PM) | Thứ tự với WP-BLUR: phần A trước `bl4` (để `EffectTransient` hưởng A1 ngay) hay sau `bl9` | Không | Phần A sau WP-LAYER b8, trước `bl4` nếu lịch cho phép; nếu không, sau `bl9` kèm việc rebase ghi trong PR |
| Q-P10 | Cho ô **to hơn** mô tả dùng chung (A.1: byte trung bình 0,701 so 0,775) | Đổi khoá tái dùng QĐ-7, uv ghép | Không ở WP này; nợ |
| Q-P11 | Cho phép nhận thêm lớp nhờ đỉnh vật lý thấp hơn (ngân sách theo vật lý dự kiến) | Có: ít lớp lùi hơn ở ngân sách sát | Không ở WP này (I-P1 giữ quyết định y hôm nay); nợ |
| Q-P12 | A1 (pa2b) làm **giá trị** `FrameStats::targets_created` và `ResourceStats::viewport_textures` nhỏ hơn ở cảnh có target cùng khoá khoảng sống rời (S10x2, cây lồng); nghĩa trong doc không đổi. Chấp nhận như hệ quả của #174? | Có: cùng cảnh, bộ đếm công khai báo số khác `main` (test của ứng dụng so số tuyệt đối sẽ đổi) | Có (đó là mục đích của #174); PR liệt kê cảnh và số mới theo mô hình |

### 8.3 Chưa kiểm

- Tách pass cho cùng byte trên mọi backend (3.2.3, RP-2): chỉ lập luận; llvmpipe là cổng, RTX chưa đo.
- `Load` trên texture surface của cửa sổ ở đoạn 2..k (D trên cửa sổ): wgpu cho `LoadOp::Load` với surface texture, chưa chạy
  với nhiều pass mỗi khung trên mọi backend; bề mặt `PostMultiplied` có pass chia alpha cuối (không đổi).
- `on_submitted_work_done` trên `wasm32` và khi cửa sổ đứng yên (RP-4).
- Mô hình A.1 dùng phân bố cây tự đặt; số trung bình không đại diện giao diện thật. Chỉ S20, S20 gốc 4 mẫu, S10x2 là số
  chắc (tính từ định nghĩa).
- Mô hình A.2 không mô hình hoá hạn đánh thức khi cửa sổ ẩn, `headroom` thật, hay bậc `Reduced` (chỉ `cost` 50/150 so
  `headroom` 100).
- Số đoạn tối đa một cha (giới hạn timestamp, P-C4) và chi phí CPU lập hai kế hoạch (N-P5).
- Cách `claim` tương tác với dựng lại lớp (WP-LAYER 3.6 (iv), `layer_rebuild_keeps_child_target`): suy ra là không đổi gì
  (dựng lại không giữ chỗ lại cho con), kiểm ở pa2a.
- Byte theo loại khi ô dùng lại cho loại khác (3.3.1): chọn "loại lúc tạo", chưa đối chiếu `ResourceStats` công khai.
- Nhánh #128 chưa merge: mọi tham chiếu tới `check_device`/`GpuHealth::is_lost` theo nhánh `fix/render-device-lost`.

### 8.4 Nợ kỹ thuật (mỗi khoản cần issue; kế hoạch không tạo issue)

| Khoản | Nguồn | Issue |
|---|---|---|
| Tách pass cha 4 mẫu (attachment `Store` giữa đoạn, đổi K13) | P-C3 | chưa có: PM tạo |
| Ô to hơn mô tả dùng chung | Q-P10 | chưa có: PM tạo |
| Ngân sách theo đỉnh vật lý dự kiến | Q-P11 | chưa có: PM tạo |
| Một sổ chung texture + pool | Q-P4, pb3 | chưa có (hoặc giữ #179 mở tới pb3) |
| Trần `MAX_TIMED_PASSES` với cảnh tách nhiều đoạn | P-C4 | chung N-9 của WP-BLUR |
| Sửa ADR 0019 mục 6 theo Q-P3 | Q-P3 | PR tài liệu riêng khi Q-P3 quyết |

## 9. Quan hệ với WP-LAYER (b4..b10) và WP-BLUR

- **WP-LAYER b4–b8:** WP này không đổi D-L, thang `kiểm`, `alpha_scale`, damage. Nó chỉ thay **chỗ** cấp ô: `acquire` ở
  3.6 (iii)/(iv) thành `claim` (pa2a), cùng byte. Không bước GPU nào merge trước b8. Test của b4–b8 phải xanh nguyên vẹn
  sau pa2a/pa2b (I-P1, I-P3); `layer_target_reuse_frames` (b4) đổi kỳ vọng `targets_created` chỉ khi cảnh của nó có hai
  lớp cùng khoá khoảng sống rời (hôm nay: ba lớp anh em dưới gốc, cùng pass cuối, nên **không** đổi ở A1; đổi ở A2 nếu SP
  chọn tách: test ghi rõ cả hai số).
- **WP-LAYER b9 (R-L):** phần C xây trên `gpu/retry.rs` của b9, giữ R-L làm trường hợp riêng một phần tử (I-R5). Bộ đếm
  `effects_deficient`, `effects_retried` (công khai ở b9) giữ nghĩa; giá trị đổi theo Q-P6.
- **WP-LAYER b10 (`B_eff`):** đề nghị b10 định nghĩa `U_k` = Σ byte **ô phân biệt** loại `Layer`/`EffectTransient` bị pin
  lúc submit (P-C10), bằng `transient_physical_bytes` của A1; hôm nay cùng giá trị. `B_eff` bước 0 vẫn cộng byte **giữ chỗ**
  (logic) như 3.8 của WP-LAYER (I-P1), không cộng byte vật lý.
- **WP-BLUR:** `EffectTransient` (`bl4`) tự hưởng A1 (khoá đầy đủ) mà không cần sửa C-B8: ping-pong trong lớp vẫn một
  `TargetId`; dùng chung giữa lớp (N-4 của WP-BLUR, cùng #174) là A1. Phần B ánh xạ `TargetKind::EffectTransient` →
  `ResourceKind::EffectTransient` (một dòng khi `bl4` có). `bl10` (S-B, bậc `Reduced`) là đầu vào của pc1; `bl11` dùng
  `U_k` như trên. Không bước nào của WP này mở rộng phạm vi sang Blur/Glass.
- **#128:** pb1 cần nhánh `fix/render-device-lost` đã merge (P-C11).

## 10. Lịch sử và kết quả

- 2026-12-20: bản đầu (bước 0). Hai mô hình Python cục bộ (phụ lục A) đã chạy; chưa chạy cargo.
- 2026-12-21: kiểm lại các `tệp:dòng` chính (plan, book, draw, profile, ledger, context, policy, frame_timer, wgpu
  `queue.rs:328`) ở `2518887`: khớp. Chạy lại A.1 (khớp từng dòng). Thêm 5.1 (điều kiện bắt đầu), 6.7 (điều kiện đóng
  issue), Q-P12 (giá trị bộ đếm công khai giảm ở A1, trước đây kế hoạch coi là được phép mà chưa hỏi).

## Phụ lục A. Mô hình Python (cục bộ, tệp trong `changes/WP-LAYER-POOL-model/`)

### A.1 `pool_model.py`: đỉnh bộ nhớ theo thuật toán (#174)

Lệnh: `python -I -X utf8 changes/WP-LAYER-POOL-model/pool_model.py` (khoảng 10 s, Python 3.10.11, seed `20261220`).
Nội dung: cây nút có target; thứ tự `single` (hôm nay) và `split` (3.2.3, không tách cha 4 mẫu); `phys_now` (mọi ô pin tới
cuối khung, attachment một mỗi cỡ); `span_peak` (đỉnh khoảng sống, như `Lifetimes`); `linear_scan` khoá đầy đủ (`exact`)
và "ô to hơn" (`larger`, Q-P10); `check_assignment` là oracle độc lập (khoảng rời trên mỗi ô; `exact`: số ô mỗi khoá = độ
chồng lớn nhất). Mọi ca `assert span ≤ exact ≤ phys_now`. Kết quả (in nguyên văn, rút gọn khoá):

```
S20 single: passes 21, now 21600000, span 21600000, exact 21600000, larger 21600000
S20 split : passes 40, now 21600000, span  1080000, exact  1080000, larger  1080000   chain 1080000
S20 gốc 4 mẫu single và split: passes 21, mọi số 54777600                              chain 1080000
S10x2 single: passes 21, now 6000000, span 4920000, exact 4920000, larger 4920000
S10x2 split : passes 30, now 6000000, span  600000, exact  600000, larger  600000       chain 600000
ca 16687
single_exact p50 0.845 p90 1.000 max 1.000 min 0.372 mean 0.834
single_larger p50 0.787 p90 1.000 max 1.000 min 0.336 mean 0.784
split_span p50 0.448 p90 0.938 max 1.000 min 0.092 mean 0.511
split_exact p50 0.777 p90 1.000 max 1.000 min 0.205 mean 0.775
split_larger p50 0.687 p90 1.000 max 1.000 min 0.189 mean 0.701
pass_ratio p50 1.471 p90 1.650 max 1.781 min 1.000 mean 1.414
tỉ lệ ca giảm byte: single 0.811 split 0.838
SP: ca 16687 chọn tách 0.673
SP byte/hôm nay p50 0.772 p90 1.000 mean 0.772 min 0.205
SP pass/hôm nay p50 1.444 p90 1.650 mean 1.350 max 1.781
```

Đọc: (1) S20 không tách: 0 % (P-C1). (2) "chain" (Σ trên đường gốc→lá nặng nhất, tiêu chí cũ của C-L1) = byte của kế hoạch
tách ở cả ba cảnh cố định. (3) Khoá đầy đủ làm mất phần lớn lợi của khoảng sống ở cây cỡ ngẫu nhiên (`split_span` 0,511 so
`split_exact` 0,775).

### A.2 `retry_model.py`: lịch theo phần tử (#178)

Lệnh: `python -I -X utf8 changes/WP-LAYER-POOL-model/retry_model.py` (khoảng 4 phút). 100.000 chuỗi × 60 sự kiện (khung
bước 1/7/16/17/33/30.000 ms hoặc nhảy tới hạn đánh thức ±7 ms, 8 % thế hệ tăng, 2 % mất device, 5 % khung không kết quả,
5 % khung ẩn, tập thiếu ngẫu nhiên trên 4, 8 hoặc 80 phần tử, chi phí 50/150 so `headroom` 100). `assert` sau mọi sự kiện:
I-R1, I-R2 (mỗi lần thử cách lần trước ≥ 500 ms), I-R3 (mỗi phần tử ≤ 6 lần thử theo hạn trong một đợt), I-R4 (sau khung
hiện). Kết quả:

```
chuỗi 100000, lần thử 1500908
một phần tử [500, 1500, 3500, 7500, 15500, 23500]
hai phần tử [(500, [0]), (1500, [0]), (2000, [1]), (3000, [1]), (3500, [0]), (5000, [1]), (7500, [0]), (9000, [1]), (15500, [0]), (17000, [1]), (23500, [0]), (25000, [1])]
```

Ca một phần tử là `assert` (khớp I-L10 của WP-LAYER). Kẹp hạn theo `last + T_MIN` (3.4.2) có từ lần chạy đầu (suy ra
khi viết bảng, không phải mô hình tìm ra). Lần chạy đầu kiểm I-R4 sau **mọi** khung và đỏ ở một chuỗi: hạn đánh thức
60.609 ms < `t` = 90.109 ms sau một khung ẩn (phần tử quá hạn không được thử vì cửa sổ ẩn, đúng QĐ-15). Bản trong repo chỉ
kiểm I-R4 sau khung hiện; quy tắc "khi ẩn, hạn theo thời gian không vào hạn đánh thức" (E4) không có trong mô hình, test pc2
kiểm (8.3).
