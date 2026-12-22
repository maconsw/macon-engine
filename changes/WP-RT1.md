# WP-RT1: `TargetPool` + `FramePlan`, một submit mỗi khung, `R` thành `SceneTarget` (kế hoạch, BƯỚC 0)

ADR 0015 (QĐ-3, QĐ-4, QĐ-5, QĐ-6, QĐ-7 kể cả "Ngoại lệ tạm thời E-D3a", QĐ-9, QĐ-10, QĐ-12, QĐ-14, 4.1, 4.2, mục 5,
6.2, 7, 8 R-1/R-7), ADR 0017 (QĐ-9/9.1/9.2, QĐ-10, QĐ-12, QĐ-15), ADR 0019 (K1, 8.2, mục 9 "Thứ tự trên làn L-DRAW"),
ADR 0018 QĐ-7 và mục 3 (sẵn sàng cho web), ADR 0013 (H1–H5 qua ADR 0015 QĐ-5); `ENGINE-FX-PLAN.md` (PM, ngoài repo)
dòng WP-RT1 mục 4.2; `changes/E-D3.md`, `changes/WP-GRAD.md`, `changes/WP-SHADOW.md` (làm mẫu cấu trúc). Mốc:
`origin/main` `b77f1d0` (đã có WP-GRAD, WP-SHADOW, E-D3a). Nhánh `feat/wp-rt1-plan`.

**Trạng thái: RT1-a đã cài (mục 10: phần CPU thuần `gpu/plan.rs`, `gpu/targets/book.rs`, mô hình tham chiếu, kit
đột biến), đã sửa theo Codex review r1 của RT1-a (10.8). RT1-b đã làm b1–b9 (mục 11: viewport và `R` chạy qua kế
hoạch, một submit mỗi khung, chính sách rảnh của ADR) và đã sửa theo Codex review rt1b-r1/rt1b-r2main (11.19). Đã
merge: RT1-a PR #135, RT1-b PR #136.** Các mục 0–9 dưới đây là kế hoạch viết TRƯỚC khi cài; chỗ bản cài khác kế hoạch ghi ở mục 10–11. Kế hoạch đã sửa theo Codex review r1 và quyết định PM 2026-12-16 (mục 9, 8.2). Test đo hiện trạng
`tests/offscreen/rt1_baseline.rs` giữ nguyên (mọi test `#[ignore]`, chỉ in dòng `MEASURED`, không khẳng định hành vi).
Số ghi "đo" có nguồn ở mục 2.3. Số ghi "suy ra từ mã" chưa được đo; số ghi "mô hình" là giá trị mô hình tham chiếu
của kế hoạch này sẽ cho, chưa chạy.

## 0. Quyết định đã có, không đổi trong WP này

- QĐ-7: `TargetPool` thay `ViewportPool`; khoá tái dùng `(size, format, samples, usage)`; mục bền không bao giờ làm mục
  tạm; mỗi mục giữ texture, view, bind group lấy mẫu; byte theo định dạng và số mẫu.
- QĐ-7: `FramePlan` dựng trên CPU, **kiểm trước khi encode**, một encoder, **một submit** mỗi khung; khung không hiệu
  ứng và không bật damage rendering có đúng một pass `Draw` lên `Surface`.
- QĐ-7 "Ngoại lệ tạm thời E-D3a": WP-RT1 **bắt buộc** chuyển `R` thành `Persistent(TargetOwner::Scene)` của
  `TargetPool`, giữ máy trạng thái ADR 0017 QĐ-9.1/9.2. Sau WP-RT1, texture `R` chỉ được cấp và thả qua `TargetPool`.
  Ngoại lệ đóng khi WP-RT1 merge.
- QĐ-5: mục rảnh của pool được giữ khi đủ bốn điều kiện: đặt trước `GpuLayer` cuối khung, `N_IDLE = 2`, `T_IDLE = 1 s`,
  trong hạn mức. `N_IDLE`, `T_IDLE` là đề xuất, chốt bằng `targets_created` và số đo của WP này (6.2).
- QĐ-6: kế hoạch sai là lỗi lập trình: `debug_assert`; bản phát hành bỏ nhóm và đếm, **không panic**.
- QĐ-3: chỉ nhóm Giữ lại (R, mục rảnh của pool) vào `MemoryLedger` (`GpuLayer`). Nhóm Khung (target đang dùng trong
  khung) chỉ chịu trần cứng `ResourceBudget`.
- QĐ-14 "Thuộc WP-RT1": đếm nợ `pinned_over_quota_bytes` vào `FrameStats` và hẹn lần cắt trả nợ.
- ADR 0017 QĐ-15: vòng timestamp không chặn; query set đủ cho `1 + M` pass, `M` có trần, vượt thì không đo và đếm.
  Offscreen giữ chế độ đồng bộ cho benchmark; `set_gpu_timing`/`take_gpu_time_ns` không đổi nghĩa.
- Mục 5 ADR 0015 (đổi hành vi, ghi `docs/RELEASE_NOTES.md`): (3) một submit mỗi khung; (4) mục rảnh sống tới
  `N_IDLE`/`T_IDLE`.
