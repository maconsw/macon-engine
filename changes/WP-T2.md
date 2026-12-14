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
| P0 | `update_with_the_wrong_ledger_changes_nothing_in_every_state`; mô hình sở hữu | `update_cpu_errors_change_nothing` (cả bốn lỗi); mô hình | `prepare_error_changes_nothing` (P0, R); mô hình | `prepare_panic_unwinds_and_changes_nothing`; mô hình | `accepted_update_bumps_the_revision_and_records_damage` (P0, R); mô hình | `apply_panic_after_write_keeps_the_revision_and_abandons_the_result`; mô hình |
| PU | như trên | như trên (trần: `outstanding_cap_refuses_before_the_gpu`) | mô hình | mô hình | `results_settle_in_any_order_with_one_event`; mô hình | `codex_r7_pending_update_and_panicking_update` (kịch bản A/B); mô hình |
| PF | như trên | mô hình | mô hình | mô hình | **nhận** (công khai vẫn `Pending`; kết cục `Failed` theo lỗi đầu tiên): `a_pending_texture_with_a_known_failure_still_accepts_updates`; mô hình | mô hình |
| R | như trên | `update_cpu_errors_change_nothing` | `prepare_error_changes_nothing` | `prepare_panic_unwinds_and_changes_nothing` | `accepted_update_bumps_the_revision_and_records_damage` | `apply_panic_after_write_keeps_the_revision_and_abandons_the_result` |
| F | như trên | — (D8 tới trước: `Failed` ⇒ `InvalidHandle`) | — (không closure nào chạy) | — | `failed_texture_refuses_updates` (D8); mô hình | — |
| D | `every_operation_on_a_destroyed_texture_changes_nothing` | `InvalidHandle` (tay cầm kiểm trước): cùng test | — | — | — | — |
| L (kho thật) | — (kho thật không nhận sổ từ ngoài) | `Error::Device` trước mọi việc: `gpu_device_loss_contract` (V6) | `prepare` thật trả `Err(Device)` nếu mất device giữa kiểm và ghi: `prepare_error_changes_nothing` (giả); kho thật kiểm trước nên không tái hiện được bằng GPU | — | — | — |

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
| `create_texture` | thành công: `Pending`, rồi `Ready` ở lần `render` kế; byte vào sổ | `gpu_upload_reads_back_premultiplied_bytes` (V4) |
| `create_texture` | cạnh 0 / vượt giới hạn ⇒ `InvalidSize`; tay cầm giả/chết/bộ vẽ khác ⇒ `InvalidHandle` | `gpu_invalid_handles_and_sizes` (V5) |
| `create_texture` | vượt `max_gpu_bytes` ⇒ `Budget`, không gì đổi | `gpu_texture_budget_is_exact` |
| `create_texture` | lỗi validation trong `make` (tiêm) ⇒ `Ok(handle)`, `Failed(Validation)` ở lần `render` kế, đúng texture | `gpu_injected_errors_are_attributed_to_their_operation` |
| `create_texture` | OOM thật (instance với ngưỡng bộ nhớ 0) ⇒ `Failed(OutOfMemory)` | `gpu_out_of_memory_fails_the_texture` (in `SKIPPED` nếu adapter không báo OOM) |
| `create_texture` | `make` panic sau khi tạo đối tượng (tiêm) ⇒ unwind; không còn texture, ô hay byte; không gì được submit | `gpu_make_panic_leaves_nothing` |
| `update_texture` | như 1.1, với `prepare`/`apply` thật; kịch bản A/B với GPU thật | `gpu_update_a_pending_b_panics` |
| mọi thao tác | sau `device.destroy()`: `create`/`update`/`texture_info` ⇒ `Error::Device`; `destroy_texture` ⇒ `Ok`; 0 panic | `gpu_device_loss_contract` (V6) |
| `destroy_texture` | 1.000 vòng tạo/huỷ ⇒ sổ về 0 byte sau `render` | `gpu_create_destroy_cycles_return_every_byte` |

## 2. Còn lại: viết sau khi mã xong

Các mục kiểm chứng, đột biến, số đo, lệnh và điều chưa kiểm được thêm khi mã và test xong.
