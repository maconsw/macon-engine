# WP-RT1: bảng đột biến (7.4, RT1-a và RT1-b)

Bảng đầy đủ cho `WP-RT1.md` mục 7.4, 10.4, 10.8 và 11: mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay
đúng một lần khớp), lệnh chạy riêng từng oracle dự kiến (`--exact`) và kết quả thật của lượt. Bộ vá là
[`WP-RT1-mutations/run.py`](WP-RT1-mutations/run.py) (danh sách `MUTANTS`; oracle dự kiến ghi trong kit TRƯỚC khi
chạy). 62 đột biến:

- RT1-a (38): các mã RT1-a của 7.4 (M-1 đến M-9, M-21, M-22, M-23, M-25, M-26), M-27 đến M-42 (mỗi luật K và mỗi bước
  của sổ mà 7.4 không liệt kê: K1, K5–K11, công thức nợ, đặt trước ở bước 2, thứ tự cắt, thứ tự chọn của `acquire`,
  đọc đồng hồ ở `fit_to_quota`, pin của `R` khi thả, phần `R` của nợ, `T_IDLE` ở `fit_to_quota`), và M-43 đến M-50
  (sau Codex review r1 của RT1-a, một đột biến cho mỗi đổi hành vi: K12, K3 theo ô vật lý, `Copy` vùng con, giới hạn
  `TargetId`, pin giữ `R` khi `ensure_persistent`, `TooLarge` ở `acquire` và ở `ensure_persistent`, tổng byte bão
  hoà). Sau review r1, M-2 và M-40 đổi chuỗi vá theo mã mới (cùng nghĩa: K3 tắt; `drop_persistent` bỏ qua pin).
- RT1-b (21, bước b8): mười mã RT1-b của 7.4 (M-10, M-11, M-12, M-14 đến M-18, M-20, M-24) và M-51 đến M-61, mỗi cái
  cho một hành vi của b2–b7 mà 7.4 không liệt kê: query set của timer cũ lớn theo số pass của kế hoạch (RA-12), đồng
  hồ ảo của headless (cả hai chỗ), pin của `R` ở khung F, `scene_release_pending`, chính sách rảnh (`N_IDLE = 2`,
  `T_IDLE = 1 s`), `targets_created`, `transient_peak_bytes`, trả nợ của `R` ở `finish_scene`, nhóm pass của vòng
  profiler, và hai đường lùi khi kế hoạch bị từ chối (bỏ nhóm viewport, lớp chính về D).
- Sau Codex review rt1b (fix1, 3): M-62 (điểm kiểm sau sự kiện của headless bỏ kiểm hạn tuổi, chỉ cắt khi vượt hạn
  mức), M-63 (`end_frame` không tính lại mốc hết tuổi lưu sẵn của sổ), M-64 (`attach_memory` lỗi để `R` ở sổ cũ và
  pool không sổ, hành vi trước fix1).
- KHÔNG có M-13 và M-19 (lý do sửa sau Codex rt1b-r1). M-13: 7.4 nêu hai cách bắt, `debug_assert` K2 của `validate`
  trong `Gpu::sealed_plan` và golden `viewport_golden_1x`; kit chạy bản debug nên K2 panic trong engine trước khi golden
  so ảnh (`INFRA_ERROR` theo thiết kế: `KILLED` phải là assertion của mã test), còn golden chỉ quyết được ở bản phát
  hành (đường lùi bỏ viewport): golden bản phát hành là ca còn thiếu. M-19: cách bắt duy nhất 7.4 nêu là `debug_assert`
  E-1 của máy trạng thái lần vẽ, nên M-19 là khoảng trống kiểm chứng của E-1. K2 đã có M-1 (CPU).

Oracle RT1-a là test CPU của binary `lib` (`gpu/plan/tests.rs`, `gpu/targets/tests.rs`). Oracle RT1-b là test GPU trên
adapter phần mềm: module test của binary `lib` ở `offscreen/submit_tests.rs`, `plan_tests.rs`, `scene_pool_tests.rs`,
`retained_tests.rs`, `idle_tests.rs`, `stats_tests.rs`, và binary `headless` (`tests/headless.rs`). Kit đặt
`MACON_REQUIRE_GPU=1` cho mọi lần chạy oracle (thiếu adapter thì lượt nền đỏ, không `SKIPPED` mà qua) và chạy từng
oracle một (một tiến trình GPU).

Lượt: home1 `rt1bfix1-mut2-1216` (2026-12-16), cây của commit `8d65d5d` (nhánh `feat/wp-rt1-b`, fix1 sau Codex
review rt1b; lượt chạy trên cây làm việc trước khi commit, khác `8d65d5d` chỉ ở cách ngắt dòng một comment), chép ra
thư mục tạm ngoài repo (không `.git`). Lệnh trên home1 (giữ mã thoát của Python):

```sh
python3 changes/WP-RT1-mutations/run.py > mut.log; rc=$?; cat mut.log; echo KIT_RC=$rc
```

Kết quả: `KIT_STATUS=0`, `KIT_RC=0`; lượt nền 63 oracle đều `PASS` (44 CPU, 19 GPU); 62 đột biến, 106 lần chạy
oracle dự kiến, cả 106 `KILLED`; 0 `SURVIVED`, 0 `BUILD_ERROR`, 0 `TIMEOUT`, 0 `INFRA_ERROR`, 0 lỗi vá. Cả 106 lần
panic tại dòng `assert*!` của tệp test oracle (ví dụ M-10, M-11, M-12 ở `submit_tests.rs:119`, `submits = 1`; M-52 ở
`tests/headless.rs:371`, ô phải bị thả sau 2 s ảo; M-24 ở `tests/headless.rs:369`, ô phải còn giữ sau 0,5 s ảo; M-62
và M-63 ở `tests/headless.rs:403`, sự kiện không vẽ phải thả ô quá tuổi; M-64 ở `scene_pool_tests.rs:173`). Định
nghĩa từng loại: docstring của kit.

Lượt fix1 đầu `rt1bfix1-mut-1216` (cây trước `8d65d5d`): `KILLED` 105, `SURVIVED` 1, `KIT_STATUS=1`. Còn sống: M-24
trên `virtual_time_releases_an_idle_viewport_texture_after_t_idle`. Lý do: điểm kiểm sau sự kiện của fix1 thả ô quá
tuổi ngay ở sự kiện hẹn giờ, trước khung 2; đồng hồ ảo bắt đầu ở `Instant` thật lúc tạo runner, nên `since` M-24 đọc
bằng đồng hồ thật chỉ lệch mốc ảo vài ms và ô không bị coi quá tuổi. `8d65d5d` cho test chạy khung 1 sau `LEAD = 30 s`
ảo: mốc đọc nhầm lệch khoảng 30 s, ô bị thả ở sự kiện và test (ca 0,5 s) đỏ. Oracle còn lại của M-24
(`idle_tests.rs:133`) `KILLED` ở cả hai lượt. Self-test của bộ phân loại, kiểm nền tảng, đường dọn tiến trình sau timeout, `MACON_REQUIRE_GPU`
của lần chạy oracle và mọi điểm vá trên cây thật:
`python -m unittest discover -s changes/WP-RT1-mutations -p "test_*.py"`.

Lượt trước: RT1-b b8 `rt1b-b8-mut-1216` trên `53adf48`, 59 đột biến, 101/101 `KILLED` (trước lượt đó mỗi đột biến
RT1-b đã qua `cargo check -p macon-engine --tests` trên home1, 21/21 biên dịch); RT1-a `rt1a-fix1-mut-1216` trên
`2c25abf`, 38 đột biến, 75/75 `KILLED`; trước review r1 `rt1a-mut2-1216` trên `d0ba0a8`, 30 đột biến, 59/59 `KILLED`.

Đếm theo loại (lần chạy oracle dự kiến trên đột biến): `KILLED` 106.

## Bảng tóm tắt