- Chủ dự án: WebGPU Core. Không đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`, `.github`, ADR.
- Bài học GRAD/SHADOW áp dụng: mô hình tham chiếu CPU ngẫu nhiên ≥ 2.000 kịch bản; đột biến ≥ 12 có kit trong repo; bộ
  đếm tất định; test độc lập adapter, WARP chỉ CI Windows xác nhận; ABBA ≥ 24 vòng và ảnh A/B giống từng byte;
  số ms của adapter phần mềm (home1: `llvmpipe`) chỉ là ngữ cảnh, không phải nghiệm thu.

## 1. Mâu thuẫn và chỗ ADR không nói (nêu, không chặn)

| # | Chỗ | Vấn đề | Đề xuất (kế hoạch này làm theo đề xuất; PM/chủ dự án đổi được) |
|---|---|---|---|
| C-1 | ADR 0015 1.6 bước 4–6 | ADR xếp G2.5 (M-3/M-4/M-9) và G3 **trước** WP-RT1. Cả hai chưa làm: `ResourceLedger` (WP-T1) chỉ có một người dùng là `TextureStore`, và đó là sổ **riêng** của kho (`gpu/textures.rs:48`, `:79`, `:108`). Pool viewport, `R`, atlas vẫn đếm qua `Accounting` + `CacheLink`. "Một sổ mỗi bộ vẽ" (QĐ-1, QĐ-4) chưa có | WP-RT1 **giữ** kế toán `Accounting` + `CacheLink` như PR #97. Không đưa target vào `ResourceLedger`. G3 làm việc đó. Ghi nợ "target chưa qua `ResourceLedger`" vào mục 8.3. ĐỀ XUẤT sửa ADR 0015 1.6: ghi WP-RT1 đã chạy trước G3 và G3 nhận phần "target vào sổ" |
| C-2 | QĐ-5 `PendingRelease` | Phụ thuộc M-3 (chưa duyệt). Chưa có submit index hay callback hoàn tất ở pool | Dùng phương án lùi QĐ-5: trả byte ngay khi thả đối tượng wgpu, như hôm nay. `pending_release_bytes` (4.2) hoãn tới G3 |
| C-3 | QĐ-5, QĐ-7, 1.1, 1.2 trích dòng | Số dòng đã cũ: "thả cuối khung `gpu/viewport.rs:154-161`" nay là `:261-266`; "khoá theo kích thước `:49-57`" nay là `:152-160`; "`Entry` `:5-12`" nay là `:9-18`; "mỗi lớp một submit `gpu/draw.rs:99-158`" nay là `:429-584` | ĐỀ XUẤT PM cập nhật trích dẫn khi sửa ADR lần tới. Bảng 2.1 dưới đây dùng số dòng ở `b77f1d0` |
| C-4 | QĐ-5 điều kiện 2 "`N_IDLE = 2` khung liên tiếp" | ADR không nói mục được giữ khi đã rảnh **đúng** 2 khung hay **dưới** 2 khung. 6.2 viết "`p ≤ N_IDLE + 1` thì số tạo = số kích thước khác nhau", tức mục rảnh 2 khung liên tiếp vẫn được dùng lại ở khung thứ 3 | Định nghĩa: `idle` = số `end_frame` liên tiếp mục không được dùng. Giữ khi `idle ≤ N_IDLE`; bỏ ở `end_frame` làm `idle` thành `N_IDLE + 1`. Khớp 6.2. Hôm nay mã tương đương `N_IDLE = 0` (đo: mục 2.3, chu kỳ `p = 2` tạo 60 texture trong 60 khung) |
| C-5 | QĐ-5 điều kiện 3 `T_IDLE` | Cần đồng hồ. Offscreen không có vòng sự kiện, và test GPU tích hợp chạy đồng hồ thật: khung chậm (adapter phần mềm bận) có thể vượt 1 s, nên `targets_created` không còn tất định | Pool không tự đọc đồng hồ. Người gọi (host) truyền **nguồn thời gian** `now: impl FnOnce() -> Instant` (kiểu `crate::time::Instant`, ADR 0018 QĐ-2; cùng dạng `FrameProfiler::begin`, `profile.rs:466`): cửa sổ và `OffscreenRenderer::render` truyền `Instant::now`, headless truyền `pacer.now()` (đồng hồ ảo ở `TimeMode::Virtual`). Pool gọi nó **tối đa một lần** mỗi `end_frame`/`fit_to_quota`, và chỉ khi có ô tạm (3.2 "Đồng hồ"). Test trong crate truyền đồng hồ giả; test tích hợp `tests/` dùng headless `TimeMode::Virtual` khi cần số chính xác, còn `render` công khai chỉ khẳng định ca không phụ thuộc `T_IDLE` (`p = 1`) hoặc cận |
| C-6 | QĐ-7 `PassDesc::reads: SmallVec<[TargetRef; 2]>`, `LayerDesc::effects` | `smallvec` không phải phụ thuộc của crate; cấm đổi `Cargo.toml`. Lớp cha đọc **mọi** viewport con (`M` có thể > 2) | `reads: Vec<TargetRef>`. Pass không đọc gì thì `Vec::new()` không cấp phát. Ngân sách 0,05 ms (6.2) đo cả chi phí này |
| C-7 | QĐ-7 "Viewport: `Draw` vào `ViewportTarget` rồi `Composite` vào lớp cha" | Nếu `Composite` là **pass riêng**, pass của lớp cha phải chia đôi (`Load` ở phần sau) mỗi lần gặp viewport: `passes` tăng từ `1 + M` lên tới `1 + 3M`, thứ tự trộn đổi, và golden có nguy cơ lệch. Hôm nay blit viewport là một lượt vẽ **trong** pass của lớp cha (`gpu/draw.rs:533-541`) | Ghép viewport = lượt `BatchKind::Viewport` trong pass `Draw` của lớp cha, như hôm nay. Pass cha khai `reads` = các target viewport nó lấy mẫu. `PassWork::Composite` để dành cho lớp/hiệu ứng (WP-LAYER). `passes` giữ `1 + M`. ĐỀ XUẤT sửa chữ QĐ-7: "Composite vào cha" là lượt ghép trong pass của cha hoặc pass riêng, do bộ dựng chọn |
| C-8 | QĐ-7 `TargetOwner::{Layer, Viewport(ViewportKey), App}`, `PassWork::{Downsample, Blur, Composite}`, `TargetFormat::Rgba16Float` | `LayerKey`, `ViewportKey` chưa tồn tại (E-C1, E-C2). Biến thể không dùng là `dead_code`, mà clippy chạy `-D warnings` | WP-RT1 cài `TargetOwner::Scene`, `PassWork::{Draw, Copy}`, một định dạng (định dạng đích). Mỗi WP sau thêm biến thể của mình. Kiểu là `pub(crate)` nên thêm biến thể không phá gì. Viewport ở WP-RT1 là target **tạm** (`Transient`), loại `ViewportTarget` (QĐ-3), giữ qua khung bằng chính sách mục rảnh |
| C-9 | QĐ-6 "bản phát hành bỏ nhóm, đếm `effects_skipped`" | WP-RT1 chưa có hiệu ứng. Nhóm sai duy nhất có thể là một viewport | Bỏ pass của viewport đó và lượt ghép của nó, đếm `viewports_skipped` (bộ đếm đã có, cùng nghĩa "viewport không vẽ"). Nhóm hiệu ứng (WP sau) đếm `effects_skipped` như QĐ-6 |
| C-10 | ADR 0017 QĐ-15 "Offscreen: giữ chế độ đồng bộ hiện có" | Timer đồng bộ cũ (`gpu/timer.rs`) có **2** query, mọi pass ghi chỉ số 0/1, và chờ GPU sau **mỗi** submit (`:35`, `:51-57`, `:68-94`). Với một submit, pass sau ghi đè pass trước | Giữ nghĩa công khai ("tổng thời gian GPU các pass", gom tới lần `take`), đổi cài đặt: `2·n` query, mỗi pass một cặp, resolve một lần mỗi khung trong cùng encoder, đọc sau lần chờ đọc ảnh về đã có. Query set lớn dần khi cần (trần 4.096 query của wgpu, tức 2.048 pass); pass vượt trần không được đo. Hôm nay timer cũ đo mọi pass, nên giới hạn này là mới; ghi tài liệu |
| C-11 | QĐ-12 "thời gian GPU theo nhóm pass (vẽ cảnh, blur, composite)" | ADR không định nghĩa trường công khai nào cho số theo nhóm | WP-RT1 đo theo nhóm (`Scene`, `Viewport`) **nội bộ**; `GpuSample::ns` giữ nghĩa "tổng mọi pass đo được". Trường công khai theo nhóm: câu hỏi Q-3 (mục 8.2) |
| C-12 | QĐ-4 "Tên cụ thể, và việc mở rộng `macon.viewport_pool` thành pool của mọi loại target, do WP-RT1 quyết" | Ở WP-RT1, target tạm duy nhất vẫn là viewport | Giữ `macon.viewport_pool` cho mục rảnh của pool, `macon.scene_target` cho `R`. Không đổi tên (đổi tên thấy được trong `MemoryStats`). WP đầu tiên thêm loại target tạm khác (WP-LAYER) quyết đổi tên thành `macon.target_pool` và ghi `RELEASE_NOTES` (Q-4) |
| C-13 | QĐ-3/QĐ-7 "mọi thứ vẽ vào texture là target của cùng pool" | Đích trung gian của bề mặt `PostMultiplied` (`gpu/unpremultiply.rs:157-197`, byte ở `acct.staging_bytes`) cũng là render target, nằm ngoài pool. ADR không nhắc nó; `TargetOwner` không có biến thể phù hợp | WP-RT1 **không** chuyển nó (chỉ đường cửa sổ, alpha mode hiếm). Pass chia alpha vào **cùng encoder** để giữ một submit. Ghi nợ; Q-5 hỏi có thêm `TargetOwner::Output` ở WP sau không |
| C-14 | QĐ-12, 4.2: trường công khai | ADR liệt kê trường nhưng không chia WP nào cài trường nào, và không định kiểu (`u32`/`u64`). `ENGINE-FX-PLAN` giao trường `ResourceStats` mới cho WP-T4 | WP-RT1 thêm ba trường `FrameStats` mà kiểm chứng của nó cần: `targets_created`, `transient_peak_bytes`, `pinned_over_quota_bytes` (mục 3.10). `ResourceStats::{gpu_layer_bytes, transient_peak_bytes, pending_release_bytes}` để WP-T4/G3. Q-2 |
| C-15 | ADR 0015 mục 7 "Mỗi tệp test GPU mới thêm đúng một dòng `GPU_TESTS`" | Cấm đổi `.github` | Test GPU mới là module con của `tests/offscreen.rs` (như `tests/offscreen/paint.rs`), hoặc test trong crate (`src/offscreen/*_tests.rs`, chạy ở bước `--lib` của job `gpu-linux`) |
| C-16 | ADR 0019 mục 9 (Q1) và ADR 0015 1.6 | 0019: thứ tự ưu tiên ALPHA → GRAD → SHADOW → **MSAA/PATH** → **RT1**. 1.6 của 0015 đề xuất RT1 trước E-D3. STATUS (2026-12-14): "vị trí WP-RT1 vs MSAA/PATH quyết khi lập lịch". PM đã giao RT1 ngay sau SHADOW | Không chặn. WP-RT1 chừa chỗ cho MSAA: `samples` trong khoá, `resolve_to` trong `PassDesc`, kiểm resolve trong `validate` (test bằng mô tả giả). Chưa tạo target nhiều mẫu |
| C-17 | ADR 0015 R-7 "giữ nguyên hành vi sổ của pool viewport" và mục 5 (4) "mục rảnh sống tới `N_IDLE`" | Hai câu kéo ngược nhau: `N_IDLE = 2` làm `gpu_bytes_held` và `held` của `macon.viewport_pool` cao hơn | Hiểu R-7 là giữ **cách** dùng sổ (đặt trước cuối khung, bị từ chối thì bỏ, cắt theo hạn mức sau sự kiện và cuối khung). Thời gian giữ đổi theo mục 5 (4). Làm `N_IDLE` ở commit riêng (b5, mục 5) để tách thay đổi hành vi khỏi thay đổi cấu trúc |
| C-18 | ADR 0015 QĐ-14 "R pin cả khung khi đi P hoặc C hoặc có pass đọc cảnh" | Đường F cũng ghi `R` rồi chép (E-D3a có D và F). Thả `R` giữa F là lỗi y như giữa P | Pin `R` từ lúc bộ chọn đường trả đường ghi hay đọc `R` (F, P, C) tới hết khung. Đề xuất sửa chữ QĐ-14 thêm F |
| C-19 | QĐ-14 "nợ do grant mở" | Target của WP-RT1 không qua `ResourceLedger` (C-1), nên không có grant mở của cache. Mục rảnh không bị pin. Nhưng mục đã đặt trước từ khung trước rồi được dùng lại trong khung (`InUse{reserved: true}`) vẫn nằm trong `held` của `macon.viewport_pool` và bị pin (hôm nay `trim_to_quota` bỏ qua mục `in_use`, `gpu/viewport.rs:123-125`) | Nợ ở WP-RT1 có hai nguồn, đều do mục bị pin khi hạn mức giảm giữa khung: `R` (`macon.scene_target`) và mục pool `InUse{reserved: true}` (`macon.viewport_pool`). Trả ở cuối khung. Phần "nợ do grant mở" thuộc G3 |
| C-20 | ADR 0015 6.2 "dựng `FramePlan` ≤ 0,05 ms p95 trên máy dev" | Máy dev bị cấm chạy cargo (quy tắc của chủ dự án); chỉ có home1 | Đo trên CPU home1, bản `--release`, ghi rõ máy. Số đó không thay cho máy dev |

## 2. Hiện trạng thật của mã (`b77f1d0`)

### 2.1 Vị trí, vòng đời, đếm byte

| Mục | Hiện trạng (file:dòng) | Khác ADR / ghi chú |
|---|---|---|
| `ViewportPool` | `gpu/viewport.rs:32-43` (`entries: Vec<Option<Entry>>`, `created`, `memory: Option<CacheLink>`). `Entry` `:9-18` (texture, view, bind group, `in_use`, `reserved`). Trường `Gpu::viewports` `gpu/context.rs:38-71` | QĐ-7 đòi `TargetPool` cho mọi loại target |
| Khoá tái dùng | `acquire` `gpu/viewport.rs:152-160`: chỉ so `size` | QĐ-7: `(size, format, samples, usage)`. Hôm nay mọi viewport cùng định dạng và usage nên khoá theo cỡ là đủ đúng, không đủ cho loại target khác |
| Tạo texture viewport | `:161-207`: `RENDER_ATTACHMENT \| TEXTURE_BINDING`, `sample_count 1`, định dạng của pool, `created += 1` | |
| Thả cuối khung | `end_frame` `:261-298`, gọi ở `gpu/draw.rs:300` **sau** submit lớp chính. Bước 1 (`:262-266`) thả mọi mục không dùng trong khung; bước 2 (`:267-272`) cắt mục đã đặt trước theo hạn mức hiện tại; bước 3 (`:273-294`) mục dùng trong khung `try_reserve` → giữ hoặc thả; dồn ô `:296` | Mục không dùng 1 khung bị thả: tương đương `N_IDLE = 0` (C-4). Đo ở 2.3 |
| Thả khi thiếu chỗ | `release_idle` `:245-251` (bậc 1 của thang); gọi từ `gpu/draw.rs:686`, `:695` (nhận chỗ viewport), `:172` (`SceneRoom::evict_idle`), `offscreen.rs:599` (thang đích offscreen) | Không nhận `&FramePins` (QĐ-14): an toàn nhờ cờ `in_use`, không theo cấu trúc |
| Cắt theo hạn mức | `fit_to_quota` `:99-102` ← `Gpu::fit_memory` `gpu/context.rs:244-247` (sau sự kiện app); `trim_to_quota` `:114-131` | Giữ (PR #97) |
| `R` sống ở đâu | `gpu/retained.rs`: `Retained {machine, texture: Option<SceneTexture>, memory: Option<CacheLink>, …}`; tạo ở `sync_texture` `:280` (`RENDER_ATTACHMENT \| TEXTURE_BINDING \| COPY_SRC`); chép `copy_to` `:262`; byte `bytes` `:102`; cache `macon.scene_target`; máy trạng thái `gpu/retained/policy.rs` (`SceneMachine`, `K_SCENE = 60` `:48`) | Ngoại lệ E-D3a: phải về `TargetPool` |
| Trần cứng khi cấp `R` | `SceneRoom` `gpu/draw.rs:142-174` (cài `SceneBudget`; `evict_idle` → `viewports.release_idle()`) | Sau RT1: `SceneRoom` giữ `&mut TargetPool` |
| Dựng và encode | `draw_frame` `gpu/draw.rs:201-314`; `build_layer` `:375-425`; `encode_layer` `:429-573` (một encoder, một render pass "frame", `LoadOp::Clear`, `Store`, `:504-517`); `submit_layer` `:576-584` | |
| Viewport | nhánh `Primitive::Viewport` `gpu/draw.rs:654-749`: lồng → `viewports_skipped` `:655-660`; nhận chỗ `:670-704`; `acquire` `:705`; **vẽ đệ quy và submit ngay** `draw_layer` `:710-718` → `:356-369`; instance blit `:720-745`; lượt `BatchKind::Viewport` `:747`, encode `:533-541` | QĐ-7: kế hoạch thay "submit viewport trước lớp cha" |
| Submit mỗi khung | `queue.submit` trong mã không test: `gpu/draw.rs:580` (mỗi lớp: 1 + M), `gpu/frame_timer.rs:183` (resolve timestamp, chỉ `GpuTimings` có pass đo), `offscreen.rs:716` (đọc ảnh về), `gpu/unpremultiply.rs:268` (pass chia alpha, chỉ cửa sổ `PostMultiplied`), `gpu/textures.rs:604` (`queue.submit([])` trong `wait_idle`, chỉ ở thang thu hồi texture) | Suy ra từ mã (không có bộ đếm submit): offscreen `1 + M` vẽ + 1 đọc về (+1 timestamp ở `GpuTimings`); cửa sổ `1 + M` (+1 `PostMultiplied`) (+1 timestamp). Khung vẽ lại vì atlas đầy (`offscreen.rs:657-671`) nhân đôi phần vẽ |
| Số pass | `work.passes += 1` ở `gpu/draw.rs:446` (mỗi lớp) và `gpu/unpremultiply.rs:226` (pass chia alpha). Chép `R` → đích không phải render pass, không đếm | Đo: `passes = 1 + M` (2.3) |
| Timestamp | Vòng không chặn `gpu/frame_timer.rs`: `FRAME_TIMER_SETS = 3` `:17`, `MAX_TIMED_PASSES = 16` `:21`, `next_pass` `:135`, `submit` `:164-197` (encoder và **submit riêng**). Timer đồng bộ cũ `gpu/timer.rs` (2 query `:35`, chỉ số 0/1 `:51-57`, chờ sau mỗi submit `:68-94`), chọn ở `Gpu::pass_timestamps` `gpu/context.rs:169` | C-10 |
| Đếm byte | `Accounting` `resource/mod.rs:239-254` (`reserved_gpu`, `reserved_cpu`, `pending_instance`, `surface_bytes`, `staging_bytes`); `totals` `:329-341` (instance sống tính vào cả trần GPU và CPU); `Gpu::gpu_bytes_held` `gpu/context.rs:296-299` = `held_without_scene` `:302-305` + `R`; `bytes_outside_textures` `:308-314` = atlas + atlas màu + `viewports.bytes()` + surface + staging; `ViewportPool::bytes` `gpu/viewport.rs:223` (mọi mục, 4 B/px); `held` `:134` (mục đã đặt trước, báo `macon.viewport_pool`) | `R` tính một lần qua `retained.bytes()` |
| Instance khi có viewport | `pending_instance += reserved_here` trước khi vẽ con, `-=` sau (`gpu/draw.rs:708-719`): byte của lớp con rời sổ khi con đã submit | Hoãn encode làm mọi lớp sống tới submit: mục 3.5 |
| Thống kê | `ResourceStats::{viewport_textures, viewport_textures_created, scene_target_bytes, scene_targets_created}` `resource/mod.rs:158-173`; `FrameStats::passes` `profile.rs:248`, `gpu_passes_untimed` `:294`, `render_path` `:322` | |

### 2.2 Điều mã khác ADR (tóm tắt)

1. Khoá pool theo cỡ (QĐ-7 đòi bốn trường).
2. `N_IDLE` hiệu dụng là 0, không có `T_IDLE` (QĐ-5).
3. `1 + M` submit vẽ, cộng submit riêng cho timestamp, đọc ảnh về, pass chia alpha (QĐ-7 đòi một).
4. Không có `FramePlan`, không có kiểm trước encode (QĐ-7, QĐ-14 PL1).
5. Hàm đuổi không nhận `&FramePins` (QĐ-14).
6. `R` ngoài pool (ngoại lệ E-D3a).
7. Không có `targets_created`, `transient_peak_bytes`, `pinned_over_quota_bytes` (QĐ-12, QĐ-14).

### 2.3 Số đo hiện trạng (home1, adapter phần mềm `llvmpipe (LLVM 15.0.7, 256 bits)`, bản debug)

Nguồn: `changes/WP-RT1-baseline.md` (trong repo): lệnh tái tạo, tên adapter và mọi dòng `MEASURED` nguyên văn của
lượt `rt1fix1-gate-1216b` (2026-12-16, home1) trên cây `13af269` (= `b77f1d0` + test đo). Lượt đó chạy gate đầy đủ
(`MACON_REQUIRE_GPU=1`, không lọc) rồi 4 test đo; `REMOTE_EXIT=0`, không có dòng `SKIPPED`. Tên adapter do chính
test đo in (`MEASURED rt1 adapter … name=…`), với `with_prefer_software(true)`.

(a) Số pass theo số viewport `M` (khung thứ hai cùng cảnh; mỗi viewport 12×12 dp, một hình bên trong; cộng một hình UI):

| M | 0 | 1 | 2 | 4 | 8 | 15 | 16 | 20 |
|---|---|---|---|---|---|---|---|---|
| `passes` (Counters) | 1 | 2 | 3 | 5 | 9 | 16 | 17 | 21 |
| `batches` | 1 | 3 | 5 | 9 | 17 | 31 | 33 | 41 |
| `viewport_textures` | 0 | 1 | 2 | 4 | 8 | 15 | 16 | 20 |
| `gpu_passes_untimed` (GpuTimings, adapter có `TIMESTAMP_QUERY`) | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 5 |

Mọi khung `GpuTimings` có `GpuSample`. Trần 16 pass đo được đúng như `MAX_TIMED_PASSES`.

(b) Có `R` (`with_retained_target(true)`): khung đầu và khung lặp lại đều đi `RetainedFull` (E-D3a chưa có P/C),
`passes = 1` khi `M = 0`, `passes = 3` khi `M = 2`. Chép `R` → đích không tính là pass. `scene_target_bytes = 102400`
(320×80×4).

(c) Texture viewport tạo trong 60 khung, một viewport cỡ `(20 + 4·(i mod p)) × 20` dp:

| Kịch bản | p = 1 | p = 2 | p = 3 | p = 5 | p = 60 | có/vắng xen kẽ, vắng 1 khung | vắng 2 | vắng 3 |
|---|---|---|---|---|---|---|---|---|
| `viewport_textures_created` **đo** | 1 | 60 | 60 | 60 | 60 | 30 | 20 | 15 |
| Mô hình sau WP-RT1 (`N_IDLE = 2`, hạn mức đủ, đồng hồ giả, chưa chạy) | 1 | 2 | 3 | 60 | 60 | 1 | 1 | 15 |

(d) 1.000 hình, mức `Timings`, 200 khung sau 10 khung khởi động: `encode_ns` p50 = 3.217.866, p95 = 3.537.953,
max = 3.712.890; `frame_ns` p50 = 6.896.095, p95 = 7.433.275. **Bản debug, adapter phần mềm**: `encode_ns` gồm dựng
instance, ghi lệnh và submit (`profile.rs:273`). Số này chỉ là ngữ cảnh. Nó không phải baseline cho 6.2 (6.2 đo
riêng bước dựng kế hoạch, bản release).

Không đo được hôm nay: số submit (không có bộ đếm; bảng 2.1 là suy ra từ mã), và mọi số ms trên GPU thật (RTX là nợ #116).

## 3. Thiết kế

### 3.1 Module và kiểu (mọi kiểu `pub(crate)`)

- `gpu/plan.rs` (mới, **thuần CPU**, không import `wgpu`): `FramePlan`, `PassDesc`, `TargetRef`, `TargetId`,
  `Load`, `Store`, `PassWork`, `PassGroup`, `PlanError`, `Lifetimes`. Test ở `gpu/plan/tests.rs`.
- `gpu/targets.rs` (thay `gpu/viewport.rs`): `TargetPool` (texture, view, bind group, pipeline blit dời từ
  `ViewportPool`) dựng trên `gpu/targets/book.rs` (**thuần CPU**): `PoolBook`, `TargetDesc`, `TargetFormat`,
  `TargetUsage`, `TargetLifetime`, `TargetOwner`, `TargetKind`, `FramePins`, chính sách mục rảnh. Test và mô hình
  tham chiếu ở `gpu/targets/tests.rs`. `book` nói chuyện với hạn mức qua trait `Quota` (cài cho `CacheLink`; test
  cài sổ giả).
- `gpu/viewport.rs` bị xoá ở RT1-b. `VIEWPORT_POOL_NAME` dời sang `targets.rs`, giữ giá trị.
- Ranh giới: `plan.rs` và `book.rs` không dùng `wgpu`, `winit`, `Instant::now` (thời gian vào qua tham số).
  `check_boundaries.py` không cần đổi (module con của `gpu`). Test `window_path_sources_never_wait_for_the_gpu`
  (`gpu/frame_timer.rs:313`) thêm `targets.rs`, `plan.rs` vào danh sách tệp không được chờ GPU.

```rust
// gpu/targets/book.rs
pub(crate) struct TargetDesc { pub size: (u32, u32), pub format: TargetFormat, pub samples: u32, pub usage: TargetUsage }
pub(crate) enum TargetFormat { Output }            // định dạng đích của bộ vẽ (pipeline dựng theo nó), 4 B/px
pub(crate) struct TargetUsage(u8);                 // ATTACHMENT | SAMPLED | COPY_SRC | COPY_DST
pub(crate) enum TargetLifetime { Transient, Persistent(TargetOwner) }
pub(crate) enum TargetOwner { Scene }              // WP sau thêm Layer, Viewport, App (C-8)
pub(crate) enum TargetKind { Viewport, Scene }     // loại QĐ-3 cho thống kê; WP sau thêm EffectTransient, ...
pub(crate) struct PoolSlot(u32);                   // chỉ số ô, ổn định tới end_frame
pub(crate) struct FramePins { slots: Vec<bool>, scene: bool }
impl TargetDesc {
    pub(crate) fn checked_bytes(&self) -> Option<u64>; // w·h·bpp(format)·samples; None nếu tràn u64
    pub(crate) fn bytes(&self) -> u64;                 // checked_bytes, tràn thì u64::MAX
}
pub(crate) struct TooLarge;                        // từ chối mô tả không biểu diễn được (checked_bytes = None)
pub(crate) enum Ensured { Ready(Acquired), Deferred { kept: PoolSlot } }   // kết quả ensure_persistent
impl PoolBook<Q> {
    pub(crate) fn acquire(&mut self, desc, kind, pins: &mut FramePins) -> Result<Acquired, TooLarge>;
    pub(crate) fn ensure_persistent(&mut self, owner, desc, pins: &FramePins) -> Result<Ensured, TooLarge>;
}

// gpu/plan.rs
pub(crate) struct TargetId(u16);                   // chỉ số target tạm trong kế hoạch
pub(crate) enum TargetRef { Surface, Transient(TargetId), Persistent(TargetOwner) }
pub(crate) enum Load { Clear([f64; 4]), Load }     // màu xoá premultiplied tuyến tính (QĐ-8)
pub(crate) enum Store { Store, Discard }
pub(crate) enum PassWork { Draw(LayerIndex), Copy { src: TargetRef, rect: PixelRect } }
pub(crate) enum PassGroup { Scene, Viewport }      // nhóm timestamp (3.7); WP sau thêm Blur, Composite, ...
pub(crate) struct PassDesc {
    pub target: TargetRef, pub load: Load, pub store: Store, pub resolve_to: Option<TargetRef>,
    pub region: PixelRect, pub reads: Vec<TargetRef>, pub work: PassWork, pub group: PassGroup,
}
pub(crate) struct FramePlan { passes: Vec<PassDesc>, transients: Vec<TransientDecl> }
pub(crate) struct TransientDecl { desc: TargetDesc, kind: TargetKind, slot: PoolSlot }
pub(crate) const MAX_TRANSIENTS: usize = 1 << 16;  // mọi giá trị của TargetId(u16)
pub(crate) enum DeclareError { TooMany, SlotShared } // TooMany: hết TargetId; SlotShared: K12
impl FramePlan {
    pub(crate) fn declare(&mut self, desc: TargetDesc, kind: TargetKind, slot: PoolSlot)
        -> Result<TargetId, DeclareError>;           // lỗi thì kế hoạch không đổi
    pub(crate) fn viewport(&mut self, desc, slot, layer, clear) -> Result<TargetRef, DeclareError>;
    pub(crate) fn push(&mut self, pass: PassDesc);
    pub(crate) fn validate(&self, env: &PlanEnv) -> Result<Lifetimes, PlanError>;
}
pub(crate) struct PlanEnv<'a> {
    surface: TargetDesc, scene_valid: bool,         // scene_valid: máy trạng thái báo R Hợp lệ
    pool: &'a dyn PoolState, pins: &'a FramePins,   // K11 đọc sổ và pin; mô tả R lấy từ sổ
}
```

`PassGroup` không có trong ADR: thêm vì QĐ-12 đòi thời gian theo nhóm pass.

### 3.2 `TargetPool`

**Mục.** Mỗi ô giữ `desc`, `lifetime`, `kind` (loại lần cấp gần nhất, cho thống kê), trạng thái (bảng 4.2), cờ
`reserved` (đã đặt trước ở cache của mục), và đối tượng GPU (texture, view, bind group nếu `usage` có `SAMPLED`).

**Cấp mục tạm** `acquire(device, desc, kind, pins) -> Result<PoolSlot, TooLarge>`: tìm ô `Idle` cùng `desc` đầy đủ
(không bao giờ ô `Persistent`), chuyển sang `InUse` và ghi vào `pins`. Không có thì tạo texture (`targets_created +=
1`; viewport còn `viewport_textures_created += 1`). Thứ tự chọn khi có nhiều ô cùng khoá: ô có `idle` nhỏ nhất, rồi
chỉ số nhỏ nhất (tất định, mô hình dùng cùng luật).

**Mô tả không biểu diễn được** (PM quyết 2026-12-16, review r1 RT1-a): `w·h·bpp·samples` tràn `u64`
(`TargetDesc::checked_bytes` là `None`) thì `acquire` và `ensure_persistent` trả `TooLarge` **trước** khi ghi gì vào
sổ (không ô, không pin, không đếm tạo). Người gọi ở RT1-b xử như vượt ngân sách (bỏ viewport, C-9; với `R`: khung đi
D) và đếm. Kế hoạch không nêu trần kích thước nào khác; trần của thiết bị (`max_texture_dimension_2d`) là việc của
`TargetPool` ở RT1-b (cần `device`).

**Mục bền.** `ensure_persistent(device, owner, desc, pins) -> Result<Ensured, TooLarge>`: có ô của `owner` cùng
`desc` thì dùng lại (`Ready`, `created = false`); khác `desc` (đổi cỡ) thì thả ô cũ và tạo mới (`Ready`, `created =
true`), **trừ khi** ô cũ đang bị pin (`pins.scene()` với `Scene`): khi đó `Deferred { kept }`, ô cũ giữ nguyên mô tả
cũ tới khi pin nhả, và lần `ensure_persistent` đầu tiên sau `end_frame` mới thay (PM quyết 2026-12-16, review r1
RT1-a). Hợp đồng: **pin giữ ô vật lý của chủ (chỉ số và mô tả) không đổi trong cả khung**, như `drop_persistent`
(`Deferred`). RT1-b gọi `ensure_persistent` trước khi pin `R` (C-18); nếu vẫn nhận `Deferred` (đổi cỡ sau khi đã pin
trong cùng khung) thì khung không dùng `R` với mô tả mới. `drop_persistent(owner, pins)`, `persistent(owner) ->
Option<PoolSlot>`. Mục bền **không** qua chính sách mục rảnh và **không** vào `macon.viewport_pool`: chủ của nó
(`Retained` cho `Scene`) giữ đặt trước ở cache riêng (`macon.scene_target`) và quyết sống chết theo máy trạng thái.
Pool chỉ giữ đối tượng GPU và đếm byte.

**Đồng hồ.** Kiểu thời điểm là `crate::time::Instant` (không `Option`). Nguồn là tham số `now: impl FnOnce() ->
Instant` do host truyền (C-5): cửa sổ và `OffscreenRenderer::render` truyền `Instant::now`; headless truyền
`pacer.now()` qua `render_attempt`/`fit_memory` (`pub(crate)`), nên ở `TimeMode::Virtual` tuổi mục rảnh đo bằng
thời gian ảo, cùng nguồn `now` mà vòng lặp headless dùng cho hẹn giờ và khung (`headless.rs:1160`, `:1452`). Pool gọi `now`
**đúng một lần** ở đầu mỗi lần `end_frame`/`fit_to_quota` khi pool có **ít nhất một ô tạm** (`InUse` hoặc `Idle`),
và **không gọi** khi không có ô tạm nào (khung không viewport, pool rỗng hoặc chỉ có `R`). Ở nhánh không gọi, không
có quyết định nào phụ thuộc thời gian: không có ô để tính tuổi và không có ô chuyển sang rảnh. Mọi phép so trong một
lần gọi dùng cùng một giá trị `t = now()`. Tuổi = `t.saturating_duration_since(since)`: đồng hồ đứng thì tuổi
không tăng, đồng hồ lùi (không xảy ra với `Instant` đơn điệu, nhưng đồng hồ giả có thể) thì tuổi = 0; trong cả hai
ca ô vẫn bị thả theo `N_IDLE`, nên không có ô nào sống vô hạn.

**`since`.** Trường `since: Instant` chỉ có ở trạng thái `Idle`. Nó là thời điểm **bắt đầu** giữ ô rảnh: giá trị `t`
của chính lần `end_frame` chuyển ô `InUse → Idle`. Ô `Idle` không dùng trong khung **không** đổi `since`. Ô `Idle`
được `acquire` lại thì bỏ `since` (`InUse` không có trường thời gian); lần chuyển rảnh sau đặt `since` mới. Không có
lúc nào ô `Idle` thiếu `since`: ô chỉ vào `Idle` qua bước 2 dưới đây, và bước 2 chỉ chạy khi có ô tạm, tức là khi
`t` đã được đọc. Ở WP-RT1 không có lần đọc đồng hồ lúc `acquire`, nên "lúc dùng lần cuối" và "lúc chuyển rảnh" là
cùng một `end_frame`; đột biến M-21–M-23 (7.4) kiểm định nghĩa này.

**Cuối khung** `end_frame(now, pins: FramePins)`, gọi **sau** submit duy nhất (hoặc sau khi bỏ encoder, 3.4), luôn
đúng một lần mỗi lần `draw_frame` bắt đầu. Nếu không có ô tạm: không đọc đồng hồ, không làm gì (chỉ `report`).
Nếu có ô tạm thì đọc `t = now()` một lần, rồi:
0. Đo nợ của pool (3.8): `max(0, held − quota)` phần nằm ở ô `InUse{reserved: true}`. Bước này không dùng `t`.
1. Ô **đã `Idle` từ trước lần gọi này** (không dùng khung này): `idle += 1`; thả khi `idle > N_IDLE` hoặc
   tuổi `≥ T_IDLE`. Bước này chạy **trước** bước 2, nên ô vừa dùng trong khung không bị tăng `idle` hay tính tuổi.
2. Ô `InUse{reserved: false}`: `Quota::try_reserve(bytes)`; được thì `Idle { idle: 0, since: t, reserved: true }`,
   không thì thả. Ô `InUse{reserved: true}`: `Idle { idle: 0, since: t, reserved: true }`.
3. Cắt theo hạn mức hiện hành (thứ tự: `idle` lớn trước, rồi `since` cũ trước, rồi chỉ số lớn trước), đến khi
   `held ≤ quota`.
4. Dồn ô, `report`.

Khung đầu đời (ví dụ): khung 1 có viewport ⇒ `acquire` tạo ô `InUse{reserved: false}`; `end_frame` thấy một ô tạm,
đọc `t1`; bước 1 không có ô; bước 2 ⇒ `Idle{0, since: t1}`. Khung 2 lúc `t2 = t1 + 1,5 s` không viewport ⇒ có ô
tạm nên đọc `t2`; bước 1: `idle = 1 ≤ N_IDLE` nhưng tuổi 1,5 s `≥ T_IDLE` ⇒ thả. Đây là ca kiểm T-idle-first
(7.1, 7.2).

**Ngoài khung** (sau sự kiện app, áp lực, `attach`): `fit_to_quota(&FramePins::EMPTY, now)`: nếu có ô `Idle` thì đọc
`t` một lần, thả ô có tuổi `≥ T_IDLE` (không đổi `idle`, vì không có khung), rồi bước 3. Đây là điểm kiểm (3), (4)
của QĐ-5. WP-RT1 không thêm lần đánh thức nào: app không vẽ và không có sự kiện thì ô rảnh sống quá `T_IDLE` cho tới
điểm kiểm kế tiếp, nhưng vẫn trong hạn mức (P-1) (rà ở 3.11, mục RA-6).

**Mức `Off`/`Counters` của profiler.** Tài liệu `ProfileLevel` (`profile.rs:35-39`) hứa "không gọi `Instant::now`".
Đó là lời hứa của **profiler**. Pool là chính sách bộ nhớ, đọc đồng hồ ở mọi mức đo, nhưng chỉ khi có ô tạm (khung
không viewport không đọc). Commit b5 thêm một câu vào tài liệu `ProfileLevel::Off` và `Counters`: "(lời hứa này là
của profiler; pool target đọc đồng hồ một lần cuối khung khi đang giữ target tạm, ADR 0015 QĐ-5)".

**Thang từ chối bậc 1** `release_idle(pins)`: thả mọi ô `Idle` (không bao giờ ô trong `pins`, không bao giờ ô bền).
Mọi hàm đuổi của pool nhận `&FramePins` theo chữ ký (QĐ-14), không có hàm đuổi nào không nhận pin.

**Byte.** `bytes()` = Σ `desc.bytes()` mọi ô (tạm, rảnh, bền). `bytes_of(owner)`, `bytes_transient()`. Mọi tổng
của sổ (`bytes`, `bytes_of`, `bytes_transient`, `held`, nợ bước 0) cộng **bão hoà** (`u64::saturating_add`), cùng cách
với phép tính hạn mức; mỗi ô biểu diễn được (`TooLarge` ở trên) nhưng hai ô lớn vẫn có thể tràn tổng.
`gpu_bytes_held` sau RT1 = atlas + atlas màu + `targets.bytes()` + surface + staging + texture app, và **bỏ** số
hạng `retained.bytes()` riêng: `R` tính đúng một lần, qua pool (bất biến B-1, 4.1). `held_without_scene` =
`gpu_bytes_held − targets.bytes_of(Scene)`.

**Hằng số.** `N_IDLE = 2`, `T_IDLE = 1 s`, `pub(crate)`, ghi "đề xuất ADR 0015 QĐ-5, chốt bằng số đo WP-RT1".
`PoolBook` nhận chính sách `IdlePolicy { n_idle: u32, t_idle: Duration }` (không `Option`). `book` ở RT1-a đã có
`since` và nguồn thời gian (mô hình chạy với đồng hồ giả). Commit chuyển cấu trúc (b2) nối nguồn thời gian của host
ngay từ đầu nhưng dùng `IdlePolicy { n_idle: 0, t_idle: Duration::MAX }`: tuổi không bao giờ đạt `Duration::MAX`,
nên hành vi đúng như hôm nay. Commit b5 chỉ đổi chính sách thành `2` / `1 s` (mục 5).

**Chừa chỗ.** Lớp (WP-LAYER): `TargetKind::Layer`, mục tạm cùng khoá dùng chung với viewport. Hiệu ứng
(WP-BLUR): `TargetKind::EffectTransient`, `TargetFormat::Rgba16Float` nếu Q4 của ADR 0019 đòi; bậc hạ chất lượng là
`desc.size` nhỏ hơn. Render texture (ADR 0013 4.3): `TargetOwner::App(TextureHandle)`. MSAA: `samples > 1` chỉ với
`usage = ATTACHMENT`, kiểm ở `validate`.

### 3.3 `FramePlan` và phép kiểm CPU

**Dựng.** Kế hoạch dựng **trong lúc** dựng instance (`add_list` hiện có), không thêm một lượt duyệt display list.
Mỗi lớp (lớp chính, mỗi viewport) cho một `LayerIndex` trỏ vào `Vec<BuiltLayer>` của khung. Thứ tự pass: pass của
viewport con đứng trước pass của lớp cha (thứ tự hậu tố). Lớp chính là pass `Draw` cuối, đích `Surface` (đường D)
hoặc `Persistent(Scene)` (F, P); rồi `Copy { src: Persistent(Scene) }` lên `Surface` khi bộ chọn đường đòi chép.

| Khung | Kế hoạch |
|---|---|
| D, không viewport | `[Draw(root) → Surface, Clear]` (một pass) |
| D, M viewport | `[Draw(v1) → T1, Clear] … [Draw(vM) → TM, Clear] [Draw(root) → Surface, Clear, reads T1..TM]` |
| F | như D nhưng root → `Persistent(Scene)`, rồi `[Copy Scene → Surface]` |
| P (E-D3b) | `[Draw(root) → Persistent(Scene), Load, region = vùng hỏng]` rồi `Copy`; cần `Scene` hợp lệ |
| C (E-D3b) | chỉ `[Copy Scene → Surface]`; cần `Scene` hợp lệ |

**Kiểm (`validate`, trước encode).** Trả lỗi đầu tiên theo thứ tự pass, và khoảng sống khi hợp lệ.

| # | Luật | Lỗi |
|---|---|---|
| K1 | Mọi `TargetRef::Transient(id)` có `id` đã khai | `UnknownTarget` |
| K2 | Pass đọc (`reads`, `Copy.src`) target **đã được ghi** (`Store`) bởi pass trước trong kế hoạch, hoặc target bền có nội dung hợp lệ (`PlanEnv`). `Copy` chỉ làm đích có nội dung khi `rect` phủ **cả** đích, hoặc khi đích vốn đã có; chép vùng con vào đích chưa có nội dung để đích vẫn chưa có (review r1 RT1-a) | `ReadBeforeWrite` |
| K3 | Không pass nào đọc chính target nó ghi hay resolve vào, so theo **ô vật lý** (ô của khai báo, chủ bền, đích), không theo id (phòng thủ sau K12) | `ReadWriteSame` |
| K4 | `Load` trên target tạm chỉ sau một pass `Store` lên nó; `Load` trên `Scene` chỉ khi nội dung hợp lệ; `Load` sau `Discard` là lỗi | `LoadWithoutContent` |
| K5 | `Surface` không bao giờ được đọc (surface chỉ `RENDER_ATTACHMENT`, `gpu/surface.rs`) | `SurfaceRead` |
| K6 | `resolve_to` chỉ khi `samples > 1`, cùng cỡ, cùng định dạng, đích resolve 1 mẫu | `ResolveMismatch` |
| K7 | Pass `Draw` ghi target có `ATTACHMENT`, định dạng `Output`, 1 mẫu (pipeline hôm nay dựng cho đúng tổ hợp đó) | `AttachmentMismatch` |
| K8 | `Copy`: nguồn có `COPY_SRC`, đích có `COPY_DST` hoặc là `Surface` offscreen có `COPY_DST`; `rect` nằm trong cả hai; nguồn khác đích | `CopyMismatch` |
| K9 | Target đọc qua bind group có `SAMPLED` | `NotSampled` |
| K10 | Mọi target tạm đã khai được ghi ít nhất một lần và được đọc ít nhất một lần (không khai thừa) | `UnusedTransient` |
| K11 | PL1 (QĐ-14): mọi `PoolSlot` trong kế hoạch là ô sống, đang `InUse` và nằm trong `FramePins`; `Persistent(owner)` có ô sống | `DeadTarget` |
| K12 | Kiểm ở `declare`, không ở `validate`: mỗi `PoolSlot` được khai cho **một** `TargetId` (hai id cùng một ô thì K3 và nội dung theo id sai). Thêm: tối đa `MAX_TRANSIENTS = 65.536` target tạm (mọi giá trị `TargetId(u16)`) | `DeclareError::SlotShared` / `TooMany`, kế hoạch không đổi |

**Khoảng sống.** Với mỗi target tạm, `[dùng đầu, dùng cuối]` (dùng = đọc, ghi, resolve). `transient_peak_bytes` =
max theo chỉ số pass của tổng byte target tạm đang sống. Với viewport hôm nay: mọi target viewport sống tới pass
cha, nên đỉnh = tổng byte viewport của khung (suy ra từ mã). WP-RT1 **không** dùng chung texture giữa hai target có
khoảng sống rời nhau (chưa có ca nào); khoảng sống chỉ để tính đỉnh và cho WP-BLUR.

**"Mọi target tạm đều được nhả."** Cấu trúc: `FramePlan` giữ `PoolSlot` của mọi target tạm. `TargetPool::end_frame`
nhận `FramePins` (gồm mọi ô đã cấp trong khung) và chuyển **mọi** ô `InUse` khỏi trạng thái đó. Bất biến P-3 (4.1):
sau `end_frame` không còn ô `InUse`. Kế hoạch bị bỏ (3.4) đi cùng đường đó.

**Sai trong bản phát hành.** `validate` lỗi ⇒ `debug_assert!(false, …)`; bản phát hành bỏ **nhóm** chứa pass lỗi:
với viewport là pass của nó và lượt ghép trong pass cha (bỏ khỏi danh sách lượt, không vẽ texture chưa ghi), đếm
`viewports_skipped` (C-9). Lỗi ở lớp chính hoặc `Copy` của `R` (không có nhóm để bỏ): rơi về đường D cho khung đó
(`R` về Cũ qua `SceneEvent` sẵn có), **không** đếm `viewports_skipped` (sai nghĩa). Theo quyết định Q-6 (8.2): không
thêm bộ đếm công khai nào (không thêm trường ngoài ADR); nếu test cần đếm lần rơi về D thì dùng bộ đếm **nội bộ**
chỉ có ở test (`#[cfg(test)]`, trong `FrameWork` hoặc `Gpu`). Không panic.

**Chi phí.** Không viewport: 1 pass, 0 target tạm, `validate` O(1). `M` viewport: O(M) pass, O(M) lượt đọc. Không
`HashMap`; trạng thái "đã ghi" là `Vec<bool>` theo `TargetId`. K12 quét các khai báo trước: O(M) mỗi `declare`, O(M²)
một khung (M = 15 ở a5). Ngân sách 6.2: ≤ 0,05 ms p95 cho khung 1.000 primitive.

### 3.4 Luồng một khung: dựng → kiểm → encode → một submit

```
draw_frame:   scene_events → begin (damage, paint, pins) → build_layer(root) [đệ quy viewport: build, KHÔNG encode]
              → choose_path (có thể tạo R qua ensure_persistent; pin R nếu F/P/C)
              → plan.validate → encode mọi pass vào encoder của khung (tạo buffer instance ở đây)
              → ghi Copy R → đích nếu có
caller:       [PostMultiplied: pass chia alpha vào CÙNG encoder] [offscreen: copy đích → buffer đọc về vào CÙNG encoder]
              → timer: resolve query + copy vào CÙNG encoder → Gpu::submit_frame()  (queue.submit DUY NHẤT)
              → map_async timestamp → targets.end_frame(now, pins) → retained.record / trả nợ (3.8) → present / chờ đọc về
```

- `Gpu` giữ `frame: Option<FrameEncoder>` (encoder + `FramePins` + mốc timer). `Gpu::submit_frame()` là **chỗ duy
  nhất** gọi `queue.submit` cho việc vẽ của khung, và đếm `work.submits` (trường `pub(crate)` của `FrameWork`, không
  công khai; Q-1). `Gpu::discard_frame()` bỏ encoder không submit.
- **Vẽ lại vì atlas đầy** (`offscreen.rs:657-671`): lần vẽ đầu **không submit**; `discard_frame` bỏ encoder, quay
  timer về mốc (3.7), `targets.end_frame` nhả ô. Lần vẽ thứ hai dựng kế hoạch mới. Hôm nay lần đầu đã submit (lãng
  phí GPU); sau RT1 khung vẽ lại vẫn một submit. Máy trạng thái `R` không đổi: lần đầu đã ghi "atlas đầy" ⇒ `R` Cũ,
  lần hai đi F (`gpu/draw.rs:294-299`, `offscreen.rs:658-661`).
- **Thứ tự `end_frame`:** hôm nay `viewports.end_frame()` chạy sau submit lớp chính (`gpu/draw.rs:300`). Sau RT1 nó
  chạy sau `submit_frame` (do người gọi `draw_frame`), vì kế hoạch chưa submit vẫn tham chiếu ô. Bất biến E-1 (4.1).
- **Atlas glyph:** `write_texture` của glyph chạy ngay khi dựng instance (staging của wgpu) và mọi lệnh vẽ của khung
  chạy sau submit duy nhất. Đúng khi và chỉ khi trong một khung không ô atlas nào bị ghi hai lần. Hôm nay atlas chỉ bị
  xoá ở đầu khung (`reset_if_overflowed`, `gpu/draw.rs:213`), và ô chỉ được cấp mới trong khung. Bất biến A-1 (4.1),
  test GPU T-atlas (7.2).
- **Bộ đệm `paint` (gradient):** mỗi lớp tạo buffer riêng (`gpu/draw.rs:1002-1027`, `create_buffer_init`), không có
  buffer dùng chung ghi bằng `write_buffer`, nên hoãn submit không làm lớp sau ghi đè dữ liệu lớp trước (đã `grep`
  `write_buffer` trong `src/gpu`: không có ở mã không test).
- **Đối tượng bị thả khi encoder còn mở:** wgpu giữ tài nguyên mà command encoder tham chiếu. Không gọi
  `Texture::destroy()` (H5 của ADR 0014 9.4); pool chỉ thả handle.

### 3.5 Kế toán instance khi hoãn encode

Hôm nay byte instance của lớp con rời `pending_instance` ngay sau khi con submit (`gpu/draw.rs:709`, `:719`). Sau RT1
mọi lớp sống tới encode/submit: dữ liệu CPU (`Vec<u8>`) của mọi lớp, rồi buffer GPU của mọi lớp.

- **Thiết kế:** sau khi dựng xong một viewport, `pending_instance += con.used()` và **giữ** tới
  `submit_frame`/`discard_frame` (đặt lại về 0). Lớp cha nhận chỗ trên tổng đó. Phép tính `Accounting::totals` không
  đổi (`resource/mod.rs:329-341`). Đây là con số đúng: bộ nhớ đó sống thật. KHÔNG cộng `blit` (sửa theo PM, 11.7 điểm
  1): instance blit 64 B của viewport được ghi ngay vào lớp cha sau khi dựng con, nên đã nằm trong `build.used()` của
  cha. Phép tính: viewport 4 hình (4 × 64 B = 256 B) trong lớp cha rỗng thì phần sống là 256 B (con, trong
  `pending_instance`) + 64 B (blit, trong `build.used()` của cha) = 320 B; cộng thêm `blit` vào `pending_instance` sẽ
  ra 384 B, tức 64 B đếm hai lần mỗi viewport.
- **Hệ quả:** với ngân sách sát và nhiều viewport, khung có thể bỏ primitive hoặc viewport sớm hơn hôm nay. Ảnh của
  test không đặt ngân sách sát không đổi. Test ngân sách (`tests/budget*.rs`, `qa_p5_budget`, `hardening_repro*`) có
  thể đổi số `over_budget`/`viewports_skipped` nếu có viewport. Chưa kiểm: RT1-b chạy cả bộ. PM đã quyết (Q-7):
  chấp nhận đổi hành vi, **nhưng** b2 phải liệt kê **từng** test ngân sách đổi kết quả, mỗi dòng gồm: tên test, chỉ số
  đổi (`over_budget`, `viewports_skipped`, `primitives_skipped`, lỗi `Budget`…), số **trước** (trên `main`) và
  **sau** (trên b2), và lý do cụ thể bằng phép tính byte (Σ byte instance của viewport nay nằm trong
  `pending_instance`). PM duyệt danh sách trước khi đi tiếp b3. **Không** nới ngân sách của test nào để giữ kết quả
  cũ; test đổi khẳng định chỉ sau khi PM duyệt dòng của nó.
- Encode tạo buffer của từng lớp rồi thả `Vec` của lớp đó ngay, nên đỉnh CPU lúc encode không vượt đỉnh lúc dựng.

### 3.6 Một submit mỗi khung, R-1 và cách đo

| Đường | Hôm nay (suy ra từ mã) | Sau RT1 |
|---|---|---|
| Offscreen `render` | `1 + M` + 1 đọc về (+1 timestamp ở `GpuTimings`) (+ `1 + M` nữa nếu vẽ lại) | **1** (vẽ + chép `R` + resolve timestamp + copy đọc về trong một encoder) |
| Cửa sổ | `1 + M` (+1 `PostMultiplied`) (+1 timestamp) | **1** |
| Thang thu hồi texture (`gpu/textures.rs:604`, `queue.submit([])` để đẩy upload và chờ) | chỉ khi ngân sách thiếu | giữ nguyên, ngoài encoder của khung. Bản cài (11.16 điểm 5): `queue.submit([])` của `wait_idle` không qua `Gpu::submit_frame` nên KHÔNG vào `FrameWork::submits`; không có bộ đếm `reclaim_submits`. RA-17 giữ bằng test quét nguồn `queue_submit_lives_only_in_submit_frame_and_wait_idle` (`gpu/context.rs`: `queue.submit` chỉ ở `submit_frame` và `wait_idle`) |

**R-1 (thời điểm GPU bắt đầu).** Hôm nay GPU vẽ viewport con trong lúc CPU còn dựng lớp cha. Sau RT1 GPU chỉ bắt đầu
sau khi CPU dựng và encode xong cả khung. Độ trễ thêm tối đa ≈ min(thời gian GPU của các viewport, thời gian CPU dựng
phần còn lại của khung) (suy luận). Khung không viewport: không đổi (một submit cả trước và sau).

Đo:
1. Bằng chứng tất định (home1, CI): `submits = 1`, `passes = 1 + M`, ảnh A/B giống từng byte (6).
2. Số ms (RTX, nợ #116): `examples/frame_report.rs` thêm chế độ `viewports` (M ∈ {0, 4, 15}), ABBA A = `main`,
   B = nhánh RT1, ≥ 24 vòng, script theo mẫu `changes/WP-SHADOW-perf/run.sh`. Chỉ số: `frame_ns` p50/p95 (offscreen:
   gồm chờ đọc về, tức là thước đo độ trễ "submit → xong"), `encode_ns`, `GpuSample::ns` ghép theo `attempt_id`
   (chỉ lấy mẫu của 200 khung đo, vẽ thêm tối đa 8 khung để thu mẫu trễ, như `frame_report.rs:731-804`).
3. Trên home1: chạy cùng ABBA nhưng **nói thẳng** là adapter phần mềm không phân giải 5 % (như SHADOW-b 11.4).

**Phương án lùi R-1** (ADR 8 R-1 "cho phép chia nhóm submit nếu số đo đòi"): `FrameEncoder::flush()` nội bộ, gọi sau
nhóm viewport khi `M ≥ M_SPLIT` (hằng nội bộ, mặc định tắt). Chỉ bật khi số RTX đòi và PM duyệt; bộ đếm `submits` cho
thấy ngay.

### 3.7 Timestamp theo nhóm pass, ghép `attempt_id`

- **Vòng không chặn** (`gpu/frame_timer.rs`): giữ `FRAME_TIMER_SETS`, `MAX_TIMED_PASSES = 16`, `next_pass`. Thêm:
  mỗi cặp query ghi `PassGroup` (`groups: [PassGroup; MAX_TIMED_PASSES]` trong `TimerSet`); `submit` đổi thành
  `record_resolve(&mut encoder)` (resolve + copy vào encoder của khung) và `after_submit()` (`map_async`); `harvest`
  trả thêm tổng ns theo nhóm (nội bộ). `GpuSample { attempt_id, ns }` giữ nguyên nghĩa: `ns` = tổng mọi pass đo được,
  `attempt_id` = lần thử đã submit. Với một submit, mọi pass của một lần thử nằm trong một submit, nên mẫu luôn đủ
  pass của lần thử đó (trừ pass vượt trần, đếm `gpu_passes_untimed` như hôm nay).
- **Mốc và quay lại:** `FrameTimer::mark()` trước lần vẽ, `rewind(mark)` khi `discard_frame`, để cặp query của lần
  vẽ bị bỏ không bị resolve (query chưa ghi). Bất biến T-2 (4.1).
- **Timer đồng bộ cũ** (`gpu/timer.rs`, benchmark offscreen): C-10. `pass_writes(i)`, `record_resolve(encoder, n)`,
  `collect` đọc sau lần chờ đọc ảnh về của `render` (không thêm lần chờ). `take_gpu_time_ns` không đổi chữ ký và nghĩa.
- **Pass chia alpha** (`PostMultiplied`): đã nhận chỗ ghi timestamp như mọi pass (`gpu/unpremultiply.rs:232`, `:238`,
  `:261`). RT1 giữ, gắn nhóm `Scene` (pass cuối của cảnh).
- Số theo nhóm: PM quyết (Q-3) nội bộ tới WP-BLUR; có test trong crate (`Scene + Viewport = ns`).

### 3.8 Quan hệ với `MemoryLedger` và `ResourceLedger`

| Phần | WP-RT1 | Hoãn (WP nào) |
|---|---|---|
| Mục rảnh của pool vào `GpuLayer` qua `macon.viewport_pool` (đặt trước cuối khung, bị từ chối thì thả, cắt theo hạn mức sau sự kiện và cuối khung) | Có, giữ đúng cách PR #97; thêm `N_IDLE`/`T_IDLE` | |
| `R` vào `GpuLayer` qua `macon.scene_target` (`min_bytes`, `try_reserve` trước khi tạo) | Có, không đổi (`Retained` vẫn là chủ của đặt trước) | |
| Mục đang dùng trong khung (nhóm Khung) | Chỉ trần cứng `Accounting`, không vào `MemoryLedger` | |
| `FramePins` + mọi hàm đuổi của pool và `R` nhận `&FramePins` | Có (pool, `SceneRoom::evict_idle`, `Retained::fit_to_quota`/`shed_scene`) | LayerCache: WP-LAYER/FXCACHE |
| `pinned_over_quota_bytes` | Có: cuối khung, trước khi nhả pin, đo `max(0, held(scene_target) − quota)` nếu `R` bị pin; cộng `max(0, held(viewport_pool) − quota)` phần nằm ở mục pool bị pin (`InUse{reserved: true}`, C-19). Ghi `FrameStats`. Rồi **trả**: cắt `R` (về Vắng, `SceneEvent` hạn mức) và cắt pool | Nợ do grant mở: G3 |
| Lịch cắt trả nợ | Cuối khung (sau submit, khi pin nhả), cộng các điểm hiện có (sau sự kiện app) | Sau `commit` grant: G3 |
| Yêu cầu bỏ `R` khi `R` bị pin | `scene_release_pending`: hoãn tới đầu khung kế (QĐ-14) | |
| Target vào `ResourceLedger` (một sổ) | **Không** (C-1) | G3 |
| `pending_release` của target | Không (C-2) | G3 / M-3 |
| `B_eff` cho `EffectTransient` (ADR 0019 8.2) | Không | WP-LAYER/WP-BLUR |
| Huỷ-dựng-lại kế hoạch một lần, `plan_rebuilds` | Không có đường nào cần (không hiệu ứng; `R` chỉ bị thả trước `choose_path`) | WP-LAYER |

Đổi hành vi nhỏ: hôm nay `R` vượt hạn mức chỉ bị cắt ở `fit_memory` (sau sự kiện app); sau RT1 cũng bị cắt ở cuối
khung. Ghi `RELEASE_NOTES`.

### 3.9 `R` thành `SceneTarget` của pool; E-D3b vẫn chạy

- `Retained` mất trường `texture`; giữ `machine`, `memory` (`macon.scene_target`), `ledger`, `enabled`, `pending`.
  `sync_texture` → `targets.ensure_persistent(device, TargetOwner::Scene, desc_R, pins)` (trước khi pin `R`) với
  `desc_R = { size: physical, format: Output, samples: 1, usage: ATTACHMENT | SAMPLED | COPY_SRC }`, đúng mô tả của
  ngoại lệ E-D3a. `drop_scene` (máy trạng thái) → `targets.drop_persistent(Scene)`. `scene_targets_created` đếm khi
  `ensure_persistent` báo `created`. `copy_to` thành pass `Copy` của kế hoạch.
- `SceneRoom` (`gpu/draw.rs:142-174`) giữ `&mut TargetPool` thay `&mut ViewportPool`; `hard_fits` dùng
  `targets.bytes_transient()` (thay `viewports.bytes()`); `evict_idle` → `targets.release_idle(pins)`.
- `SceneHolder` (`gpu/admit.rs`) đọc byte `R` từ pool. `held_without_scene` không còn trừ tay (`gpu/draw.rs:334-336`).
- Máy trạng thái `gpu/retained/policy.rs` **không đổi**. Test `src/offscreen/retained_tests.rs` (D ≡ F từng byte, byte
  `R` đúng ở sổ, `R` bị thả trước mọi primitive) phải xanh không sửa khẳng định nào.
- **E-D3b:** P = pass `Draw` lên `Persistent(Scene)` với `Load`, `region` = hộp bao vùng hỏng (lượt vẽ cắt theo vùng
  hỏng như E-D3 thiết kế), rồi `Copy`. C = chỉ `Copy`. `PlanEnv::scene_valid` = máy trạng thái báo Hợp lệ. K2/K4 từ
  chối P/C khi `R` không Hợp lệ. WP-RT1 thêm test CPU cho hai dạng kế hoạch này (chưa có đường thật: `PathCaps`
  vẫn `default()`, `gpu/draw.rs:347`).

### 3.10 API công khai

Không đổi chữ ký nào. Thêm (struct đã `#[non_exhaustive]`, ADR 0015 QĐ-12 và QĐ-14 đã nêu tên; kiểu do kế hoạch chọn
vì ADR không ghi):

```rust
// profile.rs — FrameStats
pub targets_created: u64,          // texture target tạo trong lần thử (pool: tạm + bền, gồm R); QĐ-12
pub transient_peak_bytes: u64,     // đỉnh byte target tạm của kế hoạch lần thử; QĐ-12
pub pinned_over_quota_bytes: u64,  // nợ hạn mức của mục bị pin, đo cuối khung trước khi trả; QĐ-14
```

Ba trường là bộ đếm tất định ở mức `Counters` trở lên, `0` ở `Off` (như các bộ đếm khác). `FrameStats::passes` giữ
nghĩa (render pass; pass `Copy` không đếm); tài liệu của nó (`profile.rs:246-248`) thêm câu "chép `R` không phải
pass". Cập nhật `docs/SDK.md` (mục profiler, viewport), `docs/RELEASE_NOTES.md` (một submit, `N_IDLE`, cắt `R` cuối
khung, ba trường). Không thêm trường `ResourceStats` (C-14, Q-2). `ResourceStats::{viewport_textures,
viewport_textures_created}` giữ nghĩa: đếm ô loại `Viewport` của pool (ADR 0015 4.2 cuối).

PM đã quyết (Q-2): thêm ba trường này ở RT1-b (b6); WP-T4 gom các trường còn lại. Số submit (`work.submits`) và
thời gian GPU theo nhóm pass **không** công khai (Q-1, Q-3).

### 3.11 Rà lỗi cùng loại: ca "chưa có dữ liệu" ở đầu đời (mục 3)

Lỗi chặn của review r1 là một giá trị (`since`) được dùng trước khi có nguồn (đồng hồ chưa đọc ở khung đầu). Đã rà
toàn bộ mục 3 tìm mọi giá trị đọc ở lần đầu, khi đối tượng vừa tạo, sổ chưa gắn, hay bộ đếm chưa có mẫu:

| # | Chỗ (mục) | Ca đầu đời | Kết luận |
|---|---|---|---|
| RA-1 | 3.2 `since` của ô `Idle` | khung đầu chỉ có `InUse`, chưa có mốc rảnh | **Lỗi, đã sửa**: `since` không `Option`, lấy từ `t` đọc ở chính `end_frame` chuyển ô sang `Idle`; luôn có vì bước chuyển chỉ chạy khi đã đọc `t` (3.2 "Đồng hồ", "`since`"), ví dụ khung đầu ở 3.2, ca T-idle-first (7.1, 7.2) |
| RA-2 | 3.2 thứ tự bước của `end_frame` | bản cũ không nói ô vừa chuyển `Idle` ở bước 1–2 có bị bước 3 tăng `idle` và tính tuổi trong cùng lần gọi không: nếu có thì ô dùng ở khung đầu bị đếm `idle = 1` ngay | **Lỗi cùng loại (không rõ thứ tự), đã sửa**: tính tuổi ô `Idle` cũ **trước**, chuyển ô `InUse` sau |
| RA-3 | 3.2 đồng hồ đứng, lùi | khung đầu và khung kế cùng `t` (đồng hồ giả chưa tiến, hoặc hai khung trong một tick) | Đã nêu: tuổi = `saturating_duration_since`, ô vẫn bị thả theo `N_IDLE`; thêm vào mô hình (4.4) |
| RA-4 | 3.2 `fit_to_quota` trước khung đầu | gọi sau sự kiện app khi pool rỗng | Không đọc đồng hồ (không có ô tạm), chỉ bước cắt; không có giá trị nào thiếu |
| RA-5 | 3.2 b2 → b5 | bước chuyển tiếp có `Idle` không có `since` | Đã loại: `book` có `since` từ RT1-a; b2 dùng `IdlePolicy { 0, Duration::MAX }`, không có trạng thái `since` tuỳ chọn |
| RA-6 | 3.2 không có khung sau | ô vừa rảnh ở khung cuối rồi app không vẽ nữa | Không phải thiếu dữ liệu mà là thiếu điểm kiểm: ô sống quá `T_IDLE` tới điểm kiểm kế tiếp (khung hoặc `fit_to_quota` sau sự kiện), vẫn trong hạn mức (P-1). Chấp nhận, như QĐ-5 "không thêm đánh thức"; ghi `RELEASE_NOTES` ở b5 |
| RA-7 | 3.2 `acquire` khi có nhiều ô cùng khoá | luật chọn dùng `idle`; ô `InUse` không có `idle` | Không lỗi: chỉ ô `Idle` là ứng viên, mọi ô `Idle` có `idle` và `since` |
| RA-8 | 3.2, 3.8 sổ chưa gắn (`memory = None`) | trước `attach_memory` hoặc ở test không có sổ | Bảng 4.2: ô dùng trong khung luôn được giữ, `reserved = false`, chỉ chịu `N_IDLE`/`T_IDLE`; `held` = 0. Offscreen gắn sổ trong `new` (`offscreen.rs:256`) nên không có khung nào chạy trước khi gắn |
| RA-9 | 3.8 `pinned_over_quota_bytes` khung đầu | `R` chưa có, hoặc cache chưa đăng ký | Nợ = 0 khi không có `CacheLink` hoặc khi cache chưa giữ byte nào; công thức `max(0, held − quota)` không đọc giá trị nào chưa có. Ghi rõ ở b6 |
| RA-10 | 3.3 `PlanEnv::scene` khung đầu | `R` Vắng: P/C không có nội dung | K2/K4 từ chối P/C; F ghi `R` bằng `Clear` trước `Copy` nên hợp lệ. `ensure_persistent` chạy trước `validate`, nên K11 thấy ô sống. Có ca CPU (7.1) |
| RA-11 | 3.4 `FrameTimer::mark()`/`rewind` lần thử đầu | chưa bộ query nào được dùng; adapter không có `TIMESTAMP_QUERY` | `mark` của timer mới là vị trí đầu; `rewind` về đó là không làm gì. Không có timer ⇒ `mark`/`rewind` là no-op. Thêm ca T-2 ở lần thử đầu tiên của bộ vẽ (7.2) |
| RA-12 | 3.7 timer đồng bộ cũ, query set lớn dần | khung đầu tạo set nhỏ (hôm nay 2 query) mà kế hoạch có `1 + M` pass | **Thiếu, đã bổ sung**: cỡ set tính từ `plan.passes.len()` **trước** encode; set nhỏ hơn thì tạo lại set và buffer resolve trước khi pass đầu ghi; pass vượt trần 2.048 không đo (C-10). Ca T-timer với `M = 20` ở **khung đầu** (7.2) |
| RA-13 | 3.7 vòng không chặn | lần thử đầu chưa có mẫu cũ để thu | Hôm nay đã đúng (`harvest` trả rỗng); không đổi |
| RA-14 | 3.9 `scene_targets_created` | lần `ensure_persistent` đầu | Đếm khi `created = true`, kể cả lần đầu; P-6 |
| RA-15 | 3.10 ba trường `FrameStats` | lần thử đầu, mức `Off` | `0` ở `Off` như các bộ đếm khác; ở `Counters` lần đầu có `targets_created` = số texture tạo (≥ 1 nếu có viewport) |
| RA-16 | 3.4 `scene_release_pending` | yêu cầu bỏ `R` trước khung đầu | Cờ khởi tạo `false`; yêu cầu khi `R` chưa có là không làm gì |
| RA-17 | 3.6 `reclaim_submits` | thang thu hồi chạy trước mọi khung | Kế hoạch: đếm vào lần thử đang mở; ngoài lần thử thì không vào `FrameStats` (như `queue.submit([])` hôm nay). Bản cài: không đếm ở đâu cả (`submits` chỉ đếm `submit_frame`), giữ bằng test quét nguồn (3.6, 11.16 điểm 5) |

## 4. Bất biến, bảng trạng thái, mô hình tham chiếu

### 4.1 Bất biến

| # | Bất biến | Kiểm ở |
|---|---|---|
| P-1 | Sau `end_frame` và sau `fit_to_quota`: `held(macon.viewport_pool) ≤ quota` | mô hình, `debug_assert` |
| P-2 | Ô `Persistent` không bao giờ được `acquire` trả cho yêu cầu tạm | mô hình |
| P-3 | Sau `end_frame`: không ô nào `InUse`; mọi ô được cấp trong khung đã ở `Idle` hoặc đã thả | mô hình, `debug_assert` |
| P-4 | Sau `end_frame` có đọc đồng hồ (giá trị `t`): mọi ô `Idle` có `idle ≤ N_IDLE` và `t.saturating_duration_since(since) < T_IDLE` | mô hình |
| P-10 | Mọi ô `Idle` có `since` (kiểu `Instant`, không `Option`), và `since` = giá trị `t` của lần `end_frame` chuyển ô từ `InUse` sang `Idle` gần nhất; ô `Idle` không dùng thì `since` không đổi | mô hình (mô hình ghi `t` của từng lần chuyển, so với `since` của cài đặt) |
| P-11 | Mỗi `end_frame`/`fit_to_quota` gọi nguồn thời gian **0 hoặc 1** lần: 1 khi và chỉ khi lúc gọi có ô tạm (`end_frame`) hoặc ô `Idle` (`fit_to_quota`) | mô hình (nguồn thời gian giả đếm số lần gọi) |
| P-5 | `bytes()` = Σ `w·h·bpp·samples` ô sống; `bytes_of(Scene)` = byte `R` báo ở `ResourceStats::scene_target_bytes` | mô hình, GPU |
| P-6 | `targets_created` tăng đúng 1 mỗi texture tạo; `viewport_textures_created` chỉ cho ô loại `Viewport` | mô hình |
| P-7 | Cờ `reserved` ⇔ khoản đặt trước ở cache: Σ byte ô `reserved` = `held` của cache giả (mô hình) / `CacheLink::held` (GPU) | mô hình, GPU |
| P-8 | Chỉ số ô (`PoolSlot`) không đổi từ `acquire` tới `end_frame` (không dồn giữa khung) | mô hình |
| P-9 | Không hàm đuổi nào thả ô có trong `FramePins` | mô hình (thử mọi hàm đuổi với pin ngẫu nhiên) |
| P-12 | Khi `R` bị pin: ô vật lý của `R` (chỉ số và mô tả) không đổi tới hết khung; `drop_persistent` và `ensure_persistent` khác mô tả trả `Deferred` (review r1 RT1-a) | mô hình (so sau mỗi bước khi `pins.scene()`), `s4_pinned_scene_keeps_its_slot_when_the_desc_changes` |
| P-13 | Mọi ô của sổ có `checked_bytes` khác `None`; mọi tổng byte của sổ cộng bão hoà | mô hình (thao tác `TooLarge`), `unrepresentable_descs_are_refused`, `byte_sums_of_two_large_slots_saturate` |
| B-1 | `gpu_bytes_held` tính byte `R` đúng một lần | GPU (`retained_target_bytes_are_exact_in_the_ledger`) |
| PL-1 | Kế hoạch được encode đã qua `validate` (K1–K11) | `debug_assert` trong `encode`, test CPU |
| PL-2 | Mỗi `PoolSlot` có tối đa một `TargetId` trong kế hoạch (K12, `declare`) | mô hình kế hoạch (1), phép phá 11, `two_ids_on_one_slot_are_rejected` |
| E-1 | `targets.end_frame` chạy sau `submit_frame` hoặc `discard_frame`, đúng một lần mỗi `draw_frame` | `debug_assert` (cờ `frame` của `Gpu`), test trong crate |
| S-1 | Mỗi lần thử vẽ không qua thang thu hồi: `work.submits == 1`; `queue.submit` chỉ xuất hiện ở `Gpu::submit_frame` và `gpu/textures.rs` `wait_idle` (mã không test) | test GPU trong crate; test quét nguồn (như `window_path_sources_never_wait_for_the_gpu`) |
| A-1 | Trong một khung, không ô atlas glyph nào bị ghi hai lần | `debug_assert` trong `text_render` (đếm lần reset trong khung = 0 sau khi dựng bắt đầu); test GPU T-atlas |
| T-1 | Mẫu GPU của lần thử `k` chỉ chứa pass của lần thử `k` | test GPU trong crate (như `gpu_sample_matches_the_attempt_that_submitted_it`) |
| T-2 | Lần vẽ bị bỏ không để lại cặp query nào trong bộ của lần thử | test GPU (atlas đầy ở `GpuTimings`) |
| D-1 | Nợ `pinned_over_quota_bytes` của khung `f` đã trả trước khi khung `f+1` bắt đầu: sau `end_frame`, `held ≤ quota` cho mọi cache của bộ vẽ | mô hình, GPU (hạn mức giảm giữa khung qua móc test) |

### 4.2 Bảng trạng thái của một ô `TargetPool`

Trạng thái: **S0** (chưa có ô), **S1** `InUse{reserved: false}`, **S2** `InUse{reserved: true}`, **S3** `Idle{idle:
n, since: s, reserved: r}` (`s: Instant`, luôn có, P-10), **S4** `Persistent(owner)`. `t` là giá trị duy nhất đọc từ
nguồn thời gian trong lần gọi (3.2 "Đồng hồ"); tuổi = `t.saturating_duration_since(s)`. `InUse` chỉ tồn tại giữa
`draw_frame` và `end_frame` của nó (P-3). Mỗi cặp (trạng thái, sự kiện) có đúng một dòng; ô "không áp dụng" là cặp
không thể xảy ra, có `debug_assert` nếu ghi rõ.

| Trạng thái | Sự kiện | Kết quả |
|---|---|---|
| S0 | `acquire(desc)`, không ô `Idle` nào khớp | tạo ô ⇒ S1, vào `pins`; `targets_created += 1` (`viewport_textures_created += 1` nếu loại `Viewport`) |
| S0 | `end_frame` | pool không có ô tạm ⇒ **không** đọc đồng hồ; không đổi gì (P-11) |
| S0 | `fit_to_quota` ngoài khung | không có ô `Idle` ⇒ không đọc đồng hồ; không đổi gì |
| S0 | `ensure_persistent(owner, desc)` | tạo ô ⇒ S4, `targets_created += 1`, báo `created` (cả khi pin `R` đã bật: không có ô cũ để giữ) |
| mọi trạng thái | `acquire(desc)` / `ensure_persistent(owner, desc)` với `desc.checked_bytes() = None` | `TooLarge`; không đổi gì (không ô, không pin, không đếm) |
| S0 | `release_idle`, cắt hạn mức, `drop_persistent`, `attach`, đồng hồ đứng/lùi | không đổi gì |
| S1 | `acquire` (bất kỳ) | không là ứng viên (đang dùng); yêu cầu khác được ô khác hoặc ô mới |
| S1 | `end_frame` (có ô tạm ⇒ đã đọc `t`) | bước 2: có sổ và `try_reserve` được ⇒ S3 `{0, since: t, reserved: true}`; bị từ chối ⇒ thả; không gắn sổ ⇒ S3 `{0, since: t, reserved: false}` |
| S1 | `release_idle(pins)` giữa khung | giữ (ô nằm trong `pins`, P-9) |
| S1 | cắt hạn mức, `fit_to_quota` | không áp dụng ngoài khung (P-3, `debug_assert`); giữa khung: giữ (chưa vào hạn mức) |
| S1, S2 | `ensure_persistent`, `drop_persistent` | không đổi (chỉ chạm S4 của `owner`) |
| S1, S2 | `attach` sổ mới | không áp dụng: `attach` chỉ gọi ngoài khung (`debug_assert`) |
| S1, S2 | đồng hồ đứng/lùi | không áp dụng (`InUse` không có trường thời gian) |
| S2 | `acquire` (bất kỳ) | không là ứng viên |
| S2 | `end_frame` | bước 0 đo phần vượt hạn mức nằm ở ô này vào nợ (C-19, 3.8); bước 2 ⇒ S3 `{0, since: t, reserved: true}` |
| S2 | `release_idle(pins)` giữa khung | giữ (bị pin) |
| S2 | hạn mức giảm giữa khung | giữ (bị pin); phần vượt tính nợ ở `end_frame`, trả ở bước 3 cùng lần gọi |
| S3 | `acquire(desc)` khớp khoá đầy đủ | ⇒ S1/S2 theo cờ `r`; bỏ `idle` và `since`; vào `pins`. Nhiều ô khớp: `idle` nhỏ nhất, rồi chỉ số nhỏ nhất |
| S3 | `acquire` khác khoá | không đổi |
| S3 | `end_frame`, ô không dùng trong khung | bước 1 (trước bước 2): `idle = n + 1`; thả nếu `n + 1 > N_IDLE` hoặc tuổi `≥ T_IDLE`; ngược lại S3 `{n + 1, since: s}` (`since` **không** đổi) |
| S3 | `fit_to_quota` ngoài khung | đọc `t` (có ô `Idle`); thả nếu tuổi `≥ T_IDLE`; `idle` không đổi; rồi cắt hạn mức |
| S3 | cắt hạn mức (bước 3, `fit_to_quota`) | thả theo thứ tự `idle` lớn, `since` cũ, chỉ số lớn, tới khi `held ≤ quota` |
| S3 | `release_idle(pins)` | thả (ô `Idle` không bao giờ trong `pins`) |
| S3 | `attach` sổ mới | thả (đặt trước thuộc sổ cũ) |
| S3 | `ensure_persistent`, `drop_persistent` | không đổi |
| S3 | đồng hồ đứng (`t = s`) hoặc lùi (`t < s`) | tuổi = 0; ô vẫn bị thả khi `idle > N_IDLE` (không sống vô hạn) |
| S4 | `acquire` (bất kỳ) | không bao giờ khớp yêu cầu tạm (P-2) |
| S4 | `end_frame`, `fit_to_quota`, `release_idle`, cắt hạn mức của pool | không đổi; không tính là "ô tạm" khi quyết có đọc đồng hồ không. Chủ tự cắt qua cache của nó (`macon.scene_target`) |
| S4 | `ensure_persistent(owner, desc)` cùng `desc` | dùng lại, `created = false` |
| S4 | `ensure_persistent(owner, desc')` khác `desc`, ô **không** bị pin | thả ô cũ, tạo ô mới ⇒ S4, `targets_created += 1`, `created = true` |
| S4 | `ensure_persistent(owner, desc')` khác `desc`, ô bị pin | `Deferred { kept }`: không đổi gì (P-12); lần gọi đầu sau `end_frame` thay ô |
| S4 | `drop_persistent(owner)` | thả (nếu `R` bị pin: hoãn tới đầu khung kế, `scene_release_pending`, 3.8) |
| S4 | `attach` sổ mới | thả (chủ bị bỏ đăng ký trước, như `Gpu::attach_memory`) |
| S4 | đồng hồ đứng/lùi | không áp dụng |

Bước 0 của `end_frame` (đo nợ, 3.8) chạy trước bước 1; nó không đọc đồng hồ. Không gắn sổ (`memory = None`, chỉ test):
ô dùng trong khung luôn được giữ (như `gpu/viewport.rs:278`), `reserved = false`, chỉ chịu `N_IDLE`/`T_IDLE`.

Ca khung đầu, đủ cặp: khung 1 (S0 → `acquire` → S1 → `end_frame`, đọc `t1` → S3 `{0, t1}`); khung 2 không viewport
lúc `t1 + 1,5 s` (S3 → `end_frame`, đọc `t2` → thả vì tuổi). Cùng kịch bản với đồng hồ đứng (`t2 = t1`): S3 `{1,
t1}`, `{2, t1}`, rồi thả ở khung 4 vì `idle = 3 > N_IDLE`.

### 4.3 Bảng trạng thái của `FramePlan` (một lần thử)

| Trạng thái | Sự kiện hợp lệ | Kế tiếp | Sự kiện cấm (⇒ `debug_assert`) |
|---|---|---|---|
| `Building` | `declare`, `push`, `acquire` ô (vào pins), bỏ viewport (nhả ô ngay) | `validate` ⇒ `Sealed` hoặc `Rejected` | `encode`, `submit` |
| `Sealed` | `encode` | `Encoded` | `push`, `declare` |
| `Rejected` (bản phát hành) | bỏ nhóm lỗi (C-9) rồi `validate` lại **một** lần | `Sealed`, hoặc khung đi D không viewport | lặp lần hai |
| `Encoded` | `submit_frame` ⇒ `Submitted`; `discard_frame` (vẽ lại) ⇒ `Discarded` | | `push`, `validate` |
| `Submitted` | `targets.end_frame`, nhả pin, trả nợ | `Retired` | `encode` thêm |
| `Discarded` | `targets.end_frame` (ô về `Idle`/thả như thường), timer `rewind` | `Retired` | `submit_frame` |
| `Retired` | (kế hoạch bị huỷ) | — | mọi thao tác |

### 4.4 Mô hình tham chiếu ngẫu nhiên (CPU, mọi job CI)

Không thêm dependency: PRNG xorshift64* có seed (như test ngẫu nhiên WP-GRAD/SHADOW và `resource/ledger/tests.rs`).

**Mô hình pool** (`gpu/targets/tests.rs`, ≥ 2.000 seed × 200 bước): mô hình là một `Vec` bản ghi `(desc, lifetime,
state, idle, since, reserved)` viết thẳng theo bảng 4.2, không tối ưu, cộng sổ giả `QuotaBook {quota, held}`. Cài đặt
`PoolBook` chạy song song trên cùng chuỗi thao tác sinh ngẫu nhiên:
`begin_frame`; `acquire(desc)` với desc rút từ 6 khoá (2 cỡ × 3 tổ hợp usage/samples, gồm `samples = 4`), 3 % là
mô tả tràn `u64` (`TooLarge`); `ensure_persistent(Scene, desc, pins)` (5 % tràn) / `drop_persistent`; pin `R` giữa
khung (thay ô bị hoãn khi đang pin, P-12); `set_quota(q)` (tăng, giảm, về 0); `fit_to_quota`;
`release_idle(pins)`; `end_frame(now)`; `attach` (sổ mới); hạn mức từ chối ngẫu nhiên. Đồng hồ giả là một bước
thời gian riêng trong chuỗi thao tác: tiến 0–1,5 s (vượt `T_IDLE` thường xuyên), **đứng** (tiến 0, khoảng 1/4 số
bước) và **lùi** tới 0,5 s (khoảng 1/20 số bước, chỉ đồng hồ giả). Chuỗi luôn bắt đầu từ pool rỗng, nên mọi seed có
khung đầu đời; khoảng 1/4 seed ép khung đầu có viewport rồi tiến thời gian `> T_IDLE` ở bước kế. Nguồn thời gian
giả đếm số lần bị gọi. Sau **mỗi** thao tác so: tập ô (khoá, trạng thái, `idle`, `since`, `reserved`), `created`,
`viewport_created`, `bytes`, `held` sổ giả, số lần đọc đồng hồ; và kiểm P-1…P-11. Mô hình ghi `since` bằng giá trị
`t` của lần chuyển `InUse → Idle` mà nó tự tính, không đọc của cài đặt. Ca cố định thêm: bảng 6.2 (`p` = 1, 2, 3, 5,
60, hạn mức đủ và thiếu) với số mô hình ghi sẵn (mục 2.3 bảng (c), dòng "Mô hình"); T-idle-first (3.2: khung đầu có
viewport, khung 2 lúc `+1,5 s` ⇒ thả ở khung 2); T-idle-stalled (đồng hồ đứng ⇒ thả ở khung 4 do `N_IDLE`);
T-idle-two-ages (ô A rảnh lúc `t0`, ô B khác khoá rảnh lúc `t0 + 0,8 s`; lúc `t0 + 1,2 s` thả A, giữ B); T-idle-reuse (ô dùng
liên tục 5 s, vắng một khung, quay lại: không tạo texture mới); T-no-clock (60 khung không viewport, rồi
`fit_to_quota` với pool rỗng: 0 lần đọc đồng hồ).

**Mô hình kế hoạch** (`gpu/plan/tests.rs`, ≥ 2.000 seed):
1. *Kế hoạch tuỳ ý:* sinh 1–12 pass trên 0–6 target tạm + `Scene` + `Surface`, load/store/reads/Copy/resolve/samples
   ngẫu nhiên (khoảng một nửa hợp lệ). Mỗi khai báo sau khai báo đầu có 10 % khai lại ô của một khai báo trước:
   `declare` phải trả `SlotShared` (mô hình của `declare`), rồi khai báo trùng được dựng thẳng vào kế hoạch để kiểm K3
   theo ô vật lý. Kế hoạch dựng có `R` thì 30 % thêm một target chép từ `R` (cả đích hay vùng con) rồi được lớp chính
   lấy mẫu. Bộ kiểm tham chiếu viết O(n²) thẳng theo bảng K1–K11, chạy từng luật trên từng pass theo thứ tự; nội dung
   tìm bằng cách quét ngược, `Copy` vùng con (không phủ cả đích theo `pixel_box`) không quyết định nên quét tiếp. So: kết quả `Ok`/`Err(lỗi đầu tiên, pass)`; khi `Ok`, khoảng sống từng target và
   `transient_peak_bytes` (mô hình tính bằng cách duyệt từng chỉ số pass).
2. *Kế hoạch từ cảnh:* đường D/F/P/C với `R` Hợp lệ hoặc không, và một **danh sách phẳng** 0–20 viewport (không có
   C), 10 % cỡ 0. Bộ sinh bỏ viewport cỡ 0 ngay trong vòng lặp (mô phỏng luật bỏ của `draw.rs`, không gọi
   `FramePlan::viewport`), không sinh vị trí, không sinh viewport lồng. `FramePlan::viewport` và `root` cho kế hoạch;
   khẳng định: hợp lệ khi đầu vào hợp lệ (P/C chỉ khi `R` Hợp lệ); số pass `Draw` = 1 + số viewport được vẽ; pass con
   đứng trước pass cha; khung D không viewport có đúng một pass, đích `Surface`, `Clear`; khoảng sống và đỉnh byte.
   **Viewport lồng và viewport ngoài đích** là luật của `draw.rs` (`allow_viewports`, `viewport_placement`), không
   của kế hoạch: kiểm ở bước tích hợp RT1-b (b2), khi `draw.rs` dựng kế hoạch thật (review r1 RT1-a).
3. *Chèn lỗi:* lấy kế hoạch hợp lệ của (2), áp một trong 11 phép phá (đảo thứ tự con/cha, đổi `Clear` → `Load`, đọc
   chính mình, xoá pass ghi, `Discard` trước `Load`, khai thừa, `Surface` thành nguồn, `resolve_to` với 1 mẫu, ô
   chết, `Copy` thiếu usage, và từ review r1: hai id một ô, tức `declare` phải trả `SlotShared` rồi khai báo trùng dựng
   thẳng có pass ghi nó đọc viewport đầu) ⇒ phải bị từ chối đúng mã lỗi và đúng pass.

**Mô hình vòng đời khung** (`gpu/targets/tests.rs`, ≥ 2.000 seed): chuỗi lần thử với vẽ lại ngẫu nhiên (atlas đầy),
bỏ kế hoạch, pin `R`, hạn mức `scene_target` giảm giữa khung. Kiểm bảng 4.3 (thao tác cấm ⇒ lỗi trong mô hình),
E-1, P-3, D-1, và `pinned_over_quota_bytes` = số mô hình tính.

## 5. Thứ tự commit/PR, cổng, phương án lùi

Mỗi commit: nhỏ, tiếng Anh, mệnh lệnh, ≤ 60 ký tự. Trước khi báo xong mỗi PR: gate đầy đủ trên home1 (không lọc),
`python tools/generate_codemap.py` + `--check`; PM đẩy và mở PR; CI (gồm `check (windows-latest)`, tức WARP nếu
runner có) xanh.

### RT1-a — kế hoạch + phần CPU thuần (không đổi hành vi)

| Commit | Nội dung | Cổng của bước |
|---|---|---|
| a1 `Add the frame plan and its CPU checks` | `gpu/plan.rs` (kiểu 3.1, `validate` K1–K11, khoảng sống), test đơn vị từng luật | test CPU xanh; `#[cfg_attr(not(test), allow(dead_code))]` có ghi người nhận (RT1-b), như `gpu/textures.rs:70` |
| a2 `Add a reference model for frame plans` | mô hình 4.4 (1)–(3), ≥ 2.000 seed | 0 lệch |
| a3 `Add the target pool book` | `gpu/targets.rs` (chỉ `mod book`), `book.rs` (bảng 4.2, `N_IDLE` tham số), `FramePins`, trait `Quota` | test đơn vị |
| a4 `Add a reference model for the target pool` | mô hình pool + vòng đời khung, ca 6.2 | 0 lệch; bảng (c) mô hình khớp số ghi trong kế hoạch |
| a5 `Measure frame plan build time` | test `#[ignore]` bản release: dựng + `validate` kế hoạch của khung 1.000 hình (1 pass) và khung 15 viewport, 10.000 lần, p50/p95 | số ghi vào kế hoạch; chạy `cargo test --release` trên home1 |
| a6 `Record RT1-a results` | `changes/WP-RT1.md` mục 10, CODEMAP | |

Cổng PR RT1-a: gate đầy đủ; không thay đổi ở mã không test ngoài module mới; ≥ 2.000 kịch bản mỗi mô hình, 0 lệch;
dựng kế hoạch ≤ 0,05 ms p95 (home1, release; C-20). Lùi: revert PR (không có người gọi lúc chạy).

### RT1-b — viewport và `R` chạy qua kế hoạch, một submit

| Commit | Nội dung | Cổng của bước (mỗi bước gate đầy đủ trên home1) |
|---|---|---|
| b1 `Count frame submits` | `Gpu::submit_frame` là chỗ submit duy nhất của `draw.rs`/`offscreen.rs`/`unpremultiply.rs`/`frame_timer.rs`; `work.submits`; test quét nguồn; test GPU ghi số hôm nay (`1 + M` …) | số `submits` khớp bảng 3.6 cột "Hôm nay": biến suy luận thành số đo |
| b2 `Draw viewports through the frame plan` | `TargetPool` thay `ViewportPool` (`N_IDLE = 0`, không `T_IDLE`: hành vi cũ), dựng hai pha, `validate`, encode mọi pass vào **một encoder mỗi `draw_frame`**, kế toán instance 3.5 | golden + mọi test GPU xanh không sửa khẳng định, TRỪ các test ngân sách trong danh sách bị ảnh hưởng (xem dưới); ảnh A/B giống từng byte (mục 6); `viewport_textures_created` bảng (c) **bằng số đo hôm nay**; danh sách test ngân sách đổi (nếu có): từng test, chỉ số, số trước/sau, lý do theo phép tính byte; PM duyệt trước b3; chỉ SAU khi PM duyệt từng test thì sửa đúng các khẳng định đã duyệt (không sửa khẳng định khác), rồi TOÀN BỘ test xanh; không nới ngân sách (Q-7) |
| b3 `Submit each frame once` | offscreen: copy đọc về, resolve timestamp, timer cũ `2·n` query vào cùng encoder; cửa sổ: pass chia alpha, resolve; vẽ lại khi atlas đầy bỏ encoder + `rewind` | `submits = 1` (offscreen mọi mức đo, M ∈ {0, 1, 15, 16, 20}); `passes = 1 + M`; T-1, T-2; T-timer (7.2): khi `set_gpu_timing(true)` trả `true` thì `take_gpu_time_ns()` là `Some(ns)` với `ns > 0`; khi trả `false` thì `take_gpu_time_ns()` là `None` và test in `SKIPPED-CAPABILITY` (có đếm) |
| b4 `Move the scene target into the target pool` | `R` = `Persistent(Scene)`; `SceneRoom`, `SceneHolder`; xoá `SceneTexture`; pin `R`; `scene_release_pending` | `retained_tests` xanh không sửa khẳng định; B-1; ảnh A/B |
| b5 `Keep idle targets for two frames` | `IdlePolicy` thành `N_IDLE = 2`, `T_IDLE = 1 s` (nguồn thời gian của host đã nối từ b2, 3.2); câu làm rõ ở tài liệu `ProfileLevel::{Off, Counters}`; `RELEASE_NOTES` (gồm RA-6) | bảng (c) GPU = dòng "Mô hình" (test trong crate, đồng hồ giả); T-idle-first GPU (trong crate) và headless `TimeMode::Virtual` (7.2); `held` ≤ hạn mức |
| b6 `Report targets created and pinned debt` | ba trường `FrameStats` công khai (Q-2 đã chốt: thêm ở b6), trả nợ cuối khung, `SDK.md` | test trường; D-1 |
| b7 `Time frame passes by group` | `PassGroup` trong vòng timestamp | `Scene + Viewport = ns` |
| b8 `Add the WP-RT1 mutation kit` | `changes/WP-RT1-mutations/run.py` + `test_classify.py` (mẫu SHADOW) | ≥ 12 KILLED, nền PASS |
| b9 `Add a viewports mode to frame_report` + `Record RT1-b results` | ABBA, số, chưa kiểm | |

Cổng PR RT1-b: gate đầy đủ; golden byte-exact; S-1; `passes = 1` khung không hiệu ứng; mô hình T-pool khớp; kit đột
biến; ABBA home1 (ghi "không phân giải"); CI Windows xanh. PM đã quyết (Q-8): RT1-b merge khi chưa có số RTX, như
GRAD/SHADOW, với cổng thay thế là bộ đếm (`submits`, `passes`, `targets_created`) + ảnh A/B giống từng byte với `main`
(home1) + mô hình ngẫu nhiên (4.4). RTX p95 ≤ +5 % và R-1 là cổng **sau merge**, ghi nợ #116 (8.3).

**Phương án lùi.** b2 lỗi ảnh: dừng, không đi tiếp (b2 là bước rủi ro nhất; giữ `N_IDLE = 0` để mọi khác biệt là do
cấu trúc). b3 làm lệch timestamp: tách b3 làm hai (đọc về trước, timestamp sau). R-1 xấu trên RTX: `flush` theo nhóm
(3.6). Revert cả RT1-b: mở lại ngoại lệ E-D3a (PM ghi lại; ADR không phải sửa vì điều kiện đóng là "WP-RT1 merge").

## 6. Ngân sách đo được

| Chỉ số | Mục tiêu | Cách đo | Máy |
|---|---|---|---|
| Golden hiện có (viewport, `R`, damage D/F, gradient, shadow) | giữ nguyên | test golden hiện có (dung sai 3/255) **và** ảnh A/B: test `#[ignore]` vẽ bộ cảnh (17 golden GPU, `viewport_scene` 1×/1,25×/1,5×/2×, `profile_scene`, cảnh gradient và bóng của `tests/offscreen/paint.rs` và bóng, `R` bật F, 20 viewport, viewport có chữ) rồi in SHA-256 từng ảnh; chạy trên `main` và trên nhánh, so dòng. CI không có ảnh `main` để so: ở CI chỉ có golden hiện có và so ảnh trong cùng lần chạy (7.3) | A/B với `main`: home1. Golden và so trong cùng lần chạy: home1 + CI |
| `passes` khung không hiệu ứng, không viewport | 1 | bộ đếm (đo hôm nay: 1) | mọi máy |
| `passes` với `M` viewport | `1 + M` (không đổi) | bộ đếm (đo hôm nay: `1 + M`) | mọi máy |
| Số submit mỗi khung có `M` viewport | 1 (hôm nay suy ra `1 + M` + đọc về + timestamp) | `work.submits` (b1) | mọi máy |
| Dựng kế hoạch 1.000 primitive | ≤ 0,05 ms p95 | a5, release | home1 CPU (C-20) |
| `targets_created` chu kỳ `p` | = mô hình (bảng 2.3 (c)) | test GPU trong crate, đồng hồ giả; headless `TimeMode::Virtual` | home1 (adapter phần mềm, tên ở 2.3) + CI |
| Khung không hiệu ứng p95 | ≤ +5 % so `main` | ABBA ≥ 24 vòng `frame_report` | **RTX (nợ #116)**. home1: chạy nhưng ghi thẳng "adapter phần mềm, không phân giải 5 %", nghiệm thu bằng bộ đếm + ảnh A/B |
| R-1 với M viewport | báo số, không cổng | ABBA chế độ `viewports` | RTX; home1 chỉ ngữ cảnh |

## 7. Kiểm chứng

### 7.1 CPU (mọi job CI)

- Test từng luật K1–K11, khoảng sống, đỉnh; kế hoạch P/C (E-D3b) hợp lệ/không hợp lệ theo `R`.
- Bảng 4.2 và 4.3: mỗi ô một test.
- Mô hình 4.4: pool, kế hoạch (3 phần), vòng đời khung; mỗi mô hình ≥ 2.000 seed; seed lỗi in ra để chạy lại.
- Test quét nguồn S-1 và danh sách tệp không chờ GPU.

### 7.2 GPU (`llvmpipe` home1, job `gpu-linux`; module con `tests/offscreen/*.rs` hoặc `src/offscreen/*_tests.rs`)

- Toàn bộ golden và test GPU hiện có, không sửa khẳng định, ngoại lệ duy nhất là các test ngân sách do b2 liệt kê và PM đã duyệt từng test (Q-7; sau đó toàn bộ xanh) (`tests/offscreen.rs`, `paint.rs`, `retained_tests.rs`,
  `headless.rs:335-336` khẳng định `passes`, `frame_counters_are_equal_across_two_runs_of_the_same_scene`).
- T-viewport: ảnh A/B (mục 6).
- T-submit: `submits = 1` ở offscreen với M ∈ {0, 1, 15, 16, 20}, mọi mức đo, có và không `R`; vẽ lại khi atlas đầy
  vẫn 1.
- T-pool GPU: bảng (c) với đồng hồ giả (test trong crate gọi `render_attempt`/`draw_frame` với nguồn thời gian giả);
  hạn mức thiếu (`MemoryLedger` hạn mức nhỏ) ⇒ `targets_created` và `reserve_denied` khớp mô hình.
- T-idle-first GPU: (trong crate, đồng hồ giả) khung 1 có viewport, khung 2 không viewport lúc `+1,5 s` ⇒ sau khung
  2 `viewport_textures = 0` và `held(macon.viewport_pool) = 0`; khung 3 có lại viewport ⇒ `viewport_textures_created
  = 2`. Cùng kịch bản lúc `+0,5 s` ⇒ texture giữ, khung 3 dùng lại (`created = 1`). (tích hợp, headless
  `TimeMode::Virtual`) app vẽ viewport ở khung đầu, hẹn giờ 2 s, khung sau không viewport ⇒ `viewport_textures = 0`;
  bắt đột biến M-24 (pool đọc `Instant::now` thay nguồn của host: thời gian thật chỉ trôi vài ms).
- T-atlas: khung có chữ trong viewport và ngoài viewport, atlas gần đầy (cảnh `atlas_flood_scene`, `tests/offscreen.rs:298`)
  ⇒ ảnh bằng ảnh `main` (A/B), `overflowed` như `main`.
- T-timer: theo khả năng của adapter. Hai lần đo TÁCH RIÊNG, không chạy đồng thời: quy tắc loại trừ hiện tại (mã `gpu/context.rs`: vòng profiler chỉ chạy khi timer cũ tắt; `next_timed_pass` trả `None` khi timer cũ bật) GIỮ NGUYÊN ở WP-RT1, không thay đổi nghĩa timer cũ; nếu sau này muốn chạy đồng thời thì là thay đổi riêng có đặc tả và kiểm tương thích. Nhánh có `TIMESTAMP_QUERY` (`set_gpu_timing(true)` trả `true`): lần 1 tắt timer cũ, `GpuTimings`
  với M = 0, 4, 16: mẫu của chính lần thử (`attempt_id`), `gpu_passes_untimed` = `max(0, 1 + M − 16)` (đo hôm nay:
  0, 0, 1); tổng theo nhóm = `ns`; lần 2 bật timer cũ (và tắt `GpuTimings`): `take_gpu_time_ns()` là `Some(ns)`, `ns > 0`, và không panic với M = 20
  ở **khung đầu** của bộ vẽ (set query lớn dần, RA-12). Nhánh không có (`set_gpu_timing(true)` trả `false`): khẳng
  định `take_gpu_time_ns()` là `None`, `FrameStats::gpu` là `None` ở `GpuTimings`, khung vẫn ra ảnh và `submits = 1`;
  rồi `common::skip_capability(..)` in `SKIPPED-CAPABILITY` (CI đếm riêng, không bao giờ xanh giả ở nhánh có số đo).
  `llvmpipe` trên home1 báo có `TIMESTAMP_QUERY` (2.3 (a) `timestamp_query=true`); WARP chưa biết, CI Windows cho biết.
- T-pin: hạn mức `macon.scene_target` giảm giữa khung (móc test) ⇒ khung vẫn ra ảnh đúng, `pinned_over_quota_bytes`
  = số tính, `R` Vắng ở khung sau; `release_idle` gọi giữa khung không thả ô đang dùng.
- T-lifecycle (phần pool): 1.000 khung đổi cỡ ngẫu nhiên, sổ `macon.viewport_pool` và `gpu_bytes_held` về đúng giá trị
  khi viewport biến mất quá `N_IDLE` khung.

### 7.3 Độc lập adapter, WARP

CI chỉ có một commit, nên không so được ảnh với ảnh `main` vẽ trên cùng adapter. Test trên CI khẳng định bộ đếm (số
submit, `passes`, `targets_created`) và so ảnh **trong cùng lần chạy**: viewport vẽ qua kế hoạch so với cùng nội dung
vẽ thẳng (nền viewport đục, như `viewport_content_is_placed_clipped_and_layered`), và F so với D (`retained_tests`).
Ảnh A/B với `main` (mục 6) chỉ chạy trên home1. WARP: chỉ job `check (windows-latest)` (`cargo test --workspace`),
không chạy cục bộ.

### 7.4 Đột biến (≥ 12, mô tả trước; M-21–M-26 là nhóm đồng hồ/`since` thêm sau review r1; kit `changes/WP-RT1-mutations/run.py` theo mẫu SHADOW: vá trong bộ nhớ, đúng một lần khớp, khôi phục ở `finally`, từ chối chạy trong cây có `.git`, phân loại KILLED/SURVIVED/BUILD_ERROR/INFRA_ERROR/TIMEOUT, nền phải PASS)

Chuỗi "cũ" là mã **sẽ viết** ở RT1; kit chốt chuỗi đúng khi cài.

| # | Tệp | Cũ → mới | Test dự kiến đỏ |
|---|---|---|---|
| M-1 | `plan.rs` K2 | `if !written[id] {` → `if false {` | `validate_rejects_read_before_write`, mô hình kế hoạch (3) |
| M-2 | `plan.rs` K3 | điều kiện `reads.contains(&pass.target)` → `false` | `validate_rejects_read_write_same`, mô hình |
| M-3 | `plan.rs` K4 | `Load::Load if !has_content` → `Load::Load if false` | `validate_rejects_load_without_content`, kế hoạch P khi `R` Cũ |
| M-4 | `plan.rs` khoảng sống | `last[id] = i` → `last[id] = first[id]` | mô hình (khoảng sống, `transient_peak_bytes`) |
| M-5 | `book.rs` khoá | so `desc == want` → so `desc.size == want.size` (hành vi cũ) | `acquire_matches_the_full_key`, mô hình pool |
| M-6 | `book.rs` | bỏ điều kiện `lifetime == Transient` khi tìm ô | `persistent_is_never_lent`, P-2 |
| M-7 | `book.rs` `N_IDLE` | `idle > N_IDLE` → `idle >= N_IDLE` | ca `p = 3` (3 → 60), mô hình |
| M-8 | `book.rs` `T_IDLE` | `now - since >= T_IDLE` → `false` | `idle_entries_expire_after_t_idle`, mô hình |
| M-9 | `book.rs` `release_idle` | bỏ kiểm `pins` | P-9, mô hình |
| M-10 | `draw.rs` | `draw_layer` gọi lại `submit_layer` cho viewport (hành vi cũ) | T-submit (`submits = 1 + M`), quét nguồn S-1 |
| M-11 | `offscreen.rs` | đọc về dùng encoder + submit riêng | T-submit |
| M-12 | `frame_timer.rs` | `record_resolve` vào encoder riêng + submit | T-submit ở `GpuTimings` |
| M-13 | `draw.rs` thứ tự pass | đẩy pass lớp chính **trước** pass viewport | `validate` (K2) trong debug ⇒ panic test; golden `viewport_golden_1x` |
| M-14 | `draw.rs` kế toán | bỏ `pending_instance += con.used()` | test ngân sách viewport sát (mới, b2): khẳng định `over_budget` theo phép tính |
| M-15 | `context.rs` `discard_frame` | bỏ `timer.rewind(mark)` | T-2 |
| M-16 | `timer.rs` cũ | `pass_writes(i)` → luôn cặp 0/1 (hành vi cũ) | `legacy_timer_times_every_pass` (số cặp resolve = `passes`) |
| M-17 | `context.rs` | `gpu_bytes_held` cộng thêm `retained` lần nữa | B-1 `retained_target_bytes_are_exact_in_the_ledger` |
| M-18 | `retained.rs` | `drop_scene` không gọi `drop_persistent` | `retained_target_bytes_are_exact_in_the_ledger`, `retained_target_is_shed_before_any_primitive` |
| M-19 | `draw.rs` | `targets.end_frame` chuyển lên trước `submit_frame` | E-1 `debug_assert` ⇒ test GPU bất kỳ có viewport |
| M-20 | `context.rs` nợ | `pinned_over_quota_bytes = debt` → `= 0` | T-pin, mô hình vòng đời |
| M-21 | `book.rs` bỏ `since` | tuổi tính từ mốc chung của pool (`t` của lần `end_frame` trước) thay vì `since` của ô | T-idle-two-ages, mô hình (P-4, P-10) |
| M-22 | `book.rs` `since` = lúc pool xử lý ô lần cuối | bước 1 đặt lại `since = t` cho ô `Idle` không dùng, trước phép so tuổi (tức "mốc dùng/chạm lần cuối" thay vì "lúc chuyển rảnh") | T-idle-first (thả ở khung 2 thành thả ở khung 4), mô hình (P-10) |
| M-23 | `book.rs` không đặt lại `since` khi chuyển rảnh lần sau | `Idle → InUse` giữ `since` cũ, bước 2 không ghi `since = t` nếu đã có (cần trường ẩn trong ô) | T-idle-reuse, mô hình (P-10) |
| M-24 | `context.rs` / `offscreen.rs` sai đồng hồ | `targets.end_frame(Instant::now, …)` thay nguồn thời gian của host (`now` của `render_attempt`) | T-idle-first headless `TimeMode::Virtual`, T-pool GPU đồng hồ giả |
| M-25 | `book.rs` thứ tự bước | bước 2 (chuyển `InUse → Idle`) chạy trước bước 1 (tính tuổi) | bảng (c) `p = 3` (3 → 60), mô hình (RA-2) |
| M-26 | `book.rs` đọc đồng hồ | gọi `now()` cả khi không có ô tạm | T-no-clock (P-11) |

Thêm sau Codex review r1 của RT1-a (một đột biến cho mỗi đổi hành vi; chuỗi chính xác ở kit):

| # | Tệp | Cũ → mới | Test dự kiến đỏ |
|---|---|---|---|
| M-43 | `plan.rs` K12 | kiểm ô đã khai trong `declare` → `false` | `two_ids_on_one_slot_are_rejected`, mô hình (1), phép phá 11 |
| M-44 | `plan.rs` K3 | ô vật lý của target tạm → chỉ số id (hành vi trước sửa) | `two_ids_on_one_slot_are_rejected`, mô hình (1), phép phá 11 |
| M-45 | `plan.rs` K2 | `Copy` vùng con đánh dấu cả đích có nội dung (hành vi trước sửa) | `partial_copy_into_a_new_target_leaves_it_unwritten`, mô hình (1) |
| M-46 | `plan.rs` `declare` | hết `TargetId` vẫn nhận, id bão hoà (hành vi trước sửa) | `declare_stops_at_the_last_target_id` |
| M-47 | `book.rs` `ensure_persistent` | bỏ kiểm pin, thay `R` đang bị pin (hành vi trước sửa) | `s4_pinned_scene_keeps_its_slot_when_the_desc_changes`, mô hình pool (P-12) |
| M-48 | `book.rs` `acquire` | bỏ kiểm `checked_bytes` | `unrepresentable_descs_are_refused`, mô hình pool |
| M-49 | `book.rs` `ensure_persistent` | bỏ kiểm `checked_bytes` | `unrepresentable_descs_are_refused`, mô hình pool |
| M-50 | `book.rs` tổng byte | cộng bão hoà → cộng cuộn (như `.sum()` bản release) | `byte_sums_of_two_large_slots_saturate` |

## 8. Rủi ro, câu hỏi, chưa kiểm

### 8.1 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| RK-1 | R-1: một submit làm GPU bắt đầu muộn; cảnh nhiều viewport trễ hơn | đo RTX; `flush` theo nhóm (3.6) |
| RK-2 | Kế toán instance đúng hơn (3.5) đổi kết quả test ngân sách có viewport | b2 chạy cả bộ, liệt kê, PM quyết (Q-7) |
| RK-3 | Hoãn submit lộ giả định ẩn về thứ tự upload (atlas, buffer) | A-1, T-atlas, ảnh A/B; đã `grep` không có `write_buffer` ở mã không test |
| RK-4 | `N_IDLE = 2` làm VRAM giữ cao hơn sau khi viewport biến mất | trong hạn mức `GpuLayer` (P-1); `RELEASE_NOTES` |
| RK-5 | `T_IDLE` làm `targets_created` phụ thuộc đồng hồ trong test tích hợp | C-5: nguồn thời gian do host truyền; số chính xác ở test trong crate với đồng hồ giả và ở headless `TimeMode::Virtual`; `render` công khai chỉ khẳng định ca không phụ thuộc `T_IDLE` |
| RK-6 | RT1-b chạm `draw.rs`, `context.rs`, `offscreen.rs`, `surface.rs`, `unpremultiply.rs`, `frame_timer.rs`, `timer.rs`, `retained.rs` cùng lúc: va chạm làn L-DRAW (R-7) | làn tuần tự; RT1-b rebase trên `main` mới nhất trước mỗi lượt gate; commit nhỏ theo 5 |
| RK-7 | Đường cửa sổ (`surface.rs`, `PostMultiplied`) không chạy được trên CI và home1 không có màn hình | test trong crate cho `unpremultiply` (đã có GPU test ở `:400`, `:513`); ví dụ cửa sổ chỉ biên dịch; ghi "chưa kiểm cửa sổ thật" |
| RK-8 | Timer cũ: 2.048 pass trần mới (C-10) | tài liệu `set_gpu_timing` |
| RK-9 | wasm32: pool đọc `crate::time::Instant` | đã là seam web (`web-time`); job `wasm` biên dịch |

### 8.2 Câu hỏi cho chủ dự án / PM: PM quyết 2026-12-16

Giữ nguyên câu hỏi; dòng **PM quyết** là quyết định, kế hoạch đã làm theo (chỗ áp dụng ghi trong ngoặc).

- **Q-1** Có công khai số submit (`FrameStats::submits`) không? ADR không có. Mặc định: không, nội bộ.
  **PM quyết:** không công khai; `work.submits` nội bộ (3.4, 3.10).
- **Q-2** WP-RT1 thêm ba trường `FrameStats` (3.10) hay để WP-T4 gom mọi trường mới? Mặc định: thêm ở RT1-b (b6),
  vì T-pool và QĐ-14 cần chúng.
  **PM quyết:** thêm ba trường ở RT1-b (b6), vì ADR 0015 QĐ-12/QĐ-14 đã nêu và T-pool cần chúng; WP-T4 gom phần còn
  lại (3.10, C-14).
- **Q-3** Thời gian GPU theo nhóm pass có ra công khai ở WP-RT1 không, và dạng nào? Mặc định: nội bộ tới WP-BLUR.
  **PM quyết:** nội bộ tới WP-BLUR (3.7).
- **Q-4** Đổi tên `macon.viewport_pool` → `macon.target_pool` lúc nào? Mặc định: WP-LAYER (C-12).
  **PM quyết:** đổi ở WP-LAYER, không đổi ở RT1 (C-12).
- **Q-5** Đích trung gian `PostMultiplied` có vào pool (thêm `TargetOwner::Output`) ở WP sau không? (C-13)
  **PM quyết:** vào pool ở một WP sau, không ở RT1 (C-13, 8.3).
- **Q-6** Kế hoạch sai ở lớp chính (bản phát hành): có cần bộ đếm riêng không, hay chỉ `debug_assert` + rơi về D? (C-9)
  **PM quyết:** `debug_assert` + rơi về đường D; **chưa** thêm bộ đếm công khai (không thêm trường ngoài ADR); nếu cần
  đo thì bộ đếm **nội bộ** chỉ cho test (3.3).
- **Q-7** Nếu kế toán instance đúng (3.5) đổi kết quả test ngân sách: chấp nhận đổi hành vi (khuyến nghị) hay giữ cách
  đếm cũ và ghi nợ?
  **PM quyết:** chấp nhận đổi hành vi vì kế toán instance đúng hơn, **nhưng** b2 phải liệt kê **từng** test ngân sách
  đổi kết quả, với lý do cụ thể và số trước/sau; PM duyệt danh sách; không nới ngân sách (3.5, cổng b2).
- **Q-8** RT1-b merge khi chưa có số RTX (nợ #116), như WP-GRAD/WP-SHADOW, với cổng thay thế là bộ đếm + ảnh A/B?
  **PM quyết:** có, như GRAD/SHADOW, với cổng thay thế: bộ đếm + ảnh A/B giống từng byte + số submit/pass + mô hình
  ngẫu nhiên; nợ #116 ghi lại (cổng RT1-b, 8.3).
- **Q-9** Chấp nhận định nghĩa `N_IDLE` ở C-4 và pin `R` cả ở đường F (C-18)? (Đề xuất sửa chữ ADR, không sửa trong WP.)
  **PM quyết:** chấp nhận cả hai. Các đề xuất sửa chữ ADR 0015 (C-1, C-3, C-4, C-7, C-18) do PM gom vào **một** cập
  nhật ADR duyệt riêng; WP không sửa ADR.

### 8.3 Nợ ghi lại

- Target chưa qua `ResourceLedger` (C-1) → G3.
- `pending_release_bytes`, `gpu_layer_bytes`, `transient_peak_bytes` của `ResourceStats` → WP-T4/G3.
- Đích `PostMultiplied` ngoài pool (C-13) → một WP sau (Q-5).
- RTX: p95 ≤ +5 %, R-1 (#116): cổng sau merge của RT1-b (Q-8).
- Đề xuất sửa chữ ADR 0015 (C-1, C-3, C-4, C-7, C-18): PM gom vào một cập nhật ADR riêng (Q-9).

### 8.4 Chưa kiểm (đến lúc viết kế hoạch)

| Điều | Vì sao chưa | Kiểm ở |
|---|---|---|
| Số submit mỗi khung hôm nay | chưa có bộ đếm; bảng 3.6 suy ra từ mã | b1 |
| Bước dựng kế hoạch ≤ 0,05 ms | chưa có mã | a5 |
| Ảnh A/B giống từng byte | chưa có mã | b2–b4 |
| Test ngân sách có đổi khi đếm instance đúng | chưa có mã | b2 |
| Mô hình bảng 2.3 (c) | số "Mô hình" là tính tay theo định nghĩa C-4, chưa chạy | a4, b5 |
| Cửa sổ thật (Windows/Wayland/X11) sau một submit | không có màn hình ở home1/CI | chạy tay ví dụ cửa sổ (chủ dự án) |
| WARP | chỉ CI Windows | PR RT1-b |
| RTX | nợ #116 | sau merge |
| `encode_ns` bản release | số 2.3 (d) là bản debug | a5 / b9 |

Lệch quy tắc giao việc: quy tắc 4 ghi lệnh gate có `grep` và `--skip offscreen_`; quy tắc cứng khác ghi "gate đầy đủ,
KHÔNG grep". Lượt đo dùng gate đầy đủ không lọc (chặt hơn), có `MACON_REQUIRE_GPU=1`.

## 9. Lịch sử sửa

| Lượt | Phát hiện | Sửa |
|---|---|---|
| Codex r1 (chặn) | `since: now` với `now = None` ở khung đầu: không có mốc bắt đầu rảnh để so `T_IDLE` | 3.2 "Đồng hồ", "`since`", thứ tự bước; bảng 4.2 đủ cặp (trạng thái, sự kiện); P-4, P-10, P-11; C-5; mô hình 4.4 (đồng hồ đứng/lùi, khung đầu); T-idle-first (7.2); M-21–M-26; rà cùng loại 3.11 (RA-1–RA-17, hai lỗi cùng loại sửa thêm: RA-2, RA-12) |
| Codex r1 | Probe bỏ qua mọi lỗi khởi tạo như "no GPU adapter" | `rt1_baseline.rs`: chỉ bỏ qua `Error::NoAdapter`, lỗi khác panic (như `profiled_renderer`); in tên adapter |
| Codex r1 | T-timer đòi `take_gpu_time_ns() > 0` không xét khả năng adapter | 7.2 T-timer và cổng b3: kiểm số đo khi có `TIMESTAMP_QUERY`, kiểm nhánh `None` và `SKIPPED-CAPABILITY` khi không |
| Codex r1 | Dẫn log ngoài repo | 2.3 dẫn `changes/WP-RT1-baseline.md` (lệnh, tên adapter, dòng `MEASURED` nguyên văn); đo lại có in tên adapter |
| Codex r1 (nhỏ) | Bảng 6 ghi A/B "home1 + CI" trái 7.3 | A/B với `main` chỉ home1; CI: golden và so trong cùng lần chạy |
| PM 2026-12-16 | Q-1–Q-9 | 8.2; áp vào 3.3, 3.5, 3.7, 3.10, cổng b2/b5/RT1-b, 8.3 |
| Codex review r1 của RT1-a (không chặn; 6 nên sửa, 2 nhỏ) + PM 2026-12-16 | hai id một ô; `Copy` vùng con; pin không giữ ô khi thay `R`; tổng byte tràn; kit chờ vô hạn sau timeout; kit tính assertion production là test; `TargetId` thứ 65.537; tài liệu lệch mã | 3.1, 3.2, 3.3 (K2, K3, K12), 3.9, 4.1 (P-12, P-13, PL-2), 4.2, 4.4, 7.4 (M-43–M-50), 10.8 |

## 10. Kết quả RT1-a

Nhánh `feat/wp-rt1-a` tách từ `4ba7b5d`. Mã mới chỉ test dùng: `mod plan;` và `mod targets;` trong `gpu/mod.rs` có
`#[cfg_attr(not(test), allow(dead_code))]`, ghi người nhận RT1-b. Không đổi mã ngoài hai module mới, không đổi
`Cargo.toml`/`Cargo.lock`, golden giữ nguyên.

### 10.1 Commit

| Commit | Nội dung |
|---|---|
| `7cf72be` Add the target pool book | `gpu/targets.rs` (`mod book`), `gpu/targets/book.rs`, test đơn vị bảng 4.2 (`gpu/targets/tests.rs`) |
| `3642c29` Add the frame plan and its CPU checks | `gpu/plan.rs` (kiểu 3.1, `validate` K1–K11, khoảng sống, bảng 4.3), test đơn vị từng luật |
| `327eabb` Add a reference model for frame plans | mô hình 4.4 (1)–(3) |
| `3369457` Add a reference model for the target pool | mô hình pool (P-1…P-11), bảng (c), ca `T_IDLE`, vòng đời khung |
| `dc02750` Measure frame plan build time | `plan_build_time` (`#[ignore]`, chỉ bản release) |
| `d0ba0a8` Add the RT1-a mutation kit | `changes/WP-RT1-mutations/run.py`, `test_classify.py` |
| a6 Record RT1-a results | mục này, `changes/WP-RT1-mutations.md` |

Thứ tự khác bảng 5: a3 (sổ) đi trước a1 vì `plan.rs` dùng `TargetDesc`, `PoolSlot`, `FramePins`, `PoolState` của
`book.rs`; mô hình vòng đời (a4) dùng `PlanPhase`/`PlanStep` nên đi sau a1. Kit đột biến bảng 5 xếp ở b8; giao việc
RT1-a đòi kit ngay, nên kit ở RT1-a chỉ có đột biến của `plan.rs` và `book.rs` (b8 thêm đột biến RT1-b). Mỗi commit sinh
lại CODEMAP trong cùng commit.

### 10.2 Gate

Mỗi commit có mã chạy gate đầy đủ trên home1, không lọc, tuần tự (checkout sạch từng commit trong worktree tạm
ngoài repo, lượt `rt1a-gate-<commit>-1216`):

```sh
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked && python3 tools/check_boundaries.py && python3 -m unittest discover -s tools -p test_*.py && python3 tools/generate_codemap.py --check && python3 tools/check_user_docs.py && RUSTFLAGS="-D warnings" cargo check -p macon-engine --target wasm32-unknown-unknown --locked
```

| Commit | `REMOTE_EXIT` | Test qua / đỏ / bỏ qua (mọi binary) | Binary `lib` | Dòng `SKIPPED` |
|---|---:|---|---:|---:|
| `7cf72be` | 0 | 1.238 / 0 / 27 | 891 | 0 |
| `3642c29` | 0 | 1.261 / 0 / 27 | 914 | 0 |
| `327eabb` | 0 | 1.264 / 0 / 27 | 917 | 0 |
| `3369457` | 0 | 1.272 / 0 / 27 | 925 | 0 |
| `dc02750` | 0 | 1.272 / 0 / 28 | 925 | 0 |
| `d0ba0a8` | 0 | 1.272 / 0 / 28 | 925 | 0 |

Bỏ qua thêm một ở `dc02750` là `plan_build_time` (`#[ignore]`). Ở `d0ba0a8`: `Ranh giới kiến trúc: OK`, `tools`
282 test OK, `CODEMAP: khớp mã`, `check_user_docs: OK`, wasm32 biên dịch xong. Commit a6 chỉ đổi tài liệu trong
`changes/` (CODEMAP không đổi; `generate_codemap.py --check`, `check_user_docs.py` chạy lại cục bộ).

### 10.3 Mô hình tham chiếu (home1, lượt `rt1a-dev5-1216`, `cargo test -p macon-engine --locked --lib -- gpu::plan gpu::targets --nocapture`: 71 qua, 0 đỏ, 1 bỏ qua là `plan_build_time`)

| Mô hình | Seed | Dòng `MODEL` |
|---|---:|---|
| kế hoạch (1) tuỳ ý so bộ kiểm tham chiếu O(n²) | 2.000 | `valid=835`, mọi loại lỗi K1–K11 xuất hiện: `by_kind=[320, 181, 53, 76, 130, 37, 10, 147, 42, 11, 158]` |
| kế hoạch (2) từ cảnh (D/F/P/C, 0–20 viewport) | 2.000 | hợp lệ đúng khi đầu vào hợp lệ; khoảng sống và đỉnh byte khớp |
| kế hoạch (3) phá cảnh hợp lệ, đúng luật và đúng pass | 2.000 | 10 phép phá, mỗi phép ≥ 20 lần: `applied=[158, 121, 119, 106, 122, 290, 163, 134, 116, 88]` |
| pool: thao tác ngẫu nhiên so mô hình, kiểm P-1…P-11 sau mỗi bước | 2.000 × 200 bước | `ops=400000`, mọi seed qua khung đầu (`first_frame_forced=528`), đồng hồ đứng/lùi, `clock_reads=48738` |
| vòng đời khung (bảng 4.3 + sổ, nợ, E-1, P-3, D-1) | 2.000 | `redraws=14852`, `frames_with_debt=2427` |

0 lệch. Bảng (c) (2.3), mô hình và sổ thật cùng ra:

| Chính sách | Mô hình | Sổ |
|---|---|---|
| ADR (`N_IDLE = 2`, `T_IDLE = 1 s`), hạn mức đủ | `[1, 2, 3, 60, 60, 1, 1, 15]` | như mô hình |
| ADR, hạn mức 0 | `[60, 60, 60, 60, 60, 30, 20, 15]` | như mô hình |
| `LEGACY` (`N_IDLE = 0`, không `T_IDLE`), hạn mức đủ | `[1, 60, 60, 60, 60, 30, 20, 15]` = số đo hôm nay (2.3 (c)) | như mô hình |
| ADR, không gắn sổ | `[1, 2, 3, 60, 60, 1, 1, 15]` | như mô hình |

Dòng "Mô hình" của 2.3 (c) là `[1, 2, 3, 60, 60, 1, 1, 15]`: khớp. Mục "Mô hình bảng 2.3 (c)" của 8.4 đã kiểm ở phía
CPU; phía GPU vẫn ở b5.

### 10.4 Đột biến

Kit `changes/WP-RT1-mutations/run.py` (mẫu SHADOW sau fix1, self-test `test_classify.py`), lượt home1
`rt1a-mut2-1216` trên cây `d0ba0a8`: lượt nền 37 oracle `PASS`; 30 đột biến (M-1–M-9, M-21–M-23, M-25, M-26, M-27–M-42),
59 lần chạy oracle dự kiến, cả 59 `KILLED` tại dòng `assert*!` của mã test; 0 `SURVIVED`, 0 `INFRA_ERROR`;
`KIT_STATUS=0`, `REMOTE_EXIT=0`. Bảng, chuỗi vá chính xác và dòng panic từng lần chạy: `changes/WP-RT1-mutations.md`. Sau review r1: lượt mới ở 10.8.4 (38 đột biến, 75/75 `KILLED`); tệp đó nay chứa lượt mới.

### 10.5 Số đo a5 (dựng + `validate`, home1 CPU, bản release, lượt `rt1a-a5-1216`)

`cargo test -p macon-engine --release --locked --lib plan_build_time -- --ignored --nocapture`, 10.000 lần sau 1.000
lần khởi động, ô pool cấp trước (không đo):

```
MEASURED rt1 plan_build case=frame_1000_shapes viewports=0 passes=1 iters=10000 p50_ns=333 p95_ns=342 max_ns=9869
MEASURED rt1 plan_build case=frame_15_viewports viewports=15 passes=16 iters=10000 p50_ns=3547 p95_ns=3603 max_ns=8131
```

| Khung | Pass | p50 | p95 | Ngân sách p95 |
|---|---:|---:|---:|---:|
| 1.000 hình, không viewport | 1 | 0,33 µs | 0,34 µs | 50 µs |
| 15 viewport | 16 | 3,5 µs | 3,6 µs | 50 µs |

Trong ngân sách (C-20: home1, không thay số máy dev). Hình không vào kế hoạch (chúng là instance của lớp), nên khung
1.000 hình là kế hoạch 1 pass; số đo không phụ thuộc số hình. Chi phí dựng kế hoạch theo số viewport (≈ 0,22 µs mỗi
viewport ở đây). `encode_ns` bản release (8.4) chưa đo: đó là b9.

### 10.6 Lệch kế hoạch và điều quan sát

- **`PlanEnv`** (3.1 từng ghi `PlanEnv { surface, scene: Option<SceneEnv> }`; đã sửa 3.1, 3.9 ở 10.8): mã có
  `surface`, `scene_valid`, `pool: &dyn PoolState`, `pins: &FramePins`. Mô tả của `R` lấy từ sổ pool
  (`persistent_desc(Scene)`), không chép vào `SceneEnv`; K11 cần sổ và pin, nên `PlanEnv` mang chúng. Không đổi luật
  nào.
- **Công thức nợ bước 0** (3.2 "`max(0, held − quota)` phần nằm ở ô `InUse{reserved: true}`"): mã tính `max(0,
  Σ byte InUse{reserved: true} − quota)`, tức phần vượt còn lại sau khi bước 3 cắt hết ô rảnh. Cách đọc khác,
  `min(max(0, held − quota), Σ byte bị pin)`, tính cả phần mà cắt ô rảnh trả được; ca S2 (`s2_end_frame_measures_debt_then_settles`)
  phân biệt hai cách (A = 1.600 byte, hạn mức 800, B rảnh 1.920: nợ 800 theo mã, 1.600 theo cách đọc kia; bản cài
  đầu tiên dùng cách đọc kia và đỏ đúng ở khẳng định này). Đột biến M-35 (nợ = Σ byte bị pin, không trừ hạn mức) đỏ
  sớm hơn, ở khung đầu của cùng ca (nợ phải 0, ra 1.600). Cần PM/review xác nhận cách đọc trước b6.
- **Khoá phụ không bao giờ quyết định một mình**: hai ô rảnh cùng `idle` đã chuyển rảnh trong cùng một lần
  `end_frame`, nên có cùng `since`; khoá `since` của thứ tự cắt (bảng 4.2) chỉ là thừa. Tương tự, theo phân tích tay,
  khoá `idle` của `acquire` trùng khoá chỉ số. Hai khoá giữ như kế hoạch; không có đột biến nào nhắm riêng chúng
  (M-37, M-38 đảo cả khoá).
- **`region`** của pass chưa có luật K nào kiểm (K8 kiểm `rect` của `Copy`, không kiểm `region` của `Draw`). Đề xuất:
  RT1-b thêm luật "region nằm trong target" nếu cần, hoặc ghi rõ là không kiểm.
- **Luật bỏ viewport** (cỡ 0, lồng) là của `draw.rs`; bộ sinh của mô hình (2) mô phỏng luật đó (không gọi
  `FramePlan::viewport` cho chúng). Khi RT1-b nối `draw.rs`, mô hình phải đối chiếu lại.
- **M-24** (đồng hồ của host) thuộc RT1-b (`context.rs`), không có trong kit RT1-a.
- Lệch quy tắc giao việc như 8.4: lệnh sau-sửa có `grep` và `--skip offscreen_`; gate ở 10.2 chạy đầy đủ, không lọc.

### 10.7 Chưa kiểm

- Mọi phần GPU (RT1-b): kế hoạch chưa có người gọi lúc chạy.
- `encode_ns` bản release, RTX, WARP, cửa sổ thật: như 8.4.
- Số a5 là CPU home1, không phải máy dev (C-20).

### 10.8 Sửa sau Codex review r1 của RT1-a (lượt `rt1a-fix1`)

Review `results/codex-review-rt1a-r1.md` (tài khoản ta): **không chặn**, 6 nên sửa và 2 nhỏ. Kiểm từng điểm bằng mã
thật trước khi sửa: cả 8 điểm đúng. Mỗi điểm hành vi có test hồi quy viết theo ca Codex nêu, chạy **đỏ** trên mã cũ
trước khi sửa (home1, lượt `rt1a-fix1-red-1216`, mã chưa đổi):

| Điểm | Test hồi quy (API cũ) | Kết quả trên mã cũ |
|---|---|---|
| 1 hai id một ô | `two_ids_on_one_slot_are_rejected` (ba pass của Codex) | `Ok(Lifetimes { spans: [(0, 1), (1, 2)], .. })`, mong `ReadWriteSame` ở pass 1 |
| 2 `Copy` vùng con | `partial_copy_into_a_new_target_leaves_it_unwritten` | `Ok(..)`, mong `ReadBeforeWrite` ở pass 1 |
| 3 pin không giữ ô khi thay `R` | `s4_pinned_scene_keeps_its_slot_when_the_desc_changes` | mô tả `R` thành `(24, 20)` ngay trong khung, mong `(20, 20)` |
| 4 mô tả tràn | `unrepresentable_descs_are_refused` | 2 ô được tạo, mong 0 |
| 4 tổng tràn | `byte_sums_of_two_large_slots_saturate` | panic `attempt to add with overflow` trong `Iterator::sum` |
| 5 kit chờ vô hạn | `test_timeout_does_not_wait_for_a_pipe_holder_outside_the_group` | `run` chờ 20,2 s (hết đời tiến trình giữ pipe), mong < 15 s |
| 6 kit tính assertion production | `test_assertion_after_the_test_module_is_infra_error` | `KILLED`, mong `INFRA_ERROR` (cũng đỏ cục bộ) |
| 7 `TargetId` thứ 65.537 | `declare_stops_at_the_last_target_id` | 65.537 khai báo trong kế hoạch, mong 65.536 |

#### 10.8.1 Quyết định PM 2026-12-16 (áp vào kế hoạch)

- **QĐ-r1-1 (điểm 1).** `declare` từ chối khai báo thứ hai trỏ cùng `PoolSlot` (K12, `DeclareError::SlotShared`, kế
  hoạch không đổi), và K3 so xung đột theo **ô vật lý** để phòng thủ nhiều lớp. Bảng K (3.3) có K12 và K3 mới.
- **QĐ-r1-2 (điểm 2).** `Copy` chỉ làm đích có nội dung toàn bộ khi `rect` phủ cả đích hoặc đích vốn đã có; chép vùng
  con vào đích chưa có nội dung để đích vẫn chưa có (đọc là K2, `Load` là K4). Mô hình tham chiếu sửa theo.
- **QĐ-r1-3 (điểm 3).** Khi `R` bị pin, thay ô (mô tả đổi) bị hoãn như thả: `Ensured::Deferred { kept }`, ô cũ giữ
  nguyên, lần `ensure_persistent` đầu sau khi pin nhả mới thay. Hợp đồng ở rustdoc `ensure_persistent`, 3.2, bảng 4.2
  (S4) và bất biến P-12.
- **QĐ-r1-4 (điểm 4).** Mô tả không biểu diễn được (`w·h·bpp·samples` tràn `u64`) bị từ chối ngay ở `acquire` và
  `ensure_persistent` (`TooLarge`), trước khi ghi vào sổ; RT1-b xử như vượt ngân sách và đếm. Mọi tổng của sổ cộng bão
  hoà. Kế hoạch không nêu trần kích thước nào khác ngoài tràn `u64` (3.2): trần thiết bị để RT1-b.
- **QĐ-r1-5, QĐ-r1-6 (điểm 5, 6).** Kit chỉ hỗ trợ POSIX (home1): kiểm nền tảng lúc khởi động (`INFRA_ERROR`,
  `KIT_STATUS=1` nếu không phải POSIX), `killpg` cả nhóm, thu đầu ra sau timeout có hạn (`DRAIN_TIMEOUT = 5 s`) rồi bỏ
  pipe. `KILLED` chỉ khi dòng panic nằm trong `plan/tests.rs` hoặc `targets/tests.rs`.
- **Điểm 7, 8.** `declare` trả `DeclareError::TooMany` khi đã có `MAX_TRANSIENTS = 65.536` target; tài liệu sửa ở đầu
  tệp, 3.1, 3.2, 3.3, 3.9, 4.4 (2): viewport lồng và ngoài đích kiểm ở bước tích hợp RT1-b.

Không quyết định nào ở trên mâu thuẫn bất biến khác. Một hệ quả cần RT1-b xử: `ensure_persistent` nhận `pins`, nên
`Retained::sync_texture` phải gọi nó **trước** khi pin `R` (C-18 đã đặt thứ tự này: cấp rồi pin); `Deferred` chỉ xảy ra
khi cỡ đổi sau khi đã pin trong cùng khung.

#### 10.8.2 Commit sửa

| Commit | Điểm | Nội dung |
|---|---|---|
| `f8ade4e` Refuse oversized pool targets and saturate byte sums | 4 | `checked_bytes`, `TooLarge` ở `acquire`/`ensure_persistent`, tổng bão hoà (cắt hạn mức tính lại `held` sau mỗi lần thả thay vì trừ dần một tổng có thể đã bão hoà); mô hình pool có thao tác `TooLarge`; M-48, M-49, M-50 |
| `92038f0` Defer replacing a pinned scene target | 3 | `Ensured`, `ensure_persistent(.., pins)`, `owner_pinned` dùng chung với `drop_persistent`; mô hình pool hoãn thay khi pin và kiểm P-12 sau mỗi bước; M-47 (M-40 đổi chuỗi vá) |
| `790008c` Reject shared slots and spent ids in plan declare | 1, 7 | `DeclareError`, `MAX_TRANSIENTS`, K3 theo `Physical`; mô hình (1) có mô hình `declare` và khai báo trùng, phép phá 11; M-43, M-44, M-46 (M-2 đổi chuỗi vá) |
| `d0c91b2` Keep a partial copy target without content | 2 | `stored` của `Copy` theo vùng; mô hình tham chiếu quét tiếp qua `Copy` vùng con; bộ sinh (1) thêm target chép từ `R`; M-45 |
| `3e5822b` Bound the mutation kit cleanup after a timeout | 5 | `platform_problem`, `run_command` (`killpg`, `DRAIN_TIMEOUT`), self-test nền tảng và dọn tiến trình (lệnh python giả, cháu giữ pipe trong nhóm và ngoài nhóm) |
| `6d58e5f` Count only the oracle test files as test code | 6 | `TEST_FILES`; fixture có assertion production sau dấu đóng `mod tests` |
| (commit này) Update the RT1 plan after review r1 | 8 | tài liệu |

#### 10.8.3 Rà lỗi cùng loại

| Loại | Chỗ đã rà | Kết quả |
|---|---|---|
| Danh tính theo id thay vì ô vật lý (điểm 1) | K2, K4, K10, khoảng sống/đỉnh, K6, `FramePins`, `acquire`, ô bền với ô tạm | K2/K4/K10 và khoảng sống vẫn theo id: đúng khi mỗi ô một id, điều K12 bảo đảm (`transients` riêng tư, chỉ `declare` thêm; `viewport` đi qua `declare`). K6: đích và đích resolve cùng ô thì cùng mô tả (K11), mâu thuẫn `samples > 1` với `samples == 1`, nên K6 đã chặn. `acquire` không bao giờ trả ô đang `InUse` (S1/S2 không là ứng viên) nên hai lần cấp trong khung không chung ô. Ô tạm và ô bền không trùng: K11 đòi ô tạm `InUse`, ô bền không bao giờ `InUse` (P-2). Không thêm sửa |
| Ghi một phần coi như ghi cả đích (điểm 2) | `Draw` với `region` nhỏ hơn đích, `resolve_to`, `Discard` | `Draw` + `Clear` xoá cả attachment (wgpu `LoadOp::Clear` không theo scissor), `Draw` + `Load` cần nội dung có trước (K4): cả hai để đích có nội dung toàn bộ. Resolve MSAA ghi cả texture. `Discard` làm mất nội dung. Không thêm sửa. `region` vẫn chưa có luật K (10.6) |
| Thao tác thả hay thay ô bị pin (điểm 3) | `drop_persistent`, `ensure_persistent`, `release_idle`, `fit_to_quota`, cắt hạn mức, `end_frame`, `attach`, `acquire`, `create` (dùng lại chỗ trống) | `drop_persistent` và `ensure_persistent` dùng chung `owner_pinned`. `release_idle`, `fit_to_quota`, cắt hạn mức chỉ chạm ô `Idle` và kiểm `pins` (P-9). `end_frame` nhận pin rồi mới thả. `attach` thả mọi ô nhưng chỉ gọi ngoài khung (`debug_assert`, bản phát hành không kiểm; RT1-b gọi từ `Gpu::attach_memory` ngoài khung): giữ như cũ, ghi nhận. `acquire` chỉ đổi ô `Idle`. `create` dùng lại chỗ trống của ô đã thả trong khung; ô bị pin không bao giờ bị thả trong khung nên chỗ trống không bao giờ là ô bị pin |
| Tràn số (điểm 4, 7) | tổng của sổ, `trim`, `pinned_debt`, `report`, đỉnh byte của kế hoạch, `pinned_over_quota`, bộ đếm `created`, `PoolSlot::at`, `TargetId`, `FramePins::insert` | Sửa: `held`, `bytes`, `bytes_of`, `bytes_transient`, `pinned_debt` cộng bão hoà; `trim` tính lại `held` sau mỗi lần thả (trước đó trừ dần từ một tổng). Đã đúng từ trước: đỉnh byte (`saturating_add`), `pinned_over_quota`. Chấp nhận: bộ đếm `u64` tăng 1 mỗi texture; `PoolSlot::at` bão hoà ở `u32::MAX` (mảng ô > 4·10⁹ phần tử, không thực tế); `FramePins::insert` cấp `Vec<bool>` tới chỉ số ô, chỉ số đến từ chính sổ. Quan sát, không sửa (ngoài quyết định PM): mô tả cỡ 0 hoặc `samples = 0` biểu diễn được (0 byte) và được `acquire` nhận; `draw.rs` bỏ viewport cỡ 0 trước khi cấp, RT1-b nên giữ luật đó ở `TargetPool` |
| Kit chờ tiến trình (điểm 5) | mọi chỗ chờ trong `run.py` | chỉ còn `run_command`. Cùng mẫu (`proc.kill()` rồi `communicate()` không timeout, và nhánh không `killpg`) có ở `changes/WP-GRAD-mutations/run.py:266` và `changes/WP-SHADOW-mutations/run.py:328`: ngoài phạm vi WP này, không sửa; đề xuất PM giao sửa cùng mẫu |
| Kit phân loại mã test (điểm 6) | `in_test_code`, `is_test_file` | sửa trong kit RT1-a. Cùng mẫu `#[cfg(test)]` + `mod tests {` ở `changes/WP-SHADOW-mutations/run.py:303-310`: ngoài phạm vi, chưa sửa, đề xuất như trên |
| Tài liệu lệch mã (điểm 8) | toàn `WP-RT1.md`: chữ ký 3.1/3.2/3.9, bảng K, 4.2, 4.4, "đã ghi" `Vec<u8>` (3.3) | sửa: đầu tệp, 3.1 (`PlanEnv`, `TransientDecl`, `declare`, `TooLarge`, `Ensured`), 3.2 (`acquire`, `ensure_persistent`, byte), 3.3 (K2, K3, K12, `Vec<bool>`), 3.9 (`scene_valid`, `pins`), 4.1, 4.2, 4.4 (2) (danh sách phẳng), 7.4 |

#### 10.8.4 Kết quả chạy lại (home1)

Gate từng commit có mã: mỗi commit xuất bằng `git archive` ra thư mục tạm ngoài repo, chạy đúng lệnh gate của 10.2
(không lọc) cộng `python3 -m unittest discover -s changes/WP-RT1-mutations -p "test_*.py"`:

| Commit | Lượt | `cargo test` qua / đỏ / bỏ qua | `lib` | tools unittest | kit unittest | `REMOTE_EXIT` |
|---|---|---:|---:|---:|---:|---:|
| `f8ade4e` | `rt1a-fix1-gate-c1-1216` | 1.275 / 0 / 28 | 928 | 282 | 9 | 0 |
| `92038f0` | `rt1a-fix1-gate-c2-1216` | 1.276 / 0 / 28 | 929 | 282 | 9 | 0 |
| `790008c` | `rt1a-fix1-gate-c3-1216` | 1.278 / 0 / 28 | 931 | 282 | 9 | 0 |
| `d0c91b2` | `rt1a-fix1-gate-c4-1216` | 1.279 / 0 / 28 | 932 | 282 | 9 | 0 |
| `3e5822b` | `rt1a-fix1-gate-c5-1216` | 1.279 / 0 / 28 | 932 | 282 | 13 | 0 |
| `6d58e5f` | `rt1a-fix1-gate-c6-1216` | 1.279 / 0 / 28 | 932 | 282 | 15 | 0 |

Mọi lượt: fmt, clippy, doc, `check_boundaries`, `generate_codemap --check`, `check_user_docs`, wasm đều qua; 0 dòng
`SKIPPED` (`MACON_REQUIRE_GPU=1`). Commit tài liệu (`2c25abf`, commit này) không đổi mã so với `6d58e5f`.

Mô hình tham chiếu, lượt `rt1a-fix1-models-1216` trên cây `2c25abf` (`cargo test -p macon-engine --locked --lib --
gpu::plan gpu::targets --nocapture`: 79 qua, 0 đỏ, 1 bỏ qua là `plan_build_time`), 2.000 seed mỗi mô hình, 0 lệch:

```
MODEL plan arbitrary seeds=2000 valid=670 by_kind=[322, 286, 116, 69, 130, 35, 2, 183, 36, 12, 139] shared_slot=363 partial_copy=288
MODEL plan breaks seeds=2000 applied=[110, 116, 88, 104, 91, 288, 113, 130, 121, 96, 160]
MODEL lifecycle seeds=2000 redraws=14852 frames_with_debt=2427
MODEL pool random seeds=2000 ops=400000 first_frame_forced=528 clock_reads=48057 deferred=308 refused=3969
```

Bảng (c) (2.3): bốn dòng mô hình và sổ không đổi so với 10.3. `by_kind[6]` (K7) chỉ 2 lần trên 2.000 seed (trước: 10);
bộ sinh (1) đổi phân bố khi thêm khai báo trùng ô và `Copy` vùng con, nguyên nhân chính xác chưa phân tích. Số này đủ
để mô hình (1) thấy K7, nhưng mỏng: đề xuất RT1-b nâng tỉ lệ sinh ca K7.

Số đo a5, cùng lượt (`cargo test -p macon-engine --release --locked --lib plan_build_time -- --ignored --nocapture`):

```
MEASURED rt1 plan_build case=frame_1000_shapes viewports=0 passes=1 iters=10000 p50_ns=341 p95_ns=572 max_ns=18153
MEASURED rt1 plan_build case=frame_15_viewports viewports=15 passes=16 iters=10000 p50_ns=3643 p95_ns=3707 max_ns=30733
```

| Khung | p50 (10.5 → nay) | p95 (10.5 → nay) | Ngân sách p95 |
|---|---:|---:|---:|
| 1.000 hình, không viewport | 0,33 → 0,34 µs | 0,34 → 0,57 µs | 50 µs |
| 15 viewport | 3,5 → 3,6 µs | 3,6 → 3,7 µs | 50 µs |

Trong ngân sách. K3 theo ô vật lý và K12 thêm việc mỗi pass/khai báo; p95 của khung 1 pass tăng 0,23 µs, một lượt đo,
chưa tách nhiễu máy khỏi chi phí mới.

Đột biến, lượt `rt1a-fix1-mut-1216` trên cây `2c25abf`: lượt nền 43 oracle `PASS`; 38 đột biến (thêm M-43–M-50), 75
lần chạy oracle dự kiến, cả 75 `KILLED` (33 ở `plan/tests.rs`, 42 ở `targets/tests.rs`); 0 loại khác; `KIT_STATUS=0`,
`REMOTE_EXIT=0`. Bảng đầy đủ: `changes/WP-RT1-mutations.md` (thay bảng của 10.4).

## 11. Kết quả RT1-b (phần 1: b1, b2 ở 11.1–11.8; phần 2: b3–b9 ở 11.9–11.18; fix1 ở 11.19)

Nhánh `feat/wp-rt1-b` tách từ `3ec7ca5` (`main` sau PR #135). Phần 1 dừng sau b2; b3 trở đi chưa làm. Mọi lệnh cargo
chạy trên home1 (`llvmpipe (LLVM 15.0.7, 256 bits)`, bản debug, `MACON_REQUIRE_GPU=1`), tuần tự.

### 11.1 Commit

| Commit | Nội dung |
|---|---|
| `19920f1` Count frame submits | `Gpu::submit_frame` (chỗ duy nhất gọi `queue.submit` cho lệnh của khung) và `FrameWork::submits` (nội bộ, Q-1); `frame_timer.rs`: `finish_recording`/`encode_resolve`/`after_submit`; `unpremultiply.rs`: `resolve` chỉ ghi vào encoder; test quét nguồn `queue_submit_lives_only_in_submit_frame_and_wait_idle`; test GPU `src/offscreen/submit_tests.rs` ghi số "Hôm nay" (3.6) |
| `6204f64` Draw viewports through the frame plan | `gpu/targets.rs` (`TargetPool` = `PoolBook<CacheLink>` với `IdlePolicy::LEGACY` + texture/view/bind group + pipeline ghép, thay `gpu/viewport.rs` đã xoá); `draw.rs` dựng hai pha (viewport con dựng, không encode), `FramePlan` + `validate` trước encode, đường lùi của bản phát hành, mọi pass vào một encoder, kế toán instance 3.5; nguồn thời gian của host qua `render_attempt`/`fit_memory`/`draw_frame` (3.2); `Gpu::frame_pins`; test `src/offscreen/plan_tests.rs`; test A/B `tests/offscreen/rt1_ab.rs` (`#[ignore]`); neo M-23 của kit RT1-a; CODEMAP |
| (commit này) Record RT1-b part 1 results | mục 11 |

### 11.2 Gate

Lệnh gate của 10.2 (không lọc). Lượt b2 chạy thêm `python3 -m unittest discover -s changes/WP-RT1-mutations -p
"test_*.py"` và các test đo `#[ignore]` `rt1_` (A/B, `rt1_baseline`).

| Commit | Lượt | `cargo test --workspace` qua / đỏ / bỏ qua | `lib` qua / bỏ qua | Dòng `SKIPPED` | `REMOTE_EXIT` |
|---|---|---|---|---:|---:|
| `19920f1` | `rt1b-b1-gate-1216` | 1.284 / 0 / 28 | 937 / 13 | 0 | 0 |
| `6204f64` | `rt1b-b2-gate2-1216` | 1.288 / 0 / 29 | 941 / 13 | 0 | 0 |

Mọi lượt: fmt, clippy, doc, `Ranh giới kiến trúc: OK`, `tools` 282 test OK, `CODEMAP: khớp mã`, `check_user_docs:
OK`, wasm32 biên dịch xong; lượt b2 thêm unittest kit (15 test OK). Dòng `check_user_docs: 1 vi phạm` giữa log là đầu ra fixture của unittest `tools`, không
phải lỗi. Bỏ qua thêm một ở b2 là `rt1_ab_images` (`#[ignore]`).

### 11.3 Test đỏ trước khi viết mã

b1, lượt `rt1b-b1-red-1216` (cây b1 có test, chưa có mã): quét nguồn thấy `queue.submit` ở `draw.rs::submit_layer`,
`frame_timer.rs::submit`, `unpremultiply.rs::resolve`, `offscreen.rs::read_back` (ngoài `wait_idle`); test GPU đọc
`submits = 0` (bộ đếm chưa có). 5 đỏ, `REMOTE_EXIT=101`.

b2, lượt `rt1b-b2-red-1216` (cây có test b2 và hai móc rỗng: tham số `now` của `render_attempt` chưa dùng, trường
`Gpu::plan_fault`/`plan_fallbacks` chưa đọc): 7 đỏ đúng lý do, 1 xanh, `REMOTE_EXIT=101`.

| Test | Đỏ ở b1 vì | Thay đổi hành vi nó giữ |
|---|---|---|
| `submit_tests::offscreen_submits_by_viewport_count_and_level` | `m=1 level=Off`: 3 ≠ 2 | một encoder, một submit mỗi `draw_frame`; `passes = 1 + M` |
| `submit_tests::offscreen_submits_with_the_scene_target` | `m=2`: 4 ≠ 2 | chép `R` là pass `Copy` trong cùng encoder |
| `submit_tests::offscreen_submits_when_the_atlas_fills` | 5 ≠ 3 | vẽ lại: mỗi `draw_frame` một submit |
| `plan_tests::viewport_instances_stay_counted_until_the_frame_is_submitted` | `rects_dropped` 0 ≠ 3 | 3.5 (phép tính ở 11.6) |
| `plan_tests::a_rejected_viewport_pass_is_skipped_and_counted` | lỗi tiêm không được lấy | `validate` trước encode, bỏ nhóm viewport, `viewports_skipped` |
| `plan_tests::a_rejected_root_pass_falls_back_to_direct` | đường `RetainedFull` ≠ `Direct` | lỗi ở lớp chính ⇒ D, `R` Cũ |
| `plan_tests::the_pool_reads_the_host_clock_only_while_it_holds_targets` | 0 lần đọc ≠ 1 | nguồn thời gian của host vào pool, P-11 |
| `submit_tests::offscreen_submits_with_the_legacy_timer` | (xanh: số không đổi, giữ làm chốt) | timer cũ: `1 + M` submit vẽ tới b3 (11.7, điểm 3) |

Khẳng định của `submit_tests` (test của chính b1, ghi số "Hôm nay") đổi ở b2 theo thiết kế: phần vẽ `draws · (1 + M)`
thành `draws`; ca timer cũ giữ `1 + M + 1`. Không khẳng định nào khác bị sửa. Đổi ở test khác chỉ là chữ ký: thêm `now`
vào lời gọi `render_attempt` (`submit_tests`) và `fit_memory(Instant::now)` (`retained_tests.rs:366`, `:1570`,
`offscreen.rs` test khoá GPU).

### 11.4 Số submit đo (offscreen, `timestamp_query=true`)

| `M` | b1 (hôm nay) `Off`/`Counters` | b1 `GpuTimings` | b2 `Off`/`Counters` | b2 `GpuTimings` | `passes` (b1 = b2) |
|---:|---:|---:|---:|---:|---:|
| 0 | 2 | 3 | 2 | 3 | 1 |
| 1 | 3 | 4 | 2 | 3 | 2 |
| 15 | 17 | 18 | 2 | 3 | 16 |
| 16 | 18 | 19 | 2 | 3 | 17 |
| 20 | 22 | 23 | 2 | 3 | 21 |

b2: 1 submit vẽ + 1 chép ảnh về (+1 resolve timestamp ở `GpuTimings`); hai submit sau gộp vào encoder của khung ở b3
(cổng `submits = 1`). Có `R` (F): b1 `M = 0` ⇒ 2, `M = 2` ⇒ 4; b2 ⇒ 2 và 2 (khung đầu và khung lặp). Atlas đầy
(vẽ lại, `M = 1`): b1 5, b2 3. Timer cũ bật: `M = 0` ⇒ 2, `M = 15` ⇒ 17 ở cả b1 và b2.

### 11.5 Bảng (c), `passes`, A/B

Test đo `rt1_baseline` (API công khai, không sửa) trên `6204f64`:

| Kịch bản | p = 1 | p = 2 | p = 3 | p = 5 | p = 60 | vắng 1 | vắng 2 | vắng 3 |
|---|---|---|---|---|---|---|---|---|
| `viewport_textures_created` 2.3 (c) đo hôm nay | 1 | 60 | 60 | 60 | 60 | 30 | 20 | 15 |
| `viewport_textures_created` b2 | 1 | 60 | 60 | 60 | 60 | 30 | 20 | 15 |

Bảng 2.3 (a) đo lại trên b2: `passes` 1, 2, 3, 5, 9, 16, 17, 21 và `batches` 1, 3, 5, 9, 17, 31, 33, 41 với `M` = 0, 1,
2, 4, 8, 15, 16, 20, `viewport_textures = M`: giống hệt. (b): F, `passes` 1 (`M = 0`) và 3 (`M = 2`),
`scene_target_bytes = 102400`: giống hệt. Mô hình pool và kế hoạch (`gpu::targets::tests`, `gpu::plan::tests`) xanh
trong `lib`.

A/B: test `rt1_ab_images` (`tests/offscreen/rt1_ab.rs`, chỉ API công khai) ghi byte RGBA của 58 ca vào
`target/tmp/rt1-ab`, rồi `sha256sum`. A = `3ec7ca5` (`git archive` ra thư mục ngoài repo) + đúng tệp test này, lượt
`rt1b-ab-a-1216`. B = `6204f64`, lượt `rt1b-b2-gate2-1216` (cùng kết quả ở lượt `rt1b-b2-gate-1216` trên cây trước khi commit). Ca: `shapes`, `viewport`, `viewport_transparent` (nền viewport trong
suốt), `profile` (có chữ), `text`, `paint` (gradient tuyến tính, toả tròn, bóng ngoài, bóng trong, lặp lại trong
viewport), `mixed` (viewport có chữ, viewport lồng, viewport cỡ 0, viewport tràn đích), mỗi ca ở scale 1; 1,25; 1,5;
2; `viewports_m{0,1,15,16,20}` ở 1; 1,5; 2; atlas tràn (`flood_first`: lỗi `glyph atlas too small`, ghi chuỗi lỗi;
`flood_then_profile`); bộ vẽ có `R`: `retained_m{0,2,20}` ở 1 và 1,5, khung đầu và khung lặp, `retained_mixed_1x`.
**Kết quả: 58/58 tệp, 58/58 SHA-256 giống nhau** (`diff` hai danh sách rỗng).

### 11.6 Test ngân sách đổi kết quả

**Không có.** Toàn bộ `tests/budget.rs`, `budget_final.rs`, `budget_peak.rs`, `budget_slots.rs`, `budget_total.rs`,
`hardening_repro.rs`, `hardening_repro2.rs`, `qa_p5_budget.rs` và test ngân sách trong `lib` xanh ở b2 mà không sửa
khẳng định nào. Hành vi mới của 3.5 chỉ thấy ở test mới `viewport_instances_stay_counted_until_the_frame_is_submitted`:
đích 64×32 (CPU giữ sẵn 8.192 B), hạn CPU 8.192 + 448, hai viewport mỗi cái 4 hình (64 B/hình). Hôm nay lúc dựng V2
phần sống = blit của V1 + chỗ dành blit của V2 = 128 B, 4 hình vừa (128 + 256 ≤ 448). b2: thêm 256 B của V1 chưa submit
⇒ 384 B, chỉ 1 hình vừa (384 + 64 ≤ 448), 3 hình bị bỏ (`rects_dropped = over_budget = 3`, lỗi `Budget`).

### 11.7 Lệch kế hoạch và điều quan sát (cần PM xem)

1. **3.5 `pending_instance += con.used() + blit`.** Cài `+= con.used()`. Blit 64 B của viewport được ghi vào lớp cha ngay
   sau khi dựng con (`draw.rs`, nhánh `Primitive::Viewport`), nên đã nằm trong `build.used()` của cha; cộng thêm `blit`
   là đếm 64 B hai lần mỗi viewport. Đề xuất sửa câu 3.5 thành `+= con.used()`.
2. **`IdlePolicy::LEGACY` của sổ không trùng `ViewportPool` cũ khi hạn mức thiếu** (suy ra từ mã, chưa có test nào thấy).
   Cũ: cuối khung cắt ô đã đặt trước theo hạn mức TRƯỚC, rồi mới `try_reserve` ô mới; thứ tự cắt theo chỉ số tăng. Sổ
   (bảng 4.2): `try_reserve` ô mới trước (bước 2), rồi cắt (bước 3) theo `idle` lớn, `since` cũ, chỉ số LỚN trước;
   `fit_to_quota` cũng theo thứ tự đó. Khác biệt chỉ khi hạn mức nhỏ hơn byte đang giữ: có thể giữ tập texture khác
   hoặc tạo lại texture (đổi `viewport_textures_created`), không đổi ảnh. b2 giữ đúng bảng 4.2. Đề xuất: ghi
   `RELEASE_NOTES` ở b5 cùng các đổi chính sách khác, hoặc PM yêu cầu một test hạn mức thiếu trước b3.
3. **Timer đồng bộ cũ** (`set_gpu_timing(true)`, chỉ benchmark): timer chỉ có 2 query, nên tới b3 `draw_frame` đẩy
   encoder lên queue trước mỗi pass vẽ sau pass đầu và đo từng pass như hôm nay (`1 + M` submit vẽ). "Một encoder mỗi
   `draw_frame`" đúng khi timer cũ tắt (mọi đường thật, cửa sổ không có timer cũ). b3 đổi sang `2·n` query (3.7).
4. **Lý do D của đường lùi** là `DirectReason::Disabled`: Q-6 cấm thêm trường công khai, `DirectReason` không có lý do
   phù hợp. PM xác nhận hoặc chọn lý do khác.
5. **Sổ thêm hai mục nhỏ**: `Slot::serial` (riêng tư, `TargetPool::sync` ghép đối tượng GPU với ô sau khi sổ thả và dồn ô)
   và `PoolBook::detach` (thả mọi ô, bỏ liên kết, để đăng ký lại cùng tên ở cùng sổ như `ViewportPool::attach` cũ). Neo
   M-23 của kit RT1-a đổi theo (`Slot::new` có `serial: 0`); 38/38 neo khớp đúng một lần, unittest kit OK. Kit chưa
   chạy lại (b8).
6. **Test quét `window_path_sources_never_wait_for_the_gpu`** cắt nguồn ở `#[cfg(test)]` ĐẦU TIÊN; `draw.rs` có mục chỉ
   test ở dòng 52 nên gần như cả `draw.rs` không bị quét (điểm yếu có từ trước). b2 cắt ở module test cuối tệp
   (`gpu::non_test_lines`, dùng chung với test S-1) và thêm `plan.rs`, `targets.rs`, `targets/book.rs` (3.1).
7. **Mục RT1-a chưa có người gọi** giữ `#[cfg_attr(not(test), allow(dead_code))]` theo từng mục (bỏ ở mức module), có
   ghi người nhận: b3 `PlanPhase`/`PlanStep`/`Forbidden`; b4 `ensure_persistent`, `drop_persistent`, `persistent`,
   `bytes_of`, `bytes_transient`, `Ensured`, `DropOutcome`, `FramePins::pin_scene`/`scene`, `TargetKind::Scene`,
   `TargetOwner::kind`, `owner_pinned`; b5 `N_IDLE`, `T_IDLE`, `IdlePolicy::ADR`; b6 `Lifetimes::peak_bytes`,
   `pinned_over_quota`, `PoolBook::created`; WP-BLUR/chỉ test: `Store::Discard`, `Lifetimes::span`, `MAX_TRANSIENTS`,
   `TargetUsage::NONE`.
8. `reclaim_submits` (3.6, RA-17) chưa cài: b1 và b2 không đòi; test submit chỉ xét khung không qua thang thu hồi.
9. `TooLarge` từ `TargetPool::acquire` xử như vượt ngân sách (`viewports_skipped` + `over_budget`); không xảy ra vì
   `viewport_placement` kẹp cạnh theo device, nên chưa có test.
10. Viewport bị bỏ bởi đường lùi vẫn giữ ô đã cấp tới `end_frame` (ô `InUse`, pin), không vẽ; ô về rảnh như thường.

### 11.8 Chưa kiểm

- CI (`check (windows-latest)`, WARP), RTX (nợ #116), ví dụ cửa sổ (chỉ biên dịch).
- Hạn mức `macon.viewport_pool` thiếu trên GPU (điểm 2 của 11.7); A/B không có ca hạn mức thiếu.
- T-pool GPU với đồng hồ giả và headless `TimeMode::Virtual` (b5); E-1 bằng cờ `debug_assert` của `Gpu` (chỉ có
  `debug_assert` của sổ: `begin_frame` hai lần, `end_frame` không `begin_frame`).
- Kit đột biến chưa chạy cho mã b2 (b8).
- Thời gian CPU/GPU của khung (R-1): chưa đo (b9).

**Phần 2 (b3–b9).** Tiếp trên `feat/wp-rt1-b` (phần 1: 11.1–11.8, giữ nguyên làm bản ghi). Mọi lệnh cargo chạy trên home1 (`llvmpipe (LLVM
15.0.7, 256 bits)`, `MACON_REQUIRE_GPU=1`) qua `remote-check.sh`, mỗi lượt một tên; máy dev chỉ chạy `cargo fmt`,
công cụ Python và git.

### 11.9 Quyết định PM về sáu điểm của 11.7 và việc đã làm

| Điểm | Quyết định | Đã làm |
|---|---|---|
| 1 (3.5 không cộng `blit`) | đồng ý, sửa câu và phép tính | 3.5 sửa ở `59a5e2e`: `pending_instance += con.used()` kèm phép tính 256 + 64 = 320 B, cộng `blit` thành 384 B (64 B đếm hai lần) |
| 2 (`LEGACY` khi hạn mức thiếu) | chấp nhận, có test và A/B | `bb3021b`: test mô hình `gpu::targets::tests::legacy_short_quota_matches_the_model_and_counts_textures` (sổ khớp mô hình bảng 4.2 từng khung, ghi số texture của sổ và của `ViewportPool` cũ chép lại trên CPU) và ca A/B `short_pool_quota_f01`–`f24` (24 khung, nhiều viewport, hạn mức 4.000 rồi 1.920 B ép cắt). Ảnh **24/24 giống từng byte** với `main` (trong A/B 82/82 của 11.11). Số texture: hạn mức 0, 1.600, 4.000, 5.800 cho cùng số tạo/giữ (60/0, 49/1, 27/2, 14/2); 5.800 cắt về 1.920 trước khung 12: sổ tạo 33, cũ 32, khác ở 12 khung, cùng giữ 1 (lượt `rt1b-sq-a-1216`/`rt1b-sq-b-1216`) |
| 3 (timer cũ, một encoder) | b3 đưa timer cũ về `2·n` query trong cùng encoder | làm ở b3 (11.13): `submits = 1` cả khi bật timer cũ, `resolved_pairs = 1 + M` từ khung đầu với `M = 20` |
| 4 (`DirectReason::Disabled` cho đường lùi) | chấp nhận, ghi rustdoc và RELEASE_NOTES | `59a5e2e`: rustdoc của `DirectReason::Disabled` và một câu trong mục "Một lần submit mỗi khung" của `RELEASE_NOTES` |
| 5 (`Slot::serial`, `PoolBook::detach`) | chấp nhận | giữ |
| 6 (quét nguồn cắt ở module test cuối tệp) | chấp nhận | giữ |

### 11.10 Commit (phần 2)

| Commit | Nội dung |
|---|---|
| `bb3021b` Cover a short viewport pool quota | điểm 2 của 11.9: test mô hình hạn mức thiếu, ca A/B `short_pool_quota` |
| `59a5e2e` Submit each frame once | b3: `Gpu::frame` (encoder của khung) giữ từ `draw_frame` tới `submit_frame`/`discard_frame`; chép ảnh về của offscreen (`encode_in_frame`), pass chia alpha của cửa sổ, resolve của vòng profiler và của timer cũ đều vào encoder đó; vẽ lại khi atlas đầy bỏ encoder (`discard_frame`) và quay vòng timestamp về mốc (`TimerMark`); timer cũ: query set `2·n` cặp đặt trước pass đầu theo số pass vẽ của kế hoạch (`GpuTimer::reserve`, RA-12, trần 2.048 pass); máy trạng thái `PlanPhase` nối vào `Gpu` (E-1); 3.5 sửa theo điểm 1; `RELEASE_NOTES`, SDK |
| `9102be8` Move the scene target into the target pool | b4: `R` là ô `Persistent(Scene)` của pool (`TargetPool::ensure_scene`/`drop_scene`, `scene_release_pending`), `SceneTexture` bị xoá; `ScenePool`, `SceneHold`, `SceneStore`, `SceneRoom`; pin `R` ở khung F/P/C (`FramePins::pin_scene`) SAU khi bộ chọn lấy ô (`sync_texture` gọi `ensure_scene` trước khi pin); `gpu_bytes_held` đếm `R` một lần qua pool (B-1); test `offscreen/scene_pool_tests.rs` |
| `7b15c02` Keep idle targets for two frames | b5: `PoolBook::new(IdlePolicy::ADR)` (`N_IDLE = 2`, `T_IDLE = 1 s`) theo nguồn thời gian của host; tài liệu `ProfileLevel::{Off, Counters}`; `RELEASE_NOTES` (RA-6), SDK; test `offscreen/idle_tests.rs` (bảng (c) GPU, T-idle-first đồng hồ giả) và headless `TimeMode::Virtual` |
| `9b7595b` Report targets created and pinned debt | b6: ba trường công khai `FrameStats::{targets_created, transient_peak_bytes, pinned_over_quota_bytes}`; nợ = `max(0, held − quota)` đo trước khi nhả pin (pool, bước 0 của `end_frame`) cộng phần `R` nếu `R` bị pin; pool trả nợ trong `end_frame`, `R` trả ở `finish_scene`; SDK, `RELEASE_NOTES`; test `offscreen/stats_tests.rs` |
| `53adf48` Time frame passes by group | b7: `PassGroup` của từng pass ghi trong vòng timestamp (`FrameTimer::next_pass(group)`), mẫu có `GroupTimes` (ns và số pass theo nhóm `Scene`/`Viewport`, tổng = `GpuSample::ns`); nội bộ (`Gpu::gpu_groups`, người nhận WP-BLUR) |
| `549195b` Add the WP-RT1 mutation kit | b8: kit mở rộng cho RT1-b (21 đột biến mới), `changes/WP-RT1-mutations.md` |
| `6566d02` Add a viewports mode to frame_report | b9: chế độ `viewports` của `frame_report`; `changes/WP-RT1-perf/` (`run.sh`, `parse.py`, `test_parse.py`); bảng ví dụ của SDK |
| (commit này) Record RT1-b results | mục 11 phần 2 |

### 11.11 Gate (phần 2)

Lệnh gate của nhiệm vụ, không lọc: `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings
&& RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace
--locked --no-fail-fast && python3 tools/check_boundaries.py && python3 -m unittest discover -s tools -p test_*.py &&
python3 tools/generate_codemap.py --check && python3 tools/check_user_docs.py && python3 -m unittest discover -s
changes/WP-RT1-mutations -p test_*.py && RUSTFLAGS="-D warnings" cargo check -p macon-engine --target
wasm32-unknown-unknown --locked`, rồi test đo của bước (`--nocapture`) và A/B (`rt1_ab`, `--ignored`, `sha256sum`). Lượt
b3 và b4 chạy `cargo test --workspace --locked` không có `--no-fail-fast`. Lượt b9 thêm `python3 -m unittest discover
-s changes/WP-RT1-perf -p test_*.py`.

| Commit | Lượt | `cargo test --workspace` qua / đỏ / bỏ qua | `lib` qua / bỏ qua | `SKIPPED` | A/B với `main` | `REMOTE_EXIT` |
|---|---|---|---|---:|---|---:|
| `59a5e2e` b3 | `rt1b-b3-gate2-1216` | 1.293 / 0 / 30 | 946 / 13 | 0 | 82/82 giống | 0 |
| `9102be8` b4 | `rt1b-b4-gate-1216` | 1.296 / 0 / 30 | 949 / 13 | 0 | 82/82 giống | 0 |
| `7b15c02` b5 | `rt1b-b5-gate4-1216` | 1.299 / 0 / 30 | 951 / 13 | 0 | 82/82 giống | 0 |
| `9b7595b` b6 | `rt1b-b6-gate-1216` | 1.302 / 0 / 30 | 954 / 13 | 0 | 82/82 giống | 0 |
| `53adf48` b7 | `rt1b-b7-gate2-1216` | 1.303 / 0 / 30 | 955 / 13 | 0 | 82/82 giống | 0 |
| `549195b` b8 | `rt1b-b8-mut-1216` (sau kit) | 1.303 / 0 / 30 | 955 / 13 | 0 | 82/82 giống | 0 |
| `6566d02` b9 | `rt1b-b9-gate-1216` | 1.303 / 0 / 30 | 955 / 13 | 0 | 82/82 giống | 0 |

Mọi lượt trong bảng: fmt, clippy, doc, `Ranh giới kiến trúc: OK`, `tools` 282 test OK, `CODEMAP: khớp mã`,
`check_user_docs: OK`, unittest kit (15 test tới b7, 19 từ b8), wasm32 biên dịch xong. Dòng `check_user_docs: 1 vi phạm`
giữa log là đầu ra fixture của unittest `tools`. Mỗi commit có CODEMAP sinh lại trong cùng commit
(`generate_codemap.py --check` cục bộ trước commit và trên home1). Lượt đỏ không dẫn tới commit (11.15, 11.16):
`rt1b-b5-gate-1216`, `rt1b-b5-gate2-1216`, `rt1b-b5-gate3-1216`, `rt1b-b7-gate-1216`.

### 11.12 Test đỏ trước khi viết mã

| Bước | Lượt | Đỏ (giá trị đo ≠ khẳng định) |
|---|---|---|
| b3 | `rt1b-b3-red-1216` (cây b2 + test b3) | 8/8: `offscreen_submits_by_viewport_count_and_level` 2 ≠ 1; `offscreen_submits_with_the_legacy_timer` 2 ≠ 1; `offscreen_submits_with_the_scene_target` 2 ≠ 1; `offscreen_submits_when_the_atlas_fills` 3 ≠ 1; `profiler_timer_samples_the_attempt_in_one_submit` 3 ≠ 1; `legacy_timer_times_every_pass_from_the_first_frame` `Some(1)` ≠ `Some(21)`; `a_discarded_draw_leaves_no_timestamp_pairs` 4 ≠ 1 (submit); `unpremultiply::tests::post_multiplied_frame_is_one_submit` 2 ≠ 1 |
| b4 | `rt1b-b4-red-1216` | 3/3: `scene_target_is_a_pool_slot_counted_once` byte `R` trong pool 0 ≠ 102.400; `scene_target_is_pinned_while_the_frame_uses_it` 0 ≠ 3; `a_pinned_scene_release_waits_for_the_frame_end` 0 ≠ 102.400 |
| b5 | `rt1b-b5-red-1216` (`IdlePolicy::LEGACY`) | 3/3: bảng (c) GPU `[1, 60, 60, 60, 60, 30, 20, 15]` ≠ mô hình `[1, 2, 3, 60, 60, 1, 1, 15]`; T-idle-first `gap = 500 ms` giữ 0 ≠ 1; headless ảo `gap = 0,5 s` `(0, 0)` ≠ `(1, 1600)` |
| b6 | `rt1b-b6-red-1216` (bỏ bốn dòng nối) | 2 đỏ: ba trường `((0, 0, 0), (0, 0, 0))` ≠ `((3, 1152, 0), (2, 1152, 0))`; nợ 0 ≠ 103.552. `frame_stats_fields_are_zero_when_profiling_is_off` xanh cả ở cây đỏ (chốt, không phải đổi hành vi) |
| b7 | `rt1b-b7-red-1216` (nhóm không ghi) | 1/1: `profiler_timer_splits_the_sample_by_pass_group` `M = 4`: `[5, 0]` ≠ `[1, 4]` |

### 11.13 Số đo (cây cuối, home1, `timestamp_query=true`)

Submit và pass của một lần thử offscreen (`submit_tests`, `--nocapture`):

| `M` | `Off` | `Counters` | `GpuTimings` | timer cũ (`Counters`/`GpuTimings`) | `passes` |
|---:|---:|---:|---:|---:|---:|
| 0 | 1 | 1 | 1 | 1 / 1 | 1 |
| 1 | 1 | 1 | 1 | 1 / 1 | 2 |
| 15 | 1 | 1 | 1 | 1 / 1 | 16 |
| 16 | 1 | 1 | 1 | 1 / 1 | 17 |
| 20 | 1 | 1 | 1 | 1 / 1 | 21 |

- Phần 1 (b2) đo 2 (`Off`/`Counters`) và 3 (`GpuTimings`) cho mọi `M`; b1 (hôm nay) `2 + M`/`3 + M` (11.4).
- Có `R` (F), `M` = 0 và 2, khung đầu và khung lặp: 1. Atlas đầy giữa khung (vẽ lại, `M = 1`): 1 (b2: 3).
- T-timer lần 1 (timer cũ tắt, `GpuTimings`): `M` = 0, 4, 16 ⇒ submit 1, mẫu của chính lần thử (`attempt_id` 1, 2, 3),
  `gpu_passes_untimed` 0, 0, 1 (= `max(0, 1 + M − 16)`).
- T-timer lần 2 (timer cũ bật từ khung đầu): `M = 20` ở khung ĐẦU không panic, `resolved_pairs` 21, rồi `M = 0` ⇒ 1,
  `M = 16` ⇒ 17; `take_gpu_time_ns()` `Some(ns > 0)` ở mọi khung; submit 1. Adapter không có `TIMESTAMP_QUERY`: nhánh
  `None` + `SKIPPED-CAPABILITY` có trong test nhưng không chạy được trên home1 (adapter có tính năng này).
- T-2 (atlas đầy ở lần thử đầu, `GpuTimings`): `pairs = Some(2)` (chỉ cặp của lần vẽ sau, `1 + M`, `M = 1`), submit 1,
  mẫu `attempt_id = 1`, không pass nào không đo.
- Cửa sổ `PostMultiplied` (`unpremultiply::tests::post_multiplied_frame_is_one_submit`): submit 1, `passes` 2.
- b4 (`scene_pool_tests`): byte `R` trong pool 102.400 (= `scene_target_bytes`), byte tạm 1.152 (hai viewport), tổng
  103.552; `gpu_bytes_held` có `R` hơn không có `R` đúng 102.400 (B-1); `R` bị pin 3/3 khung F, 0 ở bộ vẽ không `R`;
  thả `R` khi đang pin: hoãn, giữa khung còn 102.400, sau `end_frame` 0.
- b5: bảng (c) GPU (đồng hồ giả, khung cách 16 ms) `[1, 2, 3, 60, 60, 1, 1, 15]` = dòng "Mô hình" của mô hình CPU;
  T-idle-first GPU: `gap = 1,5 s` ⇒ sau khung 2 không còn texture, pool giữ 0, tổng tạo 2; `gap = 0,5 s` ⇒ giữ 1 (1.600
  B), tổng tạo 1. Headless `TimeMode::Virtual` (`virtual_time_releases_an_idle_viewport_texture_after_t_idle`): xanh;
  đột biến M-24 và M-52 (đồng hồ thật) làm nó đỏ (11.14). `held ≤ quota` sau mỗi khung của `idle_tests`.
- b6 (`targets_created`, `transient_peak_bytes`, `pinned_over_quota_bytes`), `M = 2`, có `R` / không `R`: khung đầu
  `(3, 1152, 0)` / `(2, 1152, 0)`; khung sau `(0, 1152, 0)` / `(0, 1152, 0)`; khung không viewport `(0, 0, 0)`; mức `Off`
  `(0, 0, 0)` dù có tạo 2 texture. D-1: hạn mức `GpuLayer` về 0 giữa khung ⇒ nợ 103.552 = 2 × 576 (viewport đặt trước)
  + 102.400 (`R`), cuối lần thử pool và `R` đều `held ≤ quota` (0/0), `R` Vắng, ảnh bằng bộ vẽ không `R`; khung sau nợ 0
  (tạo lại 2 viewport, không đặt trước được).
- b7 (`GpuTimings`, `[Scene, Viewport]`): `M = 0` ⇒ pass `[1, 0]`, ns `[7.045.743, 0]`; `M = 4` ⇒ `[1, 4]`, ns
  `[6.761.683, 1.671.951]` (tổng 8.433.634 = `GpuSample::ns`); `M = 16` ⇒ `[0, 16]` (pass lớp chính không đo, 1 pass
  không đo). Số lavapipe, không phải ms GPU thật.

### 11.14 Đột biến (b8)

Kit `changes/WP-RT1-mutations/run.py` mở rộng, chi tiết từng đột biến ở `changes/WP-RT1-mutations.md`. Lượt
`rt1b-b8-mut-1216` trên cây `53adf48` + kit: nền 60 oracle `PASS` (43 CPU, 17 GPU); 59 đột biến (38 RT1-a, 21 RT1-b),
101 lần chạy oracle, **101 `KILLED`**, 0 `SURVIVED`/`BUILD_ERROR`/`TIMEOUT`/`INFRA_ERROR`, `KIT_STATUS=0`.
`KILLED` chỉ khi panic ở dòng `assert*!` của tệp test oracle đã biết (`TEST_FILES`); kit chạy oracle bằng nhóm tiến
trình riêng, timeout giết cả nhóm (`killpg`), mã thoát giữ `rc`.

| # | Đột biến | Oracle | Panic tại |
|---|---|---|---|
| M-10 | pass viewport submit riêng (trước b3) | `offscreen_submits_by_viewport_count_and_level` | `submit_tests.rs:119` |
| M-11 | chép ảnh về encoder + submit riêng | `offscreen_submits_by_viewport_count_and_level`, `profiler_timer_samples_the_attempt_in_one_submit` | `:119`, `:208` |
| M-12 | resolve profiler encoder + submit riêng | hai test như M-11 | `:119`, `:208` |
| M-14 | bỏ `pending_instance += con.used()` | `viewport_instances_stay_counted_until_the_frame_is_submitted` | `plan_tests.rs:106` |
| M-15 | `discard_frame` không `rewind(mark)` | `a_discarded_draw_leaves_no_timestamp_pairs` | `submit_tests.rs:288` |
| M-16 | timer cũ: mọi pass cặp 0/1 | `legacy_timer_times_every_pass_from_the_first_frame` | `submit_tests.rs:185` |
| M-17 | `gpu_bytes_held` cộng `R` lần nữa | `scene_target_is_a_pool_slot_counted_once`, `retained_target_bytes_are_exact_in_the_ledger` | `scene_pool_tests.rs:88`, `retained_tests.rs:328` |
| M-18 | thả `R` không thả ô pool | `pinned_debt_is_reported_and_repaid_before_the_next_frame` | `stats_tests.rs:174` |
| M-20 | `pinned_over_quota_bytes` = 0 | như M-18 | `stats_tests.rs:164` |
| M-24 | `end_frame(Instant::now, …)` ở `context.rs` | `an_idle_target_older_than_t_idle_is_released_at_the_next_frame`, headless `virtual_time_releases_an_idle_viewport_texture_after_t_idle` | `idle_tests.rs:133`, `tests/headless.rs:368` |
| M-51 | timer cũ không `reserve` theo kế hoạch | như M-16 | `submit_tests.rs:185` |
| M-52 | headless đưa đồng hồ thật (hai chỗ) | headless ảo | `tests/headless.rs:368` |
| M-53 | khung F không pin `R` | `scene_target_is_pinned_while_the_frame_uses_it` | `scene_pool_tests.rs:108` |
| M-54 | `end_frame` bỏ qua `scene_release_pending` | `a_pinned_scene_release_waits_for_the_frame_end` | `scene_pool_tests.rs:126` |
| M-55 | `IdlePolicy::LEGACY` | `table_c_on_the_gpu_matches_the_model`, T-idle-first | `idle_tests.rs:108`, `:133` |
| M-56 | `targets_created` = 0 | `frame_stats_count_created_targets_and_the_transient_peak` | `stats_tests.rs:104` |
| M-57 | `transient_peak_bytes` không ghi | như M-56 | `stats_tests.rs:104` |
| M-58 | `finish_scene` không trả nợ `R` | như M-18 | `stats_tests.rs:171` |
| M-59 | vòng profiler không ghi nhóm | `profiler_timer_splits_the_sample_by_pass_group` | `submit_tests.rs:248` |
| M-60 | kế hoạch từ chối ở viewport: không bỏ nhóm | `a_rejected_viewport_pass_is_skipped_and_counted` | `plan_tests.rs:144` |
| M-61 | kế hoạch từ chối ở lớp chính: không về D | `a_rejected_root_pass_falls_back_to_direct` | `plan_tests.rs:170` |

Không có M-13 và M-19 (lý do sửa sau Codex rt1b-r1, mục H). M-13: 7.4 nêu HAI cách bắt, K2 của `validate` trong
`Gpu::sealed_plan` (`debug_assert` của engine, bản debug) và golden `viewport_golden_1x`. Kit chạy test bản debug,
nên K2 panic trong engine trước khi golden so ảnh, và kit xếp panic đó là `INFRA_ERROR` theo thiết kế; golden chỉ
quyết được ở bản phát hành (`sealed_plan` không `debug_assert`, đường lùi bỏ viewport nên ảnh khác golden). Golden bản
phát hành là ca kiểm chứng CÒN THIẾU của M-13 (chưa làm; cần kit chạy `cargo test --release` cho oracle này). M-19:
cách bắt duy nhất 7.4 nêu là `debug_assert` E-1 của máy trạng thái lần vẽ, nên M-19 là khoảng trống kiểm chứng của E-1
(chưa có oracle là khẳng định của test). Đề xuất (nếu PM muốn có): test riêng bắt panic có chủ đích cho E-1 và K2. Trước lượt dài, 21 đột biến RT1-b
đều qua `cargo check -p macon-engine --tests` (lượt `rt1b-b8-check-1216` gọi script tạm ngoài repo).

### 11.15 Khẳng định test đổi ở phần 2 (kèm lý do)

1. b3 `submit_tests` (test của chính RT1-b): số "Hôm nay"/b2 thành `SUBMITS = 1` theo cổng.
2. b5 `src/headless.rs` `viewport_pool_follows_every_quota_change_reference_model`: mô hình tham chiếu `PoolModel` viết
   lại theo chính sách mới (ô có `idle`/`since`, `N_IDLE = 2`, `T_IDLE = 1 s` theo `ctx.now`, cắt theo `idle` lớn rồi
   `since` cũ, đặt trước chỉ khi `held + bytes ≤ quota`). Mô hình cũ ("giữ tối đa một texture, thả ở khung không dùng")
   là chính sách cũ; lượt `rt1b-b5-gate-1216` đỏ ở bước 147 (`held` 1.024 ≠ 0) đúng vì đổi chính sách.
3. b5 `tests/lifecycle.rs` `resizing_viewport_every_frame_does_not_accumulate_textures`: `viewport_textures == 1` thành
   `1..=3` (một ô đang dùng + tối đa `N_IDLE = 2` ô rảnh; đo 3), và thêm: sau 3 khung không viewport còn 0 (không tích
   luỹ). Lượt `rt1b-b5-gate-1216` đỏ 3 ≠ 1.
4. b5 `plan_tests::the_pool_reads_the_host_clock_only_while_it_holds_targets`: đồng hồ của host thành đồng hồ đứng yên
   (`frozen`), kỳ vọng khung 4–5 rỗng `(1, 1)`, khung 6 `(1, 0)`, khung 7 `(0, 0)`. Đồng hồ thật làm test phụ thuộc tốc
   độ máy: lượt `rt1b-b5-gate-1216` xanh vì máy chậm (> 1 s mỗi khung), `rt1b-b5-gate2-1216` đỏ `(1, 1)` ≠ `(1, 0)`.
5. b4 `gpu/admit/tests.rs`: đổi kiểu theo `SceneHold` (chữ ký), không đổi khẳng định.
6. Không khẳng định nào của `retained_tests` bị sửa ở b4 (cổng b4).

### 11.16 Lệch, sự cố và điều quan sát (cần PM xem)

1. **Sự cố quy tắc một tiến trình GPU:** lượt đỏ b4 (`rt1b-b4-red-1216`, test GPU) chạy CHỒNG lượt gate b3
   (`rt1b-b3-gate2-1216`) trên home1. Cả hai xanh/đỏ đúng dự kiến, không treo; vẫn là vi phạm CLAUDE.md mục 4. Từ đó
   mọi lượt GPU nối tuần tự trong một lệnh.
2. **`check_user_docs` đỏ ở b5** (`rt1b-b5-gate3-1216`): câu `RELEASE_NOTES` có tham chiếu ADR nội bộ; bỏ tham chiếu, chạy
   lại cả gate (`rt1b-b5-gate4-1216`).
3. **Test môi trường `gpu::textures::tests::texture_out_of_memory_fails_the_texture`** đỏ một lần (`rt1b-b7-gate-1216`):
   "llvmpipe reported none for 17 textures under a 15% threshold" (không có OOM thật ở ngưỡng tìm được). `textures.rs`
   không đổi so với `main`; xanh ở mọi lượt khác (b3–b6, lượt chạy lại b7, b8). Phụ thuộc bộ nhớ trống của home1.
4. **`FrameStats::passes` vẫn đếm pass của lần vẽ bị bỏ** (atlas đầy): T-2 đo `passes = 4` (2 + 2) dù chỉ lần vẽ sau
   được submit. Không đổi ở RT1-b (ngoài phạm vi); ghi để PM quyết.
5. **`reclaim_submits` không cần:** `wait_idle` của thang thu hồi texture gọi `queue.submit([])` không qua
   `submit_frame`, không đếm vào `submits` (RA-17 giữ bằng test quét nguồn S-1).
6. **Short-quota (điểm 2):** khác biệt số texture giữa sổ và `ViewportPool` cũ chỉ ở ca cắt hạn mức giữa chừng (33 so với
   32 texture tạo, 12 khung khác); ảnh giống từng byte.
7. **`frame_report viewports`** chỉ dùng API có từ trước WP-RT1, nên B của ABBA = `main` + đúng tệp ví dụ của A (`cmp`
   trong `run.sh`).

### 11.17 Số đo ABBA (b9)

Lượt home1 `rt1b-b9-abba-1216` (2026-12-16), `bash changes/WP-RT1-perf/run.sh`: `RUN_DONE status=0`,
`ABBA_STATUS=DONE`, `PARSE_RC=0`, `FRAME_COUNTERS_SAME=1`. A = `6566d02`, B = `main` (`3ec7ca5`) cộng đúng tệp
`frame_report.rs` của A, A' = `6566d02`; 24 vòng × 6 lần, mỗi lần `overhead` (khung không hiệu ứng) rồi `viewports`
(M = 0, 4, 15), bản release, `taskset` 4 lõi, `LP_NUM_THREADS=4`, llvmpipe. Đầu ra nguyên văn của parser, kể cả 144
dòng số thô: `changes/WP-RT1-perf.md`. **Số llvmpipe/lavapipe, KHÔNG phải ms GPU thật; ngân sách trên RTX là nợ #116,
không tuyên bố đạt.**

**Theo quy tắc đã đăng ký: 24/24 vòng bị loại vì tải ≥ 1,0** (tải lớn nhất của hai dòng `start`/`done` mỗi vòng: 2,69
đến 22,28; vòng 8–19 từ 11 đến 22). Bảng đã lọc rỗng, không có kết luận đã lọc. **home1 không phân giải được 2 %.**
Không nới quy tắc. Ghi chú cho lần sau (không áp dụng ở đây): dòng tải đọc ngay sau lần chạy trước nên gồm cả tải
của chính bench (4 luồng llvmpipe, khoảng 4 điểm loadavg), tức quy tắc "tải ≥ 1,0" như đang đo loại mọi vòng kể cả
khi máy không có ai khác; cần đọc tải sau một quãng nghỉ, hoặc một máy không dùng chung.

Số chưa lọc (chênh % = mean(A) / mean(B) − 1 mỗi vòng; trung vị, IQR, dải qua 24 vòng):

| số đo | A/B trung vị (IQR; dải) | vòng A chậm hơn | A/A' trung vị (IQR; dải) | ms A / B (trung vị) |
|---|---|---:|---|---|
| `render:Off` | −5,88 (−7,40..−2,79; −16,86..+3,49) | 2/24 | −0,02 (−3,11..+1,90; −11,01..+11,42) | 31,475 / 32,920 |
| `render:Counters` | −4,56 (−8,55..−1,57; −23,62..+4,27) | 4/24 | +1,21 (−1,94..+5,02; −17,32..+18,00) | 31,984 / 33,218 |
| `render:Timings` | −5,73 (−10,99..−2,40; −15,12..+4,90) | 3/24 | −0,74 (−4,16..+2,75; −13,27..+13,60) | 31,437 / 33,365 |
| `render:GpuTimings` | −2,07 (−3,41..−0,61; −12,63..+9,64) | 5/24 | +0,97 (−4,23..+2,93; −12,33..+17,78) | 30,540 / 30,772 |
| `encode:Timings` | −5,14 (−16,02..+4,30; −27,50..+36,36) | 9/24 | +0,07 (−3,11..+6,73; −28,25..+57,54) | 2,736 / 3,006 |
| `encode:GpuTimings` | −7,42 (−13,23..−3,38; −29,12..+16,19) | 5/24 | +3,94 (−5,53..+8,60; −24,21..+33,53) | 2,601 / 2,809 |
| `vp:render:M0` | −14,02 (−21,55..−8,31; −43,98..+14,97) | 2/24 | −1,48 (−8,64..+11,26; −26,90..+33,92) | 7,282 / 8,286 |
| `vp:render:M4` | −16,75 (−21,33..−11,78; −44,85..+15,43) | 2/24 | +0,90 (−12,89..+10,85; −31,57..+40,02) | 8,799 / 10,431 |
| `vp:render:M15` | −16,26 (−27,75..−7,86; −44,99..+17,87) | 3/24 | −2,89 (−11,16..+12,53; −36,19..+37,51) | 13,303 / 16,282 |
| `vp:render95:M0` | −18,33 (−28,78..−11,23; −54,09..+16,04) | 2/24 | +1,09 (−10,55..+19,64; −27,51..+47,82) | 9,388 / 11,070 |
| `vp:render95:M4` | −15,64 (−23,91..−6,73; −53,46..+20,82) | 2/24 | +0,33 (−18,36..+9,52; −39,57..+53,97) | 10,520 / 13,362 |
| `vp:render95:M15` | −15,74 (−29,27..−7,55; −51,31..+53,09) | 2/24 | −3,35 (−12,77..+14,18; −41,56..+66,13) | 16,544 / 20,804 |
| `vp:encode:M0` | −34,11 (−41,81..−23,94; −63,76..+11,41) | 1/24 | −1,62 (−12,87..+15,05; −40,22..+42,04) | 0,101 / 0,151 |
| `vp:encode:M4` | −91,23 (−91,73..−90,28; −93,59..−84,75) | 0/24 | +0,61 (−10,90..+15,55; −40,40..+36,87) | 0,150 / 1,731 |
| `vp:encode:M15` | −95,23 (−95,78..−94,60; −96,92..−92,59) | 0/24 | −3,29 (−12,80..+12,43; −41,32..+30,81) | 0,282 / 5,912 |

Đọc bảng (chỉ báo, không phải kết luận theo quy tắc):

- Sàn nhiễu A/A' (cùng mã) rộng: IQR 5–7 điểm % ở `render` của `overhead`, 20–30 điểm % ở `viewports`, dải tới
  +66 %. Chênh A/B của khung không hiệu ứng (`render`, −2 đến −6 %) nằm trong dải A/A'. Ở `viewports`, A nhanh hơn B
  14–18 % (trung vị), ngoài IQR của A/A' trừ `vp:render95:M4`, nhưng trong dải A/A'. Không tuyên bố nhanh hơn hay chậm hơn. Không số đo nào có trung vị A/B
  dương.
- **`encode` A/B không so được:** trên `main`, `encode_ns` của `draw_frame` gồm cả `queue.submit` của lớp chính và của
  mỗi viewport (`submit_layer` gọi trong `draw_frame`); ở A submit duy nhất nằm ở `Gpu::submit_frame`, ngoài `encode_ns`.
  `vp:encode:M4`/`M15` giảm 91–95 % chủ yếu vì phạm vi đổi. Số `encode_ns` bản release của A (cho a5/b9): `overhead`
  2,736 ms (`Timings`), 2,601 ms (`GpuTimings`); `viewports` 0,101 / 0,150 / 0,282 ms với M = 0 / 4 / 15.
- Bằng chứng tất định cùng lượt: dòng "khung cuối" giống nhau ở mọi lần chạy A, A', B (`FRAME_COUNTERS_SAME=1`, không
  có `FRAME_COUNTERS_AB`): khung không hiệu ứng 60 primitive, 1 lượt vẽ, **1 pass**, 630.720 byte instance; `viewports`
  M = 0 / 4 / 15: 1 / 5 / 16 pass, 1 / 9 / 31 lượt vẽ, 25.600 / 33.536 / 55.360 byte instance.
- GPU lavapipe của A (lượt `rt1b-b9-gate-1216`, `frame_report viewports`, mức `GpuTimings`, 200 khung, không phải ms
  GPU thật): p50 4,417 / 5,846 / 9,874 ms với M = 0 / 4 / 15.

Bằng chứng thay RTX (cổng Q-8): bộ đếm (`submits = 1` mọi mức đo và mọi `M`; `passes = 1 + M`, 1 cho khung không hiệu
ứng; `targets_created` 11.13), ảnh A/B giống từng byte với `main` (82/82 ở mọi commit b3–b9, kể cả 24 khung hạn mức
thiếu), mô hình ngẫu nhiên (`gpu::targets::tests::random_pool_operations_match_the_model`,
`frame_lifecycle_matches_the_model`, `gpu::plan::tests::arbitrary_plans_match_the_reference_checker`, mô hình pool của
headless) xanh ở mọi lượt gate, và kit đột biến (11.14).

### 11.18 Chưa kiểm

- CI (`check (windows-latest)`, WARP): chưa push.
- RTX: ngân sách thời gian khung trên GPU thật là nợ #116, không tuyên bố đạt; mọi số GPU ở đây là llvmpipe/lavapipe.
- Ví dụ cửa sổ (chỉ biên dịch); đường cửa sổ chỉ có test `post_multiplied_frame_is_one_submit` (offscreen của bề mặt
  `PostMultiplied`), không có cửa sổ thật.
- Nhánh `SKIPPED-CAPABILITY` (adapter không có `TIMESTAMP_QUERY`): có trong test, không chạy được trên home1.
- M-13, M-19 (11.14).

### 11.19 Sửa sau Codex review rt1b (fix1)

Đầu vào: Codex review `rt1b-r1` và `rt1b-r2main` của PR #136 (nhánh đã đẩy tới `4f120e9`). Từng phát hiện đã kiểm
bằng mã thật trước khi sửa; không bác bỏ phát hiện nào (A–H đều đúng với mã). Mọi lệnh cargo chạy trên home1 qua
`remote-check.sh`, tuần tự; Python của `changes/WP-RT1-perf` chạy cục bộ.

| Commit | Mục | Nội dung |
|---|---|---|
| `b2cb8d2` Release idle targets past T_IDLE after events | A | Sổ giữ mốc hết tuổi sớm nhất của ô rảnh (`idle_deadline`, tính lại ở `detach`/`attach`/`end_frame`/`fit_to_quota`, không bao giờ muộn hơn mốc thật); `OffscreenRenderer::fit_memory` (điểm kiểm sau mỗi sự kiện của headless) so mốc đó với nguồn thời gian của host, khoá GPU và cắt khi đã tới mốc hoặc vượt hạn mức; test sổ, test headless, M-62, M-63; SDK.md |
| `a2f5518` Leave every ledger when a ledger change fails | C | `attach_memory` lỗi thì `TargetPool::detach` + `Retained::detach`: cả hai cache rời mọi sổ, `R` đã thả; test lỗi + thử lại; M-64 |
| `d339a14` Limit the one-submit claim to encoded attempts | B | SDK.md: "một submit" chỉ cho lần thử có encode khung; liệt kê lần thử không submit |
| `5ea7800` Reject non-finite and non-positive bench numbers | D | `parse.py`: thời gian hữu hạn và > 0, tải hữu hạn và ≥ 0 |
| `c5983c7` Check ABBA runs against the round schedule | E | `parse.py`: thứ tự khai báo và thứ tự THẬT của các lần chạy so với lịch ABBA của `run.sh` |
| `cf042c1` Time out stuck ABBA bench runs | F | `run.sh`: `timeout -k 10 $RUN_TIMEOUT` mỗi tiến trình bench, dòng `RUN_TIMEOUT round/run/mode`; `parse.py` coi là lỗi dữ liệu |
| `0669644` Update the RT1 status and the reclaim submit count | G | Trạng thái đầu tệp; 3.6 và RA-17 khớp 11.16.5 (`queue.submit([])` của `wait_idle` không đếm, không có `reclaim_submits`) |
| `489f44f` Correct why M-13 is not in the RT1 mutation kit | H | Lý do M-13/M-19 (11.14, kit, bảng đột biến) |
| `fd9525c` Scope the O(1) idle check note to headless | A | SDK.md: O(1) chỉ là đường headless |
| `8d65d5d` Run the idle headless tests after a virtual lead | A | Test headless T-idle chạy khung 1 sau `LEAD = 30 s` ảo để M-24 không bị điểm kiểm sau sự kiện che (xem dưới) |
| (commit này) Record the RT1-b fix1 results | — | Mục này; bảng đột biến |

**A, chi phí.** Đường headless: mỗi sự kiện so một `Option<Instant>` lưu sẵn, O(1); đồng hồ của host đọc tối đa một
lần và chỉ khi có ô rảnh; khoá GPU (`lock_gpu`) chỉ lấy khi đã tới mốc hoặc vượt hạn mức, giữ quy tắc khoá GPU. Tính
lại mốc là O(số ô) nhưng chỉ ở bốn chỗ vốn đã duyệt ô (`detach`, `attach`, `end_frame`, `fit_to_quota`). Đường cửa
sổ (`surface.rs`) đã gọi `gpu.fit_memory` sau mỗi sự kiện từ trước (quét O(số ô)), không đổi.

**Test đỏ trước khi sửa** (cây có test mới, mã cũ):

- A, `rt1bfix1-red-a`: `an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle` đỏ ở
  `tests/headless.rs:400`, `seen=[(1, 1600), (1, 1600)]` (texture còn giữ sau sự kiện không vẽ, quá 1 s ảo),
  `REMOTE_EXIT=101`. Xanh (`rt1bfix1-green-a`): test headless T-idle, `gpu::targets::tests` 52 qua, `offscreen::` 112
  qua / 4 bỏ qua, `REMOTE_EXIT=0`.
- C, `rt1bfix1-red-c`: `a_failed_ledger_change_leaves_every_ledger_and_can_be_retried` đỏ, sổ cũ còn
  `[("macon.scene_target", 0)]`, `REMOTE_EXIT=101`. Xanh (`rt1bfix1-green-c`): hai ca chặn (tên pool, tên `R`) đều sổ
  cũ rỗng, `R` = `Absent`; `scene_pool`, `retained`, `offscreen::tests`, `gpu::` 296 qua / 4 bỏ qua, `REMOTE_EXIT=0`.
- D, E, F (cục bộ, `python -m unittest discover -s changes/WP-RT1-perf -p "test_*.py"`): trước sửa 11 đỏ + 2 lỗi
  (`ZeroDivisionError` với `0.000`); sau sửa 27 OK. Fixture: `0.000`, `nan`, `inf`, số âm (thời gian và tải), hai lần
  chạy hoàn chỉnh đổi chỗ, lần chạy ngoài vòng của nó, thứ tự khai báo sai, dòng `RUN_TIMEOUT`, và kiểm tĩnh mọi lệnh
  bench của `run.sh` có `timeout`. `bash -n run.sh` OK; mã thoát `timeout` kiểm cục bộ: 124 khi quá hạn, 1 khi lệnh lỗi.

**C, phạm vi.** Lỗi duy nhất của `attach` là `DuplicateName` (`memory/mod.rs`), API công khai không gây được (tên
`macon.` bị `register_cache` từ chối bằng `ReservedName`); test chặn bằng `CacheLink` nội bộ. Vẫn sửa vì trước fix1
trạng thái sau lỗi bị tách đôi (pool không sổ, `R` ở sổ cũ).

**Gate** (lệnh của 10.2 không lọc, thêm unittest kit và `changes/WP-RT1-perf`): lượt `rt1bfix1-gate-1216` trên
`489f44f`: `cargo test --workspace` 1.306 qua / 0 đỏ / 30 bỏ qua, `lib` 957 / 13, 0 dòng `SKIPPED`; `Ranh giới kiến
trúc: OK`, `tools` 282 OK, perf 27 OK, kit 19 OK, `CODEMAP: khớp mã`, `check_user_docs: OK`, wasm32 xong,
`REMOTE_EXIT=0`. Cây cuối (lượt `rt1bfix1-gate2-1216`, mã `8d65d5d` + tài liệu của commit này): cùng số, 1.306 / 0 /
30, `lib` 957 / 13, 0 `SKIPPED`, mọi bước trên OK, `REMOTE_EXIT=0`.

**A/B với `main`** (`rt1bfix1-ab2-a` trên nhánh, `rt1bfix1-ab2-main` trên `3ec7ca5` + `rt1_ab.rs`, cả hai test
`rt1_ab::` với `--ignored`): 82/82 ảnh giống từng SHA-256, cả hai `REMOTE_EXIT=0`.

**Kit đột biến chạy lại toàn bộ** (`changes/WP-RT1-mutations.md`): lượt `rt1bfix1-mut2-1216`, nền 63 oracle `PASS`
(44 CPU, 19 GPU); 62 đột biến, 106 lần chạy, **106 `KILLED`**, `KIT_STATUS=0`, `KIT_RC=0`. Mới: M-62 (điểm kiểm sau
sự kiện bỏ kiểm hạn tuổi, mục A) `KILLED` ở `tests/headless.rs:403`; M-63 (`end_frame` không tính lại mốc) `KILLED` ở
`gpu/targets/tests.rs:516`, `:2057` (mô hình ngẫu nhiên) và `tests/headless.rs:403`; M-64 (`attach_memory` lỗi giữ
trạng thái cũ) `KILLED` ở `scene_pool_tests.rs:173`. Lượt đầu `rt1bfix1-mut-1216` có M-24 `SURVIVED` trên oracle
headless: sửa A thả ô quá tuổi ngay ở sự kiện hẹn giờ, và vì đồng hồ ảo bắt đầu ở `Instant` thật nên `since` đọc nhầm
bằng đồng hồ thật chỉ lệch vài ms. `8d65d5d` thêm `LEAD = 30 s` ảo trước khung 1 (chỉ đổi test); lượt 2 M-24 `KILLED`
ở `tests/headless.rs:369` (ca 0,5 s: ô phải còn giữ) và `idle_tests.rs:133`. Cùng lượt: `cargo fmt --check`, clippy
`-D warnings`, `--test headless` 8 qua.

**Chưa kiểm (fix1):**

- Đường cửa sổ với cửa sổ thật (chỉ có test offscreen; điểm kiểm sau sự kiện ở đó là quét O(số ô) có từ trước).
- CI Windows/WARP (chưa push), RTX (không chạy).
- `run.sh` với `timeout` chưa chạy một lượt ABBA đầy đủ (không đo thêm theo yêu cầu); chỉ kiểm tĩnh và mã thoát cục bộ.
- Golden bản phát hành cho M-13 vẫn thiếu; M-19 vẫn là khoảng trống của E-1 (11.14).
