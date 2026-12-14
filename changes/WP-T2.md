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
| `create_texture`, `update_texture` | OOM **tất định** (tiêm "hết bộ nhớ" vào kết quả scope của đúng một thao tác, `cfg(test)`) ⇒ `Failed(OutOfMemory)` đúng texture, đúng một sự kiện, các texture khác `Ready`, byte giữ tới khi huỷ (Codex wpt2-r2 #3) | `offscreen_texture_injected_out_of_memory_fails_only_its_texture` |
| `create_texture` | OOM thật (instance với ngưỡng bộ nhớ nhỏ nhất còn tạo được device) ⇒ `Failed(OutOfMemory)` đúng texture, các texture trước vẫn `Ready`. Không đạt OOM thật (không có software adapter, không device dưới ngưỡng nào, hay adapter không báo OOM) ⇒ mọi đường đi qua một hàm kết luận: với `MACON_REQUIRE_GPU=1` hoặc `MACON_REQUIRE_REAL_OOM=1` ⇒ thất bại, không đặt biến nào ⇒ in `NOT EVIDENCE` (không phải bằng chứng) (Codex wpt2-r3 #1) | `gpu::textures::tests::texture_out_of_memory_fails_the_texture`; bảng 2×2×2 của kết luận: `gpu::textures::tests::real_oom_conclusion_fails_without_evidence_when_required` |
| `create_texture` | thiếu ngân sách: chỉ chờ GPU lấy lại byte của texture đã huỷ khi chính chúng đủ bù phần thiếu GPU và CPU tạm vừa; ngược lại `Budget` không chờ, không đổi gì (Codex wpt2-r2 #1) | `offscreen_texture_reclaim_waits_only_when_it_can_help` |
| `update_texture` | 1.024 lần ghi toàn vùng không vẽ ⇒ byte upload chờ submit ≤ 64 MiB sau mọi lời gọi, nội dung cuối đúng (Codex wpt2-r2 #2) | `offscreen_texture_update_storm_keeps_pending_uploads_capped` |
| `create_texture`, `update_texture` | biên của trần upload: không còn gì chờ ⇒ một lần ghi lớn hơn 64 MiB (4097×4096) được nhận nguyên, không chờ, byte chờ bằng đúng lần ghi đó; lần ghi kế tiếp đưa tổng vượt trần ⇒ chờ GPU đúng một lần trước khi ghi; nội dung đọc ngược đúng, sổ chỉ có byte của texture (Codex wpt2-r3 #2) | `offscreen_texture_single_write_over_upload_cap_is_taken_whole` |
| `create_texture` | `make` panic sau khi tạo đối tượng (tiêm) ⇒ unwind; không còn texture, ô hay byte; không gì được submit | `offscreen_texture_make_panic_leaves_nothing` |
| `update_texture` | như 1.1, với `prepare`/`apply` thật; kịch bản A/B với GPU thật | `offscreen_texture_update_a_pending_b_panics` |
| mọi thao tác | sau `device.destroy()`: `create`/`update`/`texture_info` ⇒ `Error::Device`; `destroy_texture` ⇒ `Ok`; 0 panic | `offscreen_texture_device_loss_contract` (V6) |
| `destroy_texture` | 1.000 vòng tạo/huỷ ⇒ sổ về 0 byte sau `render` | `offscreen_texture_create_destroy_cycles_return_every_byte` |
| `destroy_texture` | huỷ hàng loạt N texture trong một khung (đã công bố, hoặc sinh trong khung) ⇒ O(1) khấu hao mỗi lần huỷ (Codex wpt2-r2 #4) | `mass_destroy_in_one_frame_records_each_published_texture_once` (đúng damage); bench `offscreen_texture_mass_destroy_timing` (thời gian, mục 5) |
| `destroy_texture` | 100.000 vòng tạo/huỷ (1/3 kèm cập nhật) **không** `render` ⇒ kết quả chờ công bố và damage không lớn theo số vòng, byte trong ngân sách; lần công bố sau đó đúng (Codex wpt2-r1 #1) | `offscreen_texture_create_destroy_without_render_keeps_metadata_bounded`; CPU: `create_destroy_cycles_without_taking_damage_keep_the_record_bounded`; mô hình (cửa sổ không lấy damage) |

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
  trên luồng gọi). Ảnh đục nhận ra bằng quét alpha theo khối 16 texel. Việc dựng luồng tiêm được
  trong test (`spawn_fault`, chỉ `cfg(test)`; ngoài test không đổi hành vi): nhánh "không dựng được
  luồng" có test `banded_premultiply_without_threads_matches_texel_by_texel` (mọi băng, một băng,
  băng cuối bị từ chối).
- **Luồng và web (quyết định của PM, Codex wpt2-r1).** Chấp nhận thiết kế trên. Trên `wasm32`
  (ADR 0018) không có luồng: ở `wasm32-unknown-unknown`, `available_parallelism` báo không hỗ trợ
  nên số băng là 1 và chạy đường tuần tự đã test; đích nào báo nhiều luồng mà dựng luồng thất bại
  thì băng đó chạy trên luồng gọi (cùng kết quả, nhánh có test). Ngân sách 4 ms p95 cho ảnh có alpha ở mục 5 **chỉ áp dụng
  cho native**; ngân sách web đo ở WP web (ĐO-WEBGPU, issue #115). WP này **không** tuyên bố đạt
  ngân sách đó trên web.
- **Metadata CPU bị chặn (Codex wpt2-r1 #1).** Trước đó mỗi lần tạo thêm một kết quả chờ công bố,
  tạo và huỷ đều ghi damage, và cả hai chỉ được lấy ở `publish` (lần `render`), nên lặp tạo/huỷ
  không vẽ làm metadata CPU lớn theo số vòng (byte GPU vẫn được thu hồi). Phương án đơn giản nhất
  thoả bất biến "metadata bị chặn theo số texture sống, không theo số vòng": (a) huỷ bỏ ngay kết
  quả chờ của texture (`resolve` vốn bỏ kết quả của texture đã huỷ, nên không kết quả quan sát được
  nào mất; hợp đồng WP-T2 không báo sự kiện cho texture đã huỷ); (b) texture tạo sau lần lấy damage
  trước mà bị huỷ trước lần lấy kế tiếp không để lại mục damage nào (chưa khung nào vẽ nó, không
  khung nào vẽ được nữa); texture đã có ở lần lấy trước vẫn có đủ mục như cũ. Không cần trần cứng
  (c): kết quả chờ ≤ `MAX_OUTSTANDING_OPS` cho mỗi texture sống; damage ≤ `1 + MAX_OUTSTANDING_OPS`
  cho mỗi texture sống hoặc sống ở lần lấy trước, cộng một mục cho mỗi cập nhật có `apply` panic;
  số texture sống đã bị ngân sách và bảng giới hạn. Ngoại lệ này của tiêu chí (c) ghi trong `//!` của
  `graphics/texture.rs`.
- Tiêu chí (b) của `changes/WP-T1.md` mục 8 (không bản sao tay cầm GPU ngoài chủ sở hữu). Trước r2:
  test `the_store_never_copies_a_gpu_handle` đếm chuỗi `clone(` trong mã nguồn (`texture.clone ()`
  lọt qua). Sau r2 (Codex wpt2-r2 #6): `wgpu::Texture` nằm trong `GpuTexture`, kín trong module con
  `sealed` của `gpu/textures.rs` (trường riêng; ngoài `cfg(test)` không phương thức nào trả
  `&wgpu::Texture`), và một phép kiểm lúc biên dịch (cách của `assert_not_impl_any!`) chứng minh
  `GpuTexture` không `Clone`. Đã bỏ phép đếm văn bản. Giới hạn: bên trong module con (`make`, `write`,
  khoảng 80 dòng kể cả tài liệu) `self.0.clone()` vẫn biên dịch được; phần đó giữ bằng review. Không dùng doctest
  `compile_fail`: `GpuTexture` là `pub(crate)`, doctest không thấy nó nên sẽ "không biên dịch" vì lý
  do sai.
- **Sửa Codex wpt2-r2** theo bất biến mục 8: thu hồi chỉ khi giúp được (#1), trần upload chờ submit
  (#2), OOM tất định và chế độ bắt buộc OOM thật (#3), huỷ O(1) khấu hao (`ByTexture`, `born`, không
  bảo trì sổ mỗi lần huỷ) (#4), tài liệu `update_texture`/`create_texture`/SDK (#5), niêm phong tay cầm
  GPU (#6).
- **Sửa Codex wpt2-r3** (mức test/tài liệu, không đổi hành vi runtime): mọi đường không có bằng chứng
  của test OOM thật (kể cả không có software adapter) đi qua một hàm kết luận, thất bại khi đặt
  `MACON_REQUIRE_GPU` hoặc `MACON_REQUIRE_REAL_OOM` (#1); tài liệu trần upload ghi đúng giới hạn thực
  tế `max(64 MiB, cỡ một lần ghi)` và thêm test biên (#2); ghi rõ bench huỷ hàng loạt không đạt 50 ms
  cho cả đường API (#3).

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
  tăng ngặt; revision sống bằng revision damage cuối) và sổ. 19 bộ đếm phủ (8 mới cho cập nhật, 2
  mới ở r1) phải đều > 0. Mô hình cũ của WP-T1 (`texture_reference_model_with_fault_injection`) vẫn
  chạy. Codex wpt2-r1 #1: không phải bước nào cũng lấy damage (cửa sổ 200 bước lấy mỗi bước xen cửa
  sổ chỉ lấy mỗi 37 bước), texture sinh và huỷ giữa hai lần lấy không để lại mục nào, và sau **mọi**
  bước số mục damage chưa lấy (`damage_len`, chỉ test) bằng đúng số mục mô hình chờ.
- (A') Codex wpt2-r1 #1, 100.000 vòng tạo/huỷ **không** `render`: GPU thật
  (`offscreen_texture_create_destroy_without_render_keeps_metadata_bounded`: sau mỗi vòng
  `metadata_len() == (1, 1)`, byte trong ngân sách bốn texture, lần công bố sau đúng một `Ready` và một
  mục damage của texture có từ trước) và CPU (`create_destroy_cycles_without_taking_damage_keep_the_record_bounded`).
- Codex wpt2-r1 #2: mọi test trong `offscreen/texture_tests.rs` bật `test_watchdog` ở dòng đầu (gồm
  cả thời gian chờ khoá GPU: mỗi lần chờ có hạn riêng); chờ GPU trong test dùng `PollType::Wait` có
  hạn 60 s và `recv_timeout`, quá hạn thì panic kèm thông điệp; treo trong driver thì watchdog
  `abort()` kèm `HANG:`.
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
BASELINE xanh. 22/22 bị giết; U2 không biên dịch (đúng: rào chắn kiểu). Sau sửa Codex wpt2-r1
(lượt `wpt2r1-m1`; bộ đột biến gửi kèm lệnh dưới dạng base64, không chép vào worktree): neo của M5
đổi theo `record_destroy`, thêm M23–M25; BASELINE xanh, 25/25 bị giết, U2 không biên dịch.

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
| M23 | huỷ không bỏ kết quả chờ của texture (metadata không thu hồi) | `offscreen_texture_create_destroy_without_render_keeps_metadata_bounded` |
| M24 | huỷ giữ damage của texture tạo sau lần lấy trước | `create_destroy_cycles_without_taking_damage_…`, mô hình, `offscreen_texture_create_destroy_without_render_…` |
| M25 | băng không dựng được luồng làm lại ở sai chỗ | `banded_premultiply_without_threads_matches_texel_by_texel` |
| M26 | không trần byte upload chờ submit (r2 #2) | `offscreen_texture_update_storm_keeps_pending_uploads_capped` |
| M27 | `create_texture` chờ GPU ở mọi lần bị từ chối khi còn byte chờ (hành vi r1, r2 #1) | `offscreen_texture_reclaim_waits_only_when_it_can_help` |
| M28 | thu hồi bỏ qua thiếu CPU tạm (r2 #1) | `offscreen_texture_reclaim_waits_only_when_it_can_help` |
| M29 | huỷ bảo trì sổ mỗi lần (quét tuyến tính hàng chờ GPU, r2 #4) | bench `offscreen_texture_mass_destroy_timing` (release) |
| M30 | `ByTexture` nén ở mỗi lần bỏ (quét tuyến tính mỗi lần huỷ, r2 #4) | bench `offscreen_texture_mass_destroy_timing` (release): tiến trình thoát lỗi, không có dòng `FAILED` (nhiều khả năng watchdog `abort()` vì chạy bậc hai; chưa xác minh) |
| M31 | OOM tiêm không tới kết quả scope (r2 #3) | `offscreen_texture_injected_out_of_memory_fails_only_its_texture` |
| M32 | lượt OOM thật không đạt OOM (bỏ ngưỡng) phải thất bại, không im lặng qua (r2 #3) | `texture_out_of_memory_fails_the_texture` với `MACON_REQUIRE_REAL_OOM=1` |
| U2 | `prepare` nhận phần GPU | không biên dịch |

Sau sửa Codex wpt2-r2 (lượt `wpt2r2-m1`; bộ đột biến `run_r2.py` gửi kèm lệnh dạng base64): neo của
M5, M11, M19, M23, M24 đổi theo mã mới; thêm M26–M32. Đột biến có lệnh riêng: M29, M30 chạy bench
release; M32 chạy test OOM thật với `MACON_REQUIRE_REAL_OOM=1`. Ba BASELINE (test `texture`, bench,
OOM thật bắt buộc) xanh; **32/32 bị giết**, U2 không biên dịch. M10 giờ bị giết cả bởi test OOM tất
định (không còn phụ thuộc adapter có báo OOM theo ngưỡng). Đột biến "`GpuTexture` derive `Clone`" (r2
#6) là rào chắn biên dịch, như U2; không chạy trong bộ.

## 5. Số đo (E)

Sau sửa Codex wpt2-r2 (lượt `wpt2r2-m1`, hai lần, cùng cách đo như dưới): đục lời gọi p50/p95
0,86 / **1,00** ms và 0,91 / **0,99** ms (cả chép GPU p95 1,81 và 1,75 ms); có alpha 2,00 / **2,77** ms
và 2,02 / **2,82** ms (cả chép GPU p95 3,67 và 3,44 ms). Đạt cả hai ngân sách ở cột "lời gọi", không
nới. Đường tạo thêm phép so trần upload (không chờ: lần tạo đầu sau một lần vẽ có 0 byte chờ).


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
| sau sửa r1 (lần 1, `wpt2r1-m1`) | đục | 0,80 / 0,92 ms | 1,65 / 1,77 ms |
| sau sửa r1 (lần 1) | có alpha | 2,23 / 2,83 ms | 3,05 / 3,65 ms |
| sau sửa r1 (lần 2, cùng lượt) | đục | 1,02 / 1,26 ms | 1,88 / **2,12** ms |
| sau sửa r1 (lần 2) | có alpha | 2,66 / 3,06 ms | 3,54 / 3,90 ms |

Bản cuối đạt cả hai ngân sách trên lavapipe ở cột "lời gọi" (`create_texture` p95, là chỉ tiêu của
WP), mọi lượt. Sửa r1 không chạm đường tạo (chỉ huỷ bỏ kết quả chờ; móc tiêm luồng chỉ có ở
`cfg(test)`, tối đa bốn lần đọc thread-local mỗi ảnh lớn trong bản test). Lượt `wpt2r1-m1` lần 2 chậm hơn
lần 1 khoảng 15–25% trên cùng mã; ở lần đó cột "cả chép GPU" của ảnh đục (2,12 ms) vượt 2 ms, các lượt
khác dưới 2 ms: không tuyên bố đạt 2 ms cho cột đó. Biên của ảnh có
alpha mỏng (p95 3,75–3,83 ms so 4 ms khi tính cả chép GPU) và số đo home1 dao động khoảng ±15%.
Phân tích (`premultiply_report`, bỏ qua mặc định): lượt tra bảng tuần tự (một luồng) 1024² ≈ 2,7–3,1 ms
(≈2,7 ns/texel), cấp và chạm 4 MiB mới ≈ 0,2 ms: chi phí nằm ở vòng tra bảng chứ không ở lỗi trang,
nên chia băng là cách còn lại không đổi kết quả. Sai số so công thức `f64` vẫn ≤ 1/255 (255 trên
65.536 cặp lệch 1).

### 5.1 Huỷ hàng loạt (Codex wpt2-r2 #4)

Bench `offscreen_texture_mass_destroy_timing` (release, lavapipe, home1; bỏ qua mặc định): huỷ N
texture 1×1 trong một khung qua `destroy_texture`; (a) texture đã công bố (một `render` sau khi tạo),
(b) sinh và huỷ trong cùng khung. Tiêu chí: tỉ lệ 100k/10k ≤ 14 (O(1) khấu hao); ngân sách đề xuất
100k ≤ 50 ms.

| Lượt | Mã | (a) 1k / 10k / 100k | (b) 1k / 10k / 100k | Tỉ lệ (a) / (b) |
|---|---|---|---|---|
| `wpt2r2-red1` | trước sửa (r1) | 2,4 / 112 / **8.799** ms | 2,9 / 246 / **22.028** ms | **78,6 / 89,4** |
| `wpt2r2-g3` | `ByTexture` có bảng băm đếm | 1,8 / 26,4 / 260,0 ms | 0,95 / 14,7 / 180,3 ms | 9,83 / 12,29 |
| `wpt2r2-b2` | đếm từ mục của texture | 2,2 / 24,6 / 239,6 ms | 1,4 / 10,1 / 135,0 ms | 9,73 / 13,42 |
| `wpt2r2-b3` lần 1 (nhỏ nhất của 3) | như trên | 2,0 / 25,1 / 240,3 ms | 1,3 / 10,7 / 130,4 ms | 9,58 / 12,23 |
| `wpt2r2-b3` lần 2 | như trên | 1,3 / 19,9 / 243,5 ms | 0,8 / 9,8 / 120,3 ms | 12,21 / 12,27 |

Phân rã 100k (`wpt2r2-b3`, hai lần): khoá GPU của **bản test** (`lock_gpu` báo pha cho watchdog qua
kênh) 15,0–15,7 ms khi gọi riêng, nhưng qua API thì cách biệt với gọi thẳng kho dưới một lần giữ
khoá là ≈ 85–88 ms; gọi thẳng kho 152,8–155,4 ms; trong đó wgpu thả 100k `wgpu::Texture` thô (đã ghi
và submit) 98,9–111,3 ms; phần CPU của kho (`Textures` + sổ, phần GPU rỗng) 18,9–19,2 ms (trước khi
bỏ bảng băm đếm: 34,4 ms, `wpt2r2-b1`).

**KHÔNG ĐẠT cho cả đường API (240–244 ms trên lavapipe); chỉ phần CPU của kho đạt 50 ms; 50 ms là
ngân sách PM đề xuất, không phải tiêu chí ADR; thành phần chính là wgpu thả 100k texture (≈ 100 ms);
quyết định thay đổi mục tiêu thuộc chủ dự án nếu muốn coi đây là yêu cầu nghiệm thu** (Codex wpt2-r3
#3). Riêng wgpu-core + lavapipe thả 100k
texture đã ≈ 100 ms, lớn hơn cả ngân sách; phần đó ngoài kho. Đã tối ưu phần của kho (bỏ băm mỗi
lần ghi: 34 → 19 ms) và bench kiểm ngân sách 50 ms trên phần đó; kết quả cả đường API được in
(`NOT MET`), không giấu. Không nới. Chưa đo trên GPU thật (RTX) và chưa đo bản không-test (không
có watchdog trong `lock_gpu`).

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

- Sửa Codex wpt2-r1 (home1, `remote-check.sh`):
  - `wpt2r1-g1`: cổng đầy đủ; clippy `manual_is_multiple_of` ở mô hình ⇒ `REMOTE_EXIT=101`, sửa.
  - `wpt2r1-g2`: cổng đầy đủ; test mới hỏng ở lần vẽ đầu (ngân sách bốn texture 4×4 không đủ cho
    một lần vẽ cần 1.088 byte) ⇒ `REMOTE_EXIT=101`; sửa test (ngân sách chặt chỉ quanh vòng lặp).
  - `wpt2r1-g3`: `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings
    && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1
    cargo test --workspace --locked && python3 tools/check_boundaries.py && python3
    tools/generate_codemap.py --check`: `REMOTE_EXIT=0`; lib 706 qua, 0 hỏng, 10 bỏ qua; mọi test
    tích hợp và doctest `ok`; "Ranh giới kiến trúc: OK"; "CODEMAP: khớp mã".
  - `wpt2r1-m1`: hai lượt `offscreen_texture_upload_timing` (release), test 100.000 vòng với
    `--nocapture` (24,0 s, bản debug, lavapipe), rồi bộ đột biến (mục 4): `REMOTE_EXIT=0`.
- Cục bộ: `cargo fmt --all`, `python tools/generate_codemap.py` rồi `--check`,
  `python tools/check_boundaries.py`, `python tools/check_user_docs.py` (OK).

- Sửa Codex wpt2-r2 (home1, `remote-check.sh`, mỗi lượt một tên):
  - `wpt2r2-red1`: test đỏ trên mã r1, trước khi sửa: `offscreen_texture_reclaim_waits_only_when_it_can_help`
    (`held` giảm 64 byte, `completed` 1 → 2 dù lỗi là thiếu CPU tạm),
    `offscreen_texture_update_storm_keeps_pending_uploads_capped` (byte upload chờ vượt trần), bench
    huỷ hàng loạt (tỉ lệ 78,6 / 89,4): `REMOTE_EXIT=101`.
  - `wpt2r2-g1`: clippy xanh; test #1 hỏng vì test so cả `budget` của sổ (đặt lại ở mỗi lời gọi):
    sửa test, không sửa mã.
  - `wpt2r2-g2`: clippy `needless_maybe_sized` ở phép kiểm không-`Clone` ⇒ `REMOTE_EXIT=101`, sửa.
  - `wpt2r2-g3`: clippy xanh, 68 test `texture` qua, OOM thật với `MACON_REQUIRE_REAL_OOM=1` (hết
    bộ nhớ ở texture thứ 5, ngưỡng 6%), bench tuyến tính nhưng 260 ms > 50 ms ⇒ `REMOTE_EXIT=101`.
  - `wpt2r2-b1`, `wpt2r2-b2`, `wpt2r2-b3`: bench có phân rã, rồi bỏ bảng băm đếm (mục 5.1).
  - `wpt2r2-g4`, cổng đầy đủ trên commit cuối của mã: `cargo fmt --check && cargo clippy --workspace
    --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
    --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked && python3 tools/check_boundaries.py
    && python3 tools/generate_codemap.py --check`: `REMOTE_EXIT=0`; lib 710 qua, 0 hỏng, 11 bỏ qua;
    37 khối test/doctest `ok`; "Ranh giới kiến trúc: OK"; "CODEMAP: khớp mã". Cảnh báo duy nhất: "unused
    workspace dependency `macon-engine`" (có sẵn).
  - `wpt2r2-m1`: hai lượt `offscreen_texture_upload_timing` (mục 5) rồi bộ đột biến (mục 4).
- Cục bộ: `cargo fmt --all`, `python tools/generate_codemap.py` rồi `--check`,
  `python tools/check_boundaries.py`, `python tools/check_user_docs.py` (OK).

- Sửa Codex wpt2-r3 (home1, `remote-check.sh`), sau khi gộp `origin/main`:
  - `wpt2r3-g1`: `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings
    && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1
    cargo test --workspace --locked && python3 tools/check_boundaries.py && python3 -m unittest
    discover -s tools -p test_*.py && python3 tools/generate_codemap.py --check`, rồi ba test mới/sửa
    với `--nocapture`: `REMOTE_EXIT=0`; lib 713 qua, 0 hỏng, 11 bỏ qua; mọi khối test tích hợp và
    doctest `ok`; "Ranh giới kiến trúc: OK"; 275 test Python OK; "CODEMAP: khớp mã". OOM thật đạt với
    `MACON_REQUIRE_GPU=1` (hết bộ nhớ ở texture thứ 1, ngưỡng 5%, llvmpipe). Cảnh báo duy nhất:
    "unused workspace dependency `macon-engine`" (có sẵn).
- Cục bộ: `cargo fmt --all`, `python tools/generate_codemap.py` rồi `--check`,
  `python tools/check_boundaries.py`, `python tools/check_user_docs.py` (OK).

## 7. Chưa kiểm, giới hạn

- Số RTX chưa đo (issue #116). Số lavapipe ở mục 5 không thay được số RTX.
- OOM thật chỉ tái hiện bằng ngưỡng bộ nhớ của instance (`memory_budget_thresholds`); ngưỡng nhỏ
  nhất còn tạo được device đổi theo bộ nhớ máy lúc chạy (5% và 13% ở các lượt khác nhau), nên
  texture hết bộ nhớ có thể là bất kỳ texture nào trong dãy. OOM do driver báo thật (không qua ngưỡng
  của wgpu) chưa kiểm.
- Lỗi `Err` của `make`/`prepare` thật khi mất device **giữa** lúc kiểm health và lúc chạm GPU không
  tái hiện được bằng GPU; chỉ kho giả và mô hình phủ.
- `apply` panic **trước** khi ghi vẫn tăng revision (damage thừa, không bao giờ thiếu).
- Nhánh "không dựng được luồng" của nhân alpha song song có test bằng tiêm (`spawn_fault`), không
  bằng lỗi tạo luồng thật của hệ điều hành. Đường `wasm32` chưa chạy (chưa có đích web trong CI).
- Cập nhật có `apply` panic lặp lại không vẽ vẫn thêm một mục damage mỗi lần (thao tác bị bỏ không
  tính vào trần thao tác chờ). `apply` thật là `write_texture` trong error scope; panic ở đó là lỗi
  của wgpu, nên không thêm trần riêng.
- Hàng phiếu giải phóng của sổ (texture đã huỷ chờ GPU rảnh) bị chặn theo **byte** (ngân sách: tạo
  thiếu chỗ thì kho chờ GPU rồi trả), không theo số mục; ngân sách rất lớn với texture rất nhỏ cho
  nhiều mục chờ tới lần `render` kế tiếp. Từ r2 việc huỷ không quét hàng này nữa (bảo trì một lần ở
  mốc GPU rảnh), nên số mục chỉ tốn bộ nhớ, không tốn thời gian bậc hai.
- Byte upload chờ submit (staging của wgpu) **không** nằm trong `ResourceBudget`: chúng bị chặn riêng
  (`max(64 MiB, cỡ một lần ghi)`: không còn gì chờ thì một lần ghi lớn hơn trần, vd. ảnh 8192² =
  256 MiB, vẫn được nhận nguyên; trần không chia upload). Mức staging thật của wgpu-core chưa đo; trần dựa trên hành vi đã biết
  (staging giữ tới khi submission chứa nó xong) và việc `poll` có chờ trả nó.
- Đường từ chối vì ngân sách của sổ dùng chung (thang đuổi, WP-T1) quét mục của sổ: ngoại lệ B2 ở mục
  8.2, không phải đường nóng.
- `GPU_WAIT_LIMIT` (10 s) chọn theo cảm tính cho lavapipe và GPU thật; ca hết hạn không tái hiện được
  trong test (cần GPU treo), chỉ có đường mã.
- Bench huỷ hàng loạt (mục 5) bỏ qua mặc định, chạy tay ở bản release; cổng CI không đo thời gian.
- Hạ ngân sách xuống dưới byte đang dùng: cập nhật cần CPU tạm vẫn có thể bị `Budget`; chưa có
  chính sách đuổi texture (WP sau).
- Bản ghi damage chưa có bên đọc (WP-T3/WP-IMG): kho thật lấy và xoá nó ở `publish`; tiêu chí (c)
  kiểm ở chính chỗ ghi.
- Đường cửa sổ có kho nhưng chưa có API dùng (WP-T3); chỉ `OffscreenRenderer` dùng.

## 8. Bất biến tài nguyên của kho (Codex wpt2-r2)

Hai vòng review liên tiếp cùng một lớp lỗi: thứ đang chờ không được tính hay không có trần (r1:
metadata kết quả và damage lớn theo số vòng tạo/huỷ; r2: byte upload chờ submit không được tính,
huỷ quét tuyến tính). Vì vậy r2 sửa theo **một bất biến cho cả kho**, không vá từng ca:

> **B1.** Mọi thứ kho còn giữ giữa hai lần `render`/submit (byte GPU, byte CPU tạm, byte upload chờ
> submit, số mục metadata) đều được **một sổ** tính và có **trần**; bảng dưới nói sổ nào, trần nào,
> ai giải phóng.
>
> **B2.** Mọi thao tác của kho là O(1) khấu hao theo số texture N (không quét toàn bộ damage, kết quả
> chờ hay hàng chờ GPU của sổ), trừ các ngoại lệ ghi rõ ở bảng thứ hai.
>
> **B3.** Lời gọi trả `Err` không đổi gì; ngoại lệ có chủ đích duy nhất là lần lấy lại byte của
> texture đã huỷ trước lần thử lại của `create_texture` (bảng thứ nhất, hàng 2), ghi trong rustdoc.
> Mọi lần kho chờ GPU có hạn (`GPU_WAIT_LIMIT` = 10 s); hết hạn ⇒ `Budget`, không đổi gì.

### 8.1 Thứ được giữ → sổ → trần → ai giải phóng

| Thứ được giữ | Sổ tính | Trần | Ai giải phóng | Test |
|---|---|---|---|---|
| Byte GPU của texture sống và texture chờ kết quả tạo | `ResourceLedger` của kho: `held` (đã có kết quả GPU) + `reserved` (`HeldGrant`, chờ kết quả); vào `gpu_bytes_held` | `max_gpu_bytes` trừ byte GPU ngoài texture, đặt lại ở mỗi lời gọi | huỷ ⇒ `Destroyed::release` ⇒ hàng 2 | `offscreen_texture_budget_is_exact`, `offscreen_texture_create_destroy_cycles_return_every_byte` |
| Byte GPU của texture đã huỷ mà GPU có thể chưa xong | sổ: `pending_release` (nằm trong `used`, nên trong `gpu_bytes_held`) | cùng trần hàng 1 | mốc GPU rảnh (`gpu_idle`/`note_idle`): `render` thành công; `reclaim` của `render` khi thiếu chỗ; `create_texture` **chỉ** khi thiếu GPU, byte chờ đủ bù và CPU tạm vừa (r2 #1); lần đẩy upload (hàng 4). Mất device: ngay | `offscreen_texture_reclaim_waits_only_when_it_can_help` |
| CPU tạm của bộ đệm nhân alpha | sổ: `cpu_reserved` (grant, ở cập nhật là grant chỉ CPU) | `max_cpu_bytes` | trong chính lời gọi, ở mọi kết cục (kể cả panic) | `offscreen_texture_budget_is_exact`, `update_cpu_errors_change_nothing` |
| Byte upload chờ submit (bản sao staging của `write_texture`, giữ tới khi GPU chép xong) | `TextureStore::upload_pending` (**không** thuộc `ResourceBudget`) | `max(MAX_PENDING_UPLOAD_BYTES, cỡ một lần ghi)`, `MAX_PENDING_UPLOAD_BYTES` = 64 MiB (một texture 4096²): không còn gì chờ thì một lần ghi lớn hơn trần được nhận nguyên | còn byte chờ mà lần ghi sẽ đưa tổng vượt trần: submit rồi chờ GPU có hạn trước lần ghi (`make_room_for_upload`, r2 #2); mọi mốc GPU rảnh | `offscreen_texture_update_storm_keeps_pending_uploads_capped`, `offscreen_texture_single_write_over_upload_cap_is_taken_whole` |
| Kết quả GPU chờ công bố (`results`) | `ByTexture` (sống / vật lý) | sống ≤ `MAX_OUTSTANDING_OPS` × texture sống; vật lý < 2 × sống (hoặc 0) | `publish` ở `render`; huỷ bỏ mọi kết quả của texture (bia mộ, nén khấu hao) | `offscreen_texture_create_destroy_without_render_keeps_metadata_bounded`, `by_texture_removes_a_texture_and_stays_compact` |
| Bản ghi damage | `ByTexture` (sống / vật lý) | sống ≤ (1 + `MAX_OUTSTANDING_OPS`) × (texture sống hoặc sống ở lần lấy trước) + số cập nhật có `apply` panic; vật lý < 2 × sống (hoặc 0) | `take_damage` ở `publish`; huỷ texture sinh sau lần lấy trước bỏ mọi mục của nó | `create_destroy_cycles_without_taking_damage_keep_the_record_bounded`, `mass_destroy_in_one_frame_records_each_published_texture_once`, mô hình (`damage_footprint`) |
| Thao tác chờ kết quả của một texture (`outstanding`) | `TextureEntry::outstanding` | `MAX_OUTSTANDING_OPS` = 1024 (đạt trần ⇒ `Budget` trước mọi việc GPU) | `resolve` ở `publish`; huỷ | `outstanding_cap_refuses_before_the_gpu` |
| Mục chờ GPU của sổ (`awaiting_gpu`) | sổ (byte trong `pending_release`) | ≤ `used` / 4 mục (mỗi texture ≥ 4 byte) | bảo trì ở mốc GPU rảnh (một lần quét mỗi khung); mất device | `offscreen_texture_mass_destroy_timing` |
| Ô bảng texture, bia mộ của `ByTexture` | `ResourceTable` (ô tái dùng); `dead`/`counts` | ô ≤ số texture sống lớn nhất; bia mộ ≤ phần tử vật lý | huỷ (ô vào danh sách rảnh); nén, `take` | `a_thousand_create_destroy_cycles_do_not_leak`, `by_texture_removes_a_texture_and_stays_compact` |

### 8.2 Chi phí theo số texture N

| Thao tác | Chi phí | Ghi chú |
|---|---|---|
| `create_texture` vừa ngân sách | O(1) khấu hao (+ O(byte ảnh)) | sổ không quét khi vừa trần; `ByTexture::push` |
| `create_texture` bị từ chối vì ngân sách | O(số mục của sổ) (+ tối đa một lần chờ GPU) | **ngoại lệ B2**: thang đuổi của sổ dùng chung (WP-T1) quét mục khi thiếu trần; đường lỗi, không phải đường nóng. `reclaim_would_fit` O(1) cộng một lần quét alpha của ảnh |
| `update_texture` | O(1) (+ O(byte vùng)) | trần 1024 thao tác chờ |
| `destroy_texture` | O(1) khấu hao | `ByTexture::remove`; không bảo trì sổ khi device còn sống (r2 #4: trước đó mỗi lần huỷ quét `awaiting_gpu`); `accepts`/`confirm_released` quét `releasing`, ở kho này luôn ≤ 1 mục (huỷ nộp phiếu ngay) |
| `publish` (đầu `render`) | O(kết quả + damage) = O(1) khấu hao mỗi thao tác đã ghi | `resolve` tìm trong `outstanding` (≤ 1024) |
| mốc GPU rảnh | O(mục chờ GPU) = O(1) khấu hao mỗi lần huỷ | |