| đột biến | mô tả | oracle | kết quả |
|---|---|---|---|
| M-1 | K2 tắt: đọc target chưa có nội dung | `gpu::plan::tests::validate_rejects_read_before_write` | `KILLED` |
| M-1 | K2 tắt: đọc target chưa có nội dung | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| M-2 | K3 tắt: pass đọc chính target nó ghi | `gpu::plan::tests::validate_rejects_read_write_same` | `KILLED` |
| M-2 | K3 tắt: pass đọc chính target nó ghi | `gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule` | `KILLED` |
| M-3 | K4 tắt: Load khi chưa có nội dung | `gpu::plan::tests::validate_rejects_load_without_content` | `KILLED` |
| M-3 | K4 tắt: Load khi chưa có nội dung | `gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene` | `KILLED` |
| M-4 | khoảng sống: dùng cuối = dùng đầu | `gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it` | `KILLED` |
| M-4 | khoảng sống: dùng cuối = dùng đầu | `gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are` | `KILLED` |
| M-5 | khoá tái dùng chỉ so cỡ (hành vi cũ) | `gpu::targets::tests::acquire_matches_the_full_key` | `KILLED` |
| M-5 | khoá tái dùng chỉ so cỡ (hành vi cũ) | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-6 | ô bền là ứng viên của acquire | `gpu::targets::tests::persistent_is_never_lent` | `KILLED` |
| M-6 | ô bền là ứng viên của acquire | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-7 | N_IDLE: idle > n_idle thành >= | `gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book` | `KILLED` |
| M-7 | N_IDLE: idle > n_idle thành >= | `gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle` | `KILLED` |
| M-8 | T_IDLE ở end_frame: tuổi không bao giờ hết hạn | `gpu::targets::tests::idle_entries_expire_after_t_idle` | `KILLED` |
| M-8 | T_IDLE ở end_frame: tuổi không bao giờ hết hạn | `gpu::targets::tests::t_idle_first_drops_at_frame_two` | `KILLED` |
| M-9 | release_idle bỏ kiểm pin | `gpu::targets::tests::release_idle_never_frees_pinned_slots` | `KILLED` |
| M-9 | release_idle bỏ kiểm pin | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-21 | tuổi tính từ mốc chung của pool (t của end_frame trước) thay since | `gpu::targets::tests::t_idle_two_ages_drops_only_the_older` | `KILLED` |
| M-21 | tuổi tính từ mốc chung của pool (t của end_frame trước) thay since | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-22 | since = lúc pool chạm ô lần cuối (bước 1 đặt lại since = t) | `gpu::targets::tests::t_idle_first_drops_at_frame_two` | `KILLED` |
| M-22 | since = lúc pool chạm ô lần cuối (bước 1 đặt lại since = t) | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-23 | không đặt lại since khi chuyển rảnh lần sau (trường ẩn trong ô) | `gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds` | `KILLED` |
| M-23 | không đặt lại since khi chuyển rảnh lần sau (trường ẩn trong ô) | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-25 | bước 2 (InUse → Idle) chạy trước bước 1 (tính tuổi) | `gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book` | `KILLED` |
| M-25 | bước 2 (InUse → Idle) chạy trước bước 1 (tính tuổi) | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-26 | end_frame đọc đồng hồ cả khi không có ô tạm | `gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots` | `KILLED` |
| M-26 | end_frame đọc đồng hồ cả khi không có ô tạm | `gpu::targets::tests::s0_end_frame_does_not_read_the_clock` | `KILLED` |
| M-27 | K5 tắt: đọc Surface | `gpu::plan::tests::validate_rejects_surface_reads` | `KILLED` |
| M-27 | K5 tắt: đọc Surface | `gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule` | `KILLED` |
| M-28 | K6 tắt: resolve sai vẫn qua | `gpu::plan::tests::validate_checks_resolve_targets` | `KILLED` |
| M-28 | K6 tắt: resolve sai vẫn qua | `gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule` | `KILLED` |
| M-29 | K7 tắt: vẽ vào target không phải attachment | `gpu::plan::tests::validate_rejects_draws_into_non_attachments` | `KILLED` |
| M-29 | K7 tắt: vẽ vào target không phải attachment | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| M-30 | K8 tắt: chép sai usage/vùng | `gpu::plan::tests::validate_checks_copies` | `KILLED` |
| M-30 | K8 tắt: chép sai usage/vùng | `gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule` | `KILLED` |
| M-31 | K9 tắt: lấy mẫu target thiếu SAMPLED | `gpu::plan::tests::validate_rejects_reads_without_sampled_usage` | `KILLED` |
| M-31 | K9 tắt: lấy mẫu target thiếu SAMPLED | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| M-32 | K10 chỉ đòi được ghi, không đòi được đọc | `gpu::plan::tests::validate_rejects_unused_transients` | `KILLED` |
| M-32 | K10 chỉ đòi được ghi, không đòi được đọc | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| M-33 | K11 bỏ kiểm pin của ô | `gpu::plan::tests::validate_rejects_dead_targets` | `KILLED` |
| M-33 | K11 bỏ kiểm pin của ô | `gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule` | `KILLED` |
| M-34 | K1 tắt: id chưa khai rơi xuống K11 | `gpu::plan::tests::validate_rejects_unknown_target` | `KILLED` |
| M-34 | K1 tắt: id chưa khai rơi xuống K11 | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| M-35 | nợ pool tính cả phần trả được bằng ô rảnh (bỏ trừ hạn mức) | `gpu::targets::tests::s2_end_frame_measures_debt_then_settles` | `KILLED` |
| M-35 | nợ pool tính cả phần trả được bằng ô rảnh (bỏ trừ hạn mức) | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-36 | bước 2 giữ ô mà không đặt trước ở sổ | `gpu::targets::tests::s1_end_frame_reserves_or_drops` | `KILLED` |
| M-37 | thứ tự cắt hạn mức đảo (idle nhỏ, chỉ số nhỏ trước) | `gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot` | `KILLED` |
| M-37 | thứ tự cắt hạn mức đảo (idle nhỏ, chỉ số nhỏ trước) | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-38 | acquire chọn idle lớn nhất, chỉ số lớn nhất | `gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot` | `KILLED` |
| M-38 | acquire chọn idle lớn nhất, chỉ số lớn nhất | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-39 | fit_to_quota đọc đồng hồ cả khi không có ô Idle | `gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock` | `KILLED` |
| M-39 | fit_to_quota đọc đồng hồ cả khi không có ô Idle | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-40 | drop_persistent bỏ qua pin của R | `gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned` | `KILLED` |
| M-40 | drop_persistent bỏ qua pin của R | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-41 | pinned_over_quota cộng phần R cả khi R không bị pin | `gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned` | `KILLED` |
| M-41 | pinned_over_quota cộng phần R cả khi R không bị pin | `gpu::targets::tests::frame_lifecycle_matches_the_model` | `KILLED` |
| M-42 | fit_to_quota không thả ô quá T_IDLE | `gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest` | `KILLED` |
| M-42 | fit_to_quota không thả ô quá T_IDLE | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-43 | K12 tắt: declare nhận ô đã khai cho id khác | `gpu::plan::tests::two_ids_on_one_slot_are_rejected` | `KILLED` |
| M-43 | K12 tắt: declare nhận ô đã khai cho id khác | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| M-43 | K12 tắt: declare nhận ô đã khai cho id khác | `gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule` | `KILLED` |
| M-44 | K3 so theo id thay vì ô vật lý (hành vi trước review r1) | `gpu::plan::tests::two_ids_on_one_slot_are_rejected` | `KILLED` |
| M-44 | K3 so theo id thay vì ô vật lý (hành vi trước review r1) | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| M-44 | K3 so theo id thay vì ô vật lý (hành vi trước review r1) | `gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule` | `KILLED` |
| M-45 | Copy vùng con đánh dấu cả đích có nội dung (hành vi trước review r1) | `gpu::plan::tests::partial_copy_into_a_new_target_leaves_it_unwritten` | `KILLED` |
| M-45 | Copy vùng con đánh dấu cả đích có nội dung (hành vi trước review r1) | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| M-46 | declare hết TargetId vẫn nhận (id bão hoà, hành vi trước review r1) | `gpu::plan::tests::declare_stops_at_the_last_target_id` | `KILLED` |
| M-47 | ensure_persistent thay R đang bị pin (hành vi trước review r1) | `gpu::targets::tests::s4_pinned_scene_keeps_its_slot_when_the_desc_changes` | `KILLED` |
| M-47 | ensure_persistent thay R đang bị pin (hành vi trước review r1) | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-48 | acquire nhận mô tả tràn u64 | `gpu::targets::tests::unrepresentable_descs_are_refused` | `KILLED` |
| M-48 | acquire nhận mô tả tràn u64 | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-49 | ensure_persistent nhận mô tả tràn u64 | `gpu::targets::tests::unrepresentable_descs_are_refused` | `KILLED` |
| M-49 | ensure_persistent nhận mô tả tràn u64 | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-50 | tổng byte của sổ cuộn khi tràn (như .sum() bản release) | `gpu::targets::tests::byte_sums_of_two_large_slots_saturate` | `KILLED` |
| M-10 | pass viewport submit riêng sau khi encode (hành vi trước b3) | `offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level` | `KILLED` |
| M-11 | chép ảnh về bằng encoder và submit riêng sau submit của khung (hành vi trước b3) | `offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level` | `KILLED` |
| M-11 | chép ảnh về bằng encoder và submit riêng sau submit của khung (hành vi trước b3) | `offscreen::submit_tests::profiler_timer_samples_the_attempt_in_one_submit` | `KILLED` |
| M-12 | resolve timestamp của profiler vào encoder riêng, submit riêng sau khung | `offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level` | `KILLED` |
| M-12 | resolve timestamp của profiler vào encoder riêng, submit riêng sau khung | `offscreen::submit_tests::profiler_timer_samples_the_attempt_in_one_submit` | `KILLED` |
| M-14 | bỏ cộng byte instance của viewport đã dựng vào pending_instance (3.5) | `offscreen::plan_tests::viewport_instances_stay_counted_until_the_frame_is_submitted` | `KILLED` |
| M-15 | discard_frame không quay vòng timestamp của profiler về mốc | `offscreen::submit_tests::a_discarded_draw_leaves_no_timestamp_pairs` | `KILLED` |
| M-16 | timer cũ: mọi pass dùng cặp 0/1 (hành vi cũ) | `offscreen::submit_tests::legacy_timer_times_every_pass_from_the_first_frame` | `KILLED` |
| M-17 | gpu_bytes_held cộng R thêm một lần | `offscreen::scene_pool_tests::scene_target_is_a_pool_slot_counted_once` | `KILLED` |
| M-17 | gpu_bytes_held cộng R thêm một lần | `offscreen::retained_tests::retained_target_bytes_are_exact_in_the_ledger` | `KILLED` |
| M-18 | thả R không thả ô Scene của pool (drop_persistent không được gọi) | `offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame` | `KILLED` |
| M-20 | pinned_over_quota_bytes luôn 0 | `offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame` | `KILLED` |
| M-24 | pool đọc Instant::now thay nguồn thời gian của host ở cuối khung | `offscreen::idle_tests::an_idle_target_older_than_t_idle_is_released_at_the_next_frame` | `KILLED` |
| M-24 | pool đọc Instant::now thay nguồn thời gian của host ở cuối khung | `virtual_time_releases_an_idle_viewport_texture_after_t_idle` | `KILLED` |
| M-51 | timer cũ không lớn query set theo số pass của kế hoạch (RA-12) | `offscreen::submit_tests::legacy_timer_times_every_pass_from_the_first_frame` | `KILLED` |
| M-52 | headless đưa đồng hồ thật thay thời gian ảo cho pool (hai chỗ) | `virtual_time_releases_an_idle_viewport_texture_after_t_idle` | `KILLED` |
| M-53 | khung F không pin R | `offscreen::scene_pool_tests::scene_target_is_pinned_while_the_frame_uses_it` | `KILLED` |
| M-54 | end_frame bỏ qua yêu cầu thả R đã hoãn | `offscreen::scene_pool_tests::a_pinned_scene_release_waits_for_the_frame_end` | `KILLED` |
| M-55 | pool dùng chính sách cũ thay N_IDLE = 2, T_IDLE = 1 s | `offscreen::idle_tests::table_c_on_the_gpu_matches_the_model` | `KILLED` |
| M-55 | pool dùng chính sách cũ thay N_IDLE = 2, T_IDLE = 1 s | `offscreen::idle_tests::an_idle_target_older_than_t_idle_is_released_at_the_next_frame` | `KILLED` |
| M-56 | FrameStats::targets_created luôn 0 | `offscreen::stats_tests::frame_stats_count_created_targets_and_the_transient_peak` | `KILLED` |
| M-57 | transient_peak_bytes không được ghi | `offscreen::stats_tests::frame_stats_count_created_targets_and_the_transient_peak` | `KILLED` |
| M-58 | finish_scene không trả nợ hạn mức của R | `offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame` | `KILLED` |
| M-59 | vòng profiler không ghi nhóm của pass | `offscreen::submit_tests::profiler_timer_splits_the_sample_by_pass_group` | `KILLED` |
| M-60 | kế hoạch bị từ chối ở viewport: không bỏ nhóm của viewport đó | `offscreen::plan_tests::a_rejected_viewport_pass_is_skipped_and_counted` | `KILLED` |
| M-61 | kế hoạch bị từ chối ở lớp chính: không rơi về D | `offscreen::plan_tests::a_rejected_root_pass_falls_back_to_direct` | `KILLED` |
| M-62 | điểm kiểm sau sự kiện bỏ kiểm hạn tuổi (chỉ cắt khi vượt hạn mức) | `an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle` | `KILLED` |
| M-63 | end_frame không tính lại mốc hết tuổi lưu sẵn | `gpu::targets::tests::idle_deadline_is_the_earliest_expiry_of_an_idle_slot` | `KILLED` |
| M-63 | end_frame không tính lại mốc hết tuổi lưu sẵn | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| M-63 | end_frame không tính lại mốc hết tuổi lưu sẵn | `an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle` | `KILLED` |
| M-64 | attach_memory lỗi để R ở sổ cũ, pool không sổ (hành vi trước fix1) | `offscreen::scene_pool_tests::a_failed_ledger_change_leaves_every_ledger_and_can_be_retried` | `KILLED` |

