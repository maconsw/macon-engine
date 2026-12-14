# WP-T2: kho texture thật trong `Gpu`, đường cập nhật, API offscreen

ENGINE-FX-PLAN hàng WP-T2. Nguồn: ADR 0013 (QĐ-3 (b), QĐ-5 bảng trạng thái, QĐ-8, QĐ-9, 4.1,
V4–V6, V13), ADR 0015 (QĐ-3..QĐ-5, QĐ-8, QĐ-13, QĐ-14, 4.1), `changes/WP-T1.md` mục 8 (tiêu chí
nghiệm thu (a)–(d) của WP này). KHÔNG làm: `ResourceService` trong `Context` (WP-T3),
`Primitive::Image` (WP-IMG), `flush_resources`/`texture_status`/bản blocking (WP-T3).

## 1. Kiểm kê trước khi viết mã: trạng thái × thao tác × kết quả

Làm lại kiểm kê 3.4b của WP-T1 cho đường cập nhật, **trước** khi viết mã (yêu cầu mục 8 của
WP-T1). Định nghĩa dùng trong bảng:

- **Thao tác GPU** = một lần tạo hoặc một cập nhật được nhận. Mỗi thao tác có định danh
  `TextureOp` = (texture, revision cấp lúc nhận). Revision là bộ đếm chung của bảng và chỉ cấp được
  khi chưa cạn (`reserve_revision`), nên định danh không trùng. `resolve` nhận **định danh**, không
  nhận loại thao tác.
- **Trạng thái** của texture (hàm duy nhất `TextureEntry::status`): còn thao tác chờ ⇒ `Pending`;
  hết ⇒ `Failed(lỗi đầu tiên)` nếu có lỗi, ngược lại `Ready`. Bảng phân biệt các trạng thái con
  vì hợp đồng khác nhau: **P0** (chỉ lần tạo đang chờ), **PU** (lần tạo đã có kết quả, còn cập nhật
  chờ), **PF** (`Pending` nhưng đã nhận một lỗi: công khai vẫn `Pending`), **R** (`Ready`),
  **F** (`Failed`), **D** (đã huỷ: tay cầm chết), **L** (mất device; chỉ ở kho thật).
- **Nội dung quan sát được** của texture = (dãy lần ghi vào phần GPU, `Failed` hay không). Tiêu chí
  (c): nội dung quan sát được đổi ⇔ revision tăng ⇔ bản ghi damage có `(texture, revision mới)`.
  Kiểm ở chỗ damage được ghi thật (`Textures::take_damage`, cũng là chỗ kho thật đọc ở đầu khung).
- Kết cục của closure: `make` (tạo), `prepare` (giai đoạn 1 của cập nhật: **không** nhận phần GPU),
  `apply` (giai đoạn 2: ghi; kiểu trả về `()`).

Bất biến của mọi ô: (i) sổ sai ⇒ `InvalidHandle`, không closure nào chạy, kho và cả hai sổ không
đổi; (ii) lời gọi trả `Err` ⇒ nội dung, trạng thái, revision, bản ghi damage và sổ không đổi, không
còn grant, ô hay CPU tạm (L2a, L2e); (iii) panic tiếp tục unwind, không thành `Err`; (iv) không lỗi
CPU nào tới sau lúc chạm GPU (D17).

### 1.1 Cập nhật (`Textures::update`; `OffscreenRenderer::update_texture`)

