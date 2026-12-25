# WP-LAYER-POOL: tái dùng target trong khung, pool qua `ResourceLedger`, QĐ-15 đầy đủ (kế hoạch, BƯỚC 0)

Nguồn: issue #174 (tái dùng target sau V1), #179 (pool qua `ResourceLedger`, C-L4), #178 (QĐ-15 đầy đủ);
`changes/WP-LAYER.md` (C-L1, C-L2, C-L4, 3.5, 3.8, 3.11, 3.12 bảng R-L, 8.4, N-4, Q-L1, Q-L2, ghi chú thực thi b3);
`changes/WP-BLUR.md` (C-B8, C-B9, 3.5, 3.8, 3.10 S-B, `bl4`, `bl10`, `bl11`, 8.4 N-4, N-9); ADR 0015 (QĐ-3, QĐ-4, QĐ-5,
QĐ-7, QĐ-14, QĐ-15), ADR 0019 (mục 6, 8.2), ADR 0017 QĐ-8; issue #128 (nhánh `fix/render-device-lost`, đã merge vào
`main` qua PR #196; `changes/fix128-device-lost.md`). Nhánh `docs/wp-layer-pool-plan` từ `origin/main`
`2518887`, đã gộp `origin/main` `1f99b1f` (gồm #196 và WP-BLUR `bl2`).

**Trạng thái: kế hoạch, chưa có mã sản phẩm.** Chủ dự án đã quyết Q-P1..Q-P9 và Q-P12 (2026-12-21, áp cho head
`b18958f`; nguyên văn và nơi áp ở 8.2), Q-P13 = (a), Q-P14 = duyệt (2026-12-21, head `b662e3f`, kèm yêu cầu QC nhiều
khung 6.8), Q-P15 = (a) và xác nhận Q-P6-PM (2026-12-21, #195; gỡ chặn pb2 và pc0); Q-P10, Q-P11 **hoãn** (issue
riêng). PR ADR của Q-P3 **chờ** (8.2). Ba phần A (#174), B (#179), C (#178) độc lập về mã, chung một tệp kế
hoạch vì cùng chạm pool, sổ và bản ghi khung. Kế hoạch không đổi mã Rust: chưa có lượt cargo nào **đo** nội dung kế
hoạch (mọi số cần GPU ghi "chưa đo: cần home1"); cổng CI của repo (fmt, clippy, doc, test, `check_boundaries.py`,
`generate_codemap.py --check`) chạy trên home1 ở mỗi lượt sửa chỉ để xác nhận repo vẫn xanh (kết quả nguyên văn ở A.3).
Điểm nào đổi hành vi nhìn thấy được hay API công khai mà chủ dự án chưa quyết thì kế hoạch **không** tự quyết. Hai
**quyết định của PM** (không phải chủ dự án) được ghi riêng (8.2): Q-P8-PM (điều kiện (a) của nhóm `OVERFLOW` theo thành
viên) áp đúng chữ ADR 0015, không chờ; Q-P6-PM (chuyển nhóm `OVERFLOW`, 3.4.1) đổi số lần thử thấy được nên đã chờ chủ dự
án, và chủ dự án đã xác nhận (2026-12-21). Q-P16 (đánh thức vòng lặp cửa sổ khi GPU xong) = (a), hẹn bảo trì nội bộ
(chủ dự án 2026-12-21, bình luận #195 `7916550230`, review head `8e3147d`; nguyên văn ở 8.2, thiết kế ở 3.3.3); gỡ chặn
pc1 sau khi kế hoạch cập nhật (lượt fix7), giữ cổng Q-P3, pb1 và CI. Q-P17 (test wasm thực của Q-P16 khi chưa có vòng
lặp web) = **A** (chủ dự án 2026-12-22, bình luận #195 `7932811648`, review head `7f77d012`; nguyên văn ở 8.2): pb1 và pc1
merge khi native đạt và wasm biên dịch xanh (5.1); test trên trình duyệt WebGPU thật là cổng nghiệm thu WP (issue #204,
6.7), không miễn, không ghi PASS; không mở rộng E-W1 trong WP này.

**Nhãn nguồn.** "suy ra từ mã" = đọc mã, chưa chạy. "tính" = mô hình Python `changes/WP-LAYER-POOL-model/` chạy trên
home1 (lệnh và kết quả nguyên văn ở phụ lục A); mọi số "tính" trong tệp này được `check_plan.py` (A.3) đối chiếu với đầu
ra mô hình: bảng số là bảng sinh (`<!-- model:table … -->`, so toàn văn), số trong văn xuôi là số ghim theo đúng
ô/đoạn và token nguyên vẹn; không chép tay. "đọc mã wgpu" = mã nguồn `wgpu-31.0.1` trong `~/.cargo/registry`.
"chưa đo: cần home1" = bước đo ghi ở 7. Mọi `tệp:dòng` dưới `crates/macon-engine/src/` đọc ở `2518887` trừ chỗ ghi
`1f99b1f` hoặc `b662e3f`; giữa hai mốc đầu, `main` đổi `gpu/context.rs`, `gpu/draw.rs`, `gpu/retained/policy.rs`,
`resource/mod.rs` (dòng dẫn trong các tệp đó có thể lệch vài dòng ở `1f99b1f`, chưa dò lại từng chỗ).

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
- Quyết định của chủ dự án cho chính WP này (2026-12-21): bảng 8.2, kèm nơi mỗi quyết định được áp trong tệp. Chủ dự án
  "cho phép merge kế hoạch khi ghi quyết định và CI xanh, không tự mở rộng Layer V1; chưa nghiệm thu khi thiếu đo thực,
  wasm callback, A/B và ngân sách" (điều kiện nghiệm thu: 6.7).

## 1. Mâu thuẫn và chỗ chưa rõ (nêu, không chặn)

| # | Nguồn | Vấn đề | Cách xử lý |
|---|---|---|---|
| P-C1 | #174, hướng đề xuất (A) "tính lần dùng cuối trong `FramePlan`, tái dùng target tương thích sau khi hết vòng đời"; số "20,6 MiB → 1,03 MiB" của S20 | Với thứ tự pass hôm nay, cha vẽ **một** pass sau mọi con và đọc **mọi** con trong pass đó (`FramePlan::tree`, `gpu/plan.rs:464-484`: `reads[parent].push(target)`, rồi `node()` thêm một pass; `encode_plan` ghép theo cha, `gpu/draw.rs:1146-1151`). 20 lớp anh em của S20 vì vậy có cùng lần dùng cuối (pass gốc): mọi khoảng sống chồng nhau ở pass đó, nên **không** phép tô màu khoảng nào xuống dưới Σ. Mô hình (tính, A.1): S20 giữ một pass mỗi cha cho 21.600.000 B cả trước lẫn sau khi tái dùng theo khoảng sống (giảm 0 %). Số 1.080.000 B (1,03 MiB) chỉ đạt khi **tách pass cha** (C-L1 (B) của WP-LAYER): mỗi con ghép ngay sau cây con của nó, pass cha thành 20 đoạn `Load`/`Store`, khung có 40 pass thay 21 | (A) **bác bỏ như một lời giải cho S20**, **giữ** như cơ chế chung (3.2 A1: lợi ở cây lồng, A.1: S10x2 6.000.000 → 4.920.000 B). S20 cần thêm A2 (tách pass), đổi `passes` công khai ⇒ Q-P1 (đã duyệt: A2 chỉ cha 1 mẫu, chính sách SP; số S20 là mô hình, chưa phải số đo) |
| P-C2 | `gpu/plan.rs:350-352` (K12 `SlotShared`), `gpu/targets/book.rs:538-541` (`acquire` chỉ lấy ô `Idle`) | Hôm nay không có tái dùng trong khung: mọi ô cấp trong khung bị pin tới `end_frame`, và kế hoạch cấm hai `TargetId` cùng một ô. Byte vật lý trong khung = Σ ô đã cấp, còn `transient_peak_bytes` (`profile.rs:347-351`) là đỉnh **khoảng sống** (`gpu/plan.rs:763-779`). Hai số đã có thể khác nhau hôm nay: hai viewport cỡ khác nhau đều có path ở `Msaa::Auto` cho hai attachment (một mỗi cỡ, `gpu/draw.rs:721`) mà khoảng sống không chồng, nên đỉnh khoảng sống < vật lý (suy ra từ mã) | Giữ nghĩa công khai của `transient_peak_bytes`; thêm số vật lý `pub(crate)` cho test và bộ đo (3.2.5). Q-P3 đã quyết đúng như vậy, chưa thêm API công khai |
| P-C3 | K13 (`gpu/plan.rs:677-685`) | Pass 4 mẫu vẽ vào attachment `Clear` + `Discard` + resolve, không `Load` được, nên **không tách** được. S20 mà lớp chính có path (`Msaa::Auto`) giữ 54.777.600 B (21.600.000 B target + attachment 1920 × 1080 × 4 × 4 = 33.177.600 B; tính, A.1) | A2 chỉ tách cha 1 mẫu. Tách cha 4 mẫu (attachment `Store` giữa đoạn, bỏ `TRANSIENT`, đổi K13) là nợ, không làm (8.4) |
| P-C4 | `profile.rs:250-252` (`passes`: "một pass chính cộng một pass mỗi viewport"), `gpu/draw.rs:1296`; `gpu/frame_timer.rs:22` `MAX_TIMED_PASSES = 16` | A2 thêm pass: S20 40 pass. Bộ đếm công khai `passes` đổi; 24 pass không có timestamp (`gpu_passes_untimed`), như C-B9 của WP-BLUR | Q-P1 (đổi hành vi thấy được; đã duyệt). Không đổi `MAX_TIMED_PASSES`: số đo GPU theo pass lấy trên cảnh S8: 16 pass khi tách, mọi pass có timestamp; S20 chỉ đo CPU và thời gian `render` (N-P6). Trần timestamp cho cảnh nhiều đoạn: nợ N-9 của WP-BLUR |
| P-C5 | ADR 0015 QĐ-4 "một sổ"; `gpu/textures.rs:79`, `:108`; `gpu/context.rs:684-719` | Sổ `ResourceLedger` hôm nay chỉ thuộc kho texture của ứng dụng, với ngân sách = tổng − phần cố định − **mọi** byte pool (`texture_budget`, `:712-719`). Pool tự giữ byte (`PoolBook`), hạn mức mềm qua `CacheLink`, trần cứng qua `Demand`/`Admit` (`gpu/draw.rs:1591-1621`). Dồn về **một** sổ chung thì thang từ chối của sổ (bước 1 "mục rảnh của pool", `resource/ledger.rs:22-28`) có thể thả ô rảnh của pool để tạo texture ứng dụng: kết quả `create_texture` dưới ngân sách sát đổi | #179 làm sổ của pool + bất biến I-L1..I-L5 (B0–B2, B4). Q-P4: hướng một sổ chung là có, nhưng B3 là WP riêng sau pb2 (ngoài WP này) |
| P-C6 | `resource/ledger.rs:252-261`, `:363-370`; `gpu/targets/book.rs:982-1010`, `:638-650` | Nhóm (`Retention`) của một mục sổ cố định lúc `try_reserve`. Ô pool đổi nhóm: dùng trong khung (Khung, chỉ trần cứng) ↔ rảnh (Giữ lại, cộng hạn mức `GpuLayer` lúc `retire_where`); ô `Idle` được lấy lại vẫn giữ đặt trước (`reserved`); `unreserve_msaa` trả hạn mức của attachment đang dùng. Sổ chưa có thao tác đổi nhóm cho mục sống | Thêm hai thao tác sổ (B0, 3.3.2) và mở rộng mô hình độc lập `graphics/texture/ownership_model.rs` |
| P-C7 | `gpu/targets/book.rs:767-775`; `resource/ledger.rs:5-7`, `:83-84`; `gpu/textures.rs:396-400`; đọc mã wgpu `wgpu-31.0.1/src/api/queue.rs:328` | Sổ pool trừ byte ngay khi thả ô; texture thả mà GPU chưa dùng xong (tới 3 bản) nằm **ngoài** sổ. `ResourceLedger` giữ chúng ở `pending_release` tới khi GPU xong, và `used` gồm phần đó. Kho texture chỉ báo "GPU xong" ở các mốc chờ GPU rảnh; pool cần mốc theo submit (`Queue::on_submitted_work_done`, có trong wgpu 31). Tính `pending_release` vào trần cứng (đúng chữ QĐ-4) làm phép nhận chỗ chặt hơn: lớp/viewport có thể bị từ chối ở ngân sách sát mà hôm nay vừa | B1 chỉ đối chiếu (bóng), không đổi quyết định. Q-P5 = có về nguyên tắc: pb2 tính `pending_release` vào trần cứng tới khi GPU xác nhận xong (3.3.4) |
| P-C8 | ADR 0015 QĐ-15 (`0015:431-450`); WP-LAYER 3.12 (R-L, "một lịch cho cả tập", "đơn giản hoá ghi trong mô tả PR") | QĐ-15 đòi lịch **theo phần tử**, "vùng hỏng chỉ gồm các phần tử đến hạn", điều kiện (a) gồm "ước tính chi phí `Full` vừa `headroom`", và thử lại do bảo trì trả VRAM. R-L không có ba điều đó | Phần C (3.4) |
| P-C9 | `gpu/retained/policy.rs:53` `RETRY_AFTER_FRAMES = 8`; `gpu/samples.rs:128-172` `AttachmentRetry` | Hai cơ chế thử lại **theo số khung** đang có (cấp lại `R` sau lỗi; 4 mẫu sau OOM attachment), trái chữ QĐ-15 "theo đồng hồ thật, không theo số khung". Pass hạ 1 mẫu đếm `effects_degraded`, tức là phần tử `deficient` theo QĐ-3 hàng `MsaaAttachment` | Gộp vào lịch QĐ-15 đổi thời điểm phục hồi thấy được. Q-P7 = có: bước riêng pc3, sau khi E-D4 chốt `R`, kiểm bằng đồng hồ ảo |
| P-C10 | ADR 0019 8.2 `U_k` (`0019:767`: "target bị pin cả khung … nên lúc submit khung giữ đúng đỉnh của nó"); WP-LAYER 3.11 | Sau A1, nhiều target logic dùng chung một ô: "byte đang dùng" phải là byte **vật lý** (Σ ô phân biệt loại `Layer`/`EffectTransient` bị pin lúc submit), không là Σ target logic. Hôm nay hai số bằng nhau (chưa có tái dùng trong khung) | Đề nghị WP-LAYER b10 định nghĩa `U_k` theo ô phân biệt ngay (cùng giá trị hôm nay), để A1 không phải sửa `B_eff` (mục 9) |
| P-C11 | #128, đã merge vào `main` (PR #196); `offscreen.rs:443-473`, `gpu/context.rs:637` ở `1f99b1f` | Sau mất device, `render` trả `Error::Device` **trước** mọi việc chạm pool (`render_attempt` gọi `check_device`); ô pool vẫn sống trong sổ, texture vẫn bị giữ tới khi bỏ bộ vẽ. Bất biến "byte sổ = byte pool" phải đúng ở trạng thái đó | B1 có test riêng cho đường này (#128 đã có trong `main`, mục 5) |
| P-C12 | Review Codex r1b; `gpu/context.rs:684-700` (`held_without_scene` cộng `bytes_transient()`), `:712-719` (`texture_budget` trừ `targets.bytes()`) | A1 giữ ít ô hơn, và mọi ô về `Idle` ở `end_frame`: khung sau **bắt đầu** với ít byte pool hơn `main`. Mô hình khung 2 (tính, A.1, ngân sách vô hạn, không thu hồi): S10x2 một-một (= `main`) giữ 6.000.000 B suốt pha 1; A1 đầu pha 1 4.920.000 B, cuối pha 1 6.000.000 B (ô ảo bù đủ); S20 tách (SP) đầu 1.080.000 B, cuối 21.600.000 B. Vì vậy ở ngân sách sát, quyết định đầu lần dựng (`Demand`, D-L) và ngân sách của kho texture giữa hai khung có thể khác `main`: I-P1 bản trước ("mọi cảnh, mọi ngân sách") sai xuyên khung | I-P1 thu về "cùng trạng thái đầu khung" (3.2.5). Hệ quả xuyên khung: Q-P13 = (a) (chủ dự án 2026-12-21): hạch toán bộ nhớ vật lý thực tế, chấp nhận quyết định cấp phát đổi giữa các khung; kèm QC nhiều khung sát ngưỡng (6.8) |
| P-C13 | Review Codex r1b; `resource/ledger.rs:1104-1112` (`touch` cần mục Live), `:1414-1427` (`commit` mới trả `ResourceId`; `HeldGrant::begin_release(last_submit)`), `gpu/draw.rs:751` (lỗi scope chỉ đọc sau submit) | Bản trước bắt `touch(id, submit)` lúc submit cho ô vừa tạo, khi ô chưa có `ResourceId` (chỉ có sau `commit` ở cuối lần thử) | Submit cuối do pool giữ trên ô, chuyển cho sổ lúc thả; ô giữ `Pending(HeldGrant)`/`Committed(ResourceId)` như kho texture (3.3.3) |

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

<!-- model:table scenes -->
| Cảnh (A.1) | Hôm nay (Σ ô) | A1 (một pass mỗi cha) | A1 + A2 (tách) | Pass (một / tách) |
|---|---|---|---|---|
| S20 (20 lớp anh em 600 × 450 px, gốc 1 mẫu) | 21.600.000 | 21.600.000 | 1.080.000 | 21 / 40 |
| S20, gốc 4 mẫu (path ở lớp chính) | 54.777.600 | 54.777.600 | 54.777.600 (không tách, P-C3) | 21 / 21 |
| S10x2 (10 lớp 400 × 300 px, mỗi lớp một con 200 × 150 px) | 6.000.000 | 4.920.000 | 600.000 | 21 / 30 |
| 16.687 cây ngẫu nhiên: byte so hôm nay, trung bình (p50) | 1 | 0,834 (0,845) | 0,775 (0,777) | pass ×1,414 (p50 ×1,471, lớn nhất ×1,781) |
| Như trên, chính sách SP (3.2.4: tách chỉ khi giảm byte) | 1 | — | 0,772 (p50 0,772); chọn tách ở 67,3 % ca | pass ×1,350 |
<!-- /model:table -->

## 3. Thiết kế

### 3.1 Phạm vi và những gì KHÔNG làm

Làm: (A) cấp ô vật lý theo khoảng sống trong khung (A1) và tách pass cha 1 mẫu khi giảm byte (A2; Q-P1, Q-P2 đã duyệt:
lớp và viewport, chính sách SP); (B) sổ `ResourceLedger` cho pool, bất biến byte sổ = byte pool ở mọi trạng thái (B0–B2,
B4), `pending_release` của pool tính vào trần cứng (Q-P5); (C) lịch QĐ-15 theo phần tử (bảng R-E), bản ghi
`quality_used`, (a) có phép kiểm `headroom`, thử lại do bảo trì, hạn đánh thức đúng (C0–C2, C4), gộp hai thử lại theo số
khung (pc3; Q-P7 đã duyệt, sau E-D4).

KHÔNG làm: tách pass cha 4 mẫu (P-C3; Q-P1 "không tách 4 mẫu trong WP này"); một sổ chung texture + pool (B3; Q-P4: WP
riêng sau pb2); dùng ô **to hơn** mô tả (khoá tái dùng QĐ-7 là khoá đầy đủ; đổi uv ghép và khoá: Q-P10 hoãn, issue
riêng); nhận thêm lớp nhờ đỉnh vật lý **dự kiến** thấp hơn (Q-P11 hoãn, issue riêng; hệ quả xuyên khung của A1 là điểm
riêng, Q-P13 = (a) đã chấp nhận); cache lớp `LayerKey`/`quality` trong khoá (WP-FXCACHE); đổi `max_gpu_bytes`; `B_eff` (WP-LAYER b10);
API công khai mới (Q-P3); Blur/Glass ngoài phần target `EffectTransient` tự hưởng A1; mở rộng Layer V1.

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
  thì thêm một "ô ảo" `desc.bytes()` vào `bytes_transient()`. Vì vậy, **với cùng trạng thái pool ở đầu khung** (cùng ô
  `Idle`, cùng sổ), `held_without_scene` tại mọi thời điểm dựng bằng đúng giá trị của `main`, và mọi quyết định
  (`Demand`, thang thả, `admit` bỏ `R`, D-L `pre_ok`/`fin_ok`, `B_eff` bước 0) không đổi (I-P1). Không tạo texture ở pha 1.
- **Xuyên khung (P-C12, Q-P13 = (a)).** Pha 2 dùng chung ô nên cuối khung pool giữ ít ô hơn `main`; khung sau bắt đầu với
  ít ô `Idle` hơn, nên trạng thái đầu khung **không** còn bằng `main` và I-P1 không nói gì về khung đó. Mô hình khung 2
  (A.1) cho thấy byte giữ của A1 thấp hơn ở đầu pha 1 và bằng `main` ở cuối pha 1 (ô ảo bù đủ), với cùng các quyết định.
  Chủ dự án chọn (a) ở Q-P13 (2026-12-21): hạch toán bộ nhớ vật lý thực tế (QĐ-4 "tổng vật lý"), chấp nhận quyết định cấp
  phát thay đổi giữa các khung: ở ngân sách sát, khung sau có thể nhận lớp/viewport hay texture ứng dụng mà `main` từ chối.
  Không làm phương án (b) (mô phỏng sổ ô của `main`, hạch toán lớn hơn byte vật lý). Đi kèm yêu cầu QC của chủ dự án:
  nhiều khung liên tiếp sát ngưỡng, damage và `R` đúng khi trạng thái fallback đổi (6.8).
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
- **Kiểm (K12 → K15).** `declare` thôi trả `SlotShared`. `validate` thêm K15 `AliasOverlap`: hai `TargetId` cùng một ô thì
  khoảng sống rời nhau. K2/K4 theo id vẫn giữ (id sau phải được ghi trước khi đọc; `Load` trên id chưa có nội dung là K4),
  K3 theo ô vật lý giữ (một pass không đọc và ghi cùng ô). Gán lỗi ⇒ K15 đỏ ⇒ đường lùi có sẵn của `sealed_plan`
  (`gpu/draw.rs:864-970`); bản debug `debug_assert`.
- **Encode.** `encode_plan` lấy ô của lượt ghép con từ `TargetId` của kế hoạch (`plan.transients()[id].slot`), không từ
  `ChildLayer.slot` (`:1146-1151`), vì hai con có thể dùng chung ô ở hai thời điểm. Mọi ô dùng trong khung bị pin tới
  `end_frame` như hôm nay (QĐ-14): wgpu chèn rào giữa các pass ghi rồi lấy mẫu cùng texture trong một encoder.
- **Attachment.** Đã dùng chung một ô mỗi cỡ cho cả khung (`gpu/draw.rs:721`); A1 không đổi gì thêm cho attachment
  (khoá đầy đủ khác cỡ không dùng chung).
- **Bộ đếm (Q-P12, Q-P14 đã duyệt).** `FrameStats::targets_created` giảm (ít texture tạo hơn),
  `ResourceStats::viewport_textures` có thể giảm (ít ô hơn): chủ dự án chấp nhận thay số theo mô hình, không đổi nghĩa,
  công bố số trước/sau (PR pa2b có bảng cảnh × bộ đếm, `main` so A1, số theo mô hình). `ResourceStats::viewport_textures_created`
  (tăng khi tạo ô viewport mới, `gpu/targets/book.rs:560-561`; test A/B in nó, `tests/offscreen/rt1_ab.rs:431-434`) cũng
  giảm ở cảnh có viewport cùng khoá khoảng sống rời; bản trước bỏ sót nó trong câu hỏi Q-P12 nên hỏi riêng ở Q-P14:
  chủ dự án duyệt (2026-12-21), giữ nguyên ý nghĩa bộ đếm, công bố số trước/sau cùng bảng của Q-P12. `transient_peak_bytes` **không** đổi ở A1 (đỉnh khoảng sống của cùng kế hoạch). Thêm `pub(crate)`
  `FrameWork::transient_physical_bytes` = Σ byte ô phân biệt dùng trong lần thử (cho test, bộ đo, và `U_k`; không công
  khai, Q-P3).

#### 3.2.3 A2: tách pass cha 1 mẫu (Q-P1 đã duyệt)

- Cha 1 mẫu có `k ≥ 2` con có target thì pass của nó thành `k` **đoạn**: cây con thứ `i`, rồi đoạn `i` ghép con `i` cùng
  nội dung của cha tới trước lượt ghép con `i + 1` (đoạn 1 gồm cả nội dung đứng trước con 1; đoạn cuối gồm nội dung sau
  con cuối). Đoạn 1 **kế thừa** load operation của pass gốc chưa tách: target lớp, D (`Surface`) và F (`R`) dùng `Clear`;
  P (`R`) dùng `LoadOp::Load` và chỉ vẽ trong vùng damage (`profile.rs:166`), nên vùng ngoài damage giữ nguyên từng byte.
  Các đoạn 2..k `Load` (K4: đích đã có nội dung từ đoạn trước), cùng vùng vẽ của pass gốc; mọi đoạn `Store`. Test
  `split_root_partial_keeps_outside_damage` (pa3b) kiểm vùng ngoài damage của P bằng `main` từng byte.
- Cha 4 mẫu (P-C3) và cha có ≤ 1 con: một pass như hôm nay.
- `PassWork::Draw(LayerIndex)` mang thêm khoảng batch `Range<u32>` của lớp (chỉ số trong `BatchPlan`). `encode_pass` tách
  hai phần: tải buffer instance một lần mỗi lớp (`BuiltLayer` hôm nay bị tiêu thụ một lần, `:1191`), rồi encode một khoảng
  batch mỗi pass; `passes += 1` mỗi đoạn. Ranh giới đoạn = chỉ số batch `BatchKind::Viewport`/ghép lớp của con thứ 2..k
  (batch ghép không bao giờ gộp, `gpu/batch.rs:75`).
- **Ảnh không đổi (lý thuyết, phải kiểm):** đích 8 bit lưu cùng định dạng giữa hai đoạn; blend trong một pass cũng đọc giá
  trị đã lưu của attachment, nên `Store` rồi `Load` cho cùng byte. Điều này là giả định về phần cứng (bộ nhớ tile có thể giữ
  độ chính xác khác) và **chưa kiểm**; A/B từng byte trên llvmpipe (6.3) là cổng, RTX là số đo khi có (#116).

#### 3.2.4 Chính sách tách SP (Q-P1, Q-P2 đã duyệt)

Mỗi lần thử lập **hai** kế hoạch logic (không tách, tách mọi cha 1 mẫu đủ điều kiện), gán ô cho cả hai bằng 3.2.2 (thuần
CPU, không tạo texture), chọn kế hoạch tách **chỉ khi** (1) byte vật lý nhỏ hơn hẳn **và** (2) thứ tự vẽ đúng: mỗi batch
của kế hoạch không tách được encode đúng một lần, cùng thứ tự, trong các đoạn (Q-P1 "chỉ chọn SP nếu byte vật lý giảm và
đúng thứ tự vẽ"; `split_segments_cover_batches_once` kiểm (2), kế hoạch vi phạm (2) thì giữ kế hoạch không tách); bằng
byte thì giữ kế hoạch không tách (ít pass hơn). Tất định theo cảnh và trạng thái pool. Áp cho cả lớp và viewport (Q-P2).
Hệ quả: cảnh không có lợi (vd. viewport cỡ khác nhau) giữ đúng số pass, bộ đếm và ảnh hôm nay (A/B 82/82 cả bộ đếm,
I-P3). Mô hình A.1: chọn tách ở 67,3 % cây ngẫu nhiên, byte trung bình 0,772, pass ×1,350. Hai phương án không được chọn
(ghi để đối chiếu): luôn tách (pass ×1,414, byte 0,775); chỉ tách khi `kiểm` thiếu chỗ (bộ đếm phụ thuộc ngân sách).

#### 3.2.5 Bất biến của A

- **I-P1** Với **cùng trạng thái pool và sổ ở đầu khung**, mọi quyết định trong lúc dựng của khung đó (bản ghi
  `admit_log`, `layer_denials`, kết cục D-L, `viewports_skipped`, `over_budget`, bỏ `R`) bằng `main` từng mục, ở mọi cảnh
  và mọi ngân sách (A1 chỉ đổi pha 2). Kiểm: bộ vẽ tắt A1 (móc `#[cfg(test)]`) `k` khung rồi bật ở khung `k + 1`, so với bộ
  vẽ tắt A1 cả `k + 1` khung (cùng trạng thái đầu khung `k + 1`). Xuyên khung (trạng thái đầu khung khác): P-C12, Q-P13 = (a) (không đòi bằng `main`; QC 6.8).
- **I-P2** Hai target logic cùng ô ⇒ cùng khoá đầy đủ và khoảng sống rời nhau; số ô mỗi khoá = độ chồng lớn nhất của khoá
  đó trong kế hoạch được chọn (tối ưu); `transient_physical_bytes` = mô hình CPU độc lập của cây (tính lại từ cây, không
  gọi `alias.rs`).
- **I-P3** Ảnh từng byte bằng hôm nay (A1 và A2), mọi golden và 82 ca `rt1_ab`; bộ đếm bằng hôm nay trừ
  `targets_created`, `viewport_textures` (A1, Q-P12), `viewport_textures_created` (A1, Q-P14
  đã duyệt), `transient_physical_bytes` (A1, `pub(crate)`) và `passes`, `transient_peak_bytes`,
  `gpu_passes_untimed` (A2, chỉ khi SP chọn tách; Q-P1), mỗi số bằng mô hình.
- **I-P4** Không pass nào đọc một ô mà pass sau trong cùng khung ghi lại trước khi lần đọc đó được encode (K3 + K15).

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
khác; ghi trong `//!`). Byte theo loại của lần cấp gần nhất (nếu cần) thuộc B3, WP riêng (Q-P4).

#### 3.3.2 Thay đổi sổ (B0, thuần CPU)

- `ResourceLedger::retain(id, cache) -> bool`: mục sống nhóm Khung đổi sang Giữ lại; tầng 3 `try_reserve` trên `cache`
  **không** đuổi LRU (`reserve_soft` với tập cho phép rỗng, `resource/ledger.rs:799-816` ở `b662e3f`: chỉ một lần
  `MemoryLedger::try_reserve`, đúng như `retire_where` hôm nay); từ chối thì không đổi gì (người gọi thả ô như
  `retire_where` hôm nay). `ResourceLedger::unretain(id)`: tầng 3 `release`,
  về nhóm Khung (cho `unreserve_msaa`). Tầng 1 không đổi ở cả hai. Đẳng thức L2c (`0015` QĐ-4) mở rộng: `held` của cache =
  Σ tầng 3 của mục sống **đang** Giữ lại + grant mở.
- `graphics/texture/ownership_model.rs` (mô hình độc lập) thêm hai thao tác và phép kiểm L2c tương ứng; bộ ngẫu nhiên có
  sẵn của mô hình chạy thêm chúng.

#### 3.3.3 Sổ của pool, chế độ bóng (B1)

- `TargetPool` giữ một `ResourceLedger` riêng (tầng 1 ngân sách ∞ ở B1: không từ chối gì, chỉ hạch toán; tầng 3 xem
  "Hạn mức mềm" dưới đây). Mỗi thao tác của sổ pool có một thao tác sổ tương ứng, ở **đúng một** chỗ: `PoolBook::create`
  ⇒ `try_reserve(kind, Frame)`, rồi `object_created`
  ngay khi `create_texture` trả về; ô giữ `Creation::Pending(HeldGrant)` (byte ở `reserved`, I-L1 cộng cả `reserved`) tới
  `commit` ở cuối lần thử khi có kết quả scope, **với mọi kết quả** (`ledger.rs:72-77`), rồi `Creation::Committed(ResourceId)`.
  Cùng mẫu với kho texture (`graphics/texture.rs:534`, `:965`, `:1001`). `retire_where` giữ ⇒ `retain`; `unreserve_msaa`
  ⇒ `unretain`; `free` ⇒ thả (dưới đây) rồi `confirm_released` ngay (pool thả handle ngay); `ensure_persistent` ⇒ như
  `create`.
- **Hạn mức mềm `macon.viewport_pool`: một chủ duy nhất (Codex r2).** Hôm nay `PoolBook` tự đặt trước qua `CacheLink`
  (`retire_where` gọi `memory.try_reserve`, `gpu/targets/book.rs:990` ở `b662e3f`; `unreserve_msaa` và `free` gọi
  `release`, `:645-647`, `:916-920`), còn
  `ResourceLedger` cũng đặt trước tầng 3 trên cùng `MemoryLedger` (`reserve`, `resource/ledger.rs:867-877` ở `b662e3f`; trả ở
  `enter_releasing`, `:741-746`). Giữ cả hai thì mỗi ô rảnh bị tính **hai lần** vào hạn mức. Từ pb1, chủ duy nhất của
  mọi lần đặt trước/trả tầng 3 của pool là **sổ pool** (`ResourceLedger`): `retire_where` gọi `ledger.retain(id, cache)`
  **thay** `memory.try_reserve(...)` và lấy `reserved` từ kết quả; `unreserve_msaa` gọi `ledger.unretain(id)` thay
  `memory.release`; thả ô đã đặt trước đi qua `begin_release` (sổ trả tầng 3 trong `enter_releasing`), không gọi
  `memory.release`. Trait `Quota` của `PoolBook` (`book.rs:251-258`) bỏ `try_reserve` và `release`, chỉ còn `quota()`
  (cho `trim`) và `report` (đối chiếu), nên trình biên dịch chặn đường đặt trước thứ hai. Quyết định giữ/thả không đổi
  (I-L5): `retain` gọi đúng một `MemoryLedger::try_reserve(desc.bytes())`, không đuổi LRU (3.3.2). **Đối chiếu bóng**
  (I-L2) sau mỗi thao tác pool: `PoolBook::held()` (Σ ô `reserved`, tính từ mảng ô) = `ledger.held_cache(pool)` (L2c,
  `State::held_cache_bytes`) = byte `MemoryLedger` báo cho `macon.viewport_pool`; tính hai lần thì số của
  `MemoryLedger` gấp đôi hai số kia ⇒ đỏ. Test `pool_soft_quota_single_owner` (pb1): giữ `k` ô rảnh qua `end_frame`,
  so ba số; đặt hạn mức bằng đúng Σ `k` ô ⇒ cả `k` ô được giữ (tính hai lần thì ô thứ `k/2 + 1` bị từ chối); đột biến
  PP-26.
- **Submit cuối và thứ tự (P-C13).** Pool giữ trên mỗi ô `last_submit` = số submit lớn nhất đã dùng ô, ghi lúc submit
  lần thử cho mọi ô bị pin (một nguồn cho cả `Pending` lẫn `Committed`; không dùng `touch`, vốn đòi `ResourceId` mà ô vừa
  tạo chưa có). Thả ô: `Committed(id)` ⇒ `ledger.begin_release(id, slot.last_submit)`; `Pending(held)` (thả trước
  `commit`) ⇒ `held.begin_release(slot.last_submit)` (`ledger.rs:1421`); sổ lấy `max` với submit đã biết
  (`State::enter_releasing`, `:729-751`). Ô chưa submit lần nào: `last_submit` = số submit hiện tại của `Gpu` (bảo thủ).
  Thứ tự cuối lần thử: đọc scope ⇒ `commit` **mọi** ô `Pending` ⇒ `finish_attachments` (có thể thả attachment vừa tạo,
  `gpu/context.rs:661-666`) ⇒ `end_frame`/`retire_where`. Vì vậy `retain`/`unretain` chỉ gặp ô `Committed`; đường thả ô
  `Pending` chỉ còn ở lần thử bị bỏ trước khi có kết quả scope (lỗi validation, unwind), test
  `pool_ledger_release_before_commit` (pb1). **Thứ tự ở lần thử bị bỏ** (Codex r5; theo mã thật `PoolBook::end_frame`,
  `gpu/targets/book.rs:688`, chạy cả "sau khi bỏ encoder": `drop(pins)` trước mọi việc giữ hay thả ô): pin của lần thử
  hết hiệu lực **trước**, rồi mới thả các ô `Pending` (`held.begin_release(last_submit)`); không bao giờ có mục
  Releasing của ô còn pin (I-L4). Bản r4 của mô hình A.4 thả grant khi ô còn pin, và bộ ngẫu nhiên gọi `end_frame` ngay
  sau đó nên lần kiểm cuối khung không thấy; nay sổ tự `assert` khi thả ô bị pin, oracle kiểm I-L4 từ mảng ô sau
  **từng** thao tác (cả từng bước của "kết thúc lần thử"), và `end_frame` là thao tác riêng sau `abandon`. Test pb1
  `pool_ledger_abandon_unpins_before_release` (`debug_assert` I-L4 sau mỗi thao tác pool, không chỉ ở `end_frame`).
- **Tiến độ GPU theo submit, và đường callback → sổ (Codex r5).** `Gpu` đếm submit; sau submit đăng ký
  `queue.on_submitted_work_done` (có trong wgpu 31). Đọc mã (Strix, bản sao `wgpu-core-31.0.1`): `Queue::on_submitted_work_done`
  (`src/device/queue.rs:2130`) chỉ cất closure; closure chạy trong `device.poll` hoặc trong **chính** `queue.submit` kế tiếp
  (`Queue::submit_inner` gọi `device.maintain(PollType::Poll)` sau mỗi submit, `queue.rs:1890`), trên luồng gọi (native).
  Cơ chế chốt: closure (phải `Send`) **chỉ** ghi `(epoch, submit)` (lấy `max` theo thế hệ) vào một ô tiến độ dùng chung
  `pub(crate)` của `Gpu`; nó không chạm sổ. Chủ sổ (luồng của bộ vẽ, nơi gọi `render`) **rút** ô đó ở các mốc bảo trì:
  đầu mỗi lần thử (sau `poll(PollType::Poll)` không chặn, trước mọi phép nhận chỗ), ngay sau submit, và ở `fit_memory`;
  rút = `ResourceLedger::note_completed(epoch, submit)` cho **từng** báo trong ô (`resource/ledger.rs:1146`: chỉ ghi
  tiến độ, không trả byte), rồi **một** lần `ResourceLedger::maintain()` (`:1158`, gọi `State::maintain` `:975`, hàm duy
  nhất trả byte, trả số byte đã trả); số đó là "byte trả" của lượt rút, > 0 ⇒ E1 (3.4.2). **Không** gọi
  `complete_up_to(epoch, submit)` (`:1151`: `note_completed` rồi `maintain`, trả byte của **riêng** lần bảo trì đó) từng
  báo rồi lấy kết quả lần cuối (Codex r6): byte có thể về ở báo giữa, các lần bảo trì sau không trả byte nào, E1 mất. Cộng kết quả
  từng `complete_up_to` cũng đúng, nhưng bảo trì N lần và chỉ đúng khi mọi lần được cộng; chọn một `maintain` vì
  `note_completed` của mã thật được viết đúng cho việc này ("chưa trả byte nào", `:1146`) và kết quả là một số. Các lời
  gọi `maintain` khác (`State::make_room` `:781` trong `State::reserve` bỏ kết quả ở `:795`; thả ô của pool, 3.3.4;
  `device_lost` `:1198`) không lấy mất byte của lượt rút: tiến độ chỉ đổi ở `note_completed` và `device_lost`, lượt rút
  bảo trì ngay sau khi ghi, `device_lost` tự bảo trì, nên ngay sau mỗi lần bảo trì không còn khoản chờ nào đã xong; lần
  bảo trì khác chỉ trả khoản vào AwaitingGpu **sau** lần trước (ô vừa thả trong chính thao tác đó). B2-19; mô hình A.4:
  oracle byte trả sau **mỗi** lượt rút (Σ cỡ ô rời sổ, từ mảng ô), ca ba báo một lượt có byte ở báo giữa, đột biến "giữ
  kết quả `complete_up_to` của báo cuối" đỏ (PP-50). Đường cửa sổ **không** chờ GPU
  (Q-P5): chỉ `poll` không chặn. **Cửa sổ đứng yên (hiện trạng):** mã hôm nay **không** có gì đánh thức vòng lặp cửa sổ hay `poll`
  device khi GPU xong: `about_to_wait` (`platform/mod.rs:471`) chỉ ngủ tới hẹn của bộ hẹn giờ ứng dụng và mốc "ẩn lâu"
  (`update_pressure`, `:249`; `control_flow`, `:426`); `Proxy` (`drain_proxy`, `:393`) chỉ chở yêu cầu vẽ lại/đánh thức
  của ứng dụng; `fit_engine_caches` (`:236`) chỉ chạy khi mức áp lực đổi; `Gpu::idle_deadline` (`gpu/context.rs:601`) chỉ
  đường offscreen đọc (`offscreen.rs:346`); kho texture chỉ báo hoàn tất ở mốc "GPU rảnh" sau khi bộ vẽ đã chờ GPU
  (`TextureStore::gpu_idle`, `gpu/textures.rs:398`, gọi từ `offscreen.rs:524`). Vì vậy khi cửa sổ đứng yên, callback
  không chạy, `pending_release` của pool vẫn tính, và E1 "bảo trì trả byte" không bao giờ tới: phần tử đã hết lượt thử
  theo hạn (chỉ còn (a)) đứng ở fallback tới sự kiện kế tiếp. Chủ dự án chọn **Q-P16 = (a)** (8.2): hẹn bảo trì nội bộ,
  đặc tả ở gạch "Hẹn bảo trì nội bộ" ngay dưới.
  Mô hình A.4 (ca "cửa sổ đứng yên") chạy cả hai nhánh: không đánh thức ⇒ byte kẹt, 0 khung; hẹn bảo trì nội bộ ⇒ bảo
  trì trả byte, E1 của máy retry thật (`retry_model.RE`, dòng E1 của 3.4.2) xin đúng một khung, lớp được nhận; số khung là
  việc máy trả, không do ca kiểm đếm (Codex r6); đột biến "bảo trì không rút ô tiến độ" đỏ (PP-47). Trên `wasm32`
  callback là WebGPU `onSubmittedWorkDone` (promise của trình duyệt, chạy trên luồng chính khi vòng lặp sự kiện của trình
  duyệt rảnh, không cần `poll`): chưa kiểm; phân bố `pending_release` (Q-P5, N-L3): pb1 đo phần native, phần wasm đo trên trình duyệt
  WebGPU thật ở cổng nghiệm thu (issue #204, Q-P17 = A). Test pb1:
  `pool_progress_cell_drained_on_owner_thread` (callback chỉ ghi ô tiến độ; byte về ở mốc bảo trì, không trong
  callback), `pool_drain_reports_bytes_of_every_report` (một lượt rút nhiều báo, byte về ở báo giữa: byte trả = Σ byte
  rời sổ, PP-50); test cửa sổ đứng yên (`window_idle_gpu_done_returns_bytes` và các test của hẹn bảo trì) ở gạch dưới.
- **Hẹn bảo trì nội bộ (Q-P16 = (a), chủ dự án 2026-12-21, bình luận #195 `7916550230`, review head `8e3147d`).** Không
  thêm mục `pub` nào (I-X1): hàm mới là `pub(crate)` hoặc riêng; `Proxy` công khai không thêm phương thức công khai.
  **Chỗ trong mã** (đọc bằng Strix ở `1bb95b3`, chưa sửa gì): vòng lặp cửa sổ `platform/mod.rs`: `run` (`:129`;
  `ControlFlow::Wait`, `Proxy::new(WinitWaker(…))`; trên `wasm32` trả `Error::EventLoop` ngay), `WinitWaker::wake`
  (`:173`, `EventLoopProxy::send_event`), `Runner` (`:186`; `state` giữ `Gfx { window, renderer }`),
  `Runner::fit_engine_caches` (`:236`), `Runner::update_pressure` (`:249`), `Runner::dispatch_event` (`:272`: lần thử
  khung `begin_attempt` rồi `Renderer::render`), `Runner::drain_proxy` (`:393`), `control_flow` (`:426`:
  `map_or(ControlFlow::Wait, ControlFlow::WaitUntil)`), `user_event` (`:461`), `new_events` (`:465`), `about_to_wait`
  (`:471`: `min` của `timers.next_deadline()` và mốc "ẩn lâu" rồi `control_flow`), `window_event` (`:483`:
  `CloseRequested`, `Resized` gọi `LoopState::set_minimized`, `Occluded`). Bộ vẽ cửa sổ `Renderer` (`gpu/surface.rs:31`,
  `pub(crate)`; `Renderer::new` `:56` trả `Error::NoAdapter` trên `wasm32`; `Renderer::fit_memory` `:145` gọi
  `Gpu::fit_memory`, `gpu/context.rs:581`). Proxy `runtime/scheduler.rs`: `Proxy` (`:233`, `pub`; trạng thái chung
  `ProxyShared` `:223` gồm bit chờ `AtomicU8`), `Proxy::post` (`:261`: `fetch_or` bit, gọi `Waker::wake` chỉ khi trước
  đó chưa có bit nào, tức gộp), `Proxy::take` (`:286`, `pub(crate)`, trả `Requests` `:245`), `Proxy::close` (`:295`).
  Sổ: `ResourceLedger::note_completed` (`resource/ledger.rs:1146`), `complete_up_to` (`:1151`), `maintain` (`:1158`),
  `device_lost` (`:1198`), `pending_release` (`:1230`). Tiền lệ `poll` không chặn trên đường cửa sổ:
  `FrameTimer::harvest` (`gpu/frame_timer.rs:308`, `device.poll(wgpu::PollType::Poll)` ở `:312`).
  - **Native.** (i) Bộ vẽ cửa sổ có hai hàm `pub(crate)`: `maintenance_deadline()` (`&mut self`: ghi nhận mất device
    trước, gạch "Mất device trên đường hẹn bảo trì") = `Some(mốc)` khi sổ pool còn `pending_release` khác không và device
    còn (chưa ghi nhận mất device), `None` khác; mốc đặt **một lần** = lúc đặt + `T_MIN` (lúc
    đặt là `about_to_wait` đầu tiên thấy byte chờ, hoặc lần bảo trì do hẹn vừa xong), đã đặt thì giữ, không dời; và
    `maintain_idle(now)` = ghi nhận mất device (mất thì dừng, không `poll`), `poll(PollType::Poll)` không chặn (như
    `FrameTimer::harvest`), ghi nhận mất device lần nữa (mất thì dừng), rút ô tiến độ (`note_completed`
    từng báo, **một** `maintain`, gạch trên), byte trả khác không ⇒ E1 qua máy retry (`RetryBook` của pc0, nối ở pc1),
    rồi trả việc của vòng lặp: `ngay` ⇒ đúng một `window.request_redraw()`; `hẹn` ⇒ hạn `last + T_MIN` vào hạn đánh thức
    (pc2); `trùng`, `không` ⇒ không gì. (ii) `about_to_wait` (`:471`) thêm vế `maintenance_deadline()` vào `min` cùng hẹn
    giờ ứng dụng và mốc "ẩn lâu", nên `control_flow` cho `WaitUntil`; **không** `ControlFlow::Poll`, **không**
    `PollType::Wait` (không busy-loop, không chặn). (iii) `new_events` (`:465`) gọi `maintain_idle` khi tới mốc, trước
    `update_pressure`; lần thức vì hẹn **không** phát sự kiện nào cho ứng dụng (không `Woken`) và không tự dựng khung
    (không `RedrawRequested` tự thân). Thu nhỏ hay ẩn không đổi hẹn: byte vẫn về; khung E1 xin chỉ vẽ khi hệ điều hành
    giao `RedrawRequested`. (iv) Huỷ: hết `pending_release` ⇒ `None` ở `about_to_wait` kế tiếp; mất device ⇒ mốc ghi
    nhận gọi `device_lost` một lần (mọi khoản chờ của device cũ rời sổ, nên đây cũng là "hết byte chờ") rồi `None`; chốt
    "đã ghi nhận" vẫn là điều kiện riêng để không `poll` device đã mất; đóng cửa sổ ⇒ `CloseRequested`/`exit`, `state`
    bỏ bộ vẽ cùng sổ, không còn hẹn. (v) Byte chỉ rời sổ ở `maintain` sau báo của GPU (không trừ sớm, Q-P5). Số lần
    bảo trì do hẹn trong khoảng `D` ≤ `D / T_MIN`.
  - **Wasm.** Hôm nay `run` và `Renderer::new` trả lỗi trên `wasm32` (vòng lặp web chưa có, ADR 0018 E-W1), nên chưa có
    vòng lặp nào để gắn (Q-P17 = A, 8.2). Thiết kế khi có: không hẹn, không giả định phải `poll`; callback `on_submitted_work_done`
    (trình duyệt chạy) ghi ô tiến độ như native rồi đặt một bit **nội bộ** mới của `Proxy` (qua hàm `pub(crate)`, không
    qua `wake`/`request_redraw` công khai; bit đã có thì `Proxy::post` không gọi `Waker::wake` lần nữa: gộp);
    `drain_proxy` (`:393`) thấy bit thì gọi `maintain_idle` (không `poll`), không phát `Woken`. `Proxy::close` sau vòng
    lặp làm mọi tín hiệu sau đó bị bỏ (teardown).
  - **Báo lặp, muộn, khác thế hệ.** Báo mang thế hệ của submit (gạch "Mất device" dưới); `note_completed` bỏ báo khác
    thế hệ; byte trả là kết quả của `maintain` (mỗi ô rời sổ một lần), nên báo hay tín hiệu lặp trả 0 byte và **không**
    là E1; giới hạn retry đã duyệt (I-R2, I-R3, `N_RETRY_MAX`) giữ nguyên vì E1 không đổi `n`.
  - **Hẹn bảo trì cạnh lịch retry đang chạy (Codex r7).** Lần bảo trì không phải lần thử: không đổi `n`, không đổi hạn
    `d` của phần tử, không đổi `last` của máy retry (E1 chỉ đổi thế hệ ngân sách); `n` chỉ tăng ở lần thử theo hạn của
    khung (K3), nên số lượt đã tiêu ≤ `N_RETRY_MAX` dù bảo trì chạy bao nhiêu lần. Hạn retry và hẹn bảo trì là hai hạn
    độc lập trong `min` của `about_to_wait` (hạn retry thuộc pc2). Hai hạn trùng nhau: lần bảo trì chạy trước khung, E1
    `ngay` và hạn retry gộp vào **một** khung (lần thử theo hạn có cả phần tử vừa `headroom`, I-R7). Xen kẽ: bảo trì trả
    byte trong khoảng `T_MIN` sau một lần thử theo hạn ⇒ E1 `hẹn` tới `last + T_MIN`, nên hai lần thử bất kỳ (gồm lần thử
    trước khi cửa sổ đứng yên) cách nhau ≥ `T_MIN` (I-R2).
  - **Mất device trên đường hẹn bảo trì (Codex r7).** Mã thật (đọc bằng Strix ở `fd25f24`): callback mất device đăng ký
    ở `attach_health` (`gpu/surface.rs:546-550`) chỉ gọi `GpuHealth::record_lost` (`resource/mod.rs:233`: ghi lý do, lần
    đầu thắng, rồi bật cờ `is_lost` với `Release`); callback không chạm sổ nào, không gọi `ResourceLedger::device_lost`
    (`resource/ledger.rs:1198`) và không đánh thức vòng lặp. Hôm nay cờ chỉ được đọc trên luồng của bộ vẽ: `render`
    (`gpu/surface.rs:188`, `lost_message` trước khi chạm pool) và kho texture, nơi `TextureStore::note_lost`
    (`gpu/textures.rs:157`, chốt `lost_noted`) gọi `device_lost` của sổ texture đúng một lần, từ `check_health` (`:151`),
    `destroy` (`:361`) và `publish` (`:380`). Cửa sổ đứng yên (kể cả thu nhỏ, bị che) không có lần thử nào, nên nếu chỉ
    lần thử gọi `device_lost` thì `pending_release` của sổ pool không về, còn hẹn thì bị huỷ vì `GpuHealth`: byte kẹt.
    Quy định (pb1, cùng mẫu với kho texture, không mục `pub` mới):
    (i) **Ghi nhận.** Bộ vẽ cửa sổ có hàm riêng `note_device_lost` với chốt `lost_noted` cho sổ pool: đọc
    `GpuHealth::is_lost` (`resource/mod.rs:245`, một lần đọc `Acquire`) trên luồng giữ sổ; lần đầu thấy cờ thì đặt chốt,
    gọi `ResourceLedger::device_lost()` của sổ pool **đúng một lần** (mọi khoản chờ của device cũ rời sổ,
    `pending_release` về không; ô sống và ô rảnh ở lại sổ tới khi bộ vẽ bị bỏ, khớp #128), rồi báo E3 cho máy retry
    (pc1); byte do `device_lost` trả **không** là E1. Không giả định callback chạy lúc nào (ngay khi mất, ở luồng khác,
    hay trong `poll` kế tiếp của chủ sổ): mọi mốc của chủ sổ gọi `note_device_lost` trước việc khác.
    (ii) **Mốc và thứ tự.** `maintain_idle`: ghi nhận (mất thì dừng, không `poll` device đã mất) ⇒ `poll` ⇒ ghi nhận lần
    nữa (callback có thể vừa chạy trong `poll`; mất thì dừng) ⇒ chỉ khi device còn mới rút ô tiến độ, `maintain`, E1.
    `maintenance_deadline` (từ `about_to_wait`) ghi nhận **trước** khi quyết hẹn, nên lần `about_to_wait` thấy cờ trả
    `None`. Đầu lần thử (`render`, trước khi chạm pool, như `lost_message` hôm nay) và `fit_memory` cũng ghi nhận trước.
    Ở mọi mốc: phát hiện ⇒ `device_lost` một lần ⇒ E3 ⇒ huỷ hẹn ⇒ không xin khung.
    (iii) **Callback lặp, muộn.** `record_lost` lặp chỉ giữ cờ (lần đầu thắng); chốt làm mọi mốc sau không gọi
    `device_lost` nữa; báo `on_submitted_work_done` muộn của device cũ bị `note_completed` bỏ (thế hệ khác, gạch "Mất
    device" dưới).
    (iv) **Không có khung tiếp theo.** Còn `pending_release` thì còn hẹn, nên lần bảo trì do hẹn kế tiếp (trong `T_MIN`,
    cả khi thu nhỏ hay bị che) ghi nhận (cờ đã bật: trước `poll`; callback chạy trong `poll`: sau `poll`); vòng lặp thức
    vì việc khác trước đó thì `about_to_wait` ghi nhận. Mất device đúng lúc tới hẹn: ghi nhận trước `poll`. Hết byte chờ
    thì không hẹn và không có gì để trả: ghi nhận ở mốc kế tiếp của chủ sổ (lần thử, `fit_memory`), không thêm đánh thức.
    (v) **Wasm (Q-P17 = A).** Callback `GPUDevice.lost` (promise của trình duyệt) gọi `record_lost` rồi đặt bit nội bộ của
    `Proxy` như callback GPU xong (gộp), để `drain_proxy` chạy `maintain_idle` (mốc ghi nhận).
  - **Mô hình** (A.4): tác nhân thứ tư `Maint` cạnh sổ, GPU và máy retry thật, trong một vòng lặp mô phỏng đồng hồ ảo;
    vòng lặp native của mô hình chỉ thức vì sự kiện cửa sổ, hẹn bảo trì, khung đang xin hay hạn retry: GPU xong, callback
    muộn và mất device không đánh thức nó, như mã thật (Codex r8, `check_wake`, PP-71);
    callback mất device chỉ đặt cờ của `Health` (ngay, hoặc trong `poll` kế tiếp), mốc của chủ sổ ghi nhận
    (`Maint.note_lost`); bộ kiểm độc lập `check_mt` (nhật ký, mảng ô, "sự thật GPU" `Pool.truth`, cờ `Health`, nhật ký
    lần thử của vòng lặp; không gọi hàm của `Maint`), gồm I-L7 hai chiều sau mỗi `about_to_wait`; mười sáu ca viết tay
    (gồm mất device khi đứng yên, khi thu nhỏ, đúng lúc tới hẹn và hạn retry, callback muộn/lặp; lịch retry còn lượt với
    hạn trùng và xen kẽ) và bộ ngẫu nhiên; mỗi điều kiện của quyết định một đột biến đỏ đúng nhãn (PP-55..PP-72). Test:
    mục 5 (pb1, pc1); bất biến: I-L7; việc còn để bước mã quyết: 8.5.
- **Mất device.** Dùng `GpuHealth` của #128. Callback mất device chỉ đặt cờ; mốc đầu tiên của chủ sổ thấy cờ (lần thử,
  lần bảo trì do hẹn hay tín hiệu, `about_to_wait`, `fit_memory`; gạch "Mất device trên đường hẹn bảo trì" ở trên) gọi
  `ledger.device_lost()` đúng một lần (khoản chờ GPU trả hết); ô sống vẫn sống tới khi bộ vẽ bị bỏ (khớp #128: `render`
  trả `Error::Device` trước khi chạm pool). **Thế hệ
  device** (Codex r5, đọc bằng Strix): mỗi mục sổ mang thế hệ lúc cấp chỗ (`State::reserve` trả `Parts.epoch`,
  `resource/ledger.rs:820`, `settle` chép vào `LiveEntry.epoch`, `:900`); tiến độ là `GpuProgress { epoch, completed }`
  (`:497`); khoản chờ xong khi `GpuProgress::done(epoch, last_submit)` = `epoch ≠ progress.epoch || last_submit ≤
  completed` (`:505`); `device_lost` tăng thế hệ và đặt `completed = 0` (`:1198`); `note_completed` bỏ báo của thế hệ
  khác (`:555`). Hệ quả cho pool: ô **sống** lúc mất device mà thả **sau** đó rời sổ ở lần bảo trì kế tiếp (không chờ
  GPU nào), và callback `on_submitted_work_done` đến muộn từ device cũ (chỉ số submit có thể trùng chỉ số của device mới)
  không trả byte của ô device mới. Pool truyền thế hệ của submit vào callback (`complete_up_to(epoch, submit)`), không
  đọc thế hệ lúc callback chạy. Test pb1: `pool_ledger_release_live_after_device_lost`,
  `pool_ledger_late_callback_old_device`; mô hình A.4 có `epoch` cho ô, tiến độ và callback (bản r4 thiếu: thả ô sống
  sau mất device còn giữ byte chờ GPU).
- **OOM.** Lần thử có lỗi scope: ô vừa tạo vẫn là mục sống (`HeldGrant::commit` với mọi kết quả, `ledger.rs:72-77`); pool
  thả chúng theo luật có sẵn (attachment: `finish_attachments`, `gpu/context.rs:661-666`) ⇒ `begin_release`.
- Bản debug và mọi test: sau mỗi thao tác pool, `debug_assert` I-L1..I-L3 (3.3.5). Quyết định nhận chỗ không đổi.

#### 3.3.4 Đọc byte từ sổ (B2) và một sổ chung (B3)

- **B2: một hàm đọc cho MỌI nơi đọc byte pool (Codex r2, r3).** Lớp lỗi của hai vòng review là hạch toán **bỏ sót một
  đường** (r2: `texture_budget`; r3: `SceneRoom::hard_fits`, byte của `R` đang `Pending(HeldGrant)`). Sửa từ gốc: bảng
  B2 dưới đây liệt kê **mọi** nơi đọc byte đang giữ hay ngân sách có dính pool, tìm bằng Strix (`refs` của
  `bytes_transient`, `texture_budget`, `hard_fits`, `gpu_bytes_held`, `held_without_scene`, `held_outside_pool`,
  `scene_bytes`, `transient_bytes`, `idle_reclaimable`, `shed_idle`, `rest`, `pending_release`) và đối chiếu bằng grep
  cú pháp gọi `targets.bytes()`. pb2 thêm đúng hai hàm đọc của sổ pool: `TargetPool::accounted() -> PoolBytes { total,
  scene }`: `total` = Σ (`held` + `reserved`) mọi loại pool + `pending_release` của sổ pool; `scene` = phần dành trước
  **hoặc** đã commit của mục `SceneTarget` **còn sống** (`R` ở `Pending(HeldGrant)` từ `ensure_persistent` tới `commit`
  cuối lần thử, hoặc `Committed`; Codex r3), nên `total − scene` không bao giờ chứa `R` sống, và `R` đã thả (đang chờ
  GPU) nằm trong `total − scene`. Đẳng thức `total = scene + phần còn lại` đúng ở **mọi** trạng thái, kể cả giữa hai lần
  kiểm của một lần thử, giữa `evict_idle` và `commit`, khi có ô `Pending(HeldGrant)`. `TargetPool::release_gain(ô) ->
  u64`: byte rời sổ **ngay** khi thả các ô đó = Σ byte ô mà GPU đã xong submit cuối (pool gọi `maintain` không chặn ngay
  sau `confirm_released`); ô GPU chưa xong sang `pending_release` và vẫn được tính (Q-P5). Mọi phép **dự đoán** "thả thì
  có chỗ" dùng `release_gain`, không dùng cỡ ô; mọi phép đọc **sau khi thả** đọc lại `accounted()`, không tự trừ. Sau
  pb2, `targets.bytes()`, `bytes_transient()`, `book.transient_bytes`, `idle_reclaimable` và giá trị trả của
  `release_next_idle` chỉ còn ở phép đối chiếu I-L1 (bản debug, test). Bằng nhau với hôm nay khi `pending_release` của
  pool bằng 0 và GPU đã xong mọi submit (I-L1).

  Bảng B2 (`tệp:dòng` ở `2f462b3`, tức `crates/` của `995d5a8` và của HEAD lượt r4: `git diff 2f462b3 HEAD -- crates/`
  rỗng; "dẫn xuất" = chỉ gọi ba hàm gốc 1–3, đúng khi chúng đúng). Ký hiệu số học **theo đúng mã** (`u64`): `⊕` =
  `saturating_add`, `⊖` = `saturating_sub` (0 khi số trừ lớn hơn, không bao giờ âm), `+?`/`−?` = `checked_add`/
  `checked_sub` (`None` ⇒ không nhánh nào). Cột "Số học" ghi từng phép của mã thật, đối chiếu bằng Strix `body`/`refs` ở
  lượt r4 (Codex r4: bản trước chép B2-3 thành phép trừ thường, mô hình A.4 và oracle của nó ra số âm). Công thức mới giữ
  đúng phép của mã hôm nay; mô hình A.4 dùng cùng phép (`sat_add`, `sat_sub`, `chk_sub`, `admission`).

| # | Nơi đọc | Tệp:dòng | Công thức hiện có | Công thức mới (qua `accounted()`) | Số học (mã thật, tệp:dòng) | Ca kiểm (A.4 nhãn; test pb2) |
|---|---|---|---|---|---|---|
| B2-1 | `Gpu::gpu_bytes_held` | `gpu/context.rs:706-710` | `fixed_bytes()` ⊕ `targets.bytes()` ⊕ `textures.bytes()` | `fixed_bytes()` ⊕ `total` ⊕ `textures.bytes()` | `saturating_add` `gpu/context.rs:708`, `:709`; `fixed_bytes` ⊕ `:727-729` | `[B2 gpu_bytes_held]`, PP-35; `pool_accounting_single_reader` |
| B2-2 | `Gpu::held_without_scene` | `gpu/context.rs:714-717` | `held_outside_pool()` ⊕ `targets.bytes_transient()` | `held_outside_pool()` ⊕ (`total` ⊖ `scene`); `scene ≤ total` là I-L6 (`debug_assert`), nên ⊖ không bao giờ bão hoà | `saturating_add` `gpu/context.rs:716`; `held_outside_pool` ⊕ `:721` | `[B2 held_without_scene]`, PP-36; `[B2 đẳng thức]` (`scene` gồm `R` Pending, PP-30) |
| B2-3 | `Gpu::texture_budget` (dùng ở `with_texture_budget`, `:755`) | `gpu/context.rs:734-742` | `max_gpu_bytes` ⊖ (`fixed_bytes()` ⊕ `targets.bytes()`) | `max_gpu_bytes` ⊖ (`fixed_bytes()` ⊕ `total`): **0** khi ngân sách ≤ cố định + pool (bảng `texture_budget` ngay dưới) | `saturating_sub` và `saturating_add` `gpu/context.rs:739`. **Từng sai** (Codex r4): kế hoạch ghi `−`, mô hình trừ thường | `[B2 texture_budget]` ở mọi trạng thái × 9 mức ngân sách (gồm bằng và thấp hơn phần giữ), PP-25, PP-40; `texture_budget_counts_pool_pending`, `texture_budget_saturates_at_zero` |
| B2-4 | `SceneRoom::hard_fits` (cấp `R` trong `Retained::select`) | `gpu/draw.rs:479-489` | `admission(rest ⊕ pool.targets.bytes_transient(), 0, live, bytes) == Fits` | `rest` ⊕ (`total` ⊖ `scene`) vào cùng `admission`, đọc lại ở **mỗi** lần gọi (sau mỗi `evict_idle`, `drop_texture`) | `saturating_add` `gpu/draw.rs:483`; `Accounting::admission` `resource/mod.rs:347-348` (`gpu ≤ max`, `gpu ⊕ scene ≤ max`), `totals` ⊕ `:397-403` | `[B2 hard_fits]`, ca Codex r3 của A.4, PP-28; `scene_room_counts_pool_pending` |
| B2-5 | `rest` của `choose_path` | `gpu/draw.rs:814-816` | `held_without_scene()` ⊖ `targets.bytes_transient()` | `held_outside_pool()` (giữ công thức cũ với B2-2 mới sẽ tính `pending_release` hai lần) | `saturating_sub` `gpu/draw.rs:816` | `[B2 hard_fits]`, PP-29 |
| B2-6 | `samples::branch` qua `choose_samples` (`grant_attachments`, `gpu/draw.rs:778-804`) | `gpu/samples.rs:86-125` | phần giữ = `outside` +? `book.transient_bytes(pins).total`, `R` = `book.bytes_of(Scene)`; nhánh `ReleaseIdle` −? `transient.idle` | phần giữ = `held_outside_pool()` ⊕ (`total` ⊖ `scene`); nhánh `ReleaseIdle` −? `release_gain(ô rảnh không pin)`; vế `R` = B2-9 | `checked_add` `gpu/samples.rs:109`, `checked_sub` `:119`; `transient_bytes` +? (`gpu/targets/book.rs:801-815`); `checked_admission` `resource/mod.rs:358-376` | `[B2 samples::branch]`, PP-31; `choose_samples_counts_pool_pending` |
| B2-7 | `Admit::reclaim` (thang thả ô rảnh của mọi phép nhận chỗ khi `R` sống) | `gpu/admit.rs:132-154`; `SceneHold::shed_idle` `gpu/retained.rs:391-394` | `held` ⊖ `freed` (`freed` = byte ô vừa thả) | `shed_idle` trả `(đã thả gì không, release_gain)`; `held` ⊖ `release_gain`; dừng khi không còn gì để thả | `saturating_sub` `gpu/admit.rs:145` (`debug_assert!(freed <= held)` `:144`); `gpu_short` ⊕ `resource/mod.rs:381` | `[B2 Admit::reclaim]`, PP-33; `admit_reclaim_counts_pool_pending` |
| B2-8 | `Gpu::instance_room` (phép kiểm chỉ đọc của path) | `gpu/draw.rs:1758-1768` | `held_without_scene()` ⊖ `idle_reclaimable(...)` | `held_without_scene()` ⊖ `release_gain(ô mà thang thả)` | `saturating_sub` `gpu/draw.rs:1759`; `idle_reclaimable` tổng ⊕ (`gpu/targets/book.rs:426-428`, `:655-664`); nhánh `R` vắng `Accounting::headroom_split` ⊖ `resource/mod.rs:423-425` | `[B2 instance_room]`, PP-32; `instance_room_matches_instance_fits` (đã có, chạy thêm với ô chờ GPU) |
| B2-9 | Vế `R` của phép nhận chỗ (`FitsAfterShed`): `scene_now` của `Admit` (`gpu/admit.rs:102`, `:239`), `SceneHold::scene_bytes` (`gpu/retained.rs:378-382`), `scene` của `add_list` (`gpu/draw.rs:1586`), `R` của B2-6 | như cột trái | byte `R` (`targets.scene_bytes()`), coi như trả ngay khi thả `R` | `release_gain(R)` (byte `R` nếu GPU đã xong submit cuối của `R`, không thì 0); sau khi thả `R` đọc lại phần giữ (byte `R` chờ GPU sang `total − scene`) | `gpu ⊕ scene` `resource/mod.rs:348`; `bytes_of` tổng ⊕ `gpu/targets/book.rs:778-786` | `[B2 shed R]`, PP-34; `shed_scene_counts_pending` (**Q-P15**) |
| B2-10 | `Gpu::admit` | `gpu/context.rs:607-618` | `held_without_scene()` → `Admit` | dẫn xuất (B2-2, B2-7, B2-9) | như B2-2, B2-7, B2-9 | như B2-2 |
| B2-11 | `add_list`: nhánh chữ (`:1517`), nhánh viewport (`:1583-1610`, đọc lại `held_without_scene()` sau `release_idle_attachments`/`release_idle_viewports`) | `gpu/draw.rs` | `held_without_scene()` | dẫn xuất; điều kiện "đã thả gì" vẫn theo số ô thả, phần giữ luôn đọc lại | như B2-2 | như B2-2 |
| B2-12 | `Gpu::instance_fits` (nhánh `R` vắng: vòng `release_next_idle` rồi đọc lại) | `gpu/draw.rs:1730-1750` | `held_without_scene()` đọc lại mỗi vòng | dẫn xuất; vòng có thể thả ô mà GPU chưa xong (không lợi trong khung này, có lợi khung sau): giữ như thang hôm nay | `Accounting::headroom_split` ⊖ `resource/mod.rs:423-425`; `gpu_short` ⊕ `:381` | như B2-2; B2-8 phải trả cùng đáp án |
| B2-13 | `PostMultipliedOutput::staging` (đích trung gian chia alpha) | `gpu/unpremultiply.rs:182-223` (`:192`) | `gpu_over_budget(gpu_bytes_held() ⊕ bytes)`, đọc lại sau `release_idle_attachments` | dẫn xuất (B2-1) | `saturating_add` `gpu/unpremultiply.rs:192` (bản trước ghi `+`); `gpu_over_budget` ⊕ `resource/mod.rs:430-432` | như B2-1 |
| B2-14 | `OffscreenRenderer::render_locked` (bộ đệm đọc lại) | `offscreen.rs:749`, `:762` | `gpu_bytes ⊕ stats().gpu_bytes_held > max_gpu_bytes` | dẫn xuất (B2-1) | `saturating_add` `offscreen.rs:750`, `:764` | như B2-1 |
| B2-15 | `Gpu::stats` → `ResourceStats::gpu_bytes_held` (công khai) | `gpu/context.rs:1075` | `gpu_bytes_held()` | dẫn xuất; giá trị lớn hơn `main` đúng bằng `pending_release` của pool (Q-P5, cùng nghĩa "byte chờ GPU vẫn tính" như texture ứng dụng, `offscreen.rs:639`, `:692`) | không có phép mới | `pool_accounting_single_reader` |
| B2-16 | Chẩn đoán bề mặt `held_over_budget` | `gpu/surface.rs:258`, `:269` | `gpu_over_budget(gpu_bytes_held())` | dẫn xuất (B2-1) | `gpu_over_budget` ⊕ `resource/mod.rs:430-432` | như B2-1 |
| B2-17 | Chỉ test: `path_room_base` (`gpu/draw.rs:300-305`), ghi chú attachment `#[cfg(test)]` (`gpu/draw.rs:740-746`), `Gpu::pool_bytes` (`gpu/context.rs:831-837`) | như cột trái | `held_without_scene()`, `gpu_bytes_held()`; `pool_bytes` đọc `targets.*` | hai cái đầu dẫn xuất; `pool_bytes` giữ (đối chiếu I-L1) | `path_room_base` ⊕ `gpu/draw.rs:300-305` | — |
| B2-18 | Điều kiện "GPU xong" của `release_gain` và của bảo trì sổ pool (mọi phép dự đoán B2-6..B2-9 dựa vào nó) | `resource/ledger.rs:505` (`GpuProgress::done`), `:555` (`note_completed`), `:975` (`maintain`), `:1198` (`device_lost`); thế hệ của mục `:820`, `:900` | `last_submit ≤ completed` (bản r4 của mô hình, bỏ thế hệ) | `epoch ≠ progress.epoch` **hoặc** `last_submit ≤ completed`; báo của thế hệ khác bị bỏ | so sánh `!=`, `<=` `resource/ledger.rs:506`; `max` `:557` | `[I-L3]` (thả ô sống sau mất device; callback muộn), PP-44, PP-45; `pool_ledger_release_live_after_device_lost`, `pool_ledger_late_callback_old_device` |
| B2-19 | Byte trả của một lượt rút ô tiến độ (E1 "bảo trì trả byte", 3.3.3; Codex r6) | `resource/ledger.rs:1146` (`ResourceLedger::note_completed`, chỉ ghi), `:1158` (`ResourceLedger::maintain`, trả byte), `:975` (`State::maintain`); không dùng `:1151` (`complete_up_to`) từng báo | `complete_up_to(epoch, submit)` từng báo, lấy kết quả lần bảo trì cuối (bản r5 của kế hoạch) | `note_completed` từng báo, rồi **một** `maintain`; byte trả = kết quả của `maintain` đó | `retain` cộng `freed += a.gpu` rồi `pending_bytes -= freed` `resource/ledger.rs:975`; `complete_up_to` = `note_completed` + `maintain` `:1151` | `[E1 byte trả]`, PP-50; `pool_drain_reports_bytes_of_every_report` |
| — | Sổ riêng của kho texture (`textures.rs:214-245`: `pending_release` của kho) | `gpu/textures.rs` | không đọc byte pool | ngoài B2 (một sổ chung là B3, Q-P4) | — | — |

  Bảng `texture_budget` (sinh từ A.4; kỳ vọng của mô hình viết tay từ `gpu/context.rs:739`, Codex r4): trạng thái
  có một ô lớp đã thả mà GPU chưa xong (`pending_release`) và `R`; ngân sách bằng hoặc thấp hơn phần cố định + pool
  cho 0, không âm.

<!-- model:table texture_budget -->
| `max_gpu_bytes` (B) | cố định + `total` (B) | so với phần giữ | `texture_budget` (B) |
|---|---|---|---|
| 40.000.000 | 9.974.400 | lớn hơn | 30.025.600 |
| 9.974.401 | 9.974.400 | lớn hơn | 1 |
| 9.974.400 | 9.974.400 | bằng | 0 |
| 9.974.399 | 9.974.400 | thấp hơn | 0 |
| 600.000 | 9.974.400 | thấp hơn | 0 |
| 0 | 9.974.400 | thấp hơn | 0 |
<!-- /model:table -->

  Trước lượt sửa này kế hoạch phủ B2-1..B2-3 (B2-2 với `scene` sai khi `R` đang `Pending(HeldGrant)`); **sáu** nơi tự
  tính byte pool hay byte "được trả" ngoài ba hàm đó bị bỏ sót: B2-4, B2-5 (Codex r3) và B2-6..B2-9 (tìm ra khi lập
  bảng: chúng coi byte ô vừa thả là trả ngay, trái Q-P5).
  **Kiểm của B2.** Mô hình A.4 (`ledger_model.py`) cài mỗi nơi đọc B2-1..B2-9 theo công thức mới và so với oracle tính
  lại từ mảng ô sau **mọi** thao tác của bộ ngẫu nhiên (thả trên bản sao rồi đọc lại cho các phép dự đoán) (A.4: 260.838
  trạng thái, 0 vi phạm); mỗi nơi đọc có một đột biến về công thức hôm nay, mỗi đột biến phải bị đúng nhãn của nơi đó
  bắt (A.3). Hai nơi đọc phụ thuộc ngân sách (`texture_budget`, `hard_fits`) được kiểm ở **mỗi** trạng thái với chín mức
  ngân sách quanh hai ngưỡng (gồm mức **bằng** và **thấp hơn** phần đang giữ, Codex r4), kỳ vọng tính trên số nguyên
  không qua hàm số học của mô hình; sáu ca `texture_budget` viết tay từ `gpu/context.rs:739` ở đầu A.4 (ngân sách thấp
  hơn phần giữ ⇒ 0, không âm); đột biến "bỏ bão hoà" (PP-40) phải đỏ. Test pb2: `texture_budget_counts_pool_pending`
  (thả một ô pool, `pending_release = P > 0`, GPU chưa báo xong, rồi `create_texture` cỡ `S` với `ngân sách − cố định −
  pool sống < S + P` nhưng `≥ S` ⇒ bị từ chối; sau `complete_up_to` cùng lời gọi thành công);
  `texture_budget_saturates_at_zero` (ngân sách bằng và thấp hơn cố định + pool gồm `pending_release` ⇒ ngân sách kho
  texture 0, `create_texture` bị từ chối, không tràn số); `scene_room_counts_pool_pending` (ca Codex r3: ô tạm rảnh của khung trước,
  GPU chưa xong; cấp `R` với ngân sách = phần ngoài pool + `R` ⇒ `hard_fits` sai sau `evict_idle`, đúng sau
  `complete_up_to`); `scene_reserved_counts_as_scene` (`R` vừa tạo: `held_without_scene` bằng nhau trước và sau
  `commit`); ba test cùng mẫu cho B2-6, B2-7, B2-9; `pool_accounting_single_reader` (sau mỗi thao tác của bộ ngẫu nhiên
  pb1: mọi nơi đọc B2-1..B2-9 bằng công thức trên của cùng `accounted()`/`release_gain`, và `total` = `scene` + phần còn
  lại tính từ mảng ô). Q-P5 = có về nguyên tắc: `pending_release` của sổ pool nằm trong `total`, tức trong trần cứng
  **và** ngân sách kho texture, tới khi GPU xác nhận xong; **không** trừ byte sớm. Hệ quả: ở ngân sách sát, lớp/viewport
  có thể bị từ chối nhiều hơn `main`; ở ngân sách không sát (`pending_release` + phần đang giữ còn dưới trần) A/B 82/82
  và bộ đếm không đổi. Danh sách quyết định đổi ở ngân sách sát lập bằng mô hình sổ (6.1 B) trước khi đo. Nếu phân bố đo
  ở pb1 (N-L3) cho thấy tác động lớn khi sát ngân sách: báo chủ dự án và điều chỉnh thu hồi (bảo trì sớm hơn), **không**
  bỏ phần tính (Q-P5).
- **Thả `R` khi GPU chưa xong (Q-P15 = (a), chủ dự án 2026-12-21).** B2-9 làm lộ một hệ quả của Q-P5: thả `R` (hay ô
  rảnh) khi GPU chưa xong submit cuối của nó không giảm phần tính vào trần cứng trong khung đó. Hôm nay phép nhận chỗ thả
  `R` khi bước "chỉ vừa sau khi thả `R`" (`FitsAfterShed`, sự kiện `SceneEvent::HardBudget`, `gpu/retained.rs:279`,
  `:388`). Chủ dự án chọn (a): "chỉ thả `R` nếu việc giải phóng tạo đủ chỗ NGAY; không thả vô ích, không chờ GPU". Luật
  của pb2: phép nhận chỗ dự đoán bằng `release_gain(R)` (B2-9: byte `R` khi GPU đã xong submit cuối của `R` hoặc device
  của `R` đã mất, 0 khi chưa), **không** trừ sớm `pending_release`, **không** chờ GPU trên đường cửa sổ; `R` chỉ bị thả
  khi bước vừa **ngay** sau khi thả, không thì bước bị từ chối và `R` được giữ (khác `main`, nơi `R` bị thả và bước được
  nhận). Phương án (b) (thả `R` như `main` dù không có chỗ ngay: mất `R`, bước vẫn bị từ chối trong khung đó) **đã loại
  theo quyết định**; mô hình A.4 giữ nó làm một đột biến phải đỏ (A.3). Bảng sau sinh từ A.4: trạng thái có `R` sống,
  không pin, không ô nào khác; ngân sách **đúng bằng** phần cần khi `R` đã trả (phần ngoài pool + một target lớp) hoặc
  **thiếu 1 B**; mỗi ca kiểm B2-9 và I-L6 trước quyết định và sau khi thả thật. Ca thứ năm của A.4: `R` bỏ vì hạn mức
  (dưới đây), GPU chưa xong ⇒ lớp bị từ chối; GPU xong, bảo trì trả byte `R` (> 0, tức E1 của 3.4.2) ⇒ lớp được nhận.

<!-- model:table q_p15 -->
| GPU xong submit cuối của `R` | Ngân sách (B) | Thả `R` | Lớp |
|---|---|---|---|
| chưa | 2.080.000 (đúng bằng) | không | fallback |
| chưa | 2.079.999 (thiếu 1 B) | không | fallback |
| có | 2.080.000 (đúng bằng) | có | Full |
| có | 2.079.999 (thiếu 1 B) | không | fallback |
<!-- /model:table -->

  Q-P15 chỉ áp cho đường **nhận chỗ** (`HardBudget`). Các đường khác bỏ `R` vì `R` hết dùng được hay theo luật riêng,
  không dự đoán chỗ, nên giữ điều kiện của chúng (`gpu/retained/policy.rs`); byte `R` đi qua cùng `begin_release` của sổ
  pool (Q-P5: tính tới khi GPU xong) trừ mất device:

  | Đường bỏ `R` | Điều kiện (mã hôm nay) | Byte `R` từ pb2 |
  |---|---|---|
  | Đổi cỡ, tắt cờ, không còn pass đọc cảnh | `SceneMachine::begin_frame` (`policy.rs:414`), `drop_unwanted` (`:355`): bỏ vô điều kiện (texture cỡ cũ vô dụng) | sang `pending_release`, về khi GPU xong |
  | Mất device | `SceneEvent::DeviceLost` (`policy.rs:399-403`): bỏ, chốt không cấp lại | thế hệ device đổi ⇒ rời sổ ở lần bảo trì kế tiếp (`GpuProgress::done`, `resource/ledger.rs:505`) |
  | Bảo trì, đổi hạn mức | `SceneEvent::QuotaBelow` (`gpu/retained.rs:202`, qua `fit_memory`): bỏ khi hạn mức tầng 3 tụt dưới `bytes(R)` | tầng 3 trả ngay (`enter_releasing`, `resource/ledger.rs:741-746`); trần cứng tới khi GPU xong |
  | Đổi định dạng, đổi sổ | `FormatChanged`, `LedgerChanged` (`policy.rs:404-407`): bỏ vô điều kiện | sang `pending_release` (sổ của `R`) |
  | Bề mặt mất (không đổi cỡ) | `SurfaceLost`: giữ `R` | — |

  Đường offscreen chờ đọc lại mỗi khung nên thường đã xong submit trước (suy ra từ mã, chưa kiểm); đường cửa sổ không
  chờ GPU (Q-P5) nên hay gặp ca "GPU chưa xong": `R` được giữ, lớp vào fallback, và lần thử lại sau khi bảo trì trả byte
  (E1) hay theo hạn lấy lại chỗ. Test pb2: `shed_scene_only_when_room_now` (bốn ca của bảng, B2-9/I-L6 trước và sau khi
  GPU xong), `scene_drop_paths_keep_own_conditions` (bảng đường bỏ `R`), `admit_after_maintenance_returns_bytes` (ca thứ năm).
- **B3: ngoài WP này (Q-P4).** Hướng một sổ chung là có, nhưng B3 là WP riêng sau pb2 (PM ghi issue B3); #179 hoàn tất
  bằng phạm vi sổ pool + I-L1..I-L5, không làm mất tính hạch toán chung (pool vẫn nằm trong `gpu_bytes_held` và
  `texture_budget` như hôm nay).

#### 3.3.5 Bất biến của B (kiểm sau **mọi** thao tác pool, kể cả OOM và mất device)

- **I-L1** Với mỗi loại pool `k`: `ledger.held(k) + reserved(k)` = Σ `desc.bytes()` của ô sống có loại tạo `k` trong sổ pool.
- **I-L2** `ledger.held_cache(macon.viewport_pool)` = `PoolBook::held()` (ô `reserved`), và `MemoryLedger` báo cùng số
  (không gấp đôi: sổ pool là chủ duy nhất của tầng 3, 3.3.3).
- **I-L3** `ledger.pending_release()` = Σ byte ô đã thả **của thế hệ device hiện tại** mà submit cuối lớn hơn mọi báo
  hoàn tất cùng thế hệ đã nhận (mô hình); ô của thế hệ cũ (kể cả ô sống lúc mất device, thả sau đó) không còn chờ; báo
  của thế hệ khác không đổi gì (`GpuProgress::done`, `resource/ledger.rs:505`).
- **I-L4** Không mục nào của ô bị pin (`FramePins`) ở Releasing/AwaitingGpu; không thao tác sổ nào thả ô bị pin. Kiểm
  ngay sau **từng** thao tác (không chỉ cuối khung); lần thử bị bỏ nhả pin trước khi thả grant (3.3.3).
- **I-L5** B1: quyết định nhận chỗ và ảnh bằng hôm nay. B2: bằng hôm nay khi `pending_release` của pool bằng 0 hoặc ngân
  sách không sát; ở ngân sách sát, quyết định khác `main` chỉ do `pending_release` được tính (Q-P5), và mỗi khác biệt
  khớp mô hình sổ (6.1 B). Từ B2, không byte nào rời phần tính vào trần cứng trước khi GPU xác nhận submit cuối của ô
  (hoặc device của ô đã mất): I-L3 cộng phép đọc byte của B2 (Q-P5).
- **I-L6** (B2) Ở mọi trạng thái: `accounted().total` = `scene` + phần còn lại, mỗi vế tính lại từ mảng ô (`scene` gồm `R`
  đang `Pending(HeldGrant)`); mỗi nơi đọc B2-1..B2-9 bằng công thức của bảng B2 trên cùng `accounted()`; mỗi phép dự đoán
  "thả thì có chỗ" bằng đúng byte rời sổ khi thả thật (`release_gain`). Mô hình A.4, test `pool_accounting_single_reader`.
- **I-L7** (hẹn bảo trì nội bộ, Q-P16 = (a), 3.3.3) Native: sau `about_to_wait`, có hẹn ⇔ sổ pool còn `pending_release`,
  cửa sổ mở và device còn (kiểm **cả hai chiều**: còn byte chờ, cửa sổ mở, device còn mà không hẹn là vi phạm, cũng như
  hẹn khi hết byte chờ); hai lần bảo trì do hẹn cách nhau ≥ `T_MIN`, số lần trong khoảng `D` ≤ `D / T_MIN`; vòng lặp
  không bao giờ `ControlFlow::Poll` hay `PollType::Wait`. Wasm: không hẹn, tín hiệu proxy chờ nhiều nhất một (gộp). Cả
  hai: mỗi E1 do bảo trì có byte trả khác không (báo lặp hay muộn khác thế hệ trả không byte, không E1); số khung bảo trì
  xin = số E1 `ngay` của máy retry (không tự render); không ô nào rời sổ trước khi GPU thật xong submit cuối của nó (hoặc
  device của nó đã mất); GPU xong lúc `tg`, cửa sổ mở và device còn tới `tg + T_MIN` ⇒ byte về ở một lần bảo trì hay một
  mốc đầu lần thử trong `[tg, tg + T_MIN]` (wasm: đúng `tg`). Mất device (Codex r7): mốc đầu tiên của chủ sổ sau khi cờ
  bật (lần bảo trì, `about_to_wait`, lần thử) gọi `device_lost` đúng một lần cho mỗi lần mất, không khoản chờ nào của
  device cũ còn lại sau mốc đó, không lần xin khung nào sau khi cờ bật. Lịch retry: bảo trì không đổi số lượt đã tiêu
  (`n` chỉ tăng ở lần thử theo hạn của khung, tổng ≤ `N_RETRY_MAX`), hai lần thử bất kỳ (gồm lần thử trước khi cửa sổ
  đứng yên) cách nhau ≥ `T_MIN`. Mô hình A.4 (`check_mt`), test pb1/pc1 (mục 5).

### 3.4 Phần C (#178): QĐ-15 đầy đủ, lịch theo phần tử (bảng R-E)

#### 3.4.1 Phần tử, chất lượng, trạng thái

- **Phần tử** = danh tính `LayerOrdinal` của WP-LAYER 3.12 (ổn định qua đổi target ↔ lùi, có `OVERFLOW`). WP-BLUR thêm
  bậc của lớp hiệu ứng (S-B, `changes/WP-BLUR.md` 3.10). Theo dõi tối đa `SEEN_MAX = 64` phần tử; phần tử thứ 65 trở đi vào
  nhóm chung `OVERFLOW` (một lịch), như `seen` của R-L. Đây là giới hạn bộ nhớ có từ R-L và có trong kế hoạch lúc chủ dự
  án quyết Q-P6 ("lịch từng phần tử, không gom danh tính"): mọi phần tử trong `SEEN_MAX` có lịch riêng; chỉ phần vượt
  `SEEN_MAX` dùng chung một khoá. Nhóm `OVERFLOW` chịu đúng mọi dòng R-E như một phần tử (K0, A.2 ca 65 và 80 phần tử).
- **Chuyển nhóm `OVERFLOW` → khoá riêng (Q-P6-PM: đề xuất của PM 2026-12-21, chủ dự án xác nhận cùng ngày; gỡ chặn
  pc0, 5.1, 8.2).** Q-P6 đòi "giới hạn mỗi phần tử". Bản trước cho khoá riêng mới `n = 0` khi một phần tử rời
  nhóm `OVERFLOW` (một khoá riêng vừa trống): ca 65 phần tử thiếu liên tục, sau 6 lần thử phần tử 0 hết thiếu, phần tử
  64 nhận lại đủ 6 lượt (Codex r2). Cách diễn giải PM chọn: phần tử thuộc nhóm `OVERFLOW` ở kết quả khung trước mà khung
  này lấy khoá riêng **kế thừa** trạng thái của nhóm (`n`, `d`, `TooLarge`; lấy `n` lớn hơn nếu khoá riêng đã có), không
  bao giờ đặt lại, và đi qua K3–K6 với tập thử của nhóm (lần thử của nhóm trong chính khung chuyển cũng tính). Nhóm
  `OVERFLOW` là phạm vi theo dõi gộp, nhưng số lần thử theo hạn có một phần tử trong damage, trong một đợt của **phần
  tử**, luôn ≤ `N_RETRY_MAX` (I-R3). Chặt hơn Q-P6, không nới: phần tử vào nhóm muộn có thể nhận ít hơn 6 lượt (nhóm đã
  tiêu). Chủ dự án xác nhận đúng cách này: khoá riêng **kế thừa** `n`, `d`, `TooLarge` của nhóm, lần thử của nhóm trong
  khung chuyển được đếm cho phần tử **đúng một lần** (qua khoá mới, không qua cả nhóm lẫn khoá), không đặt lại; giữ
  `N_RETRY_MAX` và `T_MIN`; người vào `OVERFLOW` muộn có thể có ít hơn `N_RETRY_MAX` lượt. Thành viên nhóm = các phần
  tử của kết quả khung trước được xếp vào khoá `OVERFLOW` (tối đa số phần tử trong list của khung, dựng lại ở mỗi K0;
  không lưu lịch sử). Biên của khoá `OVERFLOW` (damage của lần thử theo hạn, I-R7) =
  hợp biên các thành viên; lần thử (a) chỉ gồm biên thành viên vừa `headroom` (dưới đây).
- **Điều kiện (a) của nhóm `OVERFLOW` xét theo từng thành viên (Q-P8-PM, 8.2; Codex r3).** ADR 0015 QĐ-15 (`0015:446`)
  đặt điều kiện (a) cho **phần tử**: "ước tính chi phí chất lượng `Full` của phần tử vừa `headroom`". Bản trước cho khoá
  `OVERFLOW` một `cost` chung = lớn nhất của nhóm, nên phần tử 64 (chi phí 50) không được thử khi thế hệ đổi chỉ vì phần tử
  65 (150) không vừa `headroom` 100. Từ bản này: thành viên `e` của nhóm thuộc `A` khi `cost_e ≤ headroom` (`cost_e` của
  kết quả khung trước); khoá `OVERFLOW` thuộc `A` khi có ít nhất một thành viên như vậy, và damage của lần thử (a) chỉ gồm
  biên các thành viên đó (I-R7). Thử theo hạn (b) không đổi: khoá đến hạn thì mọi thành viên vào damage, không xét
  `headroom` (Q-P8). Tính nguyên tử của nhóm (một `n`, một `d`) không mâu thuẫn quy tắc theo thành viên: (a) không bao giờ
  đổi `n` (K4/K5), và K4 đặt `d = max(d, t + T_MIN)` cho cả nhóm khi một thành viên được thử, nhưng vì P1 cần
  `t' ≥ last + T_MIN = t + T_MIN` nên không lần thử nào trước `t + T_MIN` bị mất, và hạn đánh thức (kẹp `last + T_MIN`)
  không đổi: thành viên không được thử không bị ảnh hưởng thấy được. Không cần câu hỏi mới cho chủ dự án (đúng chữ ADR).
  Ca tất định (A.2: thử (a) ở 1.200 ms, damage chỉ gồm phần tử 64) đỏ khi xét chi phí lớn nhất của nhóm (đột biến, A.3);
  I-R7 được `assert` sau **mọi** khung (bộ ngẫu nhiên và mọi ca tất định) bằng oracle độc lập (A.2: `oracle_p1`, tính
  từ trạng thái trước khung, không gọi hàm của mô hình).
- **Chất lượng ghi trong bản ghi khung** (`quality_used`, QĐ-15): `Full` | `Reduced(k)` (WP-BLUR) | `Fallback(nguyên nhân)`
  | `Skipped`; nguyên nhân ∈ {`Demand`, `B_eff`, `TooLarge`, `Oom`}. Bản ghi giữ thêm `cost_full` (byte target ở `Full`, từ
  lượt biên: `V`, attachment, `EffectTransient` theo mô hình byte của WP-BLUR) và biên damage của phần tử.
- **Máy trạng thái của một phần tử** (yêu cầu của #178: Full → Reduced → Fallback → Chờ thử → Kiểm ngân sách):

| Trạng thái | Vào khi | Ra khi |
|---|---|---|
| `Ok` | khung ghi `Full` | khung ghi khác `Full` vì ngân sách ⇒ `Chờ{n = 0, d}` (K2); vì `TooLarge` ⇒ `TooLarge{n = 0}` (K2T) |
| `Chờ{n, d}` (`Reduced`/`Fallback`, `n < N_RETRY_MAX`) | phần tử mới thiếu vì ngân sách (K2), thử theo hạn thất bại (K3), rời `TooLarge` (K6) | tới `d` (cửa sổ hiện) ⇒ `Thử(hạn)`; thế hệ ngân sách đổi và `cost_full ≤ headroom` ⇒ `Thử(a)` |
| `Thử(hạn)` / `Thử(a)` | khung `QualityRetry` gồm biên phần tử vào damage | kết quả `Full` ⇒ `Ok`; còn thiếu ⇒ `Chờ{n + 1}` (hạn, K3) hoặc `Chờ{n}` với `d ≥ t + T_MIN` ((a), K4); thiếu vì `TooLarge` ⇒ `TooLarge{n}` (K6) |
| `Hết lượt{n = N_RETRY_MAX}` | lần thử theo hạn thứ 6 thất bại | chỉ (a) |
| `TooLarge{n}` (`d = None`, `n < N_RETRY_MAX`) | nguyên nhân `TooLarge` (tất định theo device, WP-BLUR S-B; K2T, K6) | không thử theo hạn; thế hệ đổi (E1, gồm đổi cỡ đích/scale) và `cost_full ≤ headroom` ⇒ `Thử(a)`; kết quả thiếu vì ngân sách ⇒ `Chờ{n, d = max(t + T(n + 1), last + T_MIN)}` (K6) |

#### 3.4.2 Bảng R-E (nguồn duy nhất; mở rộng R-L, mô hình A.2)

Trạng thái toàn cục: `last` (lần thử gần nhất, mọi loại; `last = None` khi bộ vẽ chưa có lần thử nào kể từ khi được tạo,
E3 giữ `last`; mọi vế `last + T_MIN` chỉ tính khi `last ≠ None`, `last = None` coi như đủ khoảng cách), `gs` (thế hệ đã
xét), `xin` (E1 đã xin một khung chưa lập); mỗi phần tử `(n, d, cost_full, biên)`.
`T(k) = min(0,5 s × 2^(k−1), 8 s)`, `T_MIN = 0,5 s`, `N_RETRY_MAX = 6`. `t` = `Clock::now()` đọc **một lần** lúc lập kế hoạch.

<!-- model:table re -->
| Dòng | Sự kiện | Điều kiện | Chuyển |
|---|---|---|---|
| P1 | Lập khung tại `t`, thế hệ `g`, `headroom` | (`H ≠ ∅` hoặc `A ≠ ∅`) và (`last = None` hoặc `t ≥ last + T_MIN`); với `H = {e : d_e ≠ None, d_e ≤ t}` khi cửa sổ hiện, `H = ∅` khi ẩn (E4); `A = {e : cost_e ≤ headroom}` khi `g ≠ gs`, `A = ∅` khi `g = gs`; `A` xét **từng phần tử**, kể cả thành viên nhóm `OVERFLOW` (Q-P8-PM) | khung `QualityRetry`: damage ∪= biên của `H ∪ A` (chỉ phần tử đến hạn, QĐ-15); `last = t`, `gs = g` |
| P2 | 〃 | không P1; `A ≠ ∅` (nên `t < last + T_MIN`) | khung thường; `gs` giữ (chờ tới `last + T_MIN`) |
| P3 | 〃 | không P1, P2 | khung thường; `gs = g` (thế hệ đã xét) |
| K0 | Kết quả khung (hoặc tập của E2), **trước** K1–K6 | — | chuẩn hoá khoá cho cả khung: phần tử đang theo dõi giữ khoá; phần tử mới lấy khoá riêng khi số khoá riêng `< SEEN_MAX`, không thì khoá `OVERFLOW`; khoá `OVERFLOW` không có `cost` chung (P1 xét `cost_e` của từng thành viên, Q-P8-PM), nguyên nhân `TooLarge` chỉ khi mọi phần tử của nhóm là `TooLarge`; dựng lại tập thành viên `OVERFLOW`. Mỗi khoá qua K1–K6 **đúng một lần** |
| K0M | 〃 | khoá riêng mới của phần tử thuộc nhóm `OVERFLOW` ở kết quả khung trước (Q-P6-PM) | khoá kế thừa `(n, d, TooLarge)` của nhóm **trước** khung này (`n` lớn hơn nếu khoá riêng đã có), coi như thuộc `H` khi nhóm thuộc `H`, thuộc `A` khi chính phần tử vừa `headroom` và nhóm thuộc `A`, rồi qua K3–K6 như khoá đang theo dõi (không K2/K2T) |
| K1 | 〃 | khoá `Full` hoặc không còn trong list | xoá khoá |
| K2 | 〃 | khoá thiếu, chưa theo dõi, không K0M, nguyên nhân khác `TooLarge` | `n = 0`, `d = max(t + T(1), last + T_MIN)` (bỏ vế sau khi `last = None`) |
| K2T | 〃 | khoá thiếu, chưa theo dõi, không K0M, nguyên nhân `TooLarge` | `n = 0`, `d = None` |
| K3 | 〃 | khoá thiếu, thuộc `H` | `n += 1`; `d = t + T(n + 1)` nếu `n < N_RETRY_MAX`, `None` nếu bằng |
| K4 | 〃 | khoá thiếu, thuộc `A ∖ H`, `d ≠ None` | `n` giữ; `d = max(d, t + T_MIN)` |
| K5 | 〃 | khoá thiếu, không thử, hoặc thử (a) khi `d = None` | giữ |
| K6 | 〃, **sau** K3–K5 | khoá thiếu, nguyên nhân khung này `TooLarge`; hoặc khoá đang `TooLarge` mà nguyên nhân khung này khác và `n < N_RETRY_MAX` | `TooLarge`: `d = None`, `n` giữ; rời `TooLarge`: `d = max(t + T(n + 1), last + T_MIN)` |
| E1 | Thế hệ tăng lúc `t` tới `g`: `set_budget`, `R` về/đi, đổi cỡ, **bảo trì trả byte** (byte trả của một lượt rút ô tiến độ > 0: `note_completed` từng báo rồi **một** `maintain`, 3.3.3), `B_eff` **không** tính (`0019:832`) | `A` như P1 với `g` và `headroom` lúc sự kiện; `xin` = E1 đã xin một khung mà chưa khung nào được lập từ đó (mỗi lần lập khung, P1–P3, xoá `xin`) | máy (`n`, `d`, `last`, `gs`) không đổi; vòng lặp: (i) `A = ∅` ⇒ **không** xin khung, không thêm hạn (ADR 0015 QĐ-15: không đủ chỗ thì không yêu cầu khung); (ii) `A ≠ ∅` và (`last = None` hoặc `t ≥ last + T_MIN`) ⇒ xin **một** khung `QualityRetry` ngay, trừ khi `xin` (không xin trùng); (iii) `A ≠ ∅`, `last ≠ None` và `t < last + T_MIN` ⇒ không khung ngay, hạn đánh thức `last + T_MIN` (vế P2) |
| E2 | Khung không kết quả (validation, bỏ trước submit) | — | như K với tập của khung trước (R-L E3) |
| E3 | Mất device | — | xoá mọi phần tử (và thành viên `OVERFLOW`), `last` giữ |
| E4 | Cửa sổ ẩn/thu nhỏ | — | không thử theo hạn (QĐ-15); `H` không vào hạn đánh thức |
<!-- /model:table -->

**Hạn đánh thức** báo cho vòng lặp (cửa sổ hiện): `min` của `max(d_e, last + T_MIN)` qua mọi phần tử có hạn, và
`last + T_MIN` khi P2 đang chờ. Cửa sổ ẩn: chỉ vế P2. **Kẹp `max(·, last + T_MIN)` là bắt buộc:** phần tử có `d_e` cũ hơn
`last + T_MIN` (vd. không vừa `headroom` ở một lần thử (a) vừa xong) cho hạn nằm trong quá khứ; vòng lặp đánh thức ở hạn đó,
P1 sai vì chưa đủ `T_MIN`, hạn không đổi ⇒ đánh thức lặp không ngủ. Mô hình A.2 `assert` "hạn đánh thức `None` hoặc > `t`"
sau mọi khung: khung hiện dùng hạn đầy đủ, khung ẩn dùng hạn khi ẩn (chỉ vế P2, E4). Một bản mô hình trước tính hạn đánh
thức không phân biệt ẩn/hiện và đỏ sau một khung ẩn (phần tử quá hạn không được thử vì cửa sổ ẩn, đúng QĐ-15, nên hạn nằm
trong quá khứ); vì vậy có E4. pc2 kiểm lại bằng test headless (6.4).

**E1 có ba trường hợp** (ADR 0015 QĐ-15, `0015:447`; Codex r6): (i) không phần tử nào vừa `headroom` ⇒ **không** yêu cầu
khung (ADR: "vẫn không đủ chỗ thì không yêu cầu khung nào"), hạn đánh thức chỉ còn hạn của phần tử; (ii) có phần tử vừa
và đủ khoảng cách (`last = None` hoặc `t ≥ last + T_MIN`) ⇒ xin **một** khung ngay, trừ khi đã có khung E1 xin mà chưa
lập (nhiều thông báo bảo trì liên tiếp chỉ ra một khung); (iii) có phần tử vừa nhưng `last ≠ None` và `t < last + T_MIN`
⇒ không khung ngay, hạn đánh thức `last + T_MIN` (vế P2). Khung xin ở (ii) lập với cùng `headroom` thì P1 đúng (A.2
`assert` ở bộ ngẫu nhiên: `[E1 khung xin]`). A.2 kiểm E1 qua máy thật (`RE.generation`) bằng oracle độc lập `oracle_e1`
(trạng thái trước sự kiện, không gọi hàm của mô hình) ở **mọi** E1 của bộ ngẫu nhiên (in số lần mỗi trường hợp, không
trường hợp nào bằng 0) và một ca tất định viết thẳng từ dòng E1 (`last = None` ⇒ ngay; lần hai trước khung ⇒ trùng; chưa đủ `T_MIN` ⇒ hẹn
`last + T_MIN`; thiếu chỗ ⇒ không; đủ chỗ và khoảng cách ⇒ ngay). A.4 nối E1 với sổ: byte trả của lượt rút (3.3.3) làm
thế hệ tăng, máy retry quyết định số khung (cửa sổ đứng yên; hai lượt rút liên tiếp ở hai ngân sách: ngay rồi trùng,
không rồi ngay).

**Bảng R-E là bảng sinh** (Codex r6): nội dung lấy từ hằng `RE_TABLE` của `retry_model.py`, mỗi dòng là một nhánh có
nhãn trong máy `RE`; `ROWS` là cột nhãn của `RE_TABLE` và mô hình `assert` nhãn duy nhất lúc nạp. Mô hình đếm số lần mỗi
dòng chạy trên bộ ngẫu nhiên và `assert` mọi dòng (P1–P3, K0, K0M, K1–K6, K2T, E1–E4; K0 đếm mỗi lần chuẩn hoá khoá, K0M
mỗi khoá chuyển nhóm) chạy ít nhất một lần (dòng "phủ dòng R-E" ở A.2). `check_plan.py` so **toàn văn** khối với bảng
sinh (mọi ô của mọi dòng), và trước đó đọc nhãn của bảng trong kế hoạch thành **danh sách**: nhãn trùng (hai dòng P1 khác
nội dung) là lỗi riêng, rồi danh sách nhãn phải bằng `ROWS` theo thứ tự và bằng tập nhãn của dòng "phủ dòng R-E", mỗi
dòng > 0 (bản r5 đưa nhãn vào tập nên hai dòng P1 vẫn qua). Sửa bảng thì sửa `RE_TABLE` và nhánh tương ứng, rồi chép
lại khối (`check_plan.py --print-table re`).

#### 3.4.3 Bất biến của C (mô hình A.2: 100.000 chuỗi, 0 vi phạm)

- **I-R1** `0 ≤ n ≤ N_RETRY_MAX`; `d = None` ⇔ (`n = N_RETRY_MAX` hoặc khoá đang `TooLarge`); số khoá theo dõi ≤
  `SEEN_MAX + 1`; có thành viên `OVERFLOW` thì có khoá `OVERFLOW`.
- **I-R2** Hai khung thử bất kỳ cách nhau ≥ `T_MIN` (≤ 2 khung thử mỗi giây, mọi nguồn: hạn, (a), bảo trì): không livelock.
- **I-R3** Theo **phần tử** (Q-P6, Q-P6-PM): trong một đợt của một phần tử (từ khi nó thiếu tới kết quả khung đầu tiên
  nó không còn thiếu, hoặc E3), số lần thử theo hạn có phần tử trong damage (qua khoá riêng hoặc qua nhóm `OVERFLOW`) ≤
  `N_RETRY_MAX`, kể cả khi phần tử đổi khoá (K0M); theo khoá cũng vậy (từ K2/K2T tới K1/E3). Lỗi kéo dài thì đúng
  `N_RETRY_MAX` (A.2: ca 65 và 80 phần tử thiếu liên tục, mỗi khoá đúng 6; ba ca chuyển nhóm sau khi hết lượt (65 và 80
  phần tử) và giữa đợt, mỗi phần tử tối đa 6 lần thử theo hạn; tắt K0M thì cả ba đỏ, A.3).
- **I-R4** Sau mọi khung, hạn đánh thức là `None` hoặc `> t` (khung hiện: hạn đầy đủ; khung ẩn: chỉ vế P2, E4): không
  đánh thức lặp. Không khung nào do lịch sinh ra
  ngoài hạn đánh thức hay khung E1 xin (nội dung tĩnh, lỗi kéo dài: số khung `QualityRetry` trong 120 s ≤
  `N_RETRY_MAX × số phần tử + số lần thế hệ tăng`).
- **I-R5** Một phần tử: đúng lịch của R-L (A.2: 500; 1.500; 3.500; 7.500; 15.500; 23.500 ms, khớp I-L10 của WP-LAYER).
- **I-R6** Phần tử mới không đặt lại `n` của phần tử khác (khác R-L; A.2 ca hai phần tử lệch pha: `assert` trực tiếp 12
  sự kiện kỳ vọng, thời điểm và phần tử được thử, viết thẳng từ bảng R-E; đột biến "lịch sai" đỏ ở `--fixed-only`, A.3).
- **I-R7** Damage của khung thử chỉ gồm biên của phần tử trong `H ∪ A` (nhóm `OVERFLOW`: mọi thành viên khi nhóm đến hạn,
  chỉ thành viên vừa `headroom` khi thử (a)). A.2 `assert` sau mọi khung (bộ ngẫu nhiên và ca tất định) bằng oracle
  **độc lập** viết thẳng từ bảng R-E trên trạng thái trước khung: `H` = khoá có `d ≠ None`, `d ≤ t` (từng khoá), thành
  viên `OVERFLOW` = phần tử của tập thiếu thô khung trước không có khoá riêng, `A` từ chi phí thô; khung có thử đúng khi
  oracle nói có, damage bằng oracle. Codex r4: bản trước tính phần theo hạn bằng `m.attempted(due)`, đúng hàm mô hình
  dùng, nên một lỗi xác định thành viên đến hạn đổi cả hai phía mà không đỏ; hai đột biến "thành viên đến hạn sai"
  (PP-42) nay đỏ (A.3). I-R3 theo phần tử đếm trên tập của oracle.
- **I-R8** Khoá đang `TooLarge` không bao giờ thuộc `H` (không thử theo hạn); nó chỉ rời `TooLarge` khi kết quả một khung
  không còn nguyên nhân `TooLarge` (K6; thường sau một lần thử (a) khi thế hệ đổi; A.2 ca `TooLarge`).

**Giá của lịch theo phần tử (Q-P6 đã duyệt).** Hai phần tử lỗi kéo dài lệch pha cho 12 khung thử trong 25 s (A.2: A ở
500 … 23.500, B ở 2.000; 3.000; 5.000; 9.000; 17.000; 25.000), vì mỗi phần tử có `N_RETRY_MAX` lượt riêng; R-L (một lịch)
gộp B vào lịch của A. Đúng chữ QĐ-15 nhưng nhiều khung hơn; I-R2 vẫn chặn tần suất (toàn cục tối thiểu 500 ms giữa hai
khung thử, giới hạn lượt mỗi phần tử, không livelock: đúng Q-P6).

## 4. Bất biến (tổng hợp)

I-P1..I-P4 (3.2.5), I-L1..I-L7 (3.3.5; I-L7 là hẹn bảo trì của Q-P16), I-R1..I-R8 (3.4.3). Cộng: **I-X1** không mục `pub` mới nào (Q-P3: chưa thêm API
công khai); **I-X2** `check_boundaries.py` xanh mỗi bước (`runtime/` không import `gpu`: hạn đánh thức của C đi qua
kiểu trung tính của WP-LAYER b9); **I-X3** biên dịch `wasm32` mỗi bước (callback `on_submitted_work_done`, `Clock`).

## 5. Các bước (PR nhỏ, tuần tự trong mỗi phần)

Cỡ gồm test: S < 300 dòng, M 300–700. **Cổng chung mỗi bước** như WP-LAYER mục 5 (lệnh CI trên home1 qua
`remote-check.sh`, `cargo doc -D warnings`, `generate_codemap --check`, `check_boundaries.py`, `cargo check --target
wasm32-unknown-unknown`, GPU tuần tự `MACON_REQUIRE_GPU=1`).

| Bước | Nội dung và tệp | Test đỏ trước | Cần | Cỡ |
|---|---|---|---|---|
| **pa0** | Đo baseline trên home1, không đổi sản phẩm: S20, S20 gốc 4 mẫu, S10x2 (cần lớp lồng của WP-LAYER b6) trên `main`: `transient_peak_bytes`, Σ ô (`TargetPool::book`), `targets_created`, `passes`, `encode_ns`/`render` ABBA; 82 sha256 + bộ đếm `rt1_ab`. Đăng ký ngân sách 7 **trước** khi đo | — | WP-LAYER b8 | S |
| **pa1** | **Xong** (mục 10). `gpu/targets/alias.rs` (thuần), `FramePlan::spans`, K12 → K15 trong `gpu/plan.rs`; chưa nối vào bộ vẽ | `alias_matches_interval_model` (≥ 10.000 kế hoạch ngẫu nhiên; oracle: độ chồng lớn nhất theo khoá, viết riêng trong test), `alias_never_same_pass`, `alias_keeps_full_key`, `k15_rejects_overlap`, `k15_accepts_disjoint`, `declare_allows_shared_slot` | WP-LAYER b3 | M |
| **pa2a** | `TargetPool::claim` + ô ảo, `bytes_transient` gồm ô ảo; bộ vẽ gọi `claim` rồi gán **một-một** (chưa dùng chung): tái cấu trúc thuần | A/B 82/82 ảnh **và** mọi bộ đếm bằng pa0; `claim_bytes_equal_acquire` (bản ghi `admit_log` từng mục bằng `main` trên bộ cảnh WP-LAYER); `claim_reuses_idle_like_acquire` | pa1, WP-LAYER b7 | M |
| **pa2b** | Bật gán theo khoảng sống (A1); `encode_plan` lấy ô theo `TargetId`; `transient_physical_bytes`; bảng bộ đếm trước/sau (Q-P12) | `alias_cousins_share_slot` (S10x2: 4.920.000 B), `alias_s20_single_pass_no_gain` (21.600.000 B), `alias_decisions_unchanged` (I-P1: cùng trạng thái đầu khung, móc tắt/bật A1), `alias_multi_frame_frame_start_bytes` (byte đầu/cuối pha 1 khung 2 = A.1; Q-P13 (a)), `alias_images_unchanged` (I-P3), `alias_child_fallback_into_msaa_parent` (P-C3 ca 2 của 3.2.1), `alias_multi_frame_near_budget` (QC 6.8) | pa2a | M |
| **pa3a** | Kế hoạch tách (Q-P1): `PassWork::Draw` mang khoảng batch, `FramePlan::tree` tách cha 1 mẫu, chính sách SP (CPU) | `split_plan_matches_model` (≥ 10.000 cây: pass, đỉnh, byte vật lý = A.1), `split_never_on_four_samples`, `sp_ties_keep_single_pass`, `split_segments_cover_batches_once` | pa2b | M |
| **pa3b** | Encode theo đoạn (`encode_pass` tách tải/encode), SP trong bộ vẽ | `split_s20_one_target` (1.080.000 B, 40 pass), `split_images_equal_unsplit` (A/B từng byte mọi golden lớp + 82 ca, tách bật/tắt), `split_root_partial_keeps_outside_damage` (đoạn 1 kế thừa `Load` của P), `split_root_direct_and_full`, `split_post_multiplied_surface` | pa3a | M |
| **pa4** | Ngẫu nhiên GPU ≥ 2.000 cảnh (byte vật lý = mô hình, ảnh tách = không tách), kit đột biến phần A (6.5), bộ đo và số đo 7 | — | pa3b | M |
| **pb0** | **Xong** (`6f6d5cc5`). `ResourceLedger::{retain, unretain}`, L2c mở rộng; `ownership_model.rs` thêm hai thao tác | `retain_charges_soft_quota_once`, `retain_refused_changes_nothing`, `retain_does_not_evict` (tầng 3 thiếu ⇒ `false`, không mục nào bị đuổi), `unretain_returns_tier3`, bộ ngẫu nhiên của mô hình độc lập chạy thêm hai thao tác | — | M |
| **pb1** | **Xong phần mã** (mục 10; N-L2, N-L3 chưa đo). Sổ bóng của pool (3.3.3), hạn mức mềm một chủ (sổ pool; `Quota` bỏ `try_reserve`/`release`), submit cuối trên ô, tiến độ theo submit, mất device, OOM; hẹn bảo trì nội bộ của vòng lặp cửa sổ (Q-P16 = (a), 3.3.3, I-L7; native; đường wasm: Q-P17 = A, merge khi biên dịch xanh, test trình duyệt thật là cổng nghiệm thu #204, 5.1), ghi nhận mất device ở mọi mốc của chủ sổ (`note_device_lost`, 3.3.3); đo phân bố `pending_release` (N-L3, phần native; phần wasm ở #204) | `pool_ledger_matches_book_random` (CPU, ≥ 100.000 thao tác: `acquire`/`end_frame`/`release_idle`/`fit_to_quota`/`attach`/`detach`/`ensure_scene`/`drop_scene`/lỗi scope/mất device, kiểm I-L1..I-L4 sau mỗi thao tác), `pool_soft_quota_single_owner` (I-L2: ba số bằng nhau, hạn mức = Σ ô rảnh giữ đủ mọi ô), `pool_ledger_pending_until_submit_done`, `pool_ledger_release_before_commit` (ô `Pending` thả với `last_submit` của ô), `pool_ledger_commit_before_finish_attachments`, `pool_ledger_device_lost_frees_pending` (cùng mẫu device thật của #128), `pool_ledger_release_live_after_device_lost`, `pool_ledger_late_callback_old_device` (thế hệ device, B2-18), `pool_ledger_abandon_unpins_before_release` (I-L4 sau từng thao tác), `pool_drain_reports_bytes_of_every_report` (B2-19: nhiều báo trong một lượt rút, byte về ở báo giữa), `pool_ledger_oom_attempt` (cờ lỗi tiêm); hẹn bảo trì nội bộ (Q-P16 = (a)) qua harness có `poll` thật trên device offscreen, `Proxy` thật với `Waker` đếm và đồng hồ ảo (8.5 mục 3), không chỉ mô hình: `window_idle_gpu_done_returns_bytes` (GPU xong khi đứng yên, không khung nào: byte về ở lần bảo trì đầu sau khi GPU xong, không khung vẽ), `window_idle_minimized_returns_bytes` (thu nhỏ, bị che: hẹn vẫn chạy, byte về), `window_idle_gpu_late_several_deadlines` (báo tới muộn qua vài hẹn: mỗi hẹn `poll` thật, không byte, hẹn lại cách `T_MIN`; báo về thì byte về ở hẹn kế), `window_maint_no_busy_loop` (số lần bảo trì do hẹn ≤ `D / T_MIN`, `control_flow` không `Poll`, không `PollType::Wait`), `window_maint_late_or_duplicate_report_no_double_bytes` (báo lặp cùng thế hệ, báo muộn của device cũ: không byte, không E1), `window_maint_cancelled_when_no_pending`, `window_maint_cancelled_on_close`, `window_maint_cancelled_on_device_lost` (teardown, I-L7), `window_maint_deadline_set_when_pending` (I-L7 chiều ngược: cửa sổ mở, device còn, `pending_release` > 0 ⇒ sau mỗi `about_to_wait` có hẹn), `window_maint_device_lost_while_idle` (Codex r7: mất device khi đứng yên, kể cả thu nhỏ, không khung nào; callback chỉ đặt cờ, chạy ngay hoặc trong `poll` kế tiếp; lần bảo trì do hẹn kế tiếp gọi `device_lost` của sổ pool đúng một lần, `pending_release` về không, hẹn huỷ, không `request_redraw`), `window_maint_device_lost_at_deadline` (mất device đúng lúc tới hẹn: ghi nhận trước `poll`, không `poll` device đã mất), `window_maint_device_lost_callback_repeated` (callback mất device lặp/muộn và báo muộn của device cũ: `device_lost` một lần, không byte lần hai), `window_maint_device_lost_seen_by_about_to_wait` (vòng lặp thức vì sự kiện khác: `maintenance_deadline` ghi nhận trước khi quyết hẹn, trả `None`), `proxy_maint_bit_coalesced` (test CPU trên `Proxy` thật: bit nội bộ gộp tín hiệu, epoch, `Proxy::close` bỏ tín hiệu sau đó, mất device, không gọi callback hai lần); **ngoài điều kiện merge** (Q-P17 = A): `wasm_maint_signal_coalesced` (trình duyệt WebGPU thật, cổng nghiệm thu #204, chờ E-W1) | pb0 (#128 đã merge) | M |
| **pb2** | Byte pool đọc từ sổ qua `TargetPool::accounted()` và `release_gain` cho **mọi** nơi đọc của bảng B2 (B2-1..B2-17); `pending_release` của pool tính vào trần cứng và ngân sách kho texture (3.3.4, Q-P5) | A/B 82/82 + bộ đếm ở ngân sách không sát; `pending_counts_toward_hard_cap`, `pending_not_released_before_gpu_done`, `texture_budget_counts_pool_pending`, `texture_budget_saturates_at_zero`, `scene_room_counts_pool_pending`, `scene_reserved_counts_as_scene`, `choose_samples_counts_pool_pending`, `admit_reclaim_counts_pool_pending`, `shed_scene_counts_pending`, `shed_scene_only_when_room_now`, `scene_drop_paths_keep_own_conditions`, `admit_after_maintenance_returns_bytes` (Q-P15 = (a)), `pool_accounting_single_reader` (I-L6), `pool_pending_multi_frame_near_budget` (QC 6.8), danh sách quyết định đổi ở ngân sách sát = mô hình sổ (6.1 B) | pb1 | M |
| **pb4** | Kit đột biến phần B, A/B cuối | — | pb2 | S |
| **pc0** | **Xong** (mục 10). `gpu/retry.rs` (của WP-LAYER b9) thêm `RetryBook` theo phần tử, bảng R-E (thuần, đồng hồ ms) | bản Rust của A.2: ca một phần tử (I-R5), hai phần tử lệch pha (I-R6), `retry_wake_clamped_to_spacing` (I-R4, ca "kẹp hạn đánh thức" của A.2), `retry_too_large_not_timed` và `retry_too_large_reenters_schedule` (K2T, K6, I-R8), `retry_overflow_group_counts_attempts` (65 và 80 phần tử, I-R3), `retry_overflow_fit_per_member` (Q-P8-PM, I-R7: 66 phần tử, 64 chi phí 50, 0..63 và 65 chi phí 150, thế hệ đổi ở 1.200 ms ⇒ damage chỉ phần tử 64), `retry_overflow_migration_inherits_attempts` (K0M, Q-P6-PM: 65 phần tử, phần tử 0 hết thiếu ở 24.000 ms sau khi hết lượt; 80 phần tử, 0..7 hết thiếu ở 24.000 ms; 80 phần tử, 0..15 hết thiếu ở 3.500 ms; lần thử và số lần thử mỗi phần tử = A.2), `retry_headroom_boundary` và `retry_headroom_changes_while_pending` (I-R7, Codex r5: `headroom` tăng tới đúng `cost_full`, giảm dưới, đổi khi P2 đang chờ, thành viên `OVERFLOW` đúng biên; = ca `headroom` của A.2), ngẫu nhiên 100.000 chuỗi với cài đặt thứ hai viết theo bảng (I-R1..I-R4 gồm I-R3 theo phần tử, I-R8) và phủ mọi dòng R-E | WP-LAYER b9 | M |
| **pc1** | Bản ghi khung: `quality_used`, `cost_full`, biên; damage chỉ phần tử đến hạn; (a) với `headroom`; E1 do bảo trì (gồm bảo trì của hẹn nội bộ, Q-P16 = (a): chỉ E1 `ngay` xin khung, giữ giới hạn retry đã duyệt) | `retry_damage_only_due_elements`, `retry_generation_needs_headroom`, bốn ca E1 của 3.4.2 qua máy retry thật (= ca E1 tất định của A.2): `retry_maintenance_requests_one_frame` (đủ chỗ, `last = None` hoặc đủ `T_MIN`), `retry_maintenance_no_duplicate_frame` (thông báo bảo trì thứ hai trước khi khung được lập), `retry_maintenance_waits_t_min` (chưa đủ `T_MIN`: hẹn `last + T_MIN`, không khung ngay), `retry_maintenance_no_room_no_frame` (không phần tử nào vừa `headroom`), `retry_beff_change_not_generation`; E1 của hẹn bảo trì nội bộ (Q-P16 = (a)) trên đường vòng lặp (harness của pb1, không chỉ mô hình): `window_maint_no_redraw_without_deficient` (byte về, không phần tử thiếu ⇒ không `request_redraw`), `window_maint_retry_when_headroom` (đủ `headroom` ⇒ đúng một `request_redraw`, khung `QualityRetry` thử (a), lớp được nhận; thiếu ⇒ không khung; chưa đủ `T_MIN` ⇒ hẹn), `window_maint_keeps_retry_limits` (E1 không đổi `n`; I-R2, I-R3 giữ), `window_maint_retry_schedule_interleaved` (Codex r7: phần tử còn lượt, hạn retry trùng hẹn bảo trì ⇒ một khung; xen kẽ ⇒ E1 hẹn tới `last + T_MIN`; lượt đã tiêu chỉ tăng ở lần thử theo hạn, hai lần thử cách nhau ≥ `T_MIN`, bảo trì không tiêu lượt) | pc0, WP-BLUR `bl10` (bậc `Reduced`), pb1 (bảo trì của sổ pool, hẹn bảo trì nội bộ) | M |
| **pc2** | Hạn đánh thức theo phần tử, cửa sổ ẩn, headless đồng hồ ảo | `retry_headless_frames_only_at_wake` (`ManualClock`, đếm submit 120 s), `retry_hidden_window_no_timed_wake`, `retry_window_wake_merges_app_deadline` | pc1 | M |
| **pc3** | (Q-P7) `RETRY_AFTER_FRAMES` của `R` và `AttachmentRetry` thành phần tử QĐ-15 | test có sẵn của `R`/MSAA đổi từ "8 khung" sang hạn đồng hồ ảo (`ManualClock`, mỗi test một dòng R-E) | pc2, E-D4 chốt `R` | M |
| **pc4** | Kit đột biến phần C (PP-13..PP-21, PP-24, PP-27), số đo 7 | — | pc2 (không chờ pc3) | S |

**Tổng: 16 bước** (pa0–pa4: 7; pb0, pb1, pb2, pb4: 4; pc0–pc4: 5). pb3 cũ (một sổ chung) ra khỏi WP này (Q-P4: WP riêng
sau pb2); giữ tên pb4 để không đổi tham chiếu. Không bước nào quá M.

**Thứ tự merge và phụ thuộc.**
- Phần A: WP-LAYER b8 (lớp vẽ được, lồng b6, thang b7) → pa0 → pa1 (chỉ cần b3; có thể sớm hơn) → pa2a → pa2b
  (Q-P13, Q-P14 đã quyết) → pa3a → pa3b → pa4. Q-P1 đã duyệt nên pa3a/pa3b/pa4 không còn nhánh "không tách". Lịch với WP-BLUR (Q-P9): phần A
  sau WP-LAYER b8, trước `bl4` chỉ nếu không chặn Blur; nếu không, sau `bl9`.
- Phần B: pb0 (độc lập) → pb1 (#128 đã merge) → pb2 → pb4. B3 (một sổ chung) là WP riêng sau pb2 (Q-P4).
- Phần C: WP-LAYER b9 → WP-BLUR `bl10` → pc0 (có thể trước `bl10`, chỉ cần b9) → pc1 (cần pb1 cho E1 bảo trì và hẹn bảo
  trì nội bộ của Q-P16 = (a); nếu pb1 chưa có thì E1 bảo trì để sau, ghi trong PR) → pc2 → pc4; pc3 sau pc2 **và** E-D4
  (Q-P7), không chặn pc4.
- Ba phần không chạm cùng hàm ngoài: `gpu/targets.rs` (A: `claim`; B: sổ bóng) và `gpu/context.rs` (B: byte; C: hạn). Merge A
  trước B ở hai tệp đó, mỗi PR rebase lên PR trước.

### 5.1 Điều kiện bắt đầu từng bước

| Bước | Chờ mã | Chờ quyết định (8.2) |
|---|---|---|
| pa0 | WP-LAYER b8 merge | ngân sách mục 7 đã commit (tệp này) |
| pa1 | WP-LAYER b3 (`TargetKind::Layer` đã có) | — |
| pa2a | pa1, WP-LAYER b7 | — |
| pa2b | pa2a | Q-P12, Q-P13 (a), Q-P14 đã duyệt; QC 6.8 là test đỏ trước |
| pa3a, pa3b | pa2b | Q-P1, Q-P2 đã duyệt |
| pb0 | — | — |
| pb1 | pb0 (#128 đã merge, PR #196) | Q-P5 đã duyệt (đo phân bố native/wasm); Q-P16 = (a) đã quyết (hẹn bảo trì nội bộ thuộc pb1, 3.3.3); **Q-P17 = A đã quyết, không chặn merge pb1**. Điều kiện merge: native đạt (toàn bộ harness có `poll` và `Proxy` thật, test CPU của `Proxy`) và wasm biên dịch xanh (`cargo check -p macon-engine --target wasm32-unknown-unknown --locked` và cùng lệnh thêm `--tests`, đều `-D warnings`). Biên dịch hay mock không phải test wasm thật; test trình duyệt WebGPU thật là cổng nghiệm thu (#204, 6.7) |
| pb2 | pb1 | Q-P5 đã duyệt (tính `pending_release` vào trần cứng); Q-P15 = (a) (thả `R` chỉ khi tạo đủ chỗ ngay) |
| pc0 | WP-LAYER b9 merge (thực tế chỉ cần lịch thuần của b9, mục 10) | Q-P6, Q-P8 đã duyệt; Q-P8-PM áp chữ ADR (không chờ); Q-P6-PM chủ dự án đã xác nhận (K0M nằm trong pc0) |
| pc1 | pc0; `bl10` cho bậc `Reduced` (không có thì chỉ `Full`/`Fallback`, ghi trong PR); pb1 cho E1 bảo trì và hẹn bảo trì nội bộ | Q-P16 = (a) đã quyết (hẹn bảo trì nội bộ, 3.3.3; gỡ chặn sau khi kế hoạch cập nhật); giữ cổng Q-P3, pb1 và CI; **Q-P17 = A đã quyết, không chặn merge pc1**: điều kiện merge như pb1 (native đạt, hai lệnh `cargo check` wasm32 xanh); test trình duyệt WebGPU thật là cổng nghiệm thu (#204, 6.7) |
| pc3 | pc2; E-D4 chốt `R` | Q-P7 đã duyệt |

Q-P3 đã quyết (số vật lý `pub(crate)`, không API công khai mới), nên không chặn bước mã nào. **Chưa triển khai trước
ADR:** tiêu chí bộ nhớ mới cho ADR 0019 mục 6 ("byte vật lý = mô hình cấp ô trên kế hoạch SP") chỉ thành tiêu chí nghiệm
thu sau khi PR ADR riêng (Q-P3) merge; trước đó N-P1 là số kiểm của WP, không thay câu chữ ADR. Q-P9 chỉ đổi thứ tự với
WP-BLUR (5, thứ tự merge).

## 6. Kiểm chứng

### 6.1 Mô hình tham chiếu (CPU, độc lập với mã sản phẩm)

- **A:** bản Rust của `pool_model.py` trong test (`gpu/targets/alias/tests.rs`): tính byte vật lý từ **cây** (không từ
  `FramePlan`), bằng độ chồng lớn nhất theo khoá; so với `alias.rs` trên kế hoạch thật. Cùng phân bố cây với A.1 (seed cố
  định) để số khớp phụ lục.
- **B:** mô hình sổ: mảng ô `{desc, loại tạo, trạng thái, submit cuối}` và tập khoản chờ; tính I-L1..I-L3, I-L6 từ mảng,
  so với `ResourceLedger::snapshot()` và mọi nơi đọc của bảng B2 sau mỗi thao tác. Bản Python: `ledger_model.py` (A.4).
- **C:** cài đặt thứ hai của R-E viết thẳng từ bảng 3.4.2 (như A.8 của WP-LAYER), so trạng thái sau mọi sự kiện với
  `RetryBook`.

### 6.2 Golden

Không golden mới: mọi phần đòi ảnh **không đổi** (I-P3). Không chạy `MACON_UPDATE_GOLDEN`.

### 6.3 A/B từng byte

`rt1_ab` 82 ca + mọi golden lớp của WP-LAYER, ảnh và bộ đếm, ở pa2a (mọi bộ đếm), pa2b, pa3b (tách bật/tắt qua móc
`#[cfg(test)]`), pb2 (ngân sách không sát; ở ngân sách sát: I-L5). Bộ đếm được phép đổi và giá trị mới: I-P3.

### 6.4 Ngẫu nhiên có oracle

pa4 (GPU ≥ 2.000 cảnh: lớp lồng ≤ 4 tầng, viewport, path; byte vật lý = mô hình 6.1, ảnh tách = không tách từng byte),
pb1 (CPU ≥ 100.000 thao tác), pc0 (CPU 100.000 chuỗi), pc2 (headless: vòng lặp mô phỏng chỉ sinh khung ở hạn đánh thức hoặc
khi được xin, như `retry_schedule_wake_only_after_p3` của WP-LAYER).

### 6.5 Kit đột biến (≥ 15; 72 dòng PP)

| # | Đột biến | Test bắt |
|---|---|---|
| PP-1 | Trả ô **trước** pass dùng cuối (cùng pass dùng lại) | `alias_never_same_pass`, K15/K3 |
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
| PP-19 | E1 do bảo trì bỏ khoảng `T_MIN` | `retry_maintenance_waits_t_min`; A.2 `[E1 quyết định]` (bản mô hình: PP-51) |
| PP-20 | `B_eff` đổi tính là thế hệ | `retry_beff_change_not_generation` |
| PP-21 | Nhóm `OVERFLOW` bỏ qua K3 (không tăng `n`; lỗi của mô hình bản trước) | `retry_overflow_group_counts_attempts` |
| PP-22 | Đoạn 1 của pass P dùng `Clear` thay `Load` kế thừa | `split_root_partial_keeps_outside_damage` |
| PP-23 | Thả ô `Pending` không mang `last_submit` của ô (dùng 0) | `pool_ledger_release_before_commit` |
| PP-24 | Phần tử rời nhóm `OVERFLOW` sang khoá riêng nhận `n = 0` (K0M tắt; lỗi của mô hình bản trước, Codex r2) | `retry_overflow_migration_inherits_attempts`, ngẫu nhiên pc0 (I-R3 theo phần tử) |
| PP-25 | `texture_budget` đọc lại `targets.bytes()` thay `accounted()` (bỏ `pending_release` của pool) | `texture_budget_counts_pool_pending`, `pool_accounting_single_reader` |
| PP-26 | `retire_where` vẫn gọi `memory.try_reserve` cạnh `ledger.retain` (tầng 3 tính hai lần) | `pool_soft_quota_single_owner` (I-L2) |
| PP-27 | Nhóm `OVERFLOW` xét `headroom` bằng chi phí lớn nhất của nhóm (bản trước, Codex r3) | `retry_overflow_fit_per_member` (ca 64/65), ngẫu nhiên pc0 (I-R7) |
| PP-28 | `SceneRoom::hard_fits` đọc `rest + bytes_transient()` (B2-4, Codex r3) | `scene_room_counts_pool_pending`, `pool_accounting_single_reader` |
| PP-29 | `rest` của `choose_path` giữ công thức cũ (tính `pending_release` hai lần, B2-5) | `scene_room_counts_pool_pending` |
| PP-30 | `scene` = `held(SceneTarget)`, bỏ `R` đang `Pending(HeldGrant)` (B2-2, Codex r3) | `scene_reserved_counts_as_scene`, I-L6 |
| PP-31 | `samples::branch` trừ mọi byte ô rảnh như đã trả (B2-6) | `choose_samples_counts_pool_pending` |
| PP-32 | `instance_room` trừ `idle_reclaimable` (B2-8) | `instance_room_matches_instance_fits` (ô chờ GPU) |
| PP-33 | `Admit::reclaim` trừ cỡ ô đã thả (B2-7) | `admit_reclaim_counts_pool_pending` |
| PP-34 | Thả `R` tính là trả ngay toàn bộ byte `R` (B2-9) | `shed_scene_counts_pending` |
| PP-35 | `gpu_bytes_held` đọc `targets.bytes()` (B2-1) | `pool_accounting_single_reader` |
| PP-36 | `held_without_scene` đọc `bytes_transient()` (B2-2) | `pool_accounting_single_reader` |
| PP-37 | `total` bỏ `pending_release` của sổ pool | `pending_counts_toward_hard_cap`, I-L6 |
| PP-38 | Damage không mở rộng khi fallback của phần tử đổi giữa hai khung (QC 6.8) | `alias_multi_frame_near_budget`, `pool_pending_multi_frame_near_budget` |
| PP-39 | `R` không được ghi khi khung chỉ đổi fallback (đi đường C; QC 6.8) | `alias_multi_frame_near_budget`, `pool_pending_multi_frame_near_budget` |
| PP-40 | `texture_budget` trừ thường thay `saturating_sub` (B2-3; Codex r4: số âm ở ngân sách thấp hơn phần giữ) | `texture_budget_saturates_at_zero`; A.4 `[B2 texture_budget]` |
| PP-41 | Phép nhận chỗ của lớp bỏ vế `R` ở đường retained (ngưỡng thiếu byte `R`; QC 6.8, Codex r4) | `alias_multi_frame_near_budget`, `pool_pending_multi_frame_near_budget`; A.4 `[QC trần cứng]` |
| PP-42 | Xác định phần tử đến hạn sai: khoá `OVERFLOW` đến hạn không đưa thành viên vào damage, hoặc đến hạn khi `t > d` thay `d ≤ t` (Codex r4) | `retry_damage_only_due_elements`, ngẫu nhiên pc0 (cài đặt thứ hai, I-R7) |
| PP-43 | Thả `R` khi thả không tạo đủ chỗ ngay (phương án (b) của Q-P15, đã loại theo quyết định: thả như `main`) | `shed_scene_only_when_room_now`; A.4 `[Q-P15 (a)]` |
| PP-44 | Bảo trì sổ pool bỏ thế hệ device của ô: ô sống thả sau mất device vẫn chờ GPU (Codex r5) | `pool_ledger_release_live_after_device_lost`; A.4 `[I-L3]` |
| PP-45 | Báo hoàn tất bỏ thế hệ device: callback muộn của device cũ trả byte ô của device mới (Codex r5) | `pool_ledger_late_callback_old_device`; A.4 `[I-L3]` |
| PP-46 | Lần thử bị bỏ thả grant khi ô còn pin (Codex r5); hai bản: sổ tự kiểm, và sổ không tự kiểm (oracle sau từng thao tác phải bắt) | `pool_ledger_abandon_unpins_before_release`; A.4 `[I-L4]` |
| PP-47 | Mốc bảo trì không rút ô tiến độ do callback ghi (cửa sổ đứng yên: byte không về dù đã `poll`) (Codex r5) | `pool_progress_cell_drained_on_owner_thread`, `window_idle_gpu_done_returns_bytes`; A.4 `[I-L3 cửa sổ đứng yên]` |
| PP-48 | Điều kiện (a) so `cost < headroom` thay `cost ≤ headroom` (lệch đúng biên `cost_full`), ở khoá riêng hoặc thành viên `OVERFLOW` (Codex r5) | `retry_headroom_boundary`; A.2 `[I-R7 damage]` |
| PP-49 | Lập khung bỏ `headroom` hiện tại, dùng hằng hoặc `headroom` của lúc thế hệ đổi (Codex r5) | `retry_headroom_changes_while_pending`; A.2 `[I-R7 damage]` |
| PP-50 | Lượt rút ô tiến độ gọi `complete_up_to` từng báo và giữ kết quả bảo trì của báo cuối: byte về ở báo giữa bị mất, E1 không tới (Codex r6) | `pool_drain_reports_bytes_of_every_report`; A.4 `[E1 byte trả]` |
| PP-51 | E1 xin khung khi chưa đủ `T_MIN` từ lần thử trước (`last ≠ None`) thay vì hẹn `last + T_MIN` (Codex r6) | `retry_maintenance_waits_t_min`; A.2 `[E1 quyết định]` |
| PP-52 | E1 xin khung khi không phần tử thiếu nào vừa `headroom` (ADR 0015 QĐ-15: không đủ chỗ thì không khung; Codex r6) | `retry_maintenance_no_room_no_frame`; A.2 `[E1 quyết định]` |
| PP-53 | Nhiều thông báo bảo trì liên tiếp trước khi khung được lập, mỗi thông báo một khung (Codex r6) | `retry_maintenance_no_duplicate_frame`; A.2 `[E1 quyết định]` |
| PP-54 | Ca kiểm tự quyết khung E1 (byte trả > 0 ⇒ một khung) thay vì hỏi máy retry thật (Codex r6) | `window_idle_gpu_done_returns_bytes`; A.4 `[E1 khung xin]` |
| PP-55 | Hẹn bảo trì bỏ giới hạn một lần mỗi `T_MIN` (hẹn ngay lúc `about_to_wait`: vòng lặp không ngủ; Q-P16) | `window_maint_no_busy_loop`; A.4 `[MT nhịp]` |
| PP-56 | Báo hay tín hiệu lặp, muộn khác thế hệ tính là bảo trì trả byte lần hai (E1 thêm; Q-P16) | `window_maint_late_or_duplicate_report_no_double_bytes`; A.4 `[MT byte một lần]` |
| PP-57 | Callback muộn ghi thế hệ hiện tại thay thế hệ của submit: ô của device mới rời sổ trước khi GPU mới xong (Q-P16) | `window_maint_late_or_duplicate_report_no_double_bytes`, `pool_ledger_late_callback_old_device`; A.4 `[MT pending sớm]` |
| PP-58 | Bảo trì tự render: mỗi lần bảo trì xin một khung, bỏ quyết định E1 của máy retry (Q-P16) | `window_maint_no_redraw_without_deficient`; A.4 `[MT không tự render]` |
| PP-59 | Đóng cửa sổ (teardown) không huỷ hẹn, không bỏ tín hiệu chờ (Q-P16) | `window_maint_cancelled_on_close`; A.4 `[MT huỷ hẹn]` |
| PP-60 | Bảo trì trừ pending sớm: coi mọi submit đã xong, không chờ báo của GPU (Q-P5, Q-P16) | `window_idle_gpu_late_several_deadlines`; A.4 `[MT pending sớm]` |
| PP-61 | Hẹn khi sổ không còn `pending_release` (Q-P16) | `window_maint_cancelled_when_no_pending`; A.4 `[MT không pending]` |
| PP-62 | Wasm không gộp tín hiệu proxy: mỗi callback một tín hiệu (Q-P16) | `proxy_maint_bit_coalesced`, `wasm_maint_signal_coalesced` (#204); A.4 `[MT gộp]` |
| PP-63 | Wasm hẹn `poll` như native thay tín hiệu của callback (Q-P16: không giả định phải `poll`) | `wasm_maint_signal_coalesced` (#204); A.4 `[MT wasm]` |
| PP-64 | Lần bảo trì không đọc cờ mất device sau `poll` (callback chạy trong `poll` mà chủ sổ không biết; Codex r7) | `window_maint_device_lost_while_idle`; A.4 `[MT thứ tự]`, `[MT mất phát hiện]` |
| PP-65 | Không chốt `lost_noted`: callback lặp hay mỗi mốc ghi nhận gọi `device_lost` lần nữa (Codex r7) | `window_maint_device_lost_callback_repeated`; A.4 `[MT mất một lần]` |
| PP-66 | `maintenance_deadline` quyết hẹn trước khi ghi nhận mất device: còn hẹn sau mất (Codex r7) | `window_maint_device_lost_seen_by_about_to_wait`; A.4 `[MT huỷ hẹn]` |
| PP-67 | Sau khi ghi nhận mất device vẫn xin khung (E1 của byte vừa trả; Codex r7) | `window_maint_device_lost_while_idle`; A.4 `[MT sau mất]` |
| PP-68 | Bỏ đặt hẹn khi còn `pending_release` (I-L7 chiều "phải có hẹn"; Codex r7) | `window_maint_deadline_set_when_pending`; A.4 `[MT thiếu hẹn]` |
| PP-69 | Bảo trì tiêu một lượt retry của phần tử còn lượt (Codex r7) | `window_maint_retry_schedule_interleaved`; A.4 `[MT retry lượt]` |
| PP-70 | Lần thử retry bỏ qua `T_MIN` sau lần thử trước (Codex r7) | `window_maint_retry_schedule_interleaved`; A.4 `[MT retry nhịp]` |
| PP-71 | GPU xong (hay callback muộn) đánh thức vòng lặp native: byte về ngoài hẹn, mô hình/harness có cơ hội xử lý mà mã thật không có (Codex r8) | `window_idle_gpu_late_several_deadlines`; A.4 `[MT đánh thức]` |
| PP-72 | Lần bảo trì không đọc cờ mất device trước `poll`: `poll` device đã mất (Codex r8) | `window_maint_device_lost_at_deadline`; A.4 `[MT thứ tự]`, `[MT poll thừa]` |

### 6.6 Adapter

Như WP-LAYER 6.6: llvmpipe home1 là cổng; số ms GPU thật chỉ trên RTX (#116), không nghiệm thu trên home1.

### 6.7 Điều kiện đóng issue và nghiệm thu

| Issue | Đòi hỏi của issue | Đóng khi |
|---|---|---|
| #174 | lớp anh em không chồng dùng chung target theo thời gian sống, "ngân sách đo được"; không sang Blur/Glass | pa2b, pa3b merge (Q-P1 đã duyệt nên không còn nhánh "không tách"); N-P1, N-P2 bằng mô hình trên home1; N-P3 82/82; N-P4, N-P5 trong ngân sách; N-P6 đã đo (Q-P1: đo CPU/GPU `Load`/`Store` trước nghiệm thu); pa4 xanh; PP-1..PP-8, PP-22, PP-38, PP-39, PP-41 bị bắt; QC 6.8 xanh |
| #179 | "tổng byte ledger = byte pool (bất biến), không đổi kết quả vẽ (A/B)" | pb1, pb2 merge; N-L1 (I-L1..I-L4 gồm OOM tiêm và mất device thật), I-L5 qua A/B 82/82 ở ngân sách không sát và mô hình sổ ở ngân sách sát; N-L2; N-L3 đã đo; PP-9..PP-12, PP-23, PP-25, PP-26, PP-28..PP-37, PP-40, PP-41, PP-43..PP-47, PP-50, PP-54, PP-55..PP-68, PP-71, PP-72 bị bắt; test hẹn bảo trì của pb1 xanh (phần trình duyệt WebGPU thật: cổng nghiệm thu #204, Q-P17 = A; chưa chạy, không miễn, không ghi PASS). Q-P4: #179 hoàn tất bằng sổ pool + I-L1..I-L5; B3 là issue/WP riêng |
| #178 | QĐ-15 đầy đủ, "ngân sách đo được và mô hình tham chiếu/bảng trạng thái" | pc0–pc4 merge (pc3 sau E-D4, Q-P7); bảng R-E là nguồn duy nhất, cài đặt thứ hai khớp trên 100.000 chuỗi và phủ mọi dòng R-E; N-R1, N-R2 qua `ManualClock`; PP-13..PP-21, PP-24, PP-27, PP-42, PP-48, PP-49, PP-51..PP-53, PP-69, PP-70 bị bắt |

**Nghiệm thu (chủ dự án, 2026-12-21).** Merge kế hoạch được khi đã ghi quyết định và CI xanh. Merge một bước mã không
phải là nghiệm thu: chưa nghiệm thu WP khi còn thiếu **đo thực** (N-P4..N-P6, N-L2, N-L3 trên home1/RTX), **wasm
callback** (`on_submitted_work_done` trên `wasm32`, 3.3.3; cổng trình duyệt ngay dưới), **A/B** (N-P3) hay
**ngân sách** (mục 7). Tiêu chí bộ nhớ theo byte vật lý trong ADR 0019 mục 6 chờ PR ADR riêng (Q-P3, 5.1).

**Cổng trình duyệt WebGPU thật (Q-P17 = A, issue #204; gắn pb1, pc1 và N-L3; phụ thuộc E-W1).** Trước khi nghiệm thu
đường web và công khai hỗ trợ web, chạy trên trình duyệt WebGPU thật bằng callback completion/lost + proxy: cửa sổ/canvas
đứng yên, byte giữ tới completion, không redraw thừa, coalescing, teardown, retry, và đo phân bố `pending_release`. Trạng
thái: **chưa chạy**. Không miễn, không ghi PASS; `cargo check` wasm32 và mock không thay được. Cổng này không chặn merge
pb1/pc1 (5.1) và WP này không mở rộng E-W1.

### 6.8 QC nhiều khung sát ngưỡng (yêu cầu chủ dự án 2026-12-21, kèm Q-P13 (a))

Q-P13 (a) chấp nhận quyết định cấp phát đổi giữa các khung (hạch toán vật lý thực tế). Rủi ro đi kèm: khi trạng thái
fallback của một phần tử đổi giữa hai khung (vào hay ra) mà ứng dụng không báo damage, vùng của phần tử phải vào damage và
`R` (retained target) phải được ghi lại; nếu không, `R` giữ ảnh của chất lượng cũ (đường P chỉ vẽ trong damage, đường C giữ
nguyên `R`).

**Kịch bản QC (chủ dự án).** Một phần tử lớp trên đường retained (bộ vẽ có `R`). `R` là ô `SceneTarget` thật của pool
(`ensure_scene`, sổ, pin khi khung đọc/ghi `R`), nên byte của `R` nằm trong mọi nơi đọc B2 (Codex r4: bản trước mô phỏng
`R` ngoài sổ, ngưỡng thiếu byte `R`). Ngân sách **đúng ngưỡng của đường retained**: lớp chỉ vừa khi pool không giữ gì
khác ngoài `R` (phần ngoài pool + `R` + một target lớp = ngân sách 10.374.400 B), N ≥ 6 khung liên tiếp; thu hồi ô rảnh
và tiến độ GPU theo dãy cố định để `pending_release` (Q-P5) đẩy lớp vào fallback rồi ra lại; damage của ứng dụng có ở vài
khung, không có ở các khung mà fallback đổi. Khi lớp chỉ vừa nếu thả `R` (`FitsAfterShed`), luật thả `R` là Q-P15 = (a)
(chủ dự án 2026-12-21, 3.3.4): thả `R` chỉ khi thả tạo chỗ ngay (`release_gain(R)`, B2-9), không thì từ chối lớp và giữ
`R` (đường P). Phương án (b) (thả `R` như `main` rồi xét lại bằng sổ, mất `R`) **đã loại theo quyết định**: mô hình không
chạy nó nữa, chỉ giữ nó làm đột biến phải đỏ (A.3). Sau **mỗi** khung kiểm: (1) damage chứa mọi vùng có ảnh đổi so với
khung trước, kể cả vùng chỉ đổi vì fallback vào/ra; (2) `R` sau khung (nếu còn) bằng ảnh dựng đầy đủ của khung (oracle);
(3) sau mỗi lần cấp (lớp, `R`), byte tính lại từ mảng ô (gồm `pending_release`) không vượt ngân sách. Kết quả A.4 (từng
khung: bảng sinh ngay dưới): dãy 8 khung, chất lượng `FfFFffFF`, fallback vào 2 lần, ra 2 lần; ba phép kiểm đúng ở mọi
khung. Ba đột biến đỏ đúng phép kiểm (A.3): "damage không mở rộng khi fallback đổi" (PP-38, nhãn `[QC damage]`), "retained
target không đổi khi fallback đổi" (PP-39, nhãn `[QC retained]`) và "phép nhận chỗ của lớp bỏ vế `R`" (PP-41, nhãn `[QC
trần cứng]`).

<!-- model:table qc -->
| Khung | Thu hồi ô rảnh cuối khung | GPU xong cuối khung | Damage ứng dụng | Lớp | `R` | Đường | Damage | Byte tính trước submit |
|---|---|---|---|---|---|---|---|---|
| 0 | có | không | 0–7 | Full | tạo | F | 0–7 | 10.374.400 |
| 1 | không | có | ∅ | fallback | có | P | 2–4 | 10.374.400 |
| 2 | không | có | ∅ | Full | có | P | 2–4 | 10.374.400 |
| 3 | có | không | 0 | Full | có | P | 0 | 10.374.400 |
| 4 | không | không | ∅ | fallback | có | P | 2–4 | 10.374.400 |
| 5 | không | có | 6 | fallback | có | P | 6 | 10.374.400 |
| 6 | có | có | ∅ | Full | có | P | 2–4 | 10.374.400 |
| 7 | không | có | ∅ | Full | có | C | ∅ | 10.374.400 |
<!-- /model:table -->

Test Rust (GPU, offscreen có `R` qua `OffscreenConfig::with_retained_target`, so ảnh đọc lại sau mỗi khung với ảnh của bộ
vẽ thứ hai không `R` dựng đầy đủ cùng khung, và damage của bản ghi khung với vùng ảnh đổi): pa2b
`alias_multi_frame_near_budget` (A1 bật, Q-P13 (a); fallback vào/ra do ô `Idle` ít hơn sau A1 và `set_budget` quanh
ngưỡng); pb2 `pool_pending_multi_frame_near_budget` (fallback vào/ra do `pending_release`, đúng dãy và ngân sách của A.4, `R`
thật trong sổ; luật thả `R` của Q-P15 = (a)). Mỗi test N ≥ 6 khung, ít nhất hai lần vào và hai lần ra fallback (test tự `assert` điều này, không thì kịch bản không kiểm gì).

## 7. Ngân sách đo (ĐĂNG KÝ TRƯỚC khi đo; quy tắc đo của WP-LAYER 7.3, ABBA 24 vòng, ba kết luận)

| # | Hạng mục | Ngân sách đề xuất | Loại | Đo ở |
|---|---|---|---|---|
| N-P1 | Byte vật lý S20 / S20 gốc 4 mẫu / S10x2 | Sau pa2b: 21.600.000 / 54.777.600 / 4.920.000 B; sau pa3b (SP): 1.080.000 / 54.777.600 / 600.000 B; mỗi số **bằng** mô hình A.1 | tất định, CI | bộ đếm `transient_physical_bytes`, `TargetPool::book` |
| N-P2 | Pass S20 / S10x2 sau pa3b | 40 / 30 (bằng A.1); cảnh không có lợi: số pass hôm nay | tất định, CI | `passes` |
| N-P3 | Ảnh | 82/82 + mọi golden lớp, từng byte (pa2a, pa2b, pa3b, pb2) | tất định | `rt1_ab --ignored` |
| N-P4 | CPU khung không lớp (`encode_ns`, `render`, cảnh S0 của WP-LAYER 7.2) | ≤ +2 % trung vị vòng sạch so `main` (như N-1 của WP-LAYER) | đo | home1, chưa đo |
| N-P5 | CPU lập kế hoạch S20 (SP lập hai kế hoạch, gán hai lần) | ≤ +10 % `encode_ns` so pa0; đề xuất, chưa có cơ sở: chốt sau pa2b, **trước** pa4 (như Q-L8) | đo | home1, chưa đo |
| N-P6 | CPU/GPU tách so không tách (`Load`/`Store` giữa đoạn) | Không ngưỡng (llvmpipe không đại diện băng thông `Load`/`Store` của GPU tile); **phải có số đo trước nghiệm thu** (Q-P1). **Số đo** (cả hai là điều kiện nghiệm thu): (i) ms GPU theo pass trên cảnh S8 (8 lớp anh em 600 × 450 px; không tách 9 pass, tách 16 pass, byte 8.640.000 B so 1.080.000 B; tính, A.1), mọi pass có timestamp vì ≤ `MAX_TIMED_PASSES` = 16: Σ ms GPU, ABBA, không tách so tách; (ii) S20 (21 / 40 pass): `encode_ns` và thời gian `render` offscreen (gồm chờ đọc lại, tức gồm phần GPU của khung), ABBA, không tách so tách. **Không đo, chỉ mô hình:** ms GPU theo pass của S20 (24 pass của S20 tách không có timestamp; không đổi `MAX_TIMED_PASSES`, P-C4); số pass và byte của S20 là số tính A.1 | đo, điều kiện nghiệm thu | home1 (llvmpipe), RTX khi có (#116); chưa đo |
| N-L1 | I-L1..I-L4 | 0 vi phạm trên ≥ 100.000 thao tác CPU và mọi test GPU | tất định | test |
| N-L2 | CPU khung không lớp sau pb1 (sổ bóng) | ≤ +2 % (như N-P4) | đo | home1, chưa đo |
| N-L3 | Phân bố `pending_release` của pool (byte và thời gian từ thả tới GPU xác nhận), native và wasm (Q-P5) | Không ngưỡng; tác động lớn khi sát ngân sách ⇒ báo chủ dự án, điều chỉnh thu hồi, không bỏ phần tính | đo, điều kiện nghiệm thu | home1 (native, pb1); wasm: trình duyệt WebGPU thật, cổng nghiệm thu #204 (chờ E-W1), chưa đo |
| N-R1 | Số khung `QualityRetry` trong 120 s đồng hồ ảo, nội dung tĩnh, lỗi kéo dài | 1 phần tử: đúng 6 (500 … 23.500 ms); 2 phần tử lệch pha: đúng 12 (A.2); 65 hoặc 80 phần tử: mỗi khoá đúng 6 lần thử theo hạn, cùng 6 khung (A.2); chuyển nhóm `OVERFLOW` (K0M, ba ca A.2): cùng 6 khung, mỗi phần tử tối đa 6 lần thử theo hạn; `TooLarge`: 0 khung theo hạn; cửa sổ ẩn: 0 khung theo hạn | tất định | test headless |
| N-R2 | Khoảng cách hai khung thử | ≥ 500 ms ở mọi chuỗi (I-R2) | tất định | test |

Đổi quy tắc sau khi thấy số ⇒ lượt đo vô hiệu, đăng ký lại (WP-LAYER 7.3).

## 8. Rủi ro, câu hỏi, chưa kiểm

### 8.1 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| RP-1 | Tách pass làm chậm GPU tile (mỗi đoạn `Load`/`Store` cả vùng của cha) | SP chỉ tách khi giảm byte; N-P6 đo RTX; có thể giới hạn số đoạn (tham số, mặc định không giới hạn) |
| RP-2 | `Store`/`Load` giữa đoạn khác byte so một pass trên một backend nào đó | A/B từng byte là cổng (llvmpipe); RTX chỉ đo được qua `gpu-run`; nếu lệch: tắt tách trên backend đó (câu hỏi lúc đó) |
| RP-3 | Tái cấu trúc `claim` đổi quyết định ngân sách ngầm | pa2a tách riêng, bản ghi `admit_log` từng mục và A/B mọi bộ đếm |
| RP-4 | `on_submitted_work_done` không gọi nếu không `poll`/`submit` (cửa sổ đứng yên; wgpu-core `queue.rs:1890`) ⇒ `pending_release` treo, từ pb2 (Q-P5) nó chiếm chỗ trong trần cứng, và E1 "bảo trì trả byte" không tới | Đường callback → sổ chốt ở 3.3.3 (ô tiến độ, chủ sổ rút ở mốc bảo trì); mã hôm nay không có cơ chế đánh thức ⇒ Q-P16 = (a) (8.2): hẹn bảo trì nội bộ ở `about_to_wait` khi còn `pending_release` (native, tối đa một lần mỗi `T_MIN`, `poll` không chặn), callback + proxy nội bộ gộp tín hiệu (wasm), huỷ khi hết byte chờ/mất device/đóng cửa sổ, mất device do chủ sổ ghi nhận ở mọi mốc vì callback chỉ đặt cờ (3.3.3, I-L7, PP-55..PP-72); test trình duyệt WebGPU thật là cổng nghiệm thu #204, chờ E-W1 (Q-P17 = A); pb1 đo phân bố native (N-L3) trước pb2, phần wasm đo ở #204; tác động lớn ⇒ báo chủ dự án và điều chỉnh thu hồi, không bỏ phần tính (Q-P5) |
| RP-5 | Lịch theo phần tử sinh nhiều khung thử hơn R-L | I-R2 chặn ≤ 2 khung/giây; Q-P6 |
| RP-6 | Ba phần chạm `gpu/targets.rs`, `gpu/context.rs` cùng WP-BLUR `bl4`–`bl11` | Thứ tự merge mục 5; mỗi PR một ý; Q-P9 |
| RP-7 | Dùng chung ô làm mất ô dự phòng của khung sau (ít ô `Idle` hơn ⇒ khung sau tạo lại) | Cùng cảnh: khung sau cùng kế hoạch nên cùng số ô; đo `targets_created` khung 2 (bằng 0) trong `alias_cousins_share_slot` |
| RP-8 | Quyết định ngân sách xuyên khung khác `main` (P-C12) | Q-P13 = (a) (chấp nhận); damage và `R` phải đúng khi fallback đổi giữa các khung: QC nhiều khung sát ngưỡng (6.8, A.4, PP-38, PP-39) |

### 8.2 Quyết định của chủ dự án và điểm còn chờ

Quyết định review của chủ dự án (2026-12-21, áp cho head `b18958f`; Q-P13, Q-P14 cho head `b662e3f`; Q-P15 và xác nhận
Q-P6-PM sau đó; Q-P16 cho head `8e3147d`; Q-P17 ngày 2026-12-22, cho head `7f77d012`; bình luận trên #195, PM đã xác minh trên GitHub). Cột "Quyết định" chép nguyên văn; cột "Áp ở" là nơi tệp này đã sửa theo quyết định.
Câu hỏi gốc (bản trước) tóm ở cột 2.

| # | Câu hỏi (tóm) | Quyết định (nguyên văn) | Áp ở |
|---|---|---|---|
| Q-P1 | Cho phép tách pass cha (A2) để S20 đạt 1.080.000 B? | "Có A2 tách pass cha 1 mẫu, chỉ chọn SP nếu byte vật lý giảm và đúng thứ tự vẽ; không tách 4 mẫu trong WP này. S20 21.600.000→1.080.000 B và 21→40 pass là mô hình, chưa phải số đo. A/B 82/82 + golden lớp, đo CPU/GPU load/store trước nghiệm thu." | P-C1, P-C4, 3.1, 3.2.3, 3.2.4 (điều kiện (2) thứ tự vẽ), 5 (pa3a/pa3b), 6.7, N-P6 |
| Q-P2 | Phạm vi tách: lớp và viewport, hay chỉ lớp | "cả lớp và viewport; cảnh không lợi giữ nguyên pass và ảnh." | 3.1, 3.2.4 |
| Q-P3 | Tiêu chí bộ nhớ sau #174; số vật lý công khai hay `pub(crate)` | "byte vật lý bằng mô hình cấp ô trên kế hoạch SP; giữ nghĩa transient_peak_bytes là đỉnh khoảng sống; transient_physical_bytes pub(crate), chưa thêm API công khai. PR ADR riêng." | P-C2, 3.1, 3.2.2, 4 (I-X1), 5.1 (chưa triển khai trước ADR), 6.7, 8.4 |
| Q-P4 | Một sổ chung texture + pool (B3) | "hướng một sổ chung là có, nhưng B3 là WP riêng sau pb2; #179 hoàn tất phạm vi sổ pool + bất biến I-L1..L5; ghi issue B3, không làm mất tính hạch toán chung." | P-C5, 3.1, 3.3.4, 5 (bỏ pb3), 6.7, 8.4 |
| Q-P5 | Tính byte chờ GPU của pool vào trần cứng | "Có về nguyên tắc, pending_release vẫn tính vào hard cap đến khi GPU xác nhận xong. pb1 đo phân bố cả native/wasm, pb2 không được trừ byte sớm; nếu tác động lớn vào sát ngân sách thì báo và điều chỉnh thu hồi, không bỏ accounting. Không chờ GPU đường cửa sổ." | P-C7, 3.3.3, 3.3.4, I-L5, 5 (pb1, pb2), N-L3, RP-4 |
| Q-P6 | Lịch QĐ-15 theo phần tử thay lịch chung R-L | "lịch từng phần tử, không gom danh tính; toàn cục giữ tối thiểu 500 ms giữa hai khung retry và giới hạn mỗi phần tử; không livelock." | 3.4.1 (ghi chú `OVERFLOW`), 3.4.3 (I-R2, I-R3, giá của lịch) |
| Q-P7 | Đổi hai thử lại theo số khung sang lịch đồng hồ | "Có, pc3 riêng sau E-D4 chốt R; kiểm virtual clock." | P-C9, 3.1, 5 (pc3), 5.1, 6.7 |
| Q-P8 | Thử theo hạn (b) có kiểm `headroom` không | "Không thêm headroom gate cho retry theo hạn (b), giữ ADR; (a) vẫn kiểm." | 3.4.2 (P1: `H` không xét `headroom`, `A` xét), 5.1 |
| Q-P9 (PM) | Thứ tự với WP-BLUR | "giữ lịch WP chính: sau Layer b8, trước bl4 chỉ nếu không chặn Blur; nếu không sau bl9." | 5 (thứ tự merge) |
| Q-P10 | Ô to hơn mô tả dùng chung (A.1: byte trung bình 0,701 so 0,775) | "Q-P10/11 hoãn và tạo issue riêng." | 3.1, 8.4 (hoãn) |
| Q-P11 | Nhận thêm lớp nhờ đỉnh vật lý dự kiến thấp hơn | 〃 | 3.1, 8.4 (hoãn) |
| Q-P12 | Giá trị `targets_created`, `viewport_textures` nhỏ hơn ở A1 | "chấp nhận thay số targets_created/viewport_textures theo mô hình; không đổi nghĩa; công bố số trước/sau." | 3.2.2 (bộ đếm), I-P3, 5 (pa2b) |
| Q-P13 | Hệ quả xuyên khung của A1 (P-C12): (a) chấp nhận, hạch toán vật lý; hay (b) giữ quyết định y `main` xuyên khung | "Q-P13 chọn (a): hạch toán bộ nhớ vật lý thực tế, chấp nhận thay đổi quyết định cấp phát giữa các khung. Yêu cầu QC bổ sung: kiểm nhiều khung liên tiếp sát ngưỡng ngân sách, bảo đảm damage và retained target cập nhật đúng khi trạng thái fallback đổi." (head `b662e3f`) | P-C12, 3.1, 3.2.2 (xuyên khung), I-P1, 5 (pa2b, thứ tự), 5.1, 6.8, RP-8, A.4 |
| Q-P14 | `ResourceStats::viewport_textures_created` giảm ở A1 | "duyệt: `viewport_textures_created` tăng ít hơn sau tối ưu được chấp nhận; giữ nguyên ý nghĩa bộ đếm." (head `b662e3f`) | 3.2.2 (bộ đếm), I-P3, 5.1 |
| Q-P15 | Thả `R` (hay ô rảnh) khi GPU chưa xong submit cuối của nó không tạo chỗ trong khung đó (hệ quả của Q-P5): (a) chỉ thả khi thả tạo chỗ ngay, hay (b) thả như `main` | "Q-P15 chọn (a): chỉ thả `R` nếu việc giải phóng tạo đủ chỗ NGAY; không thả vô ích, không chờ GPU." (#195) | 3.3.4 (luật, bảng `q_p15`, đường bỏ `R` khác), B2-9, 5 (pb2), 5.1, 6.8 (QC chạy (a), (b) đã loại), PP-43, A.4 |
| Q-P6-PM (xác nhận) | Phần tử rời `OVERFLOW` sang khoá riêng: kế thừa lượt đã tiêu hay đặt lại | "Q-P6-PM xác nhận: phần tử chuyển từ `OVERFLOW` sang khoá riêng PHẢI kế thừa số lần thử đã tiêu, không reset. Giữ tối đa 6 lần thử mỗi đợt và khoảng cách tối thiểu 500 ms giữa các khung retry; thành viên vào `OVERFLOW` muộn được phép có ít hơn 6 lượt. Gỡ chặn pb2 và pc0 (CI, phụ thuộc, review ADR vẫn giữ)." (#195) | 3.4.1, 3.4.2 (K0M), I-R3, 5 (pc0), 5.1, A.2 |
| Q-P16 | Cửa sổ đứng yên khi GPU xong (3.3.3, RP-4): mã hôm nay không `poll` device và không đánh thức vòng lặp, `pending_release` của pool kẹt, E1 "bảo trì trả byte" không tới. (a) hẹn bảo trì nội bộ; (b) không đánh thức | "Hẹn bảo trì nội bộ ở `about_to_wait` khi còn `pending_release`: native `PollType::Poll` không chặn, tối đa MỘT lần mỗi T_MIN (500 ms), rút ô tiến độ trên luồng chủ sổ; wasm dùng callback + proxy nội bộ, gộp tín hiệu, không giả định phải poll. Bảo trì KHÔNG tự render: chỉ xin khung khi thật sự trả byte và điều kiện E1/headroom/retry hiện tại thoả; giữ giới hạn retry đã duyệt. Huỷ hẹn khi hết byte chờ / mất device / đóng cửa sổ; tín hiệu muộn hoặc lặp khác epoch không trả byte lần hai. Test pb1/pc1 chạy đường event-loop thật hoặc harness có poll/proxy thực (không chỉ mô hình): GPU xong khi đứng yên (kể cả minimize/hidden), chưa xong qua vài hẹn, không có khung mới vẫn trả byte, 0 redraw nếu không deficient, đúng retry nếu đủ headroom, callback trùng/muộn, teardown, wasm thực. Không busy-loop, không Wait, không trừ pending sớm. Q-P16 gỡ chặn SAU khi cập nhật kế hoạch; giữ gate Q-P3, pb1 và CI." (#195, bình luận `7916550230`, review head `8e3147d`; chép từ bản ghi quyết định của PM) | 0, 3.3.3 (hẹn bảo trì nội bộ), 3.3.5 (I-L7), 5 (pb1, pc1), 5.1, 6.5 (PP-55..PP-72), 6.7, RP-4, 8.3, 8.5, A.4 |
| Q-P17 | Test "wasm thực" trong danh sách test của Q-P16: hôm nay mọi đường GPU trên `wasm32` trả lỗi trước khi có device (`platform/mod.rs:129` `run`, `gpu/surface.rs:56` `Renderer::new`; `offscreen`, `headless` cùng hằng `WEB_UNSUPPORTED`; ADR 0018 E-W1), nên chưa có vòng lặp web để chạy test đó. (A) merge pb1/pc1 với native đạt và wasm biên dịch xanh, test trình duyệt thật thành cổng nghiệm thu; (B) merge chờ test wasm thực | "Q-P17 — chọn A (review 2026-12-22, head 7f77d012). Hiện wasm chưa có vòng lặp/devices chạy được, đúng như 8.2; không chặn merge native pb1/pc1 vì phụ thuộc E-W1. Giữ toàn bộ harness native với poll/proxy thật, test CPU của Proxy (gộp tín hiệu, epoch, close, device lost, không gọi callback hai lần) và cả cargo check --target wasm32-unknown-unknown lẫn --tests --target wasm32-unknown-unknown với -D warnings. Không coi check compile/mock là test wasm thật. Tạo issue phụ thuộc E-W1, gắn pb1/pc1 và N-L3: trước khi nghiệm thu đường web và công khai hỗ trợ web, chạy trình duyệt WebGPU thật bằng callback completion/lost + proxy, kiểm cửa sổ/canvas đứng yên, byte giữ tới completion, không redraw thừa, coalescing, teardown, retry, và đo phân bố pending_release. Giữ đây là cổng nghiệm thu WP theo 6.7, không miễn/ghi PASS, không mở rộng E-W1 trong WP này. Gỡ chặn merge pb1/pc1 sau ghi quyết định; các cổng Q-P3 và còn lại giữ nguyên." (#195, bình luận `7932811648`) | 0, 3.3.3, 5 (pb1), 5.1 (pb1, pc1), 6.5 (PP-62, PP-63), 6.7 (cổng trình duyệt, #204), mục 7 (N-L3), RP-4, 8.3, 8.5 |
| Chung | — | "Cho phép merge kế hoạch khi ghi quyết định và CI xanh, không tự mở rộng Layer V1; chưa nghiệm thu khi thiếu đo thực, wasm callback, A/B và ngân sách." | 0, 3.1, 6.7 (nghiệm thu) |

**Quyết định của PM (không phải chủ dự án; chủ dự án xem và có thể đổi khi review).** Thẩm quyền: PM chỉ tự áp điều
đúng chữ ADR đã duyệt hay quyết định đã có của chủ dự án mà không thêm hành vi thấy được nào ngoài đó (Q-P8-PM: ADR 0015
`0015:446` nói "chi phí … của phần tử"). Điều đổi hành vi thấy được thì PM chỉ đề xuất, chủ dự án xác nhận trước khi mã
chạy: Q-P6-PM đổi số lần thử theo hạn và thời điểm phục hồi của phần tử rời nhóm `OVERFLOW` (thấy qua khung
`QualityRetry`, `effects_retried`), và K0M nằm trong pc0, nên pc0 đã chờ; chủ dự án đã xác nhận (2026-12-21, bảng trên),
pc0 không còn chờ (5.1).

| # | Điểm | Quyết định PM (2026-12-21) | Áp ở |
|---|---|---|---|
| Q-P6-PM | Diễn giải "giới hạn mỗi phần tử" của Q-P6 khi phần tử rời nhóm `OVERFLOW` sang khoá riêng (Codex r2: bản trước cho khoá mới `n = 0`, phần tử 64 nhận lại đủ 6 lượt) | Phần tử chuyển nhóm **kế thừa** số lượt đã tiêu của nhóm (không bao giờ đặt lại; lấy lớn hơn nếu khoá riêng đã có), nên tổng lượt thử theo hạn của mọi phần tử luôn ≤ giới hạn mỗi phần tử; nhóm `OVERFLOW` là phạm vi theo dõi gộp nhưng giới hạn tính cho từng phần tử không vượt (chặt hơn Q-P6, không nới) | 3.4.1, 3.4.2 (K0, K0M), I-R1, I-R3, N-R1, pc0, PP-24, A.2 |
| Q-P8-PM | Điều kiện (a) "chi phí `Full` vừa `headroom`" với nhóm `OVERFLOW` (Codex r3: bản trước lấy chi phí lớn nhất của nhóm, phần tử 64 vừa ngân sách không được thử) | Xét theo **từng thành viên** (đúng chữ ADR 0015 `0015:446`, "của phần tử"); damage của lần thử (a) chỉ gồm thành viên vừa `headroom`; thử theo hạn không đổi (Q-P8). Không mâu thuẫn tính nguyên tử của nhóm (3.4.1), nên không thành câu hỏi | 3.4.1, 3.4.2 (P1, K0, K0M), I-R7, pc0, PP-27, A.2 |

Điểm còn chờ (kế hoạch **không** tự quyết):

| # | Điểm | Vì sao chưa có câu trả lời | Chặn | Khuyến nghị |
|---|---|---|---|---|
| Q-P10, Q-P11 | — | Hoãn (chủ dự án) | không bước nào | PM tạo issue riêng |
| ADR (Q-P3) | Sửa ADR 0019 mục 6 theo tiêu chí byte vật lý | PR ADR riêng, PM giao | tiêu chí nghiệm thu theo byte vật lý (5.1) | — |

### 8.3 Chưa kiểm

- Tách pass cho cùng byte trên mọi backend (3.2.3, RP-2): chỉ lập luận; llvmpipe là cổng, RTX chưa đo.
- `Load` trên texture surface của cửa sổ ở đoạn 2..k (D trên cửa sổ): wgpu cho `LoadOp::Load` với surface texture, chưa chạy
  với nhiều pass mỗi khung trên mọi backend; bề mặt `PostMultiplied` có pass chia alpha cuối (không đổi).
- `on_submitted_work_done` trên `wasm32` và khi cửa sổ đứng yên (RP-4): đường callback → sổ chỉ đọc mã và mô hình A.4,
  chưa chạy; cơ chế đánh thức là Q-P16 = (a) (hẹn bảo trì nội bộ, 3.3.3): chỉ thiết kế và mô hình A.4, chưa có mã;
  test trên trình duyệt WebGPU thật chưa chạy, là cổng nghiệm thu #204 chờ E-W1 (Q-P17 = A, 6.7); phân bố
  `pending_release` (N-L3) chưa đo, cả native lẫn wasm.
- Callback mất device native (`set_device_lost_callback`, `gpu/surface.rs:546-550` ở `fd25f24`) chạy lúc nào: wgpu gọi
  nó ngay khi `destroy` hay trong một `poll`/`submit` sau đó tuỳ backend, chưa kiểm. Thiết kế 3.3.3 không phụ thuộc
  điều này (chủ sổ đọc cờ trước và sau `poll`), mô hình A.4 phủ cả hai cách (`ngay` và `poll`); pb1 ghi cách thấy trên
  llvmpipe vào PR.
- Mô hình A.1 dùng phân bố cây tự đặt; số trung bình không đại diện giao diện thật. Chỉ S20, S20 gốc 4 mẫu, S10x2 là số
  chắc (tính từ định nghĩa).
- Mô hình A.2 không mô hình hoá `headroom` thật hay bậc `Reduced`: `cost` 50/150 so `headroom` lấy từ tập quanh hai biên
  (A.2; tăng, giảm, đúng biên `cost_full`, cả khi P2 đang chờ), không tính từ sổ thật; `TooLarge` là tập
  ngẫu nhiên đổi khi thế hệ tăng, không phải luật thật của device. Chuyển nhóm `OVERFLOW` → khoá riêng kế thừa lượt
  của nhóm (K0M, Q-P6-PM); phần tử hết thiếu rồi thiếu lại bắt đầu đợt mới (như phần tử có khoá riêng, K1 rồi K2). Phần
  tử vào nhóm muộn có thể nhận ít hơn 6 lượt: chặt hơn Q-P6, chưa đo tác động trên giao diện thật.
- Hệ quả xuyên khung (P-C12) chỉ tính cho cảnh cố định, ngân sách vô hạn, không thu hồi (A.1 khung 2); ở ngân sách sát
  (Q-P13 = (a)) chỉ có một dãy 8 khung của QC (A.4, 6.8; luật thả `R` của Q-P15 = (a)), chưa phải mọi cảnh; bản Rust ở pa2b/pb2.
- Số đoạn tối đa một cha (giới hạn timestamp, P-C4) và chi phí CPU lập hai kế hoạch (N-P5).
- Cách `claim` tương tác với dựng lại lớp (WP-LAYER 3.6 (iv), `layer_rebuild_keeps_child_target`): suy ra là không đổi gì
  (dựng lại không giữ chỗ lại cho con), kiểm ở pa2a.
- Byte theo loại khi ô dùng lại cho loại khác (3.3.1): chọn "loại lúc tạo", chưa đối chiếu `ResourceStats` công khai.
- Mô hình A.4 là sổ trừu tượng (một loại ô tạm, `R`, phần ngoài pool cố định), không phải `ResourceLedger` thật; nó kiểm
  công thức của bảng B2 và đẳng thức I-L6, không kiểm mã Rust (pb2 kiểm bằng `pool_accounting_single_reader`). Bảng B2
  lập bằng Strix ở `2f462b3`; mã đổi sau đó (WP-LAYER b4..b10, WP-BLUR) có thể thêm nơi đọc: pb2 lập lại bảng bằng cùng
  danh sách tên trước khi sửa.
- #128 đã merge (PR #196); `check_device` (`gpu/context.rs:637`) và `render_attempt` (`offscreen.rs:443-473`) đọc ở
  `1f99b1f`. Đường sổ pool sau mất device chưa chạy (pb1).

### 8.4 Nợ kỹ thuật (mỗi khoản cần issue; kế hoạch không tạo issue)

| Khoản | Nguồn | Issue |
|---|---|---|
| Tách pass cha 4 mẫu (attachment `Store` giữa đoạn, đổi K13) | P-C3 | chưa có: PM tạo |
| Ô to hơn mô tả dùng chung | Q-P10 (hoãn, chủ dự án 2026-12-21) | chưa có: PM tạo issue riêng |
| Ngân sách theo đỉnh vật lý dự kiến | Q-P11 (hoãn, chủ dự án 2026-12-21) | chưa có: PM tạo issue riêng |
| Một sổ chung texture + pool (B3) | Q-P4: WP riêng sau pb2 | chưa có: PM ghi issue B3 |
| Trần `MAX_TIMED_PASSES` với cảnh tách nhiều đoạn | P-C4 | chung N-9 của WP-BLUR |
| Sửa ADR 0019 mục 6 theo Q-P3 | Q-P3 (đã quyết, "PR ADR riêng") | PR ADR riêng, PM giao; không viết trong WP này |

### 8.5 Việc chuyển sang WP triển khai (chưa quyết được bằng đọc mã)

Những điểm sau thuộc hẹn bảo trì nội bộ (Q-P16 = (a), 3.3.3); đọc mã không đủ để chốt, nên bước mã (pb1, pc1) chốt và ghi
trong mô tả PR. Không điểm nào cần mục `pub` mới; nếu bước mã thấy cần thì dừng và hỏi chủ dự án (I-X1).

1. **Chỗ đặt logic.** `maintenance_deadline`/`maintain_idle` ở `Renderer` (`gpu/surface.rs`) hay ở `Gpu`
   (`gpu/context.rs`) với `Renderer` chuyển tiếp. Đặt ở `Gpu` thì harness test dùng được device offscreen thật; chọn ở
   pb1.
2. **Nối callback với proxy không thêm cạnh phụ thuộc.** Callback ở `gpu`, `Proxy` ở `runtime`; `platform` là chủ cả hai.
   Hướng đề xuất: `platform` truyền vào bộ vẽ một móc `Arc<dyn Fn() + Send + Sync>` gọi hàm `pub(crate)` của `Proxy`, để
   `gpu` không nhập `runtime`; `check_boundaries.py` xác nhận ở pb1.
3. **Harness thay vòng lặp winit trên CI.** CI không mở cửa sổ (ví dụ cửa sổ chỉ biên dịch). Tách phần quyết định của
   `about_to_wait`/`new_events` thành hàm thuần (như `control_flow`, `:426`) để test gọi trực tiếp, theo mẫu `ClipboardSim`
   trong test của `platform/mod.rs`; harness dùng `poll` thật (device offscreen), `Proxy` thật với `Waker` đếm, đồng hồ ảo.
   Đường winit thật chỉ chạy tay (`runtime_window`), ghi kết quả vào PR.
4. **"Chưa xong qua vài hẹn" trên llvmpipe.** GPU phần mềm xong gần như ngay; cần móc `#[cfg(test)]` giữ báo trong ô tiến độ
   (callback thật đã chạy, báo tới muộn) hoặc công việc GPU đủ dài. Chọn ở pb1; móc không có trong bản phát hành.
5. **Thu nhỏ.** Hệ điều hành có giao `RedrawRequested` cho cửa sổ thu nhỏ hay không tuỳ nền tảng (winit); test khẳng định
   byte về và E1 xin khung, không khẳng định khung được vẽ khi thu nhỏ.
6. **Hằng `T_MIN`.** Dùng chung hằng của `gpu/retry.rs` (WP-LAYER b9) hay hằng riêng cùng giá trị: pb1 có thể merge trước pc0,
   nên hằng phải ở chỗ pb1 dùng được; giá trị không đổi.
7. **Mất device trên đường cửa sổ.** Thứ tự đã chốt ở 3.3.3 (Codex r7): callback chỉ đặt cờ, chủ sổ ghi nhận ở mọi mốc
   (`note_device_lost`, chốt `lost_noted` như `TextureStore::note_lost`), giải phóng byte một lần, huỷ hẹn, không xin
   khung. Còn chuyển sang pb1: sau `Error::Device` bộ vẽ có được dựng lại không (#128); nếu có, sổ mới, chốt mới và hẹn
   mới. Tên hàm riêng (`note_device_lost`) chốt ở pb1; không thêm mục `pub`.
8. **Đóng cửa sổ.** Byte chờ bị bỏ cùng sổ khi bộ vẽ bị bỏ (không trả); xác nhận không `debug_assert` nào đòi sổ rỗng khi
   bỏ, và `about_to_wait` sau `exit` (`event_loop.exiting()`) không đặt hẹn.
9. **Wasm.** Vòng lặp web chưa có (E-W1); Q-P17 = A: pb1/pc1 merge khi wasm biên dịch xanh, test trình duyệt WebGPU
   thật là cổng nghiệm thu (#204, 6.7). Khi có vòng lặp: callback chạy trên luồng chính của trình duyệt, cách gọi proxy từ đó (ràng buộc `Send` của backend WebGPU) chốt
   cùng vòng lặp web.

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
- **#128:** đã merge (PR #196); pb1 dùng `GpuHealth`/`check_device` của `main` (P-C11).

## 10. Lịch sử và kết quả

- 2026-12-20: bản đầu (bước 0). Hai mô hình Python cục bộ (phụ lục A) đã chạy; chưa chạy cargo.
- 2026-12-21: kiểm lại các `tệp:dòng` chính (plan, book, draw, profile, ledger, context, policy, frame_timer, wgpu
  `queue.rs:328`) ở `2518887`: khớp. Chạy lại A.1 (khớp từng dòng). Thêm 5.1 (điều kiện bắt đầu), 6.7 (điều kiện đóng
  issue), Q-P12 (giá trị bộ đếm công khai giảm ở A1, trước đây kế hoạch coi là được phép mà chưa hỏi).
- 2026-12-21 (lượt sửa sau quyết định và review Codex r1b): ghi quyết định Q-P1..Q-P12 của chủ dự án (8.2, nguyên văn,
  kèm nơi áp); gộp `origin/main` `1f99b1f` (không xung đột; #128 đã merge). Sửa theo Codex r1b: (1) `retry_model.py` nhóm
  `OVERFLOW` bỏ qua `n += 1` ⇒ viết lại mô hình theo từng dòng R-E, khoá chuẩn hoá trước khi chuyển (K0), ca tất định 65
  và 80 phần tử; (2) I-P1 mâu thuẫn A1 xuyên khung ⇒ I-P1 theo trạng thái đầu khung, P-C12, Q-P13; (3) thứ tự
  `commit`/`touch` ⇒ submit cuối giữ trên ô, `Pending`/`Committed` (P-C13, 3.3.3); (4) `TooLarge` ⇒ K2T, K6, I-R8; (5) đoạn
  1 kế thừa `Load` của pass gốc (3.2.3); (6) oracle `check_assignment` kiểm khoá/cỡ của ô và có ca gán sai có chủ đích;
  (7) `viewport_textures_created` ⇒ Q-P14; (8) pa4/pc4 không còn phụ thuộc nhánh chưa quyết (5, 6.7). Gốc của loại lỗi lặp
  (số trong kế hoạch lệch mô hình): thêm `check_plan.py` (A.3), khối A.1/A.2 là đầu ra nguyên văn. Hai mô hình và
  `check_plan.py` chạy trên home1 (A.3).
- 2026-12-21 (lượt sửa sau review Codex r2): (1) chuyển nhóm `OVERFLOW` → khoá riêng đặt lại lượt ⇒ quyết định PM
  Q-P6-PM (kế thừa lượt của nhóm), dòng K0M, I-R3 theo phần tử, ba ca tất định chuyển nhóm và đột biến "K0M tắt" đỏ
  (A.2, A.3); (2) `texture_budget` vẫn trừ `targets.bytes()` ⇒ một hàm đọc `TargetPool::accounted()` cho cả ba đường
  hạch toán, test cấp texture ứng dụng khi pool còn byte chờ GPU, PP-25 (3.3.4); (3) hạn mức mềm hai chủ ⇒ sổ pool là chủ
  duy nhất của tầng 3, `Quota` bỏ `try_reserve`/`release`, đối chiếu I-L2, PP-26 (3.3.3); (4) `check_plan.py` kiểm
  `w in text` ⇒ neo theo ô bảng (nhãn hàng + tiêu đề cột) hoặc đoạn, mẫu xuất hiện đúng một lần, đột biến từng số ghim;
  (5) bộ phân tích bỏ sự kiện nhiều phần tử ⇒ `ast.literal_eval` cả danh sách, đếm sự kiện, mọi dòng đầu ra phải được
  nhận; (6) không timeout, `while True` ⇒ timeout tiến trình con, `MAX_STEPS`, assert thời gian tiến; (7) trạng thái
  cargo ở đầu tệp đồng bộ với A.3; (8) K0 thành dòng có nhãn, tập dòng R-E = `ROWS` do `check_plan.py` kiểm.
- 2026-12-21 (lượt sửa sau review Codex r3 và quyết định Q-P13/Q-P14 của chủ dự án): (1) `SceneRoom::hard_fits` bỏ sót ⇒
  gốc của lớp lỗi "hạch toán bỏ sót một đường": bảng B2 lập bằng Strix cho **mọi** nơi đọc byte pool/ngân sách (17 nơi,
  cộng một nơi ngoài phạm vi), hai hàm đọc `accounted()`/`release_gain`, I-L6, mô hình `ledger_model.py` (A.4) kiểm đẳng
  thức và mọi nơi đọc ở mọi trạng thái, mỗi nơi đọc một đột biến; ngoài hai nơi Codex nêu, lập bảng tìm thêm bốn nơi coi
  byte ô vừa thả là trả ngay (B2-6..B2-9) ⇒ Q-P15; (2) `scene` bỏ `R` đang `Pending(HeldGrant)` ⇒ `scene` gồm phần dành
  trước của `R` sống, kiểm trước và sau `commit`; (3) nhóm `OVERFLOW` lấy chi phí lớn nhất ⇒ (a) theo thành viên
  (Q-P8-PM, ADR 0015 `0015:446`), ca 64/65, I-R7 có oracle độc lập; (4) thẩm quyền Q-P6-PM ⇒ chờ chủ dự án xác nhận, pc0
  chờ; (5) N-P6 và `MAX_TIMED_PASSES` ⇒ số đo GPU theo pass trên S8 (≤ 16 pass), S20 chỉ đo CPU và thời gian `render`,
  phần còn lại là mô hình; (6) ca hai phần tử ⇒ `assert` trực tiếp 12 sự kiện, đột biến "lịch sai"; (7) oracle gán thiếu
  ⇒ kiểm số phần tử gán và chỉ số ô, hai ca âm mới; (8) đột biến "bị bắt" khi mọi mã thoát ≠ 0 ⇒ phân loại theo nhãn
  `assert`, đột biến không hợp lệ làm đỏ; (9) `code_block` trả `None` ⇒ báo thiếu khối có kiểm soát, ca xoá tiêu đề. Ghi
  Q-P13 = (a), Q-P14 = duyệt (8.2) và yêu cầu QC nhiều khung của chủ dự án (6.8, A.4).
- 2026-12-21 (lượt sửa sau review Codex r4): (1) `texture_budget` của mô hình A.4 trừ thường (ra `-600000`) trong khi
  `gpu/context.rs:739` dùng `saturating_sub`, và oracle lặp cùng công thức ⇒ mô hình dùng đúng phép của mã (`sat_add`,
  `sat_sub`, `chk_sub`, `admission`), oracle tính độc lập (`max(0, …)` trên số nguyên, không gọi hàm của mô hình), sáu ca
  viết tay (ngân sách lớn hơn, bằng, thấp hơn phần giữ) và chín mức ngân sách ở mọi trạng thái, đột biến "bỏ bão hoà"
  (PP-40); bảng B2 thêm cột số học đối chiếu mã thật bằng Strix (tệp:dòng từng phép; hai chỗ từng chép sai: B2-3 ghi
  `−`, B2-13 ghi `+` thay `saturating_add`); (2) `check_plan.py` so chuỗi con (`N_RETRY_MAX = 6` → `60` vẫn qua) ⇒
  thiết kế lại từ gốc (A.3): số ghim là token nguyên vẹn, bảng số là bảng sinh so toàn văn, quét bảng viết tay có chữ số
  phải miễn có lý do, đột biến tự động ba loại (nối, đổi, bỏ một chữ số) cho mọi số ghim, ô bảng sinh, dòng khối nguyên
  văn, ca hồi quy r4; (3) QC nhiều khung bỏ vế `R` (`r_img` giả, ngưỡng thiếu `R_BYTES`) ⇒ `R` là ô thật của pool qua
  `ensure_scene`/sổ, ngưỡng của đường retained (ngoài pool + `R` + lớp), chạy dưới cả hai phương án Q-P15 (chưa quyết,
  không chọn), kiểm thêm trần cứng sau mỗi lần cấp, bảng từng khung, đột biến "bỏ vế `R`" (PP-41), hai đột biến của chủ
  dự án vẫn đỏ; (4) oracle I-R7 gọi `m.attempted(due)` như mô hình ⇒ `oracle_p1` tính từ trạng thái trước khung theo
  bảng R-E (từng khoá `d ≤ t`, thành viên `OVERFLOW` từ tập thiếu thô), chạy ở mọi khung kể cả ca tất định, hai đột biến
  "thành viên đến hạn sai" (PP-42); (5) hướng dẫn `--saved` nêu đủ ba tệp. Q-P6-PM và Q-P15 vẫn chờ chủ dự án.
- 2026-12-21 (lượt sửa sau quyết định Q-P15 = (a), Q-P6-PM xác nhận và review Codex r5): bước 0 ghi quyết định của chủ
  dự án (8.2 nguyên văn; Q-P13 = (a), Q-P14 đã duyệt nhắc lại): thả `R` chỉ khi thả tạo đủ chỗ ngay (`release_gain` theo
  mốc GPU xong, không trừ trước `pending_release`, không chờ GPU), bảng sinh `q_p15` (GPU xong/chưa × đúng bằng/thiếu
  1 byte), các đường bỏ `R` khác giữ điều kiện riêng, bảo trì trả byte cho phép nhận chỗ; phương án (b) bỏ khỏi lượt chạy
  chính, chỉ còn là đột biến "đã loại theo quyết định" (PP-43); QC 6.8 chạy (a). Codex r5: (1) mô hình sổ bỏ thế hệ
  device ⇒ ô, tiến độ GPU và callback mang `epoch` như `GpuProgress::done` (`resource/ledger.rs:505`), B2-18, ca thả ô
  sống sau mất device và callback muộn của device cũ (PP-44, PP-45); (2) `abandon` thả grant khi ô còn pin ⇒ nhả pin
  trước như `PoolBook::end_frame` (`drop(pins)` trước retire), I-L4 kiểm sau từng thao tác ở mô hình, oracle và bộ ngẫu
  nhiên (PP-46, hai bản); (3) N-R2 không ghim ⇒ ghim vào `T_MIN`, quét mọi số có đơn vị (A.3 mục 8, miễn có số chỗ và lý
  do), đột biến mọi số đó, ca hồi quy đổi giá trị N-R2 (A.3 mục 6); (4) đường callback → sổ khi cửa sổ đứng yên: wgpu-core 31 chỉ
  gọi callback trong `submit`/`poll` của luồng gọi, vòng lặp cửa sổ không có cơ chế đánh thức khi GPU xong ⇒ ô tiến độ
  rút ở luồng giữ sổ, mô hình "GPU xong khi không có khung", câu hỏi mới Q-P16 (PP-47); (5) `headroom` cố định ⇒ đổi
  theo khung trong A.2 (tăng, giảm, đúng biên `cost_full`, P2 đang chờ; PP-48, PP-49). Ghi chú quy trình (mục nhỏ 6):
  commit `ab2676f` (đã đẩy) gộp nhiều ý; không viết lại lịch sử đã đẩy, từ lượt này mỗi mục một commit.
- 2026-12-21 (fix6, đáp review Codex r6): (1) CHẶN: kế hoạch gọi `complete_up_to(epoch, submit)` từng báo rồi bảo trì,
  nhưng `ResourceLedger::complete_up_to` đã gọi `maintain` và trả byte (`resource/ledger.rs:1151`), nên byte về ở báo
  giữa bị mất và E1 không tới (kiểm bằng Strix: `:1146`, `:1158`, `State::maintain` `:975`) ⇒ lượt rút gọi
  `note_completed` từng báo rồi **một** `maintain`, byte trả là kết quả của `maintain` đó; lý do và tệp:dòng ở 3.3.3 và
  B2-19; (2) `ledger_model.py` theo đúng dãy gọi đó, ca rút nhiều báo (byte về ở báo giữa) và đột biến "giữ kết quả
  của báo cuối" (PP-50); (3) ca cửa sổ đứng yên không tự quyết khung: E1 đi qua máy retry thật `retry_model.RE` (đủ
  chỗ, không đủ chỗ, nhiều thông báo liên tiếp, khoảng `T_MIN`, chống xin trùng) với oracle độc lập (PP-54); (4) E1
  viết ba trường hợp và chống trùng, định nghĩa `last = None` (3.4.2, khớp ADR 0015 QĐ-15, không sửa ADR), ca tất định
  và đột biến PP-51..PP-53; (5) và lớp lỗi lặp của bộ quét số: bỏ regex "số + đơn vị", quét đảo ngược mọi token số có
  ngữ cảnh khai báo, đếm và băm, kèm fuzz định dạng và hai ca hồi quy r6 (A.3 mục 6 và mục 8); (6) bảng R-E thành bảng sinh,
  kiểm nhãn duy nhất trước khi so với `ROWS`. Mục nhỏ (7): commit `f7f272c` (đã đẩy) gộp hai quyết định; không viết lại
  lịch sử đã đẩy, từ lượt này mỗi ý một commit. Q-P16 vẫn chờ chủ dự án, không chọn.
- 2026-12-22 (fix7, áp quyết định Q-P16 = (a) của chủ dự án, bình luận #195 `7916550230`, review head `8e3147d`): (1)
  Q-P16 chuyển từ câu hỏi mở sang đã quyết ở mọi nơi (đầu tệp, 3.3.3, 5 và 5.1, RP-4, 8.2 nguyên văn, 8.3, 6.7); (2)
  thiết kế hẹn bảo trì nội bộ (3.3.3) với tệp:dòng đọc bằng Strix ở `1bb95b3` (vòng lặp `platform/mod.rs`, `Renderer`,
  `Proxy`, sổ), không mục `pub` mới; (3) mô hình A.4 thêm tác nhân `Maint`, vòng lặp mô phỏng, bộ kiểm độc lập
  `check_mt`, tám ca viết tay, bộ ngẫu nhiên và chín đột biến PP-55..PP-63; `check_plan.py` kiểm ca mới bằng kỳ vọng
  riêng và ghim `T_MIN` trong nguyên văn Q-P16; (4) test pb1/pc1 qua harness có `poll` và `Proxy` thật, bất biến I-L7;
  (5) mục 8.5 mới ghi việc chưa quyết được bằng đọc mã; câu hỏi mới Q-P17 (wasm thực cần vòng lặp web chưa có).
- 2026-12-22 (fix8, đáp review Codex r7, head `fd25f24`): (1) CHẶN: callback mất device native chỉ gọi `record_lost`
  (`gpu/surface.rs:546-550`, đọc bằng Strix), không chạm sổ và không đánh thức vòng lặp, nên khi cửa sổ đứng yên không
  ai gọi `device_lost` của sổ pool ⇒ 3.3.3 quy định chủ sổ ghi nhận ở mọi mốc (lần thử, lần bảo trì trước và sau
  `poll`, `about_to_wait`) với chốt như `TextureStore::note_lost` (`gpu/textures.rs:157`), thứ tự phát hiện → trả byte
  một lần → huỷ hẹn → không xin khung; mô hình cài đúng chuỗi đó (callback chỉ đặt cờ), thêm ca đứng yên, thu nhỏ,
  callback muộn/lặp, mất device khi còn `pending_release` và đúng lúc tới hẹn, đột biến PP-64..PP-67; không mục `pub`
  mới; (2) `check_mt` kiểm I-L7 hai chiều sau mỗi `about_to_wait` (PP-68); (3) ca phần tử còn lượt retry với hạn retry
  trùng và xen kẽ hẹn bảo trì, kiểm lượt đã tiêu và khoảng cách `T_MIN` giữa hai lần thử, bộ ngẫu nhiên khởi tạo từ
  trạng thái còn lượt (PP-69, PP-70); (4) Q-P17 không tự miễn: ghi chưa quyết, merge pb1/pc1 giữ test wasm thực theo
  Q-P16 (nhánh B) tới khi chủ dự án quyết, nhánh A là khuyến nghị (đầu tệp, 5, 5.1, 6.7, 8.2). Mục nhỏ: commit
  `f7f272c` giữ nguyên (đã đẩy); lượt này mỗi ý một commit.
- 2026-12-22 (fix9, đáp review Codex r8, head `7f77d01`; r8 không còn mục chặn): (1) vòng lặp native của mô hình chỉ thức
  vì sự kiện cửa sổ, hẹn bảo trì, khung xin hay hạn retry; bản trước để GPU xong và callback muộn đánh thức nó, tức mô
  hình có cơ hội xử lý mà mã thật không có (`check_wake`, PP-71). Ca "mất device khi đứng yên, callback muộn" nay ghi nhận
  ở hẹn kế tiếp thay vì lúc callback muộn; thêm ca thu nhỏ đánh thức vòng lặp trước hẹn; (2) PP-64 cũ tắt cả hai lần đọc
  cờ cùng lúc: tách thành bỏ đọc sau `poll` (PP-64) và bỏ đọc trước `poll` (PP-72), thêm oracle `check_order` cho thứ tự và
  số lần `poll` sau khi cờ đã bật; (3) `-B` cho mọi lệnh Python, kiểm không sinh `__pycache__`; (4) tiêu đề 6.5 ghi số dòng
  PP thật, đếm từ bảng, bỏ cụm miễn. Mục nhỏ (5): `f7f272c` và `ab2676f` gộp nhiều ý, đã đẩy nên giữ nguyên; lượt này mỗi
  ý một commit, số đếm ngữ cảnh đăng ký lại ở commit cuối. Q-P17 vẫn chưa quyết.
- 2026-12-22 (fix10, áp quyết định Q-P17 = A của chủ dự án, bình luận #195 `7932811648`, review head `7f77d012`): Q-P17
  chuyển từ điểm còn chờ sang đã quyết ở mọi nơi (đầu tệp, 3.3.3, 5 và 5.1, 6.5, 6.7, mục 7, RP-4, 8.2 nguyên văn, 8.3,
  8.5); gỡ chặn merge pb1/pc1 với điều kiện native đạt và hai lệnh `cargo check` wasm32 xanh; test trình duyệt WebGPU
  thật thành cổng nghiệm thu WP (issue #204), chưa chạy, không miễn, không ghi PASS. Hai câu ghi trạng thái cũ ở fix8 và
  fix9 giữ nguyên vì là lịch sử. Không đổi thiết kế, mô hình hay phạm vi E-W1.
- 2026-12-24 (pa1, nhánh `feat/layer-pure-steps`, làm trước PR #379): điều kiện vào đạt, WP-LAYER b3 đã có trong `main`.
  - **Đã làm:** `alias::assign` (chưa có bộ vẽ gọi), `FramePlan::spans` (`validate` dùng chung), `declare` nhận hai target cùng
    ô, `validate` kiểm khoảng sống của chúng.
  - **Đổi nhãn luật:** kế hoạch gọi luật mới là K14, nhưng ADR 0020 đã dùng K14 cho depth. Luật mới là **K15**
    `AliasOverlap`, chạy sau K10; hai test đổi tên theo.
  - **Kiểm:** 10.000 cây ngẫu nhiên và 10.000 bộ khoảng ngẫu nhiên đạt số ô ít nhất; 8.123 cây dùng ít byte hơn. Ba cảnh S20,
    S20 gốc 4 mẫu, S10x2 ra đúng số A1 của bảng ở mục 2. Bản Rust dùng bộ sinh số khác Python, nên chỉ ba cảnh cố định
    khớp từng số với A.1; tỉ lệ trung bình của cây ngẫu nhiên không so.
  - **Để lại cho pa2a:** sửa chú thích "hay ô đã khai" ở `gpu/draw.rs` (`msaa_attachments`), vì PR #379 đang sửa tệp đó;
    `declare` nhận `ClaimId` cũng thuộc pa2a.
- 2026-12-24 (pc0, nhánh `feat/layer-pure-steps-2`, làm trước khi b9 merge):
  - **Vì sao không chờ b9:** `RetryBook` chỉ dùng hằng số, `LayerOrdinal` và hàm khoảng chờ của `gpu/retry.rs`, đã có cùng
    nhánh. Nó không cần bộ vẽ, bản ghi khung hay vòng lặp. pc1 vẫn chờ b9.
  - **Đã làm:** `gpu/retry/book.rs` (tệp con của `gpu/retry.rs`), đủ mọi dòng của bảng R-E, gồm K0M và E1. Các ca cố định
    của A.2 ra đúng thời điểm và đúng phần tử.
  - **Bộ ngẫu nhiên:** so với cài đặt thứ hai viết theo bảng. Lượt thường chạy một phần; đủ số chuỗi của kế hoạch là test
    `retry_book_random_full` (`#[ignore]`).
  - **Thêm so với kế hoạch:** nhiều mục cùng danh tính (`LayerOrdinal::OVERFLOW`) gộp thành một, lấy chi phí nhỏ nhất, và
    quá lớn chỉ khi mọi mục đều quá lớn.
- 2026-12-25 (pb1, nhánh `feat/pool-ledger-pb1`, làm trước PR #379):
  - **Bước nào cần #379:** không bước nào của phần B cần (pb1, rồi pb2, rồi pb4). Cần bộ vẽ lớp: pa0, pa2a và mọi bước pa sau
    nó, pc1 và mọi bước pc sau nó.
  - **Đã làm:** `gpu/targets/shadow.rs` (sổ bóng, chủ duy nhất của hạn mức mềm), `gpu/targets/progress.rs` (tiến độ GPU, mất
    device, hẹn), `platform/maintenance.rs` (chỗ vòng lặp gọi hẹn). Byte chờ GPU chưa tính vào trần nào (pb2).
  - **Ô tiến độ:** dùng lại `SubmitMarks` của kho texture thay cho danh sách báo kèm thế hệ. Mỗi thế hệ device một ô, mất
    device thì đổi ô, nên báo muộn ghi vào ô không ai đọc. Ô chỉ giữ mốc lớn nhất nên một lượt rút là một lần bảo trì.
  - **`poll` của hẹn:** đi qua `poll_checked`, vì wgpu 31 panic khi driver báo mất device trong `poll` (issue #250, #266). Ứng
    dụng build `panic = "abort"` vẫn sập nếu điều đó xảy ra đúng lúc hẹn chạy. Đầu khung vẫn không `poll` (W-7), khác câu
    "sau `poll(PollType::Poll)` không chặn" ở 3.3.3.
  - **Vòng lặp riêng của Windows** (kéo, đổi cỡ, menu) có sau khi viết kế hoạch: hẹn cũng vào chuông `arm_alarm`.
  - **Web:** không hẹn, không `poll`. Callback GPU xong đặt một bit nội bộ của `Proxy`; `about_to_wait` bảo đảm còn byte chờ thì
    đã có callback. Chỉ biên dịch, chưa chạy trên trình duyệt (#204).
  - **Loại của depth:** kế hoạch viết trước `TargetKind::Depth`. Depth vào `MsaaAttachment`, vì cũng chỉ là attachment mà mỗi
    pass xoá rồi bỏ.
  - **Tổng byte tràn `u64`:** sổ không ghi được ô thì ô vẫn sống, nhưng không giữ lại trong cache (như trước, khi hạn mức từ
    chối nó).
  - **Đột biến:** `changes/WP-LAYER-POOL-pb1/mut.py`. Không có PP-58 và PP-67 (xin khung sau bảo trì, thuộc pc1), và bản "sổ
    không tự kiểm" của PP-46 (thứ tự nằm gọn trong `end_frame`).
  - **Còn nợ trước khi nghiệm thu #179:** đo N-L2 và N-L3 trên home1 lúc máy rảnh; cổng trình duyệt #204.

## Phụ lục A. Mô hình Python (tệp trong `changes/WP-LAYER-POOL-model/`, chạy trên home1)

### A.1 `pool_model.py`: đỉnh bộ nhớ theo thuật toán (#174)

Lệnh: `python3 -I -B -X utf8 changes/WP-LAYER-POOL-model/pool_model.py` (seed `20261220`; thời gian và phiên bản Python ở
A.3). Nội dung: cây nút có target; thứ tự `single` (hôm nay) và `split` (3.2.3, không tách cha 4 mẫu); `now` = Σ ô hôm nay
(mọi ô pin tới cuối khung, attachment một mỗi cỡ); `span` = đỉnh khoảng sống (như `Lifetimes`); `exact` = quét tuyến tính
khoá đầy đủ; `larger` = "ô to hơn" (Q-P10, hoãn); `chain` = Σ trên đường gốc→lá nặng nhất (tiêu chí cũ của C-L1).
`check_assignment` là oracle độc lập: mỗi target đúng một ô (số phần tử gán = số target, chỉ số ô trong phạm vi), ô có
đúng khoá (`exact`) hoặc chứa được target (`larger`), khoảng sống rời trên mỗi ô, `exact` thì số ô mỗi khoá = độ chồng lớn
nhất; ba dòng "oracle bắt …" là ca gán sai có chủ đích (sai khoá: oracle r1 cho qua; gán thiếu: oracle r2 cho qua ở
`larger`, Codex r3; chỉ số ô ngoài phạm vi), mỗi ca phải bị cả hai chế độ bắt. S8 là cảnh đo GPU của N-P6 (≤ 16 pass khi
tách). "khung 2, pha 1": byte pool giữ ở đầu và cuối pha 1 của khung thứ hai cùng cảnh (P-C12). Mọi ca `assert
span ≤ exact ≤ now`. Kết quả (nguyên văn):

```
S20 single: passes 21, now 21600000, span 21600000, exact 21600000, larger 21600000, chain 1080000
S20 split: passes 40, now 21600000, span 1080000, exact 1080000, larger 1080000, chain 1080000
S20 gốc 4 mẫu single: passes 21, now 54777600, span 54777600, exact 54777600, larger 54777600, chain 1080000
S20 gốc 4 mẫu split: passes 21, now 54777600, span 54777600, exact 54777600, larger 54777600, chain 1080000
S10x2 single: passes 21, now 6000000, span 4920000, exact 4920000, larger 4920000, chain 600000
S10x2 split: passes 30, now 6000000, span 600000, exact 600000, larger 600000, chain 600000
S8 single: passes 9, now 8640000, span 8640000, exact 8640000, larger 8640000, chain 1080000
S8 split: passes 16, now 8640000, span 1080000, exact 1080000, larger 1080000, chain 1080000
attachment gốc 4 mẫu 1920x1080: 33177600
S20 single khung 2, pha 1: một-một đầu 21600000 cuối 21600000; A1 đầu 21600000 cuối 21600000
S20 split khung 2, pha 1: một-một đầu 21600000 cuối 21600000; A1 đầu 1080000 cuối 21600000
S10x2 single khung 2, pha 1: một-một đầu 6000000 cuối 6000000; A1 đầu 4920000 cuối 6000000
S10x2 split khung 2, pha 1: một-một đầu 6000000 cuối 6000000; A1 đầu 600000 cuối 6000000
oracle bắt gán sai khoá: exact, larger
oracle bắt gán thiếu: exact, larger
oracle bắt chỉ số ô ngoài phạm vi: exact, larger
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

Đọc: (1) S20 không tách: 0 % (P-C1). (2) `chain` = byte của kế hoạch tách ở cả ba cảnh cố định. (3) Khoá đầy đủ làm mất
phần lớn lợi của khoảng sống ở cây cỡ ngẫu nhiên (`split_span` 0,511 so `split_exact` 0,775).

### A.2 `retry_model.py`: lịch theo phần tử (#178)

Lệnh: `python3 -I -B -X utf8 changes/WP-LAYER-POOL-model/retry_model.py [--jobs J]` (`--jobs` chỉ chia seed cho nhiều tiến
trình, mặc định 8; tổng không phụ thuộc số tiến trình; `--fixed-only` bỏ bộ ngẫu nhiên). 100.000 chuỗi × 60 sự kiện (khung
bước 1/7/16/17/33/30.000 ms hoặc nhảy tới hạn đánh thức ±7 ms, 8 % thế hệ tăng, 2 % mất device, 5 % khung không kết quả,
5 % khung ẩn, tập thiếu ngẫu nhiên trên 4, 8 hoặc 80 phần tử với xác suất 0,3, hoặc 80 phần tử với xác suất 0,9 để nhóm
`OVERFLOW` thường có mặt và phần tử thường chuyển nhóm; 10 % phần tử `TooLarge`, đổi khi thế hệ tăng; chi phí 50/150 so
`headroom` chọn lại khi thế hệ tăng và ở 5 % bước khung không đổi thế hệ, trong {49, 50, 51, 100, 149, 150, 151, 200}:
thấp hơn 1, bằng và cao hơn 1 so mỗi mức chi phí, nên P2 đang chờ có lúc gặp `headroom` mới; Codex r5). `assert` sau mọi sự kiện: I-R1 (gồm `d = None` ⇔ hết lượt hoặc `TooLarge`), I-R2 (mỗi lần thử cách lần
trước ≥ 500 ms), I-R3 (mỗi khoá ≤ 6 lần thử theo hạn trong một đợt của khoá **và** mỗi phần tử ≤ 6 trong một đợt của phần
tử, kể cả qua nhóm `OVERFLOW` và khi chuyển nhóm), I-R4 (sau mọi khung, hiện và ẩn), I-R8 (khoá `TooLarge` không thử theo
hạn); cuối cùng `assert` mọi dòng R-E đều chạy ("phủ dòng R-E": số lần mỗi dòng, gồm K0 và K0M). Ca tất định (khung chỉ ở
hạn đánh thức, thế hệ tăng hoặc nội dung đổi; tối đa `MAX_STEPS` khung và thời gian phải tăng hẳn mỗi khung, nên hồi quy
lặp hạn đánh thức là `assert`, không treo): một phần tử (I-R5), 65 và 80 phần tử thiếu liên tục (nhóm `OVERFLOW`, I-R3), ba
ca chuyển nhóm (K0M; "N phần tử, k hết thiếu ở t ms": phần tử 0..k−1 hết thiếu ở t), `TooLarge` rồi thế hệ tăng ở
10.000 ms và kết quả đổi sang thiếu vì ngân sách (K6), kẹp hạn đánh thức (I-R4), (a) theo thành viên nhóm `OVERFLOW`
(I-R7, Q-P8-PM: 66 phần tử, 64 chi phí 50, còn lại 150, thế hệ tăng ở 1.200 ms), `headroom` đổi (I-R7, Codex r5:
tăng 100 → 150 cùng thế hệ mới thử (a) phần tử chi phí 150, đúng biên `cost_full`; giảm 100 → 49 giữ lịch một phần tử;
P2 đang chờ khi `headroom` giảm (không thử) và khi tăng tới biên (thử (a) cả hai phần tử ở `last + T_MIN`); thành viên
`OVERFLOW` chi phí 50 với `headroom` 50; `headroom` đọc lúc lập khung, không nhớ từ lúc thế hệ đổi), hai phần tử lệch pha (I-R6: `assert`
trực tiếp 12 sự kiện kỳ vọng viết từ bảng R-E, in số sự kiện và mọi id của mỗi sự kiện). E1 (Codex r6): ca
tất định qua `generation` của máy (đủ chỗ, `last = None` ⇒ ngay; thông báo thứ hai trước khi khung được lập ⇒ trùng;
chưa đủ `T_MIN` ⇒ hẹn, khung ở `last + T_MIN`; không phần tử thiếu nào vừa `headroom` ⇒ không), so với `oracle_e1` tính
độc lập từ trạng thái trước; bộ ngẫu nhiên gọi E1 ở mỗi lần thế hệ tăng và phải phủ cả bốn quyết định. Mọi khung (bộ
ngẫu nhiên và ca tất định) `assert`
I-R7 bằng `oracle_p1`: có thử hay không và damage tính độc lập từ trạng thái trước khung (`snapshot`, không gọi hàm của
mô hình); I-R3 theo khoá và theo phần tử đếm trên tập của oracle. Mỗi `assert` mang nhãn bất biến (vd. `[I-R3 phần tử]`)
để bộ đột biến kiểm đúng phép kiểm bắt (A.3). Kết quả (nguyên văn):

```
chuỗi 100000, lần thử 1565027
phủ dòng R-E P1 1565027 P2 327189 P3 3550476 K0 5442692 K0M 1902036 K1 31892587 K2 31455366 K2T 3486349 K3 14956526 K4 1987395 K5 74360804 K6 1346168 E1 479167 E2 271565 E3 119664 E4 272104
E1 (bộ ngẫu nhiên): ngay 59512, trùng 1276, hẹn 282876, không 135503
một phần tử [500, 1500, 3500, 7500, 15500, 23500]
65 phần tử: khoá 65, lần thử [500, 1500, 3500, 7500, 15500, 23500], mỗi khoá 6 lần thử theo hạn
80 phần tử: khoá 65, lần thử [500, 1500, 3500, 7500, 15500, 23500], mỗi khoá 6 lần thử theo hạn
65 phần tử, 1 hết thiếu ở 24000 ms: chuyển nhóm 1, lần thử [500, 1500, 3500, 7500, 15500, 23500], mỗi phần tử tối đa 6 lần thử theo hạn
80 phần tử, 8 hết thiếu ở 24000 ms: chuyển nhóm 8, lần thử [500, 1500, 3500, 7500, 15500, 23500], mỗi phần tử tối đa 6 lần thử theo hạn
80 phần tử, 16 hết thiếu ở 3500 ms: chuyển nhóm 16, lần thử [500, 1500, 3500, 7500, 15500, 23500], mỗi phần tử tối đa 6 lần thử theo hạn
TooLarge [10000, 10500, 11500, 13500, 17500, 25500, 33500] theo hạn {0: 6}
kẹp hạn đánh thức [500, 1200, 1700, 3700, 7700, 15700, 23700]
OVERFLOW theo thành viên: thử (a) [(1200, [64])]
headroom: tăng tới đúng biên cost_full ⇒ thử (a) [(1200, [1])]; giảm dưới cost_full ⇒ lần thử [500, 1500, 3500, 7500, 15500, 23500]; P2 chờ, headroom giảm ⇒ lần thử [500, 1500, 3500, 7500, 15500, 23500]; P2 chờ, headroom tăng tới biên ⇒ thử (a) [(1000, [0, 1])]; thành viên OVERFLOW đúng biên ⇒ thử (a) [(1200, [64])]
hai phần tử: 12 sự kiện [(500, [0]), (1500, [0]), (2000, [1]), (3000, [1]), (3500, [0]), (5000, [1]), (7500, [0]), (9000, [1]), (15500, [0]), (17000, [1]), (23500, [0]), (25000, [1])]
E1 (ca tất định): [('ngay', 100), ('trùng', 110), ('khung', 110, [0]), ('hẹn', 300, 610), ('không', 400, 610), ('khung', 610, [0]), ('ngay', 1200), ('khung', 1200, [0])]
```

Ca một phần tử là `assert` (khớp I-L10 của WP-LAYER). Kẹp hạn theo `last + T_MIN` (3.4.2) có từ lần chạy đầu (suy ra
khi viết bảng, không phải mô hình tìm ra). Chín đột biến của mô hình (gồm "K0M tắt", hành vi bản trước mà Codex r2 tìm
ra, "nhóm `OVERFLOW` bỏ qua K3", lỗi Codex r1b, hai đột biến của Codex r3: "nhóm `OVERFLOW` xét `headroom` bằng chi
phí lớn nhất", "lịch sai" của ca hai phần tử, và hai đột biến "thành viên đến hạn sai" của Codex r4) chạy trong `check_plan.py` ở chế độ `--fixed-only`, mỗi đột biến phải bị
đúng phép kiểm bắt (A.3).

### A.3 `check_plan.py`: đối chiếu số của kế hoạch

Lệnh (từ gốc repo): `python3 -I -B -X utf8 changes/WP-LAYER-POOL-model/check_plan.py` (`--saved DIR`: đọc `DIR/pool.txt`,
`DIR/retry.txt`, `DIR/ledger.txt` thay vì chạy ba mô hình; chỉ để thử nhanh, không phải lượt kiểm hợp lệ). Chạy lại ba
mô hình (timeout tiến trình con: 900 s, 1.800 s, 600 s; quá ⇒ mã thoát 1), in đầu ra, rồi kiểm. Thiết kế lại ở lượt r4
sau ba vòng cùng một lớp lỗi của chính bộ kiểm (r2: `w in text`; r3: đột biến tính mọi mã thoát ≠ 0; r4: số ghim so
**chuỗi con**, nên `N_RETRY_MAX = 6` đổi thành `60` vẫn qua):

1. **Khối nguyên văn.** A.1, A.2 và A.4 trùng từng dòng đầu ra; mọi dòng đầu ra khớp đúng một mẫu của bộ phân tích
   (không bỏ sót dòng; danh sách sự kiện "hai phần tử" đọc bằng `ast.literal_eval` với mọi id); khối thiếu (tiêu đề hay
   rào mã bị xoá) là một lệch có báo lỗi, không ném ngoại lệ.
2. **Bảng sinh.** Bảng mà mọi ô số là số tính được do hàm `gen_*` của `check_plan.py` sinh từ đầu ra mô hình, đặt giữa
   `<!-- model:table TÊN -->` … `<!-- /model:table -->`; phép kiểm so **toàn bộ** văn bản khối (đầu bảng, mọi hàng, mọi
   cột), không ghim từng ô. Năm bảng: `scenes` (mục 2, A.1), `texture_budget` và `q_p15` (3.3.4, A.4), `qc` (6.8, A.4),
   `re` (bảng R-E của 3.4.2, sinh từ `RE_TABLE` của `retry_model.py`; Codex r6: nhãn phải duy nhất, kiểm trước khi so
   danh sách nhãn với `ROWS`, vì so tập nhãn của r5 để hai dòng P1 lọt qua).
   Khối lạ,
   thiếu, trùng, dấu mở/đóng lệch cặp đều đỏ. Sửa bảng sinh: sửa hàm `gen_*` hoặc mô hình, rồi chép lại khối, không sửa
   tay.
3. **Quét bảng viết tay.** Mọi bảng markdown khác (ngoài khối mã, ngoài bảng sinh) có chữ số phải nằm trong
   `TABLE_EXEMPT` kèm lý do (bảng văn xuôi: số là tên mục, tệp:dòng, tên bước, câu nguyên văn); không thì đỏ. Ô thuần số
   trong bảng miễn là đỏ (trừ mẫu được phép của bảng, `TABLE_ALLOW`: số mục), miễn không còn khớp bảng nào là đỏ. Miễn
   bảng **không** che token số trong ô (mục 8; Codex r5: N-R2 `≥ 500 ms` từng lọt qua nhờ miễn cả bảng 7).
4. **Số ghim trong văn xuôi** (đoạn, hoặc ô của bảng miễn): neo bằng tiền tố đoạn hoặc nhãn hàng + tiêu đề cột (P-C1,
   P-C3, P-C4, P-C9, P-C12, pa2b, pa3b, N-P1, N-P2, N-P6, N-R1, Q-P1, Q-P10; Q-L1, 3.2.2, 3.2.4, "Kiểm của B2", điều kiện
   (a) của nhóm `OVERFLOW`, "Đọc" của A.1, I-R3, I-R5, giá của lịch, 3.4.3, kịch bản QC 6.8, hằng số
   `T_MIN`/`N_RETRY_MAX`/`SEEN_MAX`; Codex r5: N-R2 và mọi chỗ nêu khoảng cách tối thiểu ghim vào `T_MIN` của mô hình,
   "≤ 2 khung thử mỗi giây" vào `1000 / T_MIN`, số lượt (Q-P6-PM nguyên văn, 3.4.1, 8.3) vào `N_MAX`, cửa sổ N-R1 vào
   `static(until=…)`, trần `T(k)` vào `deadline` của mô hình, timeout vào `TIMEOUT`/`MUTANT_TIMEOUT`); mẫu câu chứa số xuất hiện **đúng một lần** trong ô/đoạn; và mỗi giá trị là **token
   nguyên vẹn** (`token_ok`): ký tự kề hai bên không là chữ số, chữ cái, `_`, cũng không là dấu `.`/`,` nối tiếp chữ số
   (dấu chấm nghìn, dấu phẩy thập phân), nên `6` trong `60`, `16`, `6.5` hay `6,5` đều đỏ.
5. **Hằng số và phủ.** `MAX_TIMED_PASSES` (`gpu/frame_timer.rs`) và `RETRY_AFTER_FRAMES` (`gpu/retained/policy.rs`) khớp
   số kế hoạch dẫn, cảnh đo S8 tách ≤ `MAX_TIMED_PASSES`; ba ca âm của oracle `pool_model.py` đều bị cả hai chế độ bắt;
   ca Codex r3 của A.4, bốn ca Q-P15 = (a) và ca bảo trì, phủ trạng thái của sổ và kịch bản QC (N ≥ 6, vào ≥ 2, ra ≥ 2) đúng; tập dòng
   bảng R-E = `ROWS` của mô hình = nhãn của dòng "phủ dòng R-E", mỗi dòng > 0. E1 (Codex r6): bốn ca rút nhiều báo của
   A.4 cho đúng byte trả, đúng quyết định của máy retry và đúng số khung; ca E1 tất định của A.2 đúng; bộ ngẫu nhiên A.2
   phủ cả bốn quyết định E1 (ngay, trùng, hẹn, không). Hẹn bảo trì (Q-P16 = (a)): mười sáu ca của A.4 khớp kỳ vọng viết tay
   riêng trong check_plan.py (mốc bảo trì, byte, E1, khung, mốc và nơi ghi nhận mất device, mốc và loại lần thử, lượt
   retry trước/sau), mốc native cách nhau ≥ `T_MIN` (tính lại từ đầu ra), bộ ngẫu nhiên phủ mọi trạng thái (trừ E1
   khác `ngay`/`không` và mất device ghi nhận ở lần thử), gồm còn lượt retry, hạn trùng, bảo trì xen kẽ, mất device ở
   bảo trì và ở `about_to_wait`, callback lặp (Codex r7).
6. **Đột biến tự động** trên bản sao tài liệu trong bộ nhớ, ba loại: nối thêm một chữ số (`6` → `60`), đổi một chữ số,
   bỏ một chữ số, ở **mọi** vị trí của sáu nhóm: số ghim, số viết sẵn trong mẫu ghim, ô có chữ số của bảng sinh, số cuối
   mỗi dòng của khối nguyên văn, token của cụm miễn, token thuộc ngữ cảnh (mục 8; bắt nhờ dấu băm). Mỗi đột biến phải
   đỏ, báo số bị bắt theo nhóm và loại. Ca hồi quy: Codex r4 (`N_RETRY_MAX = 6` → `60`; in kèm kết quả
   của phép so chuỗi con cũ, phải "xanh" để chứng tỏ ca tái hiện đúng lỗi), Codex r2 (ô "Hôm nay" của S20 thành 999), xoá
   tiêu đề A.1, thêm một bảng số viết tay không miễn, xoá dấu đóng của một bảng sinh, Codex r5 (N-R2 `≥ 500 ms` →
   `5000 ms`; in kèm kết quả của bộ kiểm r4, không quét và không ghim N-R2, phải "xanh"), Codex r6 (chèn câu có số dạng
   hai dấu cách trước đơn vị, giá trị đúng và giá trị sai, và câu có hằng âm; in kèm "bộ quét r5: không thấy" để chứng
   tỏ ca tái hiện đúng lỗ; hằng âm thay đúng chỗ ghim; hai dòng P1 trong bảng R-E, in kèm kết quả của phép so tập nhãn
   cũ, phải "xanh"), một số mục mới không khai báo, một số mới không giải trình, một chuỗi miễn không còn khớp: mỗi ca
   phải đỏ đúng loại lỗi.
7. **Đột biến mô hình.** Mười lăm đột biến của `retry_model.py` (chạy `--fixed-only`; gồm ba đột biến E1: bỏ `T_MIN`, xin
   khung khi không đủ chỗ, xin trùng) và bốn mươi ba của `ledger_model.py`
   (mỗi nơi đọc B2, "bỏ bão hoà" của `texture_budget`, ba đột biến QC, Q-P15 (b) đã loại, hai đột biến thế hệ device, hai
   đột biến pin của lần thử bị bỏ, một đột biến cửa sổ đứng yên, lượt rút giữ kết quả bảo trì của báo cuối, ca kiểm tự
   quyết khung E1, chín đột biến hẹn bảo trì của Q-P16: bỏ nhịp `T_MIN`, báo lặp hay muộn tính trả byte lần hai, callback
   muộn ghi thế hệ hiện tại, tự render, không huỷ khi đóng cửa sổ, trừ pending sớm, hẹn khi hết byte chờ, wasm không gộp,
   wasm hẹn `poll`; các đột biến của Codex r7: không chốt ghi nhận, quyết hẹn trước khi
   ghi nhận, xin khung sau mất, bỏ đặt hẹn khi còn byte chờ, bảo trì tiêu lượt retry, lần thử bỏ `T_MIN`; Codex r8:
   GPU xong đánh thức vòng lặp native, bảo trì bỏ đọc cờ mất device trước `poll`, bỏ đọc cờ sau `poll`, mỗi đột biến đọc
   cờ chạy cả khi oracle thứ tự bật lẫn tắt), sửa mã trong bộ nhớ, chạy qua stdin, timeout 120 s.
   Một đột biến mô hình chỉ được tính **bị bắt** khi tiến trình con kết thúc bằng `AssertionError` mang đúng nhãn của
   bất biến mà đột biến nhắm tới (vd. `[I-R7 damage]`, `[B2 texture_budget]`); lỗi khác (`SyntaxError`, `NameError`, lỗi
   khởi động) là "không hợp lệ", nhãn khác là "bắt sai phép kiểm", treo là "sống": cả ba đều làm `check_plan` đỏ (Codex
   r3). Tự kiểm bộ phân loại: mỗi mô hình có hai đột biến hỏng cú pháp/tên phải được phân loại "không hợp lệ", và đầu ra
   của đột biến đầu với nhãn sai phải là "bắt sai phép kiểm".
8. **Quét đảo ngược mọi token số** (Codex r6; thay bộ quét "số + đơn vị" của r5, vốn bỏ sót số viết với hai dấu cách
   trước đơn vị hay hằng có dấu âm). Token hoá **toàn** văn bản kế hoạch trừ bảng sinh và ba khối nguyên văn (đã so toàn
   văn): mọi dãy chữ số (chữ số Unicode, chữ số mũ/chỉ số), kèm dấu `+`/`-`/`−` đứng trước, dấu nghìn/thập phân `.`, `,`,
   NBSP, khoảng trắng hẹp giữa hai chữ số, phần mũ khoa học và luỹ thừa; số La Mã không tính. **Không
   có danh sách đơn vị**: mỗi token phải được giải trình bằng một trong ba cách, nếu không ⇒ đỏ: (i) nằm trong chỗ khớp
   của một số ghim (mục 4); (ii) nằm trong cụm của `NUM_EXEMPT` (cụm, số chỗ, lý do: trích nguyên văn, định nghĩa ca,
   tham số bộ ngẫu nhiên, ngân sách đăng ký trước, bản ghi lượt chạy); cụm không còn che số nào hay che ở số chỗ khác số
   ghi kèm ⇒ đỏ; (iii) thuộc một **ngữ cảnh** khai báo ở `CONTEXTS` với bộ nhận dạng rõ (ngày giờ, mã commit, tệp:dòng,
   số tài liệu, định danh có chữ số như `PP-40`/`B2-9`/`I-L6`/`S20`, số mục/phiên bản/tiêu đề, số thứ tự liệt kê). Mỗi
   ngữ cảnh khai báo trong `CONTEXT_COUNT` **số token và dấu băm** của dãy token theo thứ tự: thêm, bớt hay đổi giá trị
   một token ngữ cảnh mà không sửa khai báo ⇒ đỏ. `--scan-report` in từng token theo nhóm để xem lại trước khi chép số
   và dấu mới. **Fuzz định dạng**: ở mọi số ghim, mọi biến thể in ấn (hai dấu cách, NBSP, dính đơn vị, dấu âm, dấu trừ
   Unicode, dấu cộng, chữ số toàn chiều rộng, khoa học, nghìn bằng khoảng trắng hẹp/dấu phẩy, đổi `ms`↔`s`, thập phân
   dấu chấm) phải đỏ, cả biến thể đổi giá trị lẫn giữ giá trị (mẫu ghim so nguyên văn; khoảng trắng giữ giá trị chỉ
   xét khi chữ, tức đơn vị, theo sau: trước `|` cuối ô hay dấu ngoặc thì Markdown hiện như cũ; biến thể không đổi văn bản
   bị bỏ); và câu mới chứa số (năm giá trị,
   mọi biến thể, hai mẫu câu) chèn ở bốn loại chỗ (văn xuôi, ô bảng viết tay, tiêu đề, gạch đầu dòng) phải đỏ.
9. **Không ghi tệp** (Codex r8). Lệnh trong tài liệu và mọi tiến trình Python con của `check_plan.py` chạy với `-B`;
   `ledger_model.py` còn đặt `sys.dont_write_bytecode` trước khi nhập `retry_model`. `check_plan.py` chụp danh sách tệp
   trong `__pycache__` của thư mục mô hình lúc bắt đầu và so lại sau khi mọi mô hình và đột biến chạy xong: tệp mới hay
   tệp đổi là đỏ; lệnh Python trong kế hoạch hay trong tệp mô hình thiếu `-B` cũng đỏ.
10. **Số dòng của kit đột biến** (Codex r8). Số ở tiêu đề 6.5 là số ghim, bằng số dòng PP đếm trực tiếp trong bảng; nhãn PP
    phải liên tục từ đầu, không trùng, không thiếu; mọi nhãn PP mà đột biến mô hình nêu phải có dòng trong bảng. Ca hồi
    quy: thêm một dòng PP mà không sửa tiêu đề ⇒ đỏ.

Lệch, đột biến sống hay ca hồi quy xanh ⇒ mã thoát 1. Thêm số "tính" mới vào kế hoạch: bảng số ⇒ bảng sinh mới (hàm
`gen_*` + khối có dấu); số trong văn xuôi ⇒ dòng mới trong `pins`.

Kết quả trên home1 (`remote-check.sh`, Python 3.10.12), lượt r4 kết thúc 2026-12-21 10:38 UTC, một lượt gate tuần tự
(`set -o pipefail`): cổng của repo (không đổi mã Rust) `cargo fmt --check`, `cargo clippy --workspace --all-targets
--locked -- -D warnings`, `cargo doc --workspace --no-deps --locked` với `RUSTDOCFLAGS="-D warnings"`, `cargo test
--workspace --locked -- --skip offscreen_` (37 dòng `test result: ok`, không dòng `FAILED`/`panicked`/`error`),
`check_boundaries.py` ("Ranh giới kiến trúc: OK"), `unittest` của `tools/` (307 test, OK), `generate_codemap.py --check`
(khớp); rồi `check_plan.py` chạy đủ (không `--saved`) trên ảnh `changes/` của **từng** commit trong năm commit của lượt
r4 (`git archive`), cả năm mã thoát 0 (`check_plan: 63 … 78 phép kiểm, 88 … 115 số ghim, 0 lệch`; số giảm ở commit
sinh bảng vì số của bảng cảnh chuyển từ số ghim sang bảng sinh). Ở commit cuối có mô hình (trước đoạn này; đoạn này
không chứa số ghim): `pool_model.py` mã thoát 0 (18 s), `retry_model.py` mã thoát 0 (102 s), `ledger_model.py` mã thoát 0
(26 s); dòng nguyên văn `đột biến mô hình retry (--fixed-only): 9/9 bị bắt đúng phép kiểm`, `đột biến không hợp lệ phân
loại đúng: 2/2`, `đột biến mô hình sổ (mỗi nơi đọc B2 + QC): 15/15 bị bắt đúng phép kiểm` (gồm `texture_budget bỏ bão
hoà` đỏ ở `[B2 texture_budget]` và `phép nhận chỗ của lớp bỏ vế R` đỏ ở `[QC trần cứng]`), `đột biến không hợp lệ (mô
hình sổ) phân loại đúng: 2/2`, `check_plan: 63 phép kiểm, 88 số ghim, 0 lệch`, `ALL_SNAPSHOTS_OK`, `REMOTE_EXIT=0`.
Dòng đột biến theo loại (số ghim, ô bảng sinh, khối nguyên văn: nối/đổi/bỏ đều bị bắt hết) và năm ca hồi quy (gồm r4
`N_RETRY_MAX = 60`) đều đỏ nằm trước 20 dòng cuối nên gate không in; chúng được xác nhận bằng `check_plan.py --saved` cục
bộ trên cùng mã. Sau khi viết đoạn này, `check_plan.py --saved` cục bộ trên đầu ra đã lưu và tệp cuối: 0 lệch (phần đối
chiếu văn bản và đột biến; mô hình không chạy lại).

Lượt r5: cổng chạy một lần trên commit cuối của lượt (chính commit chứa đoạn này), cùng lệnh như trên cộng
`check_plan.py` chạy đủ ba mô hình; kết quả nguyên văn (gồm dòng `REMOTE_EXIT=`) ở báo cáo của lượt, không chép vào tệp
này để không phải thêm commit sau cổng.

### A.4 `ledger_model.py`: sổ của pool, mọi nơi đọc byte, QC nhiều khung (#179, Q-P13)

Lệnh: `python3 -I -B -X utf8 changes/WP-LAYER-POOL-model/ledger_model.py` (seed `20261221`). Nội dung: pool cùng sổ của pb2
(bộ đếm cộng dồn `held`, `reserved`, `pending_release`, phần của `R`) và mỗi nơi đọc B2-1..B2-9 của bảng B2 viết theo
công thức mới, với đúng phép số học của mã (`saturating_add`/`saturating_sub`/`checked_sub`, bảng B2); oracle tính lại
từ mảng ô, không qua bộ đếm và không gọi hàm số học của mô hình (`u64` bão hoà viết `max(0, …)`). Ca Codex r4: sáu dòng
`texture_budget` đầu khối, kỳ vọng viết tay từ `gpu/context.rs:739` (ngân sách lớn hơn, bằng, thấp hơn cố định + pool ⇒
`max − phần giữ`, 0, 0). Ca Codex r3 (1): ô tạm rảnh của khung trước, GPU chưa xong,
ngân sách = phần ngoài pool + `R`: `hard_fits` của `R` sau `evict_idle` sai (công thức hôm nay cho đúng: lỗi), đúng sau
`complete_up_to`. Ca Codex r3 (2): `R` vừa tạo (`Pending(HeldGrant)`): `scene` gồm phần dành trước, `held_without_scene`
bằng nhau trước và sau `commit`. Ca Codex r5 (thế hệ device, B2-18): ô sống của device cũ thả sau mất device ⇒
`pending_release` 0; callback muộn của device cũ (submit 5) sau mất device ⇒ ô của device mới vẫn chờ, chỉ báo của device
mới trả byte. Ca Codex r5 (I-L4): lần thử bị bỏ khi ô lớp và `R` vừa tạo còn pin ⇒ nhả pin trước, hai ô `Pending` sang
Releasing, không ô nào bị pin, kiểm ngay sau `abandon` (trước `end_frame`). Ca Codex r5 (cửa sổ đứng yên, 3.3.3,
Q-P16): GPU xong khi không có khung; callback chỉ chạy trong `poll`/`submit` và chỉ ghi ô tiến độ; không đánh thức ⇒ byte
vẫn tính, 0 khung; hẹn bảo trì nội bộ ⇒ `poll`, rút ô, bảo trì trả byte, máy retry thật (`retry_model.RE`) quyết định E1 và xin
đúng một khung, lớp được nhận (Codex r6: ca kiểm không tự đếm khung). Ca Codex r6 (rút nhiều báo, B2-19): hai ô
Releasing chờ hai submit khác nhau; lượt rút đầu nhận ba báo, byte về ở báo giữa; lượt rút sau nhận một báo; byte trả
của mỗi lượt = Σ cỡ ô rời sổ (oracle từ mảng ô), E1 qua máy retry ở bốn tổ hợp ngân sách và khoảng cách (đủ chỗ ⇒
ngay rồi trùng; lượt đầu chưa đủ chỗ ⇒ không rồi ngay; không lớp nào vừa ⇒ không, không; chưa đủ `T_MIN` ⇒ hẹn, hẹn,
khung ở hạn). Bộ ngẫu nhiên 3.000 chuỗi × 60 thao tác (cấp ô, `ensure_scene`, `evict_idle` kể cả trước
`commit`, thả `R`, kết thúc lần thử, lần thử bị bỏ trước kết quả scope, GPU xong tới một submit, mất device, callback
muộn của device cũ, GPU xong / `poll` / rút ô tiến độ từng bước, byte trả của mỗi lượt rút so với Σ cỡ ô rời sổ `[E1 byte trả]`, bảo trì): sau
**mỗi** thao tác (kể cả từng bước của "kết thúc lần thử", và ngay sau `abandon`, trước `end_frame`) `assert` I-L4 (từ mảng
ô), I-L3 (tính từ nhật ký ô vào releasing và báo hoàn tất đã nhận, không qua `gpu_done` của mô hình),
I-L6 và mọi nơi đọc, phép dự đoán so với thả thật trên bản sao, `texture_budget`/`hard_fits` ở
chín mức ngân sách; cuối cùng `assert` mỗi loại trạng thái được phủ (> 0), gồm lần kiểm ở ngân sách không vượt phần
cố định + pool. Q-P15 = (a) (3.3.4): bốn ca GPU chưa xong/đã xong × ngân sách đúng bằng/thiếu 1 B, kỳ vọng viết tay
(`Q_P15_CASES`), B2-9 và I-L6 trước và sau quyết định, và ca `R` bỏ vì hạn mức rồi bảo trì trả byte. QC nhiều khung: 6.8
(`R` thật trong sổ, luật thả `R` của Q-P15 = (a), một dòng mỗi khung; phương án (b) đã loại, chỉ còn là đột biến). Hẹn
bảo trì nội bộ (Q-P16 = (a), 3.3.3, I-L7): tác nhân `Maint` trong vòng lặp mô phỏng `run_loop` (đồng hồ ảo; native
thức ở sự kiện cửa sổ, hẹn bảo trì, khung xin hoặc hạn đánh thức của máy retry khi cửa sổ hiện; GPU xong, callback muộn
và mất device không đánh thức, chỉ được thấy ở lần thức kế tiếp, `check_wake`, Codex r8; wasm thức thêm ở callback của
trình duyệt qua tín hiệu proxy), sau mỗi lần thức
`check_all` và bộ kiểm độc lập `check_mt` (nhịp `T_MIN` và số lần ≤ thời gian / `T_MIN`, huỷ hẹn khi đóng cửa sổ, mất
device hay hết byte chờ, wasm không hẹn và gộp tín hiệu, E1 chỉ khi bảo trì trả byte, số khung bảo trì xin = số E1
`ngay`, không ô nào rời sổ trước "sự thật GPU"; Codex r7: I-L7 hai chiều sau mỗi `about_to_wait`, mất device ghi nhận
ở lần thức kế tiếp của chủ sổ và gọi `device_lost` của sổ đúng một lần, không khung xin sau đó, lượt retry đã tiêu chỉ
tăng ở lần thử theo hạn và hai lần thử cách nhau ≥ `T_MIN`). Callback mất device của mô hình chỉ đặt cờ (`Health`),
chạy ngay hoặc trong `poll` kế tiếp; chủ sổ đọc cờ ở lần thử, lần bảo trì trước và sau `poll`, `about_to_wait`.
Oracle `check_order` (Codex r8) đọc nhật ký ghi ở chính lần đọc cờ và chính `poll`: mỗi lần bảo trì native khi cờ chưa bật
là đúng "đọc cờ, `poll`, đọc cờ", khi cờ đã bật thì chỉ đọc cờ; số lần `poll` bắt đầu sau khi cờ đã bật là 0 ở mọi chuỗi;
bộ ngẫu nhiên phải phủ cả hai đường (cờ thấy trước `poll`, cờ bật trong `poll`). Mười
sáu ca viết tay (`MT_CASES`; check_plan.py có bản kỳ vọng riêng): đứng yên với GPU xong sau vài hẹn, thu nhỏ rồi hiện
lại, không phần tử thiếu, thiếu `headroom`, đóng cửa sổ, mất device với callback trong `poll` rồi callback muộn, wasm
với callback lặp (gộp), wasm đổi device với callback muộn của device cũ; Codex r7: mất device khi đứng yên với
callback ngay rồi callback muộn, thu nhỏ rồi mất device, mất device đúng lúc tới hẹn, wasm mất device với callback lặp,
phần tử còn lượt retry với hạn retry trùng hẹn bảo trì, xen kẽ, và mất device ngay trước hạn retry; Codex r8:
mất device khi đứng yên chỉ được ghi nhận ở hẹn kế tiếp, còn khi thu nhỏ đánh thức vòng lặp trước hẹn thì `about_to_wait`
ghi nhận. Bộ ngẫu nhiên
(native và wasm xen kẽ, khởi tạo từ trạng thái còn lượt hay hết lượt, lệch pha giữa lần thử cuối và vòng lặp, GPU xong
ở lúc ngẫu nhiên, callback lặp và muộn, ẩn/hiện, đóng cửa sổ, mất device ngay hay trong `poll`, callback mất device
lặp) thêm `[MT sống]`: GPU xong lúc `tg`, cửa sổ mở, device còn ⇒ byte về trong `[tg, tg + T_MIN]` (wasm: đúng `tg`).
Các đột biến PP-55..PP-72 đỏ đúng nhãn `[MT …]` (A.3). Mỗi `assert` mang nhãn (`[B2 …]`, `[QC …]`) để bộ đột biến kiểm đúng phép
kiểm bắt (A.3). Kết quả (nguyên văn):

```
texture_budget: ngân sách 40000000, cố định + pool 9974400 (lớn hơn) ⇒ 30025600
texture_budget: ngân sách 9974401, cố định + pool 9974400 (lớn hơn) ⇒ 1
texture_budget: ngân sách 9974400, cố định + pool 9974400 (bằng) ⇒ 0
texture_budget: ngân sách 9974399, cố định + pool 9974400 (thấp hơn) ⇒ 0
texture_budget: ngân sách 600000, cố định + pool 9974400 (thấp hơn) ⇒ 0
texture_budget: ngân sách 0, cố định + pool 9974400 (thấp hơn) ⇒ 0
cấp R sau đuổi ô rảnh, GPU chưa xong: hard_fits False (công thức hôm nay True); sau complete_up_to: True
R Pending(HeldGrant): total 9374400 scene 8294400 trước commit, total 9374400 scene 8294400 sau commit; held_without_scene 2080000 cả hai
lần thử bị bỏ trước kết quả scope: nhả pin trước, thả 2 ô Pending; ô bị pin còn lại 0
thả ô sống của device cũ sau mất device: pending_release 0
callback muộn của device cũ (submit 5) sau mất device: ô của device mới vẫn chờ GPU, pending_release 1080000; sau báo của device mới: 0
cửa sổ đứng yên, GPU xong khi không có khung: không đánh thức ⇒ pending_release 1080000, khung xin 0; hẹn bảo trì nội bộ (Q-P16 (a)) ⇒ bảo trì trả 1080000, khung xin 1, lớp F
rút ô tiến độ (lượt một: báo submit 1, 2, 3, byte về ở báo 2; lượt hai: báo 4), ngân sách ngoài pool + 2 lớp, mốc bảo trì sau lần thử cuối 1000 và 1100 ms: byte trả [1080000, 1080000], E1 ngay, trùng, khung xin 1, khung ở hạn 0, lớp F
rút ô tiến độ (lượt một: báo submit 1, 2, 3, byte về ở báo 2; lượt hai: báo 4), ngân sách ngoài pool + 1 lớp, mốc bảo trì sau lần thử cuối 1000 và 1100 ms: byte trả [1080000, 1080000], E1 không, ngay, khung xin 1, khung ở hạn 0, lớp F
rút ô tiến độ (lượt một: báo submit 1, 2, 3, byte về ở báo 2; lượt hai: báo 4), ngân sách ngoài pool + 0 lớp, mốc bảo trì sau lần thử cuối 1000 và 1100 ms: byte trả [1080000, 1080000], E1 không, không, khung xin 0, khung ở hạn 0, lớp -
rút ô tiến độ (lượt một: báo submit 1, 2, 3, byte về ở báo 2; lượt hai: báo 4), ngân sách ngoài pool + 2 lớp, mốc bảo trì sau lần thử cuối 100 và 200 ms: byte trả [1080000, 1080000], E1 hẹn, hẹn, khung xin 0, khung ở hạn 1, lớp F
sổ ngẫu nhiên: trạng thái 260838, có Pending(HeldGrant) 89549, R Pending 27243, có pending_release 94615, có ô rảnh 117827 (GPU chưa xong 86828), evict_idle trước commit 1688, lần kiểm ở ngân sách không vượt phần cố định + pool 1060769, thả ô của device cũ 2960, callback muộn 1443, lần thử bị bỏ 9114, lượt rút nhiều báo có byte 22
QC khung 0: thu hồi 1, GPU xong 0, damage ứng dụng 0–7; lớp F, R tạo, đường F, damage 0–7; byte tính 10374400
QC khung 1: thu hồi 0, GPU xong 1, damage ứng dụng ∅; lớp f, R có, đường P, damage 2–4; byte tính 10374400
QC khung 2: thu hồi 0, GPU xong 1, damage ứng dụng ∅; lớp F, R có, đường P, damage 2–4; byte tính 10374400
QC khung 3: thu hồi 1, GPU xong 0, damage ứng dụng 0; lớp F, R có, đường P, damage 0; byte tính 10374400
QC khung 4: thu hồi 0, GPU xong 0, damage ứng dụng ∅; lớp f, R có, đường P, damage 2–4; byte tính 10374400
QC khung 5: thu hồi 0, GPU xong 1, damage ứng dụng 6; lớp f, R có, đường P, damage 6; byte tính 10374400
QC khung 6: thu hồi 1, GPU xong 1, damage ứng dụng ∅; lớp F, R có, đường P, damage 2–4; byte tính 10374400
QC khung 7: thu hồi 0, GPU xong 1, damage ứng dụng ∅; lớp F, R có, đường C, damage ∅; byte tính 10374400
QC nhiều khung sát ngưỡng (Q-P15 = (a)): 8 khung, ngân sách 10374400 (ngoài pool + R + lớp), chất lượng FfFFffFF, fallback vào 2 ra 2; damage, R và trần khớp ở mọi khung
Q-P15 (a) thả R: GPU xong False, ngân sách 2080000 (đúng bằng) ⇒ thả R False, lớp f
Q-P15 (a) thả R: GPU xong False, ngân sách 2079999 (thiếu 1 B) ⇒ thả R False, lớp f
Q-P15 (a) thả R: GPU xong True, ngân sách 2080000 (đúng bằng) ⇒ thả R True, lớp F
Q-P15 (a) thả R: GPU xong True, ngân sách 2079999 (thiếu 1 B) ⇒ thả R False, lớp f
Q-P15 (a) R bỏ vì hạn mức (QuotaBelow), GPU chưa xong: lớp f; bảo trì trả 8294400 ⇒ lớp F
hẹn bảo trì native: đứng yên, GPU xong ở +2200 ms: bảo trì ở [500, 1000, 1500, 2000, 2500] ms, byte trả [0, 0, 0, 0, 1080000], E1 [-, -, -, -, ngay], khung xin 1, khung 1, lớp F, pending_release 0; mất device ở [] ms [] trả []; lần thử ở [2500] ms [a], lượt 6→-
hẹn bảo trì native: thu nhỏ ở +100 ms, GPU xong ở +700 ms, hiện lại ở +3000 ms: bảo trì ở [500, 1000] ms, byte trả [0, 1080000], E1 [-, ngay], khung xin 1, khung 1, lớp F, pending_release 0; mất device ở [] ms [] trả []; lần thử ở [3000] ms [a], lượt 6→-
hẹn bảo trì native: không phần tử thiếu, GPU xong ở +700 ms: bảo trì ở [500, 1000] ms, byte trả [0, 1080000], E1 [-, không], khung xin 0, khung 0, lớp -, pending_release 0; mất device ở [] ms [] trả []; lần thử ở [] ms [], lượt -→-
hẹn bảo trì native: thiếu headroom, GPU xong ở +700 ms: bảo trì ở [500, 1000] ms, byte trả [0, 1080000], E1 [-, không], khung xin 0, khung 0, lớp -, pending_release 0; mất device ở [] ms [] trả []; lần thử ở [] ms [], lượt 6→6
hẹn bảo trì native: đóng cửa sổ ở +700 ms, GPU xong ở +1200 ms: bảo trì ở [500] ms, byte trả [0], E1 [-], khung xin 0, khung 0, lớp -, pending_release 1080000; mất device ở [] ms [] trả []; lần thử ở [] ms [], lượt 6→6
hẹn bảo trì native: mất device ở +700 ms (callback trong poll kế tiếp), callback muộn ở +900 ms: bảo trì ở [500, 1000] ms, byte trả [0, 0], E1 [-, -], khung xin 0, khung 0, lớp -, pending_release 0; mất device ở [1000] ms [bảo trì] trả [1080000]; lần thử ở [] ms [], lượt 6→-
hẹn bảo trì wasm: wasm, GPU xong ở +1200 ms, callback lặp ở +1200 và +1300 ms: bảo trì ở [1200, 1300] ms, byte trả [1080000, 0], E1 [ngay, -], khung xin 1, khung 1, lớp F, pending_release 0; mất device ở [] ms [] trả []; lần thử ở [1200] ms [a], lượt 6→-
hẹn bảo trì wasm: wasm, đổi device, callback muộn của device cũ ở +300 ms, GPU mới xong ở +800 ms: bảo trì ở [300, 800] ms, byte trả [0, 1080000], E1 [-, không], khung xin 0, khung 0, lớp -, pending_release 0; mất device ở [] ms [] trả []; lần thử ở [] ms [], lượt -→-
hẹn bảo trì native: mất device ở +700 ms (callback ngay), callback muộn ở +800 ms: bảo trì ở [500, 1000] ms, byte trả [0, 0], E1 [-, -], khung xin 0, khung 0, lớp -, pending_release 0; mất device ở [1000] ms [bảo trì] trả [1080000]; lần thử ở [] ms [], lượt 6→-
hẹn bảo trì native: mất device ở +700 ms (callback ngay), thu nhỏ ở +800 ms: bảo trì ở [500] ms, byte trả [0], E1 [-], khung xin 0, khung 0, lớp -, pending_release 0; mất device ở [800] ms [chờ] trả [1080000]; lần thử ở [] ms [], lượt 6→-
hẹn bảo trì native: thu nhỏ ở +100 ms, mất device ở +700 ms (callback trong poll kế tiếp): bảo trì ở [500, 1000] ms, byte trả [0, 0], E1 [-, -], khung xin 0, khung 0, lớp -, pending_release 0; mất device ở [1000] ms [bảo trì] trả [1080000]; lần thử ở [] ms [], lượt 6→-
hẹn bảo trì native: đã tiêu 2 lượt, hạn retry trùng hẹn ở +2000 ms, GPU xong ở +1700 ms: bảo trì ở [500, 1000, 1500, 2000] ms, byte trả [0, 0, 0, 1080000], E1 [-, -, -, ngay], khung xin 1, khung 1, lớp F, pending_release 0; mất device ở [] ms [] trả []; lần thử ở [2000] ms [hạn], lượt 2→-
hẹn bảo trì native: đã tiêu 2 lượt, vòng lặp từ +250 ms, hạn retry +2000 ms xen giữa hai hẹn, GPU xong ở +2100 ms: bảo trì ở [750, 1250, 1750, 2250] ms, byte trả [0, 0, 0, 1080000], E1 [-, -, -, hẹn], khung xin 0, khung 2, lớp F, pending_release 0; mất device ở [] ms [] trả []; lần thử ở [2000, 2500] ms [hạn, a], lượt 2→-
hẹn bảo trì native: đã tiêu 1 lượt, mất device (callback ngay) đúng lúc hẹn và hạn retry ở +1000 ms: bảo trì ở [500, 1000] ms, byte trả [0, 0], E1 [-, -], khung xin 0, khung 0, lớp -, pending_release 0; mất device ở [1000] ms [bảo trì] trả [1080000]; lần thử ở [] ms [], lượt 1→-
hẹn bảo trì wasm: wasm, mất device ở +600 ms, callback muộn ở +700 ms, callback mất device lặp ở +800 ms: bảo trì ở [600] ms, byte trả [0], E1 [-], khung xin 0, khung 0, lớp -, pending_release 0; mất device ở [600] ms [bảo trì] trả [1080000]; lần thử ở [] ms [], lượt 6→-
hẹn bảo trì native: đã tiêu 2 lượt, vòng lặp từ +250 ms, mất device ở +1900 ms (callback ngay), hạn retry ở +2000 ms: bảo trì ở [750, 1250, 1750] ms, byte trả [0, 0, 0], E1 [-, -, -], khung xin 0, khung 1, lớp -, pending_release 0; mất device ở [2000] ms [lần thử] trả [1080000]; lần thử ở [] ms [], lượt 2→-
hẹn bảo trì ngẫu nhiên: chuỗi 600 (native 300, wasm 300), lần bảo trì 2217 (có byte 242), E1 ngay 102, không 123, khác 17, đóng cửa sổ 100, mất device 155, ẩn 183, callback gộp 45, callback lặp/muộn 310; còn lượt retry 358, lần thử theo hạn 379, (a) 112, hạn trùng lần bảo trì 140, bảo trì xen giữa hai lần thử 187; mất device ghi nhận ở bảo trì 125, about_to_wait 2, lần thử 3, callback mất device lặp 75; số lần bảo trì do hẹn ≤ thời gian / T_MIN và byte về trong T_MIN sau khi GPU xong ở mọi chuỗi
```