## Lượt nền (cây không đột biến)

| oracle | nhị phân | exit | chạy 1 test | loại | dòng `test result` |
|---|---|---:|---|---|---|
| `gpu::plan::tests::validate_rejects_read_before_write` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_read_write_same` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_load_without_content` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_surface_reads` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_checks_resolve_targets` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_draws_into_non_attachments` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_checks_copies` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_reads_without_sampled_usage` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_unused_transients` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_dead_targets` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_unknown_target` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.06s` |
| `gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.13s` |
| `gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.07s` |
| `gpu::targets::tests::acquire_matches_the_full_key` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::persistent_is_never_lent` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.01s` |
| `gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::idle_entries_expire_after_t_idle` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_idle_first_drops_at_frame_two` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::release_idle_never_frees_pinned_slots` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_idle_two_ages_drops_only_the_older` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s0_end_frame_does_not_read_the_clock` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s2_end_frame_measures_debt_then_settles` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s1_end_frame_reserves_or_drops` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::random_pool_operations_match_the_model` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 1.73s` |
| `gpu::targets::tests::frame_lifecycle_matches_the_model` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.67s` |
| `gpu::plan::tests::two_ids_on_one_slot_are_rejected` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::partial_copy_into_a_new_target_leaves_it_unwritten` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::plan::tests::declare_stops_at_the_last_target_id` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s4_pinned_scene_keeps_its_slot_when_the_desc_changes` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::unrepresentable_descs_are_refused` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `gpu::targets::tests::byte_sums_of_two_large_slots_saturate` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.23s` |
| `offscreen::submit_tests::profiler_timer_samples_the_attempt_in_one_submit` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.17s` |
| `offscreen::submit_tests::legacy_timer_times_every_pass_from_the_first_frame` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.21s` |
| `offscreen::submit_tests::profiler_timer_splits_the_sample_by_pass_group` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.15s` |
| `offscreen::submit_tests::a_discarded_draw_leaves_no_timestamp_pairs` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.14s` |
| `offscreen::plan_tests::viewport_instances_stay_counted_until_the_frame_is_submitted` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.12s` |
| `offscreen::plan_tests::a_rejected_viewport_pass_is_skipped_and_counted` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.13s` |
| `offscreen::plan_tests::a_rejected_root_pass_falls_back_to_direct` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.13s` |
| `offscreen::scene_pool_tests::scene_target_is_a_pool_slot_counted_once` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.23s` |
| `offscreen::scene_pool_tests::scene_target_is_pinned_while_the_frame_uses_it` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.23s` |
| `offscreen::scene_pool_tests::a_pinned_scene_release_waits_for_the_frame_end` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.16s` |
| `offscreen::retained_tests::retained_target_bytes_are_exact_in_the_ledger` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.22s` |
| `offscreen::idle_tests::table_c_on_the_gpu_matches_the_model` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 1.77s` |
| `offscreen::idle_tests::an_idle_target_older_than_t_idle_is_released_at_the_next_frame` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.29s` |
| `offscreen::stats_tests::frame_stats_count_created_targets_and_the_transient_peak` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.24s` |
| `offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.23s` |
| `virtual_time_releases_an_idle_viewport_texture_after_t_idle` | `headless` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.25s` |
| `gpu::targets::tests::idle_deadline_is_the_earliest_expiry_of_an_idle_slot` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s` |
| `an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle` | `headless` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.24s` |
| `offscreen::scene_pool_tests::a_failed_ledger_change_leaves_every_ledger_and_can_be_retried` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.25s` |

## Đột biến

### M-1: K2 tắt: đọc target chưa có nội dung

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if pass.sources().any(|r| !content.has(r)) {
+            if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_read_before_write --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_read_before_write' (1326987) panicked at crates/macon-engine/src/gpu/plan/tests.rs:238:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_read_before_write' (1326987) panicked at crates/macon-engine/src/gpu/plan/tests.rs:238:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 128 })
   right: Err(PlanError { kind: ReadBeforeWrite, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1327000) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1327000) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  assertion `left == right` failed: seed 1: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Persistent(Scene), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [Transient(TargetId(0)), Transient(TargetId(1))], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0
    left: Err(PlanError { kind: CopyMismatch, pass: Some(3) })
   right: Err(PlanError { kind: ReadBeforeWrite, pass: Some(1) })
  ```

### M-2: K3 tắt: pass đọc chính target nó ghi

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                .any(|r| r == writes || Some(r) == resolves)
+                .any(|_| false)
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_read_write_same --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_read_write_same' (1327172) panicked at crates/macon-engine/src/gpu/plan/tests.rs:261:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_read_write_same' (1327172) panicked at crates/macon-engine/src/gpu/plan/tests.rs:261:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: ReadBeforeWrite, pass: Some(0) })
   right: Err(PlanError { kind: ReadWriteSame, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1327185) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1327185) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  assertion `left == right` failed: seed 5: phép phá «hai id một ô»
    left: Some((UnusedTransient, None))
   right: Some((ReadWriteSame, Some(1)))
  ```

### M-3: K4 tắt: Load khi chưa có nội dung

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if is_draw && pass.load == Load::Load && !content.has(pass.target) {
+            if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_load_without_content --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_load_without_content' (1327316) panicked at crates/macon-engine/src/gpu/plan/tests.rs:287:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_load_without_content' (1327316) panicked at crates/macon-engine/src/gpu/plan/tests.rs:287:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Err(PlanError { kind: LoadWithoutContent, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene' (1327329) panicked at crates/macon-engine/src/gpu/plan/tests.rs:666:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene' (1327329) panicked at crates/macon-engine/src/gpu/plan/tests.rs:666:9:
  assertion `left == right` failed: Partial(PixelRect { x0: 2, y0: 2, x1: 10, y1: 6 })
    left: None
   right: Some(LoadWithoutContent)
  ```

### M-4: khoảng sống: dùng cuối = dùng đầu

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    last[id] = i;
+                    last[id] = first[id];
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it' (1327521) panicked at crates/macon-engine/src/gpu/plan/tests.rs:179:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it' (1327521) panicked at crates/macon-engine/src/gpu/plan/tests.rs:179:5:
  assertion `left == right` failed
    left: Some((0, 0))
   right: Some((0, 2))
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are' (1327534) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1367:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are' (1327534) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1367:9:
  assertion `left == right` failed: seed 4
    left: Ok(Lifetimes { spans: [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6), (7, 7), (8, 8), (9, 9), (10, 10)], peak_bytes: 5776 })
   right: Ok(Lifetimes { spans: [(0, 11), (1, 11), (2, 11), (3, 11), (4, 11), (5, 11), (6, 11), (7, 11), (8, 11), (9, 11), (10, 11)], peak_bytes: 25092 })
  ```

### M-5: khoá tái dùng chỉ so cỡ (hành vi cũ)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                if slot.desc != desc {
+                if slot.desc.size != desc.size {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::acquire_matches_the_full_key --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::acquire_matches_the_full_key' (1327667) panicked at crates/macon-engine/src/gpu/targets/tests.rs:429:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::acquire_matches_the_full_key' (1327667) panicked at crates/macon-engine/src/gpu/targets/tests.rs:429:5:
  assertion `left == right` failed
    left: [false, true, true]
   right: [true, true, false]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1327698) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2141:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1327698) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2141:21:
  assertion `left == right` failed: seed 0 bước 17 Acquire(TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport)
    left: Ok((0, false))
   right: Ok((3, true))
  ```