| Trạng thái | Sổ sai | Lỗi CPU (vùng, trần thao tác chờ, revision cạn, CPU tạm) | `prepare` `Err` | `prepare` panic | Được nhận (`apply` trả về) | `apply` panic sau khi ghi |
|---|---|---|---|---|---|---|
| P0 | `update_with_the_wrong_ledger_changes_nothing_in_every_state`; mô hình sở hữu | `update_cpu_errors_change_nothing` (vùng, tràn vùng, revision cạn, CPU tạm đúng biên ±1); mô hình | `prepare_error_changes_nothing` (P0, R); mô hình | `prepare_panic_unwinds_and_changes_nothing`; mô hình | `accepted_update_bumps_the_revision_and_records_damage` (P0, R); mô hình | `apply_panic_after_write_keeps_the_revision_and_abandons_the_result`; mô hình |
| PU | như trên | như trên (trần: `outstanding_cap_refuses_before_the_gpu`) | mô hình | mô hình | `results_settle_in_any_order_with_one_event`; mô hình | `codex_r7_pending_update_and_panicking_update` (kịch bản A/B); mô hình |
| PF | như trên | mô hình | mô hình | mô hình | **nhận** (công khai vẫn `Pending`; kết cục `Failed` theo lỗi đầu tiên): `a_pending_texture_with_a_known_failure_still_accepts_updates`; mô hình | mô hình |
| R | như trên | `update_cpu_errors_change_nothing` | `prepare_error_changes_nothing` | `prepare_panic_unwinds_and_changes_nothing` | `accepted_update_bumps_the_revision_and_records_damage` | `apply_panic_after_write_keeps_the_revision_and_abandons_the_result` |
| F | như trên | — (D8 tới trước: `Failed` ⇒ `InvalidHandle`) | — (không closure nào chạy) | — | `failed_texture_refuses_updates` (D8); mô hình | — |
| D | `every_operation_on_a_destroyed_texture_changes_nothing` | `InvalidHandle` (tay cầm kiểm trước): cùng test | — | — | — | — |
| L (kho thật) | — (kho thật không nhận sổ từ ngoài) | `Error::Device` trước mọi việc: `offscreen_texture_device_loss_contract` (V6) | `prepare` thật trả `Err(Device)` nếu mất device giữa kiểm và ghi: `prepare_error_changes_nothing` (giả); kho thật kiểm trước nên không tái hiện được bằng GPU | — | — | — |

Thứ tự kiểm CPU (mã): sổ → tay cầm → `Failed` → vùng (`checked_add`, khác 0) → trần
`MAX_OUTSTANDING_OPS` → revision còn cấp → CPU tạm từ **sổ của kho** (kể cả ảnh đục: không có grant
khi CPU tạm bằng 0, nhưng sổ vẫn kiểm ở dòng đầu, D33) → `prepare`. Sau `prepare` không còn gì lỗi
được: `bump` (revision +1, ghi damage), định danh vào danh sách chờ, `apply`.

Panic trong `apply`: coi như đã ghi (an toàn: damage thừa, không bao giờ thiếu). Định danh bị **rút**
khỏi danh sách chờ (`AbandonOnUnwind`), nên kết quả GPU của nó, nếu tới, bị `resolve` bỏ và không
bao giờ được tính cho thao tác khác (R7-1). Trạng thái là trạng thái của các thao tác còn lại.
Giới hạn đã biết: `apply` panic **trước** khi ghi cũng tăng revision (damage thừa).

### 1.2 Kết quả GPU (`Textures::resolve(op, result)`)

| Định danh | Trạng thái lúc tới | Kết cục |
|---|---|---|
| lần tạo, còn chờ | P0 | rút; grant commit với **mọi** kết quả; lỗi đầu tiên giữ; danh sách rỗng ⇒ một `StatusChange` (`Ready` revision giữ; `Failed` revision +1, ghi damage): `accepted_then_ready_…`, `failure_bumps_the_revision_…` (WP-T1), `results_settle_in_any_order_with_one_event` |
| cập nhật, còn chờ | PU, PF | rút; lỗi đầu tiên giữ; danh sách rỗng ⇒ một `StatusChange`: `results_settle_in_any_order_with_one_event`; kịch bản A/B |
| bất kỳ, còn chờ, chưa phải cuối | P0, PU, PF | `None` (gộp: một sự kiện cho kết quả cuối): như trên |
| đã nhận rồi (trùng) | mọi | `None`, không đổi: `foreign_duplicate_and_abandoned_results_are_ignored` |
| thao tác bị bỏ (`apply` panic) | mọi | `None`, không đổi: cùng test; kịch bản A/B |
| của texture khác / kho khác | mọi | `None`, không đổi: cùng test |
| texture đã huỷ | D | `None`, không đổi: `every_operation_on_a_destroyed_texture_changes_nothing` |
| sổ sai | — | **bất khả thi theo kiểu**: `resolve` không nhận sổ (D33 của WP-T1) |