### M-6: ô bền là ứng viên của acquire

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    SlotState::InUse { .. } | SlotState::Persistent(_) => None,
+                    SlotState::InUse { .. } => None,
+                    SlotState::Persistent(_) => Some((0, i)),
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::persistent_is_never_lent --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::persistent_is_never_lent' (1327850) panicked at crates/macon-engine/src/gpu/targets/tests.rs:630:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::persistent_is_never_lent' (1327850) panicked at crates/macon-engine/src/gpu/targets/tests.rs:630:5:
  assertion failed: got.created
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::persistent_is_never_lent ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1327863) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2141:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1327863) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2141:21:
  assertion `left == right` failed: seed 1 bước 27 Acquire(TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport)
    left: Ok((0, false))
   right: Ok((3, true))
  ```

### M-7: N_IDLE: idle > n_idle thành >=

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if idle > self.policy.n_idle || age >= self.policy.t_idle {
+            if idle >= self.policy.n_idle || age >= self.policy.t_idle {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MODEL pool table_c case="adr, hạn mức đủ" model=[1, 2, 3, 60, 60, 1, 1, 15] book=[1, 2, 60, 60, 60, 1, 20, 15]
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (1328019) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1548:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (1328019) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1548:9:
  assertion `left == right` failed: adr, hạn mức đủ: cài đặt
    left: [1, 2, 60, 60, 60, 1, 20, 15]
   right: [1, 2, 3, 60, 60, 1, 1, 15]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle' (1328032) panicked at crates/macon-engine/src/gpu/targets/tests.rs:473:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle' (1328032) panicked at crates/macon-engine/src/gpu/targets/tests.rs:473:9:
  assertion `left == right` failed
    left: None
   right: Some(Idle { idle: 2, since: Instant { tv_sec: 1660287, tv_nsec: 478209345 }, reserved: true })
  ```

### M-8: T_IDLE ở end_frame: tuổi không bao giờ hết hạn

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if idle > self.policy.n_idle || age >= self.policy.t_idle {
+            if idle > self.policy.n_idle || false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::idle_entries_expire_after_t_idle --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::idle_entries_expire_after_t_idle' (1328202) panicked at crates/macon-engine/src/gpu/targets/tests.rs:488:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::idle_entries_expire_after_t_idle' (1328202) panicked at crates/macon-engine/src/gpu/targets/tests.rs:488:5:
  assertion `left == right` failed
    left: 1
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::t_idle_first_drops_at_frame_two --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (1328215) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1822:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (1328215) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1822:9:
  assertion `left == right` failed
    left: (1, 1600, 1, 1)
   right: (0, 0, 2, 1)
  ```

### M-9: release_idle bỏ kiểm pin

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if transient && !pins.contains(PoolSlot::at(i)) {
+            if transient {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::release_idle_never_frees_pinned_slots --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::release_idle_never_frees_pinned_slots' (1328368) panicked at crates/macon-engine/src/gpu/targets/tests.rs:853:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::release_idle_never_frees_pinned_slots' (1328368) panicked at crates/macon-engine/src/gpu/targets/tests.rs:853:5:
  assertion `left == right` failed
    left: None
   right: Some(InUse { reserved: true })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1328381) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2208:25:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1328381) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2208:25:
  seed 0 bước 48 ReleaseIdle: P-9 release_idle
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::random_pool_operations_match_the_model ... FAILED
  ```

### M-21: tuổi tính từ mốc chung của pool (t của end_frame trước) thay since

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    /// Giữa `begin_frame` và `end_frame`.
-    in_frame: bool,
-}
+    /// Giữa `begin_frame` và `end_frame`.
+    in_frame: bool,
+    mark: Option<Instant>,
+}
```

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            in_frame: false,
-        }
+            in_frame: false,
+            mark: None,
+        }
```

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            let age = t.saturating_duration_since(since);
+            let age = t.saturating_duration_since(self.mark.unwrap_or(since));
```

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            self.trim(&FramePins::EMPTY);
+            self.trim(&FramePins::EMPTY);
+            self.mark = Some(t);
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::t_idle_two_ages_drops_only_the_older --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::t_idle_two_ages_drops_only_the_older' (1328574) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1867:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_two_ages_drops_only_the_older' (1328574) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1867:9:
  assertion `left == right` failed
    left: 2
   right: 1
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1328587) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2226:29:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.06s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1328587) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2226:29:
  seed 42 bước 99 End: P-4 tuổi
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::random_pool_operations_match_the_model ... FAILED
  ```

### M-22: since = lúc pool chạm ô lần cuối (bước 1 đặt lại since = t)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            let age = t.saturating_duration_since(since);
+            let since = t;
+            let age = t.saturating_duration_since(since);
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::t_idle_first_drops_at_frame_two --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (1328720) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1822:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (1328720) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1822:9:
  assertion `left == right` failed
    left: (1, 1600, 1, 1)
   right: (0, 0, 2, 1)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1328733) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2032:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1328733) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2032:5:
  assertion `left == right` failed: seed 1 bước 5 End: tập ô
    left: [Some((TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1660344, tv_nsec: 415034346 }, reserved: false }))]
   right: []
  ```

### M-23: không đặt lại since khi chuyển rảnh lần sau (trường ẩn trong ô)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    pub(crate) state: SlotState,
-}
+    pub(crate) state: SlotState,
+    pub(crate) kept: Option<Instant>,
+}
```

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            serial: 0,
-            state,
-        }
+            serial: 0,
+            state,
+            kept: None,
+        }
```

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            slot.state = SlotState::InUse { reserved };
+            if let SlotState::Idle { since, .. } = slot.state {
+                slot.kept = Some(since);
+            }
+            slot.state = SlotState::InUse { reserved };
```

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                            since: t,
+                            since: slot.kept.unwrap_or(t),
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds' (1328924) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1894:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds' (1328924) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1894:9:
  assertion `left == right` failed
    left: 2
   right: 1
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1328937) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2226:29:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1328937) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2226:29:
  seed 2 bước 31 End: P-4 tuổi
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::random_pool_operations_match_the_model ... FAILED
  ```

### M-25: bước 2 (InUse → Idle) chạy trước bước 1 (tính tuổi)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            self.age_idle(t);
-            self.retire_in_use(t);
+            self.retire_in_use(t);
+            self.age_idle(t);
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MODEL pool table_c case="adr, hạn mức đủ" model=[1, 2, 3, 60, 60, 1, 1, 15] book=[1, 2, 60, 60, 60, 1, 20, 15]
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (1329091) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1548:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (1329091) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1548:9:
  assertion `left == right` failed: adr, hạn mức đủ: cài đặt
    left: [1, 2, 60, 60, 60, 1, 20, 15]
   right: [1, 2, 3, 60, 60, 1, 1, 15]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1329104) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2032:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1329104) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2032:5:
  assertion `left == right` failed: seed 0 bước 15 End: tập ô
    left: [Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Scene, Idle { idle: 1, since: Instant { tv_sec: 1660372, tv_nsec: 68054150 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1660372, tv_nsec: 68054150 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1660372, tv_nsec: 68054150 }, reserved: true }))]
   right: [Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Scene, Idle { idle: 0, since: Instant { tv_sec: 1660372, tv_nsec: 68054150 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1660372, tv_nsec: 68054150 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1660372, tv_nsec: 68054150 }, reserved: true }))]
  ```

### M-26: end_frame đọc đồng hồ cả khi không có ô tạm

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.has_transient() {
+        if true {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots' (1329256) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1907:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots' (1329256) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1907:13:
  assertion `left == right` failed
    left: (0, 1)
   right: (0, 0)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s0_end_frame_does_not_read_the_clock --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s0_end_frame_does_not_read_the_clock' (1329269) panicked at crates/macon-engine/src/gpu/targets/tests.rs:194:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s0_end_frame_does_not_read_the_clock' (1329269) panicked at crates/macon-engine/src/gpu/targets/tests.rs:194:5:
  assertion `left == right` failed
    left: 1
   right: 0
  ```

### M-27: K5 tắt: đọc Surface

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if pass.sources().any(|r| r == TargetRef::Surface) {
+            if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_surface_reads --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_surface_reads' (1329441) panicked at crates/macon-engine/src/gpu/plan/tests.rs:323:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_surface_reads' (1329441) panicked at crates/macon-engine/src/gpu/plan/tests.rs:323:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: ReadWriteSame, pass: Some(1) })
   right: Err(PlanError { kind: SurfaceRead, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1329454) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1329454) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  assertion `left == right` failed: seed 12: phép phá «Surface thành nguồn»
    left: Some((ReadWriteSame, Some(7)))
   right: Some((SurfaceRead, Some(7)))
  ```

### M-28: K6 tắt: resolve sai vẫn qua

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    return fail(PlanErrorKind::ResolveMismatch);
+                    let _ = ok;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_checks_resolve_targets --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_checks_resolve_targets' (1329605) panicked at crates/macon-engine/src/gpu/plan/tests.rs:344:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_checks_resolve_targets' (1329605) panicked at crates/macon-engine/src/gpu/plan/tests.rs:344:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Err(PlanError { kind: ResolveMismatch, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1329618) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1329618) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  assertion `left == right` failed: seed 3: phép phá «resolve_to với 1 mẫu»
    left: None
   right: Some((ResolveMismatch, Some(0)))
  ```

### M-29: K7 tắt: vẽ vào target không phải attachment

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                return fail(PlanErrorKind::AttachmentMismatch);
+                let _ = is_draw;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_draws_into_non_attachments --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_draws_into_non_attachments' (1329792) panicked at crates/macon-engine/src/gpu/plan/tests.rs:390:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_draws_into_non_attachments' (1329792) panicked at crates/macon-engine/src/gpu/plan/tests.rs:390:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Err(PlanError { kind: AttachmentMismatch, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1329805) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1329805) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  assertion `left == right` failed: seed 501: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Surface, load: Load, store: Store, resolve_to: Some(Transient(TargetId(2))), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [Transient(TargetId(2)), Transient(TargetId(2))], work: Copy { src: Transient(TargetId(1)), rect: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 } }, group: Scene }, Pa
    left: Err(PlanError { kind: UnknownTarget, pass: Some(1) })
   right: Err(PlanError { kind: AttachmentMismatch, pass: Some(0) })
  ```

### M-30: K8 tắt: chép sai usage/vùng

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    return fail(PlanErrorKind::CopyMismatch);
+                    let _ = ok;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_checks_copies --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_checks_copies' (1329942) panicked at crates/macon-engine/src/gpu/plan/tests.rs:414:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_checks_copies' (1329942) panicked at crates/macon-engine/src/gpu/plan/tests.rs:414:5:
  assertion `left == right` failed
    left: None
   right: Some(CopyMismatch)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1329955) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1329955) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  assertion `left == right` failed: seed 40: phép phá «Copy thiếu usage»
    left: None
   right: Some((CopyMismatch, Some(12)))
  ```

### M-31: K9 tắt: lấy mẫu target thiếu SAMPLED

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                return fail(PlanErrorKind::NotSampled);
+                let _ = is_draw;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_reads_without_sampled_usage --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_reads_without_sampled_usage' (1330130) panicked at crates/macon-engine/src/gpu/plan/tests.rs:463:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_reads_without_sampled_usage' (1330130) panicked at crates/macon-engine/src/gpu/plan/tests.rs:463:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 128 })
   right: Err(PlanError { kind: NotSampled, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1330143) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1330143) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  assertion `left == right` failed: seed 51: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Persistent(Scene), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None,
    left: Ok(Lifetimes { spans: [(0, 2), (1, 2)], peak_bytes: 8252 })
   right: Err(PlanError { kind: NotSampled, pass: Some(2) })
  ```

### M-32: K10 chỉ đòi được ghi, không đòi được đọc

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if (0..n).any(|id| !written[id] || !read[id]) {
+        if (0..n).any(|id| !written[id]) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_unused_transients --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_unused_transients' (1330314) panicked at crates/macon-engine/src/gpu/plan/tests.rs:485:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_unused_transients' (1330314) panicked at crates/macon-engine/src/gpu/plan/tests.rs:485:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 0)], peak_bytes: 128 })
   right: Err(PlanError { kind: UnusedTransient, pass: None })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1330330) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1330330) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  assertion `left == right` failed: seed 324: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(2)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to:
    left: Ok(Lifetimes { spans: [(0, 0), (1, 1), (2, 2)], peak_bytes: 128 })
   right: Err(PlanError { kind: UnusedTransient, pass: None })
  ```

### M-33: K11 bỏ kiểm pin của ô

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                env.pool.lent(decl.slot) == Some(decl.desc) && env.pins.contains(decl.slot)
+                env.pool.lent(decl.slot) == Some(decl.desc)
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_dead_targets --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_dead_targets' (1330503) panicked at crates/macon-engine/src/gpu/plan/tests.rs:511:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_dead_targets' (1330503) panicked at crates/macon-engine/src/gpu/plan/tests.rs:511:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 128 })
   right: Err(PlanError { kind: DeadTarget, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1330516) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1330516) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  assertion `left == right` failed: seed 38: phép phá «ô chết»
    left: None
   right: Some((DeadTarget, Some(0)))
  ```

### M-34: K1 tắt: id chưa khai rơi xuống K11

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                return fail(PlanErrorKind::UnknownTarget);
+                let _ = n;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_unknown_target --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_unknown_target' (1330649) panicked at crates/macon-engine/src/gpu/plan/tests.rs:221:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_unknown_target' (1330649) panicked at crates/macon-engine/src/gpu/plan/tests.rs:221:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: DeadTarget, pass: Some(0) })
   right: Err(PlanError { kind: UnknownTarget, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1330662) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1330662) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  assertion `left == right` failed: seed 15: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Load, store: Store, resolve_to: Some(Surface), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [Transient(TargetId(1))], work: Copy { src: Transient(TargetId(0)), rect: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 } }, group: Scene }, PassDesc { target: Persistent(Scene), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Surface, load: 
    left: Err(PlanError { kind: DeadTarget, pass: Some(0) })
   right: Err(PlanError { kind: UnknownTarget, pass: Some(0) })
  ```

### M-35: nợ pool tính cả phần trả được bằng ô rảnh (bỏ trừ hạn mức)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        pinned.saturating_sub(quota)
+        let _ = quota;
+        pinned
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s2_end_frame_measures_debt_then_settles --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s2_end_frame_measures_debt_then_settles' (1330853) panicked at crates/macon-engine/src/gpu/targets/tests.rs:381:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s2_end_frame_measures_debt_then_settles' (1330853) panicked at crates/macon-engine/src/gpu/targets/tests.rs:381:5:
  assertion `left == right` failed
    left: 1600
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1330866) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2217:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1330866) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2217:21:
  assertion `left == right` failed: seed 2 bước 12 End: nợ, P-11
    left: (3520, 1)
   right: (0, 1)
  ```

### M-36: bước 2 giữ ô mà không đặt trước ở sổ

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                (Some(memory), false) => memory.try_reserve(slot.desc.bytes()).then_some(true),
+                (Some(_), false) => Some(true),
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s1_end_frame_reserves_or_drops --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s1_end_frame_reserves_or_drops' (1331019) panicked at crates/macon-engine/src/gpu/targets/tests.rs:264:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s1_end_frame_reserves_or_drops' (1331019) panicked at crates/macon-engine/src/gpu/targets/tests.rs:264:5:
  assertion `left == right` failed
    left: 0
   right: 1600
  ```

### M-37: thứ tự cắt hạn mức đảo (idle nhỏ, chỉ số nhỏ trước)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                .max();
+                .min();
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot' (1331190) panicked at crates/macon-engine/src/gpu/targets/tests.rs:560:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot' (1331190) panicked at crates/macon-engine/src/gpu/targets/tests.rs:560:5:
  assertion `left == right` failed
    left: [true, true, true, false]
   right: [false, true, true, true]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1331203) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2032:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1331203) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2032:5:
  assertion `left == right` failed: seed 7 bước 20 End: tập ô
    left: [Some((TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1660536, tv_nsec: 749193310 }, reserved: true }))]
   right: []
  ```

### M-38: acquire chọn idle lớn nhất, chỉ số lớn nhất

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            .min();
+            .max();
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot' (1331356) panicked at crates/macon-engine/src/gpu/targets/tests.rs:443:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot' (1331356) panicked at crates/macon-engine/src/gpu/targets/tests.rs:443:5:
  assertion `left == right` failed
    left: (PoolSlot(2), PoolSlot(1))
   right: (PoolSlot(0), PoolSlot(1))
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1331369) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2141:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1331369) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2141:21:
  assertion `left == right` failed: seed 1 bước 39 Acquire(TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport)
    left: Ok((3, false))
   right: Ok((1, false))
  ```

### M-39: fit_to_quota đọc đồng hồ cả khi không có ô Idle

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if has_idle {
+        if true {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock' (1331540) panicked at crates/macon-engine/src/gpu/targets/tests.rs:206:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock' (1331540) panicked at crates/macon-engine/src/gpu/targets/tests.rs:206:5:
  assertion `left == right` failed
    left: 1
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1331553) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2189:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1331553) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2189:21:
  assertion `left == right` failed: seed 0 bước 27 Fit: P-11
    left: 1
   right: 0
  ```

### M-40: drop_persistent bỏ qua pin của R

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-
-        if owner_pinned(owner, pins) {
-            return DropOutcome::Deferred;
+
+        if false {
+            return DropOutcome::Deferred;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned' (1331705) panicked at crates/macon-engine/src/gpu/targets/tests.rs:686:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned' (1331705) panicked at crates/macon-engine/src/gpu/targets/tests.rs:686:5:
  assertion `left == right` failed
    left: Dropped
   right: Deferred
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1331718) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2172:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1331718) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2172:21:
  assertion `left == right` failed: seed 0 bước 102 DropPersistent
    left: Dropped
   right: Deferred
  ```

### M-41: pinned_over_quota cộng phần R cả khi R không bị pin

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let scene = if scene_pinned {
+    let scene = if true {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned' (1331871) panicked at crates/macon-engine/src/gpu/targets/tests.rs:927:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned' (1331871) panicked at crates/macon-engine/src/gpu/targets/tests.rs:927:5:
  assertion `left == right` failed
    left: 45
   right: 5
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::frame_lifecycle_matches_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::frame_lifecycle_matches_the_model' (1331904) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2421:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::frame_lifecycle_matches_the_model' (1331904) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2421:13:
  assertion `left == right` failed: seed 0 lần thử 11: pinned_over_quota_bytes
    left: 1600
   right: 0
  ```