### 1.3 Tạo, huỷ, thông tin (kho thật và `OffscreenRenderer`)

| Thao tác | Kết cục | Test |
|---|---|---|
| `create_texture` | thành công: `Pending`, rồi `Ready` ở lần `render` kế; byte vào sổ | `offscreen_texture_upload_reads_back_premultiplied_bytes` (V4) |
| `create_texture` | cạnh 0 / vượt giới hạn ⇒ `InvalidSize`; tay cầm giả/chết/bộ vẽ khác ⇒ `InvalidHandle` | `offscreen_texture_invalid_handles_and_sizes` (V5) |
| `create_texture` | vượt `max_gpu_bytes` ⇒ `Budget`, không gì đổi | `offscreen_texture_budget_is_exact` |
| `create_texture` | lỗi validation trong `make` (tiêm) ⇒ `Ok(handle)`, `Failed(Validation)` ở lần `render` kế, đúng texture | `offscreen_texture_injected_errors_are_attributed_to_their_operation` |
| `create_texture` | OOM thật (instance với ngưỡng bộ nhớ nhỏ nhất còn tạo được device) ⇒ `Failed(OutOfMemory)` đúng texture, các texture trước vẫn `Ready` | `gpu::textures::tests::texture_out_of_memory_fails_the_texture` (in `SKIPPED` nếu adapter không báo OOM) |
| `create_texture` | `make` panic sau khi tạo đối tượng (tiêm) ⇒ unwind; không còn texture, ô hay byte; không gì được submit | `offscreen_texture_make_panic_leaves_nothing` |
| `update_texture` | như 1.1, với `prepare`/`apply` thật; kịch bản A/B với GPU thật | `offscreen_texture_update_a_pending_b_panics` |
| mọi thao tác | sau `device.destroy()`: `create`/`update`/`texture_info` ⇒ `Error::Device`; `destroy_texture` ⇒ `Ok`; 0 panic | `offscreen_texture_device_loss_contract` (V6) |
| `destroy_texture` | 1.000 vòng tạo/huỷ ⇒ sổ về 0 byte sau `render` | `offscreen_texture_create_destroy_cycles_return_every_byte` |

## 2. Đã làm

- `gpu/textures.rs` (mới): `TextureStore`, kho texture thật trong `Gpu`. Đối tượng `wgpu::Texture`
  chỉ nằm trong `GpuTexture` (không derive, trường riêng), là phần GPU của `Textures` (WP-T1); byte
  đi qua `ResourceLedger` của kho, `gpu_bytes_held` cộng `textures.bytes()`. Mọi thao tác kiểm
  health device trước (`Error::Device`, `destroy` vẫn `Ok`). `make` và lần ghi chạy trong scope lỗi
  riêng (OOM, validation); kết quả scope gắn với `TextureOp` của chính thao tác và được báo cho
  `Textures::resolve` ở lần `render` kế (`publish`). Ngân sách texture = `max_gpu_bytes` trừ byte
  GPU ngoài texture, đặt lại trước mỗi lời gọi; vượt ngân sách mà còn byte chờ trả thì chờ GPU rảnh
  một lần rồi thử lại.
- `Textures::update` (đường cập nhật chuyển từ WP-T1): `prepare` (CPU, không nhận phần GPU, kiểu
  chặn: đột biến U2 không biên dịch) rồi `apply` (ghi, trả `()`), rồi `resolve(op, result)`. Bảng ở
  mục 1.
- `OffscreenRenderer`: `create_texture`, `update_texture`, `destroy_texture`, `texture_info`,
  `max_texture_dimension`. Lưu `Rgba8UnormSrgb` premultiplied tuyến tính.
- Nhân alpha: bảng `(alpha, mã)` 64 KiB; ảnh từ 2^18 texel chia tối đa 4 băng, băng đầu trên luồng
  gọi, các băng khác trên luồng tạm có phạm vi (`std::thread::scope`; không dựng được luồng thì làm
  trên luồng gọi). Ảnh đục nhận ra bằng quét alpha theo khối 16 texel.