### M-42: fit_to_quota không thả ô quá T_IDLE

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    }) => t.saturating_duration_since(since) >= self.policy.t_idle,
+                    }) => false,
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest' (1332060) panicked at crates/macon-engine/src/gpu/targets/tests.rs:500:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest' (1332060) panicked at crates/macon-engine/src/gpu/targets/tests.rs:500:5:
  assertion `left == right` failed
    left: Some(Slot { desc: TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(3) }, kind: Viewport, serial: 0, state: Idle { idle: 1, since: Instant { tv_sec: 1660605, tv_nsec: 529971810 }, reserved: true } })
   right: None
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1332073) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2032:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1332073) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2032:5:
  assertion `left == right` failed: seed 8 bước 150 Fit: tập ô
    left: [Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1660609, tv_nsec: 814818562 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1660609, tv_nsec: 814818562 }, reserved: true }))]
   right: [None, None]
  ```

### M-43: K12 tắt: declare nhận ô đã khai cho id khác

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.transients.iter().any(|decl| decl.slot == slot) {
+        if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::two_ids_on_one_slot_are_rejected --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::two_ids_on_one_slot_are_rejected' (1332226) panicked at crates/macon-engine/src/gpu/plan/tests.rs:548:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::two_ids_on_one_slot_are_rejected' (1332226) panicked at crates/macon-engine/src/gpu/plan/tests.rs:548:5:
  assertion `left == right` failed
    left: Ok(TargetId(1))
   right: Err(SlotShared)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1332239) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1119:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1332239) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1119:9:
  assertion `left == right` failed: declare 1
    left: Ok(TargetId(1))
   right: Err(SlotShared)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1332252) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1523:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1332252) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1523:13:
  assertion `left == right` failed: K12
    left: Ok(TargetId(12))
   right: Err(SlotShared)
  ```

### M-44: K3 so theo id thay vì ô vật lý (hành vi trước review r1)

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    .map_or(PoolSlot(u32::MAX), |decl| decl.slot),
+                    .map_or(PoolSlot(u32::MAX), |_| PoolSlot(u32::from(id.0))),
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::two_ids_on_one_slot_are_rejected --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::two_ids_on_one_slot_are_rejected' (1332422) panicked at crates/macon-engine/src/gpu/plan/tests.rs:568:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::two_ids_on_one_slot_are_rejected' (1332422) panicked at crates/macon-engine/src/gpu/plan/tests.rs:568:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1), (1, 2)], peak_bytes: 256 })
   right: Err(PlanError { kind: ReadWriteSame, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1332435) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1332435) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  assertion `left == right` failed: seed 73: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(2)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: 
    left: Ok(Lifetimes { spans: [(0, 2), (1, 6), (2, 6), (3, 5), (4, 5), (5, 6)], peak_bytes: 8636 })
   right: Err(PlanError { kind: ReadWriteSame, pass: Some(5) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1332448) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (1332448) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  assertion `left == right` failed: seed 5: phép phá «hai id một ô»
    left: Some((UnusedTransient, None))
   right: Some((ReadWriteSame, Some(1)))
  ```

### M-45: Copy vùng con đánh dấu cả đích có nội dung (hành vi trước review r1)

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    rect == PixelRect::full(target.size) || content.has(pass.target)
+                    true
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::partial_copy_into_a_new_target_leaves_it_unwritten --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::partial_copy_into_a_new_target_leaves_it_unwritten' (1334472) panicked at crates/macon-engine/src/gpu/plan/tests.rs:608:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::partial_copy_into_a_new_target_leaves_it_unwritten' (1334472) panicked at crates/macon-engine/src/gpu/plan/tests.rs:608:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 512 })
   right: Err(PlanError { kind: ReadBeforeWrite, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1334494) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (1334494) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  assertion `left == right` failed: seed 109: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(2)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to:
    left: Ok(Lifetimes { spans: [(0, 2), (1, 2), (2, 4), (3, 4)], peak_bytes: 8320 })
   right: Err(PlanError { kind: ReadBeforeWrite, pass: Some(4) })
  ```

### M-46: declare hết TargetId vẫn nhận (id bão hoà, hành vi trước review r1)

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let Ok(index) = u16::try_from(self.transients.len()) else {
+        let Ok(index) = u16::try_from(self.transients.len().min(65_535)) else {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::declare_stops_at_the_last_target_id --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::declare_stops_at_the_last_target_id' (1335592) panicked at crates/macon-engine/src/gpu/plan/tests.rs:644:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::declare_stops_at_the_last_target_id' (1335592) panicked at crates/macon-engine/src/gpu/plan/tests.rs:644:5:
  assertion `left == right` failed
    left: Ok(TargetId(65535))
   right: Err(TooMany)
  ```

### M-47: ensure_persistent thay R đang bị pin (hành vi trước review r1)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if owner_pinned(owner, pins) {
-                return Ok(Ensured::Deferred {
+            if false {
+                return Ok(Ensured::Deferred {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s4_pinned_scene_keeps_its_slot_when_the_desc_changes --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s4_pinned_scene_keeps_its_slot_when_the_desc_changes' (1335932) panicked at crates/macon-engine/src/gpu/targets/tests.rs:709:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s4_pinned_scene_keeps_its_slot_when_the_desc_changes' (1335932) panicked at crates/macon-engine/src/gpu/targets/tests.rs:709:5:
  assertion `left == right` failed
    left: Ok(Ready(Acquired { slot: PoolSlot(0), created: true }))
   right: Ok(Deferred { kept: PoolSlot(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1335945) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2162:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.02s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1335945) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2162:21:
  assertion `left == right` failed: seed 8 bước 130 EnsurePersistent(TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) })
    left: Ok(Ready(Acquired { slot: PoolSlot(1), created: true }))
   right: Ok(Deferred { kept: PoolSlot(1) })
  ```

### M-48: acquire nhận mô tả tràn u64

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        debug_assert!(self.in_frame, "acquire chỉ gọi trong khung");
-        if desc.checked_bytes().is_none() {
+        debug_assert!(self.in_frame, "acquire chỉ gọi trong khung");
+        if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::unrepresentable_descs_are_refused --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::unrepresentable_descs_are_refused' (1338597) panicked at crates/macon-engine/src/gpu/targets/tests.rs:750:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::unrepresentable_descs_are_refused' (1338597) panicked at crates/macon-engine/src/gpu/targets/tests.rs:750:9:
  assertion `left == right` failed
    left: Ok(Acquired { slot: PoolSlot(0), created: true })
   right: Err(TooLarge)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1338668) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2141:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1338668) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2141:21:
  assertion `left == right` failed: seed 0 bước 36 Acquire(TargetDesc { size: (4294967295, 4294967295), format: Output, samples: 1, usage: TargetUsage(3) }, Viewport)
    left: Ok((1, true))
   right: Err(TooLarge)
  ```

### M-49: ensure_persistent nhận mô tả tràn u64

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    ) -> Result<Ensured, TooLarge> {
-        if desc.checked_bytes().is_none() {
+    ) -> Result<Ensured, TooLarge> {
+        if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::unrepresentable_descs_are_refused --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::unrepresentable_descs_are_refused' (1343833) panicked at crates/macon-engine/src/gpu/targets/tests.rs:756:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::unrepresentable_descs_are_refused' (1343833) panicked at crates/macon-engine/src/gpu/targets/tests.rs:756:5:
  assertion `left == right` failed
    left: Ok(Ready(Acquired { slot: PoolSlot(0), created: true }))
   right: Err(TooLarge)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1343864) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2162:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1343864) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2162:21:
  assertion `left == right` failed: seed 3 bước 49 EnsurePersistent(TargetDesc { size: (4294967295, 4294967295), format: Output, samples: 1, usage: TargetUsage(7) })
    left: Ok(Ready(Acquired { slot: PoolSlot(3), created: true }))
   right: Err(TooLarge)
  ```

### M-50: tổng byte của sổ cuộn khi tràn (như .sum() bản release)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    bytes.fold(0, u64::saturating_add)
+    bytes.fold(0, u64::wrapping_add)
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::byte_sums_of_two_large_slots_saturate --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::byte_sums_of_two_large_slots_saturate' (1347883) panicked at crates/macon-engine/src/gpu/targets/tests.rs:812:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::byte_sums_of_two_large_slots_saturate' (1347883) panicked at crates/macon-engine/src/gpu/targets/tests.rs:812:5:
  assertion `left == right` failed
    left: 0
   right: 18446744073709551615
  ```

### M-10: pass viewport submit riêng sau khi encode (hành vi trước b3)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                        pass.group,
-                        built,
-                        viewports,
-                    );
+                        pass.group,
+                        built,
+                        viewports,
+                    );
+                    if pass.group == PassGroup::Viewport {
+                        let done = std::mem::replace(
+                            &mut encoder,
+                            self.core
+                                .device
+                                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default()),
+                        );
+                        self.work.submits += 1;
+                        self.core.queue.submit([done.finish()]);
+                    }
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level' (1349796) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:119:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.17s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level' (1349796) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:119:13:
  assertion `left == right` failed: m=1 level=Off
    left: 2
   right: 1
  ```

### M-11: chép ảnh về bằng encoder và submit riêng sau submit của khung (hành vi trước b3)

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    pub(super) work: FrameWork,
+    pub(crate) work: FrameWork,
```

Tệp `crates/macon-engine/src/offscreen.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.gpu.encode_in_frame(|_, encoder| {
-            encoder.copy_texture_to_buffer(
+        self.gpu.submit_frame(now);
+        self.gpu.work.submits += 1;
+        let mut own = self
+            .gpu
+            .core
+            .device
+            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
+        (|encoder: &mut wgpu::CommandEncoder| {
+            encoder.copy_texture_to_buffer(
```

Tệp `crates/macon-engine/src/offscreen.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        });
-        self.gpu.submit_frame(now);
-
-        let (sender, receiver)
+        })(&mut own);
+        self.gpu.core.queue.submit([own.finish()]);
+
+        let (sender, receiver)
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level' (1350031) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:119:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.15s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level' (1350031) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:119:13:
  assertion `left == right` failed: m=0 level=Off
    left: 2
   right: 1
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::submit_tests::profiler_timer_samples_the_attempt_in_one_submit --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::submit_tests::profiler_timer_samples_the_attempt_in_one_submit' (1350103) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:208:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.17s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::submit_tests::profiler_timer_samples_the_attempt_in_one_submit' (1350103) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:208:9:
  assertion `left == right` failed
    left: 2
   right: 1
  ```

### M-12: resolve timestamp của profiler vào encoder riêng, submit riêng sau khung

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if let (Some(resolved), Some(timer)) = (&resolved, &self.frame_timer) {
-            timer.encode_resolve(resolved, &mut encoder);
-        }
-        if let Some(timer) = &mut self.timer {
-            timer.resolve(&mut encoder);
-        }
-        self.work.submits = self.work.submits.saturating_add(1);
-        self.core.queue.submit([encoder.finish()]);
+        if let Some(timer) = &mut self.timer {
+            timer.resolve(&mut encoder);
+        }
+        self.work.submits = self.work.submits.saturating_add(1);
+        self.core.queue.submit([encoder.finish()]);
+        if let (Some(resolved), Some(timer)) = (&resolved, &self.frame_timer) {
+            let mut own = self
+                .core
+                .device
+                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
+            timer.encode_resolve(resolved, &mut own);
+            self.work.submits = self.work.submits.saturating_add(1);
+            self.core.queue.submit([own.finish()]);
+        }
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level' (1351712) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:119:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.12s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::submit_tests::offscreen_submits_by_viewport_count_and_level' (1351712) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:119:13:
  assertion `left == right` failed: m=0 level=GpuTimings
    left: 2
   right: 1
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::submit_tests::profiler_timer_samples_the_attempt_in_one_submit --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::submit_tests::profiler_timer_samples_the_attempt_in_one_submit' (1351803) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:208:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.16s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::submit_tests::profiler_timer_samples_the_attempt_in_one_submit' (1351803) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:208:9:
  assertion `left == right` failed
    left: 2
   right: 1
  ```

### M-14: bỏ cộng byte instance của viewport đã dựng vào pending_instance (3.5)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    self.acct.pending_instance += content.used();
+
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::plan_tests::viewport_instances_stay_counted_until_the_frame_is_submitted --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::plan_tests::viewport_instances_stay_counted_until_the_frame_is_submitted' (1352016) panicked at crates/macon-engine/src/offscreen/plan_tests.rs:106:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.16s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::plan_tests::viewport_instances_stay_counted_until_the_frame_is_submitted' (1352016) panicked at crates/macon-engine/src/offscreen/plan_tests.rs:106:5:
  assertion `left == right` failed
    left: 0
   right: 3
  ```

### M-15: discard_frame không quay vòng timestamp của profiler về mốc

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            frame_timer.rewind(mark);
+            let _ = (mark, frame_timer);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::submit_tests::a_discarded_draw_leaves_no_timestamp_pairs --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::submit_tests::a_discarded_draw_leaves_no_timestamp_pairs' (1353444) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:288:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.18s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::submit_tests::a_discarded_draw_leaves_no_timestamp_pairs' (1353444) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:288:9:
  assertion `left == right` failed: chỉ pass của lần vẽ sau (1 + M, M = 1)
    left: Some(4)
   right: Some(2)
  ```

### M-16: timer cũ: mọi pass dùng cặp 0/1 (hành vi cũ)

Tệp `crates/macon-engine/src/gpu/timer.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            self.used += 1;
-            self.used - 1
+            self.used = 1;
+            0
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::submit_tests::legacy_timer_times_every_pass_from_the_first_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::submit_tests::legacy_timer_times_every_pass_from_the_first_frame' (1359247) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:185:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.14s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::submit_tests::legacy_timer_times_every_pass_from_the_first_frame' (1359247) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:185:9:
  assertion `left == right` failed: m=20: mỗi pass một cặp
    left: Some(1)
   right: Some(21)
  ```

### M-17: gpu_bytes_held cộng R thêm một lần

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    pub(super) fn gpu_bytes_held(&self) -> u64 {
-        self.fixed_bytes()
-            .saturating_add(self.targets.bytes())
+    pub(super) fn gpu_bytes_held(&self) -> u64 {
+        self.fixed_bytes()
+            .saturating_add(self.targets.bytes())
+            .saturating_add(self.targets.scene_bytes())
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::scene_pool_tests::scene_target_is_a_pool_slot_counted_once --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::scene_pool_tests::scene_target_is_a_pool_slot_counted_once' (1359835) panicked at crates/macon-engine/src/offscreen/scene_pool_tests.rs:88:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.27s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::scene_pool_tests::scene_target_is_a_pool_slot_counted_once' (1359835) panicked at crates/macon-engine/src/offscreen/scene_pool_tests.rs:88:5:
  assertion `left == right` failed: R đếm đúng một lần
    left: 204800
   right: 102400
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::retained_tests::retained_target_bytes_are_exact_in_the_ledger --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::retained_tests::retained_target_bytes_are_exact_in_the_ledger' (1359965) panicked at crates/macon-engine/src/offscreen/retained_tests.rs:328:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.21s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::retained_tests::retained_target_bytes_are_exact_in_the_ledger' (1359965) panicked at crates/macon-engine/src/offscreen/retained_tests.rs:328:9:
  assertion `left == right` failed
    left: 4201112
   right: 4197708
  ```

### M-18: thả R không thả ô Scene của pool (drop_persistent không được gọi)

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        match self.book.drop_persistent(TargetOwner::Scene, pins) {
+        let _ = pins;
+        match DropOutcome::Absent {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame' (1362782) panicked at crates/macon-engine/src/offscreen/stats_tests.rs:174:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.32s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame' (1362782) panicked at crates/macon-engine/src/offscreen/stats_tests.rs:174:5:
  assertion `left == right` failed: ô R đã thả
    left: 102400
   right: 0
  ```

### M-20: pinned_over_quota_bytes luôn 0

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.work.pinned_over_quota_bytes = self.work.pinned_over_quota_bytes.max(debt);
+        let _ = debt;
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame' (1366069) panicked at crates/macon-engine/src/offscreen/stats_tests.rs:164:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.30s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame' (1366069) panicked at crates/macon-engine/src/offscreen/stats_tests.rs:164:5:
  assertion `left == right` failed: nợ = viewport đặt trước + R
    left: 0
   right: 103552
  ```

### M-24: pool đọc Instant::now thay nguồn thời gian của host ở cuối khung

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let end = self.targets.end_frame(now, pins);
+        let _ = now;
+        let end = self.targets.end_frame(Instant::now, pins);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::idle_tests::an_idle_target_older_than_t_idle_is_released_at_the_next_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::idle_tests::an_idle_target_older_than_t_idle_is_released_at_the_next_frame' (1366531) panicked at crates/macon-engine/src/offscreen/idle_tests.rs:133:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.13s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::idle_tests::an_idle_target_older_than_t_idle_is_released_at_the_next_frame' (1366531) panicked at crates/macon-engine/src/offscreen/idle_tests.rs:133:9:
  assertion `left == right` failed: gap 1500 ms
    left: 1
   right: 0
  ```

- `cargo test -p macon-engine --locked --test headless -- --exact virtual_time_releases_an_idle_viewport_texture_after_t_idle --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'virtual_time_releases_an_idle_viewport_texture_after_t_idle' (1366679) panicked at crates/macon-engine/tests/headless.rs:369:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.30s
  error: test failed, to rerun pass `-p macon-engine --test headless`
  thread 'virtual_time_releases_an_idle_viewport_texture_after_t_idle' (1366679) panicked at crates/macon-engine/tests/headless.rs:369:13:
  assertion `left == right` failed: gap 500ms: ô còn giữ sau khung 2
    left: (0, 0)
   right: (1, 1600)
  ```

### M-51: timer cũ không lớn query set theo số pass của kế hoạch (RA-12)

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            timer.reserve(&self.core.device, passes);
+            let _ = (timer, passes);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::submit_tests::legacy_timer_times_every_pass_from_the_first_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::submit_tests::legacy_timer_times_every_pass_from_the_first_frame' (1368040) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:185:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.14s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::submit_tests::legacy_timer_times_every_pass_from_the_first_frame' (1368040) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:185:9:
  assertion `left == right` failed: m=20: mỗi pass một cặp
    left: Some(1)
   right: Some(21)
  ```

### M-52: headless đưa đồng hồ thật thay thời gian ảo cho pool (hai chỗ)

Tệp `crates/macon-engine/src/headless.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            &|| pacer.now(),
+            &Instant::now,
```

Tệp `crates/macon-engine/src/headless.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            renderer.fit_memory(|| pacer.now());
+            renderer.fit_memory(Instant::now);
```

- `cargo test -p macon-engine --locked --test headless -- --exact virtual_time_releases_an_idle_viewport_texture_after_t_idle --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'virtual_time_releases_an_idle_viewport_texture_after_t_idle' (1369423) panicked at crates/macon-engine/tests/headless.rs:371:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.14s
  error: test failed, to rerun pass `-p macon-engine --test headless`
  thread 'virtual_time_releases_an_idle_viewport_texture_after_t_idle' (1369423) panicked at crates/macon-engine/tests/headless.rs:371:13:
  assertion `left == right` failed: gap 2s: sau khung 2 ô bị thả
    left: (1, 1600)
   right: (0, 0)
  ```

### M-53: khung F không pin R

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            self.frame_pins.pin_scene();
+            let _ = &self.frame_pins;
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::scene_pool_tests::scene_target_is_pinned_while_the_frame_uses_it --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::scene_pool_tests::scene_target_is_pinned_while_the_frame_uses_it' (1373045) panicked at crates/macon-engine/src/offscreen/scene_pool_tests.rs:108:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.23s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::scene_pool_tests::scene_target_is_pinned_while_the_frame_uses_it' (1373045) panicked at crates/macon-engine/src/offscreen/scene_pool_tests.rs:108:5:
  assertion `left == right` failed
    left: 0
   right: 3
  ```

### M-54: end_frame bỏ qua yêu cầu thả R đã hoãn

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if std::mem::take(&mut self.scene_release_pending) {
+        if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::scene_pool_tests::a_pinned_scene_release_waits_for_the_frame_end --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::scene_pool_tests::a_pinned_scene_release_waits_for_the_frame_end' (1376062) panicked at crates/macon-engine/src/offscreen/scene_pool_tests.rs:126:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.12s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::scene_pool_tests::a_pinned_scene_release_waits_for_the_frame_end' (1376062) panicked at crates/macon-engine/src/offscreen/scene_pool_tests.rs:126:5:
  assertion `left == right` failed: end_frame thả R sau khi nhả pin
    left: 102400
   right: 0
  ```

### M-55: pool dùng chính sách cũ thay N_IDLE = 2, T_IDLE = 1 s

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            book: PoolBook::new(IdlePolicy::ADR),
+            book: PoolBook::new(IdlePolicy::LEGACY),
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::idle_tests::table_c_on_the_gpu_matches_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::idle_tests::table_c_on_the_gpu_matches_the_model' (1379443) panicked at crates/macon-engine/src/offscreen/idle_tests.rs:108:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 2.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::idle_tests::table_c_on_the_gpu_matches_the_model' (1379443) panicked at crates/macon-engine/src/offscreen/idle_tests.rs:108:5:
  assertion `left == right` failed
    left: [1, 60, 60, 60, 60, 30, 20, 15]
   right: [1, 2, 3, 60, 60, 1, 1, 15]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::idle_tests::an_idle_target_older_than_t_idle_is_released_at_the_next_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::idle_tests::an_idle_target_older_than_t_idle_is_released_at_the_next_frame' (1380115) panicked at crates/macon-engine/src/offscreen/idle_tests.rs:133:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.25s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::idle_tests::an_idle_target_older_than_t_idle_is_released_at_the_next_frame' (1380115) panicked at crates/macon-engine/src/offscreen/idle_tests.rs:133:9:
  assertion `left == right` failed: gap 500 ms
    left: 0
   right: 1
  ```

### M-56: FrameStats::targets_created luôn 0

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        work.targets_created = self.targets.created().saturating_sub(self.targets_mark);
+        work.targets_created = 0;
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::stats_tests::frame_stats_count_created_targets_and_the_transient_peak --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::stats_tests::frame_stats_count_created_targets_and_the_transient_peak' (1382626) panicked at crates/macon-engine/src/offscreen/stats_tests.rs:104:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::stats_tests::frame_stats_count_created_targets_and_the_transient_peak' (1382626) panicked at crates/macon-engine/src/offscreen/stats_tests.rs:104:5:
  assertion `left == right` failed: khung đầu
    left: ((0, 1152, 0), (0, 1152, 0))
   right: ((3, 1152, 0), (2, 1152, 0))
  ```

### M-57: transient_peak_bytes không được ghi

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.work.transient_peak_bytes = self.work.transient_peak_bytes.max(peak);
+        let _ = peak;
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::stats_tests::frame_stats_count_created_targets_and_the_transient_peak --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::stats_tests::frame_stats_count_created_targets_and_the_transient_peak' (1383245) panicked at crates/macon-engine/src/offscreen/stats_tests.rs:104:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.23s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::stats_tests::frame_stats_count_created_targets_and_the_transient_peak' (1383245) panicked at crates/macon-engine/src/offscreen/stats_tests.rs:104:5:
  assertion `left == right` failed: khung đầu
    left: ((3, 0, 0), (2, 0, 0))
   right: ((3, 1152, 0), (2, 1152, 0))
  ```

### M-58: finish_scene không trả nợ hạn mức của R

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        retained.end_attempt(scope_error, pool);
-        let (retained, pool) = self.scene_pool();
-        retained.fit_to_quota(pool);
+        retained.end_attempt(scope_error, pool);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame' (1383554) panicked at crates/macon-engine/src/offscreen/stats_tests.rs:171:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.25s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame' (1383554) panicked at crates/macon-engine/src/offscreen/stats_tests.rs:171:5:
  R: held ≤ quota sau lần thử
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::stats_tests::pinned_debt_is_reported_and_repaid_before_the_next_frame ... FAILED
  ```

### M-59: vòng profiler không ghi nhóm của pass

Tệp `crates/macon-engine/src/gpu/frame_timer.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                set.groups[*used as usize] = group;
+                let _ = group;
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::submit_tests::profiler_timer_splits_the_sample_by_pass_group --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::submit_tests::profiler_timer_splits_the_sample_by_pass_group' (1384789) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:248:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.13s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::submit_tests::profiler_timer_splits_the_sample_by_pass_group' (1384789) panicked at crates/macon-engine/src/offscreen/submit_tests.rs:248:9:
  assertion `left == right` failed: m=4: số pass theo nhóm
    left: [5, 0]
   right: [1, 4]
  ```

### M-60: kế hoạch bị từ chối ở viewport: không bỏ nhóm của viewport đó

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                skipped[child] = true;
+
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::plan_tests::a_rejected_viewport_pass_is_skipped_and_counted --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::plan_tests::a_rejected_viewport_pass_is_skipped_and_counted' (1385215) panicked at crates/macon-engine/src/offscreen/plan_tests.rs:144:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.17s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::plan_tests::a_rejected_viewport_pass_is_skipped_and_counted' (1385215) panicked at crates/macon-engine/src/offscreen/plan_tests.rs:144:5:
  assertion `left == right` failed: lớp chính + viewport còn lại
    left: 3
   right: 2
  ```

### M-61: kế hoạch bị từ chối ở lớp chính: không rơi về D

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            None => decision = Decision::direct(DirectReason::Disabled),
+            None => {}
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::plan_tests::a_rejected_root_pass_falls_back_to_direct --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::plan_tests::a_rejected_root_pass_falls_back_to_direct' (1386076) panicked at crates/macon-engine/src/offscreen/plan_tests.rs:170:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.17s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::plan_tests::a_rejected_root_pass_falls_back_to_direct' (1386076) panicked at crates/macon-engine/src/offscreen/plan_tests.rs:170:5:
  assertion `left == right` failed
    left: Some(RetainedFull)
   right: Some(Direct)
  ```

### M-62: điểm kiểm sau sự kiện bỏ kiểm hạn tuổi (chỉ cắt khi vượt hạn mức)

Tệp `crates/macon-engine/src/offscreen.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if expired || self.gpu.memory_over_quota() {
+        let _ = expired;
+        if self.gpu.memory_over_quota() {
```

- `cargo test -p macon-engine --locked --test headless -- --exact an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle' (1386442) panicked at crates/macon-engine/tests/headless.rs:403:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.18s
  error: test failed, to rerun pass `-p macon-engine --test headless`
  thread 'an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle' (1386442) panicked at crates/macon-engine/tests/headless.rs:403:13:
  assertion `left == right` failed: gap 2s: sự kiện hẹn giờ 1 thả ô
    left: (1, 1600)
   right: (0, 0)
  ```

### M-63: end_frame không tính lại mốc hết tuổi lưu sẵn

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.refresh_idle_deadline();
-        self.report();
-        FrameEnd { debt }
+        self.report();
+        FrameEnd { debt }
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::idle_deadline_is_the_earliest_expiry_of_an_idle_slot --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::idle_deadline_is_the_earliest_expiry_of_an_idle_slot' (1389946) panicked at crates/macon-engine/src/gpu/targets/tests.rs:516:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::idle_deadline_is_the_earliest_expiry_of_an_idle_slot' (1389946) panicked at crates/macon-engine/src/gpu/targets/tests.rs:516:5:
  assertion `left == right` failed
    left: None
   right: Some(Instant { tv_sec: 1661058, tv_nsec: 861699100 })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1389959) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2057:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (1389959) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2057:9:
  seed 0 bước 15 End: mốc hết tuổi None muộn hơn Instant { tv_sec: 1661060, tv_nsec: 838515564 }
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::random_pool_operations_match_the_model ... FAILED
  ```

- `cargo test -p macon-engine --locked --test headless -- --exact an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle' (1390029) panicked at crates/macon-engine/tests/headless.rs:403:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.14s
  error: test failed, to rerun pass `-p macon-engine --test headless`
  thread 'an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle' (1390029) panicked at crates/macon-engine/tests/headless.rs:403:13:
  assertion `left == right` failed: gap 2s: sự kiện hẹn giờ 1 thả ô
    left: (1, 1600)
   right: (0, 0)
  ```

### M-64: attach_memory lỗi để R ở sổ cũ, pool không sổ (hành vi trước fix1)

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if attached.is_err() {
+        if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::scene_pool_tests::a_failed_ledger_change_leaves_every_ledger_and_can_be_retried --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::scene_pool_tests::a_failed_ledger_change_leaves_every_ledger_and_can_be_retried' (1390636) panicked at crates/macon-engine/src/offscreen/scene_pool_tests.rs:173:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.17s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::scene_pool_tests::a_failed_ledger_change_leaves_every_ledger_and_can_be_retried' (1390636) panicked at crates/macon-engine/src/offscreen/scene_pool_tests.rs:173:9:
  assertion `left == right` failed: macon.viewport_pool: sổ cũ
    left: [("macon.scene_target", 0)]
   right: []
  ```

Dòng kết luận của lượt: `KIT_STATUS=0`.