- Tiêu chí (b) của `changes/WP-T1.md` mục 8 (không bản sao tay cầm GPU ngoài chủ sở hữu): kiểu
  không chặn được `Clone` của `wgpu::Texture`, nên test `the_store_never_copies_a_gpu_handle` quét mã
  nguồn phần không-test của `gpu/textures.rs`: không `clone(` nào ngoài `Arc::clone(`.

## 3. Kiểm chứng

- (A) `offscreen_texture_create_destroy_cycles_return_every_byte`: 1.000 vòng tạo/huỷ qua
  `OffscreenRenderer` với GPU thật; sau `render` sổ về đúng 0 byte texture.
- (B) Mô hình tham chiếu độc lập (`ownership_model_with_fault_injection_and_reentrant_filters`, mở
  rộng mô hình sở hữu của WP-T1): 7 seed × 3.000 bước, hạn 120 s. Mô hình tự giữ trạng thái từng
  texture (lần tạo, thao tác chờ, lỗi đầu tiên, số lần ghi) từ bảng mục 1, không đọc nội bộ kho.
  Bước gồm tạo, cập nhật (sổ sai, vùng trong/ngoài, tràn `u32::MAX`, ảnh đục/có alpha, `prepare`
  `Err`/panic, `apply` panic sau khi ghi), huỷ, kết quả GPU giao theo thứ tự bất kỳ (trùng 20%, định
  danh giả 5%), OOM/validation/mất device giả lập, mất device đổi kết quả đang bay. Mỗi bước so
  trạng thái, revision, bản ghi damage (`take_damage` đúng bằng các thay đổi mô hình dự đoán; revision
  tăng ngặt; revision sống bằng revision damage cuối) và sổ. 17 bộ đếm phủ (8 mới cho cập nhật) phải
  đều > 0. Mô hình cũ của WP-T1 (`texture_reference_model_with_fault_injection`) vẫn chạy.
- (C) Mục 1: mỗi ô có test hoặc ghi rõ vì sao không áp dụng.
- Kịch bản A/B bắt buộc: `codex_r7_pending_update_and_panicking_update` (giả) và
  `offscreen_texture_update_a_pending_b_panics` (GPU thật): A chờ, B ghi rồi panic; kết quả của B
  không được tính cho A, revision và damage của B vẫn ghi, sổ không lệch.
- Hợp đồng `make` với GPU thật (lavapipe): đọc lại byte premultiplied (V4), kích thước/tay cầm (V5),
  mất device (V6), ngân sách đúng byte, lỗi validation tiêm vào đúng thao tác, `make` panic không
  để lại gì, OOM thật theo ngưỡng bộ nhớ.

## 4. Đột biến (D)

`python3 .wpt2-mut/run.py` trên home1 (bộ đột biến nằm ngoài worktree, chép vào chỉ trong lượt
chạy rồi xoá). Lệnh test: `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- texture`.
BASELINE xanh. 22/22 bị giết; U2 không biên dịch (đúng: rào chắn kiểu).

| Mã | Đột biến | Test giết (một phần) |
|---|---|---|
| M1 | kết quả GPU gán nhầm thao tác (thao tác chờ đầu tiên) | `codex_r7_…`, `foreign_duplicate_…`, mô hình |
| M2 | revision không tăng khi cập nhật đổi nội dung | `accepted_update_…`, `offscreen_texture_update_a_pending_b_panics`, mô hình |
| M3 | revision tăng khi `Ready` (nội dung không đổi) | `accepted_then_ready_…`, `results_settle_…`, mô hình |
| M4 | damage thiếu khi `bump` | `accepted_update_…`, `offscreen_texture_update_a_pending_b_panics`, mô hình |
| M5 | damage thiếu khi huỷ | `accepted_update_…`, mô hình |
| M6 | panic trong `apply` làm rò CPU tạm (lệch sổ) | `apply_panic_after_write_…`, mô hình |
| M7 | panic trong `apply` không rút thao tác | `codex_r7_…`, `offscreen_texture_update_a_pending_b_panics`, mô hình |
| M8 | bỏ kiểm health ở đường tạo (cả trong `make`) | `offscreen_texture_device_loss_contract` |
| M9 | bỏ kiểm health ở `texture_info` | `offscreen_texture_device_loss_contract` |
| M10 | bỏ qua OOM của scope | `texture_out_of_memory_fails_the_texture` |
| M11 | tạo ngoài scope lỗi của nó | `offscreen_texture_injected_errors_…` |
| M12 | byte không về sổ khi huỷ | `offscreen_texture_create_destroy_cycles_…`, OOM, mất device, V4, V5 |
| M13 | không nhân alpha (premultiplied sai) | `upload_receives_premultiplied_bytes`, `translucent_image_…`, mô hình |
| M14 | `Failed` nhận cập nhật (bỏ D8) | `failed_texture_refuses_updates`, `offscreen_texture_injected_errors_…`, mô hình |
| M15 | `prepare` lỗi sau khi đã tăng revision | `prepare_error_…`, `prepare_panic_…`, mô hình |
| M16 | bỏ trần thao tác chờ | `outstanding_cap_refuses_before_the_gpu` |
| M17 | `render` không báo kho GPU rảnh | `offscreen_texture_create_destroy_cycles_…`, V4, V5 |
| M18 | vùng cập nhật đảo x/y | `update_region_…`, `offscreen_texture_upload_reads_back_…`, mô hình |
| M19 | bỏ kết quả scope của lần tạo | `offscreen_texture_injected_errors_…` |
| M20 | nhân alpha đọc nhầm hàng bảng | `premultiplied_texels_match_the_f64_reference_within_one_step` |
| M21 | nhân alpha song song ghi băng sai chỗ | `banded_premultiply_matches_texel_by_texel` |
| M22 | quét ảnh đục bỏ phần dư cuối | `one_translucent_texel_anywhere_needs_scratch` và 5 test khác |
| U2 | `prepare` nhận phần GPU | không biên dịch |

## 5. Số đo (E)

home1, `--release`, lavapipe (llvmpipe, LLVM 15.0.7, 256 bit). **Đây KHÔNG phải số RTX**; số RTX
do chủ dự án đo sau (issue #116). Test `offscreen_texture_upload_timing` (bỏ qua mặc định, chạy
tay): xen kẽ ABBA, 82 mẫu mỗi loại, ảnh 1024². Cột "lời gọi" là `create_texture` (kiểm, nhân alpha,
tạo texture, `write_texture`); cột "cả chép GPU" là lời gọi cộng submit và chờ GPU xong (lavapipe
chép bằng CPU). Ngân sách: có alpha ≤ 4 ms p95, đục ≤ 2 ms p95; không nới.

| Phiên bản | Ảnh | Lời gọi p50 / p95 | Cả chép GPU p50 / p95 |
|---|---|---|---|
| ban đầu (giải mã, nhân, mã hoá mỗi kênh) | đục | 0,97–1,02 / 1,22–1,24 ms | — / ≈2,05 ms |
| ban đầu | có alpha | 5,9 / 8,1 ms | — / ≈9,0 ms |
| bảng `(alpha, mã)` | đục | 1,06–1,09 / 1,48–1,53 ms | — / 2,19–2,35 ms |
| bảng `(alpha, mã)` | có alpha | ≈4,0 / 7,4–7,5 ms | — / 8,1–8,3 ms |
| bảng + 4 băng | đục | 1,24 / 1,34 ms | 2,03 / 2,21 ms |
| bảng + 4 băng | có alpha | 2,26 / 3,09 ms | 3,07 / 4,00 ms |
| bảng + 4 băng + quét đục theo khối (lần 1) | đục | 0,82 / 0,92 ms | 1,57 / 1,76 ms |
| như trên (lần 1) | có alpha | 2,14 / 3,02 ms | 2,99 / 3,83 ms |
| như trên (lần 2) | đục | 0,70 / 0,90 ms | 1,55 / 1,76 ms |
| như trên (lần 2) | có alpha | 2,06 / 2,96 ms | 2,90 / 3,75 ms |

Bản cuối đạt cả hai ngân sách trên lavapipe, cả khi tính thời gian GPU chép xong. Biên của ảnh có
alpha mỏng (p95 3,75–3,83 ms so 4 ms khi tính cả chép GPU) và số đo home1 dao động khoảng ±15%.
Phân tích (`premultiply_report`, bỏ qua mặc định): lượt tra bảng tuần tự (một luồng) 1024² ≈ 2,7–3,1 ms
(≈2,7 ns/texel), cấp và chạm 4 MiB mới ≈ 0,2 ms: chi phí nằm ở vòng tra bảng chứ không ở lỗi trang,
nên chia băng là cách còn lại không đổi kết quả. Sai số so công thức `f64` vẫn ≤ 1/255 (255 trên
65.536 cặp lệch 1).

## 6. Lệnh đã chạy (home1, `remote-check.sh`, mỗi lượt một tên)

- `wpt2-g3`, cổng đầy đủ trên commit cuối (lượt `wpt2-g2` trước đó, trên cùng mã trừ `//!` và tài
  liệu, cho cùng kết quả):
  `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings &&
  RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo
  test --workspace --locked && python3 tools/check_boundaries.py`: `REMOTE_EXIT=0`; lib 703 qua,
  0 hỏng, 10 bỏ qua; mọi test tích hợp và doctest `ok`; "Ranh giới kiến trúc: OK". Cảnh báo duy nhất
  là cảnh báo có sẵn "unused workspace dependency `macon-engine`".
- `wpt2-m2`, đột biến: mục 4.
- `wpt2-i1`, `wpt2-i2`: hai commit trung gian (kết quả theo từng thao tác; nhân alpha song song),
  trong worktree tạm ngoài nhánh: `cargo fmt --check`, clippy `-D warnings`, `cargo doc` với
  `-D warnings`, `cargo test -p macon-engine --lib -- graphics::texture`: `REMOTE_EXIT=0` cả hai
  (46 và 49 qua).
- `wpt2-t6`, `wpt2-t7`: test texture, OOM với `--nocapture` (lần này hết bộ nhớ ở texture thứ 4
  dưới ngưỡng 13%), `premultiply_report`, hai lượt `offscreen_texture_upload_timing`.
- Cục bộ: `cargo fmt --all`, `python tools/generate_codemap.py` rồi `--check` ("khớp mã"),
  `python tools/check_user_docs.py` (OK).

## 7. Chưa kiểm, giới hạn

- Số RTX chưa đo (issue #116). Số lavapipe ở mục 5 không thay được số RTX.
- OOM thật chỉ tái hiện bằng ngưỡng bộ nhớ của instance (`memory_budget_thresholds`); ngưỡng nhỏ
  nhất còn tạo được device đổi theo bộ nhớ máy lúc chạy (5% và 13% ở các lượt khác nhau), nên
  texture hết bộ nhớ có thể là bất kỳ texture nào trong dãy. OOM do driver báo thật (không qua ngưỡng
  của wgpu) chưa kiểm.
- Lỗi `Err` của `make`/`prepare` thật khi mất device **giữa** lúc kiểm health và lúc chạm GPU không
  tái hiện được bằng GPU; chỉ kho giả và mô hình phủ.
- `apply` panic **trước** khi ghi vẫn tăng revision (damage thừa, không bao giờ thiếu).
- Nhánh "không dựng được luồng" của nhân alpha song song chưa có test (không tiêm được lỗi tạo luồng
  của hệ điều hành); kết quả nhánh đó là đường tuần tự đã test.
- Hạ ngân sách xuống dưới byte đang dùng: cập nhật cần CPU tạm vẫn có thể bị `Budget`; chưa có
  chính sách đuổi texture (WP sau).
- Bản ghi damage chưa có bên đọc (WP-T3/WP-IMG): kho thật lấy và xoá nó ở `publish`; tiêu chí (c)
  kiểm ở chính chỗ ghi.
- Đường cửa sổ có kho nhưng chưa có API dùng (WP-T3); chỉ `OffscreenRenderer` dùng.
