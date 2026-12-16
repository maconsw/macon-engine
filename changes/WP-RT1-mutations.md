# WP-RT1 RT1-a: bảng đột biến (7.4)

Bảng đầy đủ cho `WP-RT1.md` mục 7.4, 10.4 và 10.8: mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay đúng
một lần khớp), lệnh chạy riêng từng oracle dự kiến (`--exact`) và kết quả thật của lượt. Bộ vá là
[`WP-RT1-mutations/run.py`](WP-RT1-mutations/run.py) (danh sách `MUTANTS`; oracle dự kiến ghi trong kit TRƯỚC khi
chạy). 38 đột biến: các mã RT1-a của 7.4 (M-1 đến M-9, M-21, M-22, M-23, M-25, M-26; M-24 là của RT1-b vì đồng hồ của
host nằm ở `context.rs`), M-27 đến M-42 (mỗi luật K và mỗi bước của sổ mà 7.4 không liệt kê: K1, K5–K11, công thức
nợ, đặt trước ở bước 2, thứ tự cắt, thứ tự chọn của `acquire`, đọc đồng hồ ở `fit_to_quota`, pin của `R` khi thả,
phần `R` của nợ, `T_IDLE` ở `fit_to_quota`), và M-43 đến M-50 (sau Codex review r1 của RT1-a, một đột biến cho mỗi đổi
hành vi: K12, K3 theo ô vật lý, `Copy` vùng con, giới hạn `TargetId`, pin giữ `R` khi `ensure_persistent`, `TooLarge`
ở `acquire` và ở `ensure_persistent`, tổng byte bão hoà). Sau review r1, M-2 và M-40 đổi chuỗi vá theo mã mới (cùng
nghĩa: K3 tắt; `drop_persistent` bỏ qua pin).

Lượt: home1 `rt1a-fix1-mut-1216` (2026-12-16), cây của commit `2c25abf` (nhánh `feat/wp-rt1-a`, `git archive` vào thư
mục tạm ngoài repo; mã Rust và kit giống hệt `6d58e5f`). Lệnh (giữ mã thoát của Python):

```sh
bash remote-check.sh <bản xuất> rt1a-fix1-mut-1216 "python3 changes/WP-RT1-mutations/run.py > mut.log; rc=\$?; cat mut.log; exit \$rc"
```

Lệnh chạy trên home1 là `python3 changes/WP-RT1-mutations/run.py > mut.log; rc=$?; cat mut.log; exit $rc`: mã thoát
của cả lệnh là mã của kit, không phải của `cat`. Kit chạy trong bản sao `~/macon-build/rt1a-fix1-mut-1216` (không có
`.git`; kit không xoá gì, `remote-check` xoá `target`). Kit chỉ chạy trên POSIX (kiểm lúc khởi động). Mọi oracle là
test CPU của binary `lib`: không cần GPU, không đặt `MACON_REQUIRE_GPU`. Timeout 1.200 s mỗi lần chạy.

Kết quả: `KIT_STATUS=0`, `REMOTE_EXIT=0`; lượt nền 43 oracle đều `PASS`; 38 đột biến, 75 lần chạy oracle dự kiến, cả 75
`KILLED`; 0 `SURVIVED`, 0 `BUILD_ERROR`, 0 `TIMEOUT`, 0 `INFRA_ERROR`, 0 lỗi vá. Cả 75 lần panic tại dòng `assert*!`
của hai tệp test oracle (33 ở `gpu/plan/tests.rs`, 42 ở `gpu/targets/tests.rs`; sau review r1 kit chỉ tính hai tệp này
là mã test). Định nghĩa từng loại: docstring của kit. Self-test của bộ phân loại, kiểm nền tảng, đường dọn tiến trình
sau timeout và mọi điểm vá trên cây thật: `python -m unittest discover -s changes/WP-RT1-mutations -p "test_*.py"`.

Lượt trước review r1: `rt1a-mut2-1216` trên `d0ba0a8`, 30 đột biến, 59/59 `KILLED`, `KIT_STATUS=0`.

Đếm theo loại (lần chạy oracle dự kiến trên đột biến): `KILLED` 75.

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

## Lượt nền (cây không đột biến)

| oracle | nhị phân | exit | chạy 1 test | loại | dòng `test result` |
|---|---|---:|---|---|---|
| `gpu::plan::tests::validate_rejects_read_before_write` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_read_write_same` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_load_without_content` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_surface_reads` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_checks_resolve_targets` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_draws_into_non_attachments` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_checks_copies` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_reads_without_sampled_usage` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_unused_transients` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_dead_targets` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_unknown_target` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.05s` |
| `gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.16s` |
| `gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.12s` |
| `gpu::targets::tests::acquire_matches_the_full_key` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::persistent_is_never_lent` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.01s` |
| `gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::idle_entries_expire_after_t_idle` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_idle_first_drops_at_frame_two` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::release_idle_never_frees_pinned_slots` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_idle_two_ages_drops_only_the_older` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s0_end_frame_does_not_read_the_clock` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s2_end_frame_measures_debt_then_settles` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s1_end_frame_reserves_or_drops` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::random_pool_operations_match_the_model` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 2.42s` |
| `gpu::targets::tests::frame_lifecycle_matches_the_model` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.74s` |
| `gpu::plan::tests::two_ids_on_one_slot_are_rejected` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::partial_copy_into_a_new_target_leaves_it_unwritten` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::plan::tests::declare_stops_at_the_last_target_id` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s4_pinned_scene_keeps_its_slot_when_the_desc_changes` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::unrepresentable_descs_are_refused` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |
| `gpu::targets::tests::byte_sums_of_two_large_slots_saturate` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s` |

## Đột biến

### M-1: K2 tắt: đọc target chưa có nội dung

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if pass.sources().any(|r| !content.has(r)) {
+            if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_read_before_write --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_read_before_write' (3551695) panicked at crates/macon-engine/src/gpu/plan/tests.rs:238:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_read_before_write' (3551695) panicked at crates/macon-engine/src/gpu/plan/tests.rs:238:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 128 })
   right: Err(PlanError { kind: ReadBeforeWrite, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3551766) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3551766) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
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
  thread 'gpu::plan::tests::validate_rejects_read_write_same' (3556408) panicked at crates/macon-engine/src/gpu/plan/tests.rs:261:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_read_write_same' (3556408) panicked at crates/macon-engine/src/gpu/plan/tests.rs:261:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: ReadBeforeWrite, pass: Some(0) })
   right: Err(PlanError { kind: ReadWriteSame, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3556444) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3556444) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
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
  thread 'gpu::plan::tests::validate_rejects_load_without_content' (3559444) panicked at crates/macon-engine/src/gpu/plan/tests.rs:287:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_load_without_content' (3559444) panicked at crates/macon-engine/src/gpu/plan/tests.rs:287:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Err(PlanError { kind: LoadWithoutContent, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene' (3559457) panicked at crates/macon-engine/src/gpu/plan/tests.rs:666:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene' (3559457) panicked at crates/macon-engine/src/gpu/plan/tests.rs:666:9:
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
  thread 'gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it' (3559630) panicked at crates/macon-engine/src/gpu/plan/tests.rs:179:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it' (3559630) panicked at crates/macon-engine/src/gpu/plan/tests.rs:179:5:
  assertion `left == right` failed
    left: Some((0, 0))
   right: Some((0, 2))
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are' (3559643) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1367:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are' (3559643) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1367:9:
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
  thread 'gpu::targets::tests::acquire_matches_the_full_key' (3560610) panicked at crates/macon-engine/src/gpu/targets/tests.rs:429:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::acquire_matches_the_full_key' (3560610) panicked at crates/macon-engine/src/gpu/targets/tests.rs:429:5:
  assertion `left == right` failed
    left: [false, true, true]
   right: [true, true, false]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3560623) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1847:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3560623) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1847:21:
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
  thread 'gpu::targets::tests::persistent_is_never_lent' (3560969) panicked at crates/macon-engine/src/gpu/targets/tests.rs:597:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::persistent_is_never_lent' (3560969) panicked at crates/macon-engine/src/gpu/targets/tests.rs:597:5:
  assertion failed: got.created
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::persistent_is_never_lent ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3560982) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1847:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3560982) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1847:21:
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
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (3561392) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1515:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (3561392) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1515:9:
  assertion `left == right` failed: adr, hạn mức đủ: cài đặt
    left: [1, 2, 60, 60, 60, 1, 20, 15]
   right: [1, 2, 3, 60, 60, 1, 1, 15]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle' (3561463) panicked at crates/macon-engine/src/gpu/targets/tests.rs:473:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle' (3561463) panicked at crates/macon-engine/src/gpu/targets/tests.rs:473:9:
  assertion `left == right` failed
    left: None
   right: Some(Idle { idle: 2, since: Instant { tv_sec: 1635333, tv_nsec: 528449358 }, reserved: true })
  ```

### M-8: T_IDLE ở end_frame: tuổi không bao giờ hết hạn

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if idle > self.policy.n_idle || age >= self.policy.t_idle {
+            if idle > self.policy.n_idle || false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::idle_entries_expire_after_t_idle --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::idle_entries_expire_after_t_idle' (3566049) panicked at crates/macon-engine/src/gpu/targets/tests.rs:488:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::idle_entries_expire_after_t_idle' (3566049) panicked at crates/macon-engine/src/gpu/targets/tests.rs:488:5:
  assertion `left == right` failed
    left: 1
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::t_idle_first_drops_at_frame_two --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (3566179) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1542:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (3566179) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1542:9:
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
  thread 'gpu::targets::tests::release_idle_never_frees_pinned_slots' (3568323) panicked at crates/macon-engine/src/gpu/targets/tests.rs:820:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::release_idle_never_frees_pinned_slots' (3568323) panicked at crates/macon-engine/src/gpu/targets/tests.rs:820:5:
  assertion `left == right` failed
    left: None
   right: Some(InUse { reserved: true })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3568414) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1914:25:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3568414) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1914:25:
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
  thread 'gpu::targets::tests::t_idle_two_ages_drops_only_the_older' (3568587) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1587:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_two_ages_drops_only_the_older' (3568587) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1587:9:
  assertion `left == right` failed
    left: 2
   right: 1
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3568600) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1932:29:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.06s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3568600) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1932:29:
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
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (3572864) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1542:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (3572864) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1542:9:
  assertion `left == right` failed
    left: (1, 1600, 1, 1)
   right: (0, 0, 2, 1)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3572877) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1752:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3572877) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1752:5:
  assertion `left == right` failed: seed 1 bước 5 End: tập ô
    left: [Some((TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1635391, tv_nsec: 243542883 }, reserved: false }))]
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
-        Self { desc, kind, state }
+        Self {
+            desc,
+            kind,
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
  thread 'gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds' (3574517) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1614:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds' (3574517) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1614:9:
  assertion `left == right` failed
    left: 2
   right: 1
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3574530) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1932:29:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3574530) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1932:29:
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
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (3574747) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1515:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (3574747) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1515:9:
  assertion `left == right` failed: adr, hạn mức đủ: cài đặt
    left: [1, 2, 60, 60, 60, 1, 20, 15]
   right: [1, 2, 3, 60, 60, 1, 1, 15]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3574760) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1752:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3574760) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1752:5:
  assertion `left == right` failed: seed 0 bước 15 End: tập ô
    left: [Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Scene, Idle { idle: 1, since: Instant { tv_sec: 1635418, tv_nsec: 359896873 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1635418, tv_nsec: 359896873 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1635418, tv_nsec: 359896873 }, reserved: true }))]
   right: [Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Scene, Idle { idle: 0, since: Instant { tv_sec: 1635418, tv_nsec: 359896873 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1635418, tv_nsec: 359896873 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1635418, tv_nsec: 359896873 }, reserved: true }))]
  ```

### M-26: end_frame đọc đồng hồ cả khi không có ô tạm

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.has_transient() {
+        if true {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots' (3575994) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1627:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots' (3575994) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1627:13:
  assertion `left == right` failed
    left: (0, 1)
   right: (0, 0)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s0_end_frame_does_not_read_the_clock --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s0_end_frame_does_not_read_the_clock' (3576007) panicked at crates/macon-engine/src/gpu/targets/tests.rs:194:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s0_end_frame_does_not_read_the_clock' (3576007) panicked at crates/macon-engine/src/gpu/targets/tests.rs:194:5:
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
  thread 'gpu::plan::tests::validate_rejects_surface_reads' (3576533) panicked at crates/macon-engine/src/gpu/plan/tests.rs:323:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_surface_reads' (3576533) panicked at crates/macon-engine/src/gpu/plan/tests.rs:323:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: ReadWriteSame, pass: Some(1) })
   right: Err(PlanError { kind: SurfaceRead, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3576569) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3576569) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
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
  thread 'gpu::plan::tests::validate_checks_resolve_targets' (3576711) panicked at crates/macon-engine/src/gpu/plan/tests.rs:344:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_checks_resolve_targets' (3576711) panicked at crates/macon-engine/src/gpu/plan/tests.rs:344:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Err(PlanError { kind: ResolveMismatch, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3576724) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3576724) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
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
  thread 'gpu::plan::tests::validate_rejects_draws_into_non_attachments' (3576897) panicked at crates/macon-engine/src/gpu/plan/tests.rs:390:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_draws_into_non_attachments' (3576897) panicked at crates/macon-engine/src/gpu/plan/tests.rs:390:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Err(PlanError { kind: AttachmentMismatch, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3576910) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3576910) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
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
  thread 'gpu::plan::tests::validate_checks_copies' (3577736) panicked at crates/macon-engine/src/gpu/plan/tests.rs:414:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_checks_copies' (3577736) panicked at crates/macon-engine/src/gpu/plan/tests.rs:414:5:
  assertion `left == right` failed
    left: None
   right: Some(CopyMismatch)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3577749) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3577749) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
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
  thread 'gpu::plan::tests::validate_rejects_reads_without_sampled_usage' (3577925) panicked at crates/macon-engine/src/gpu/plan/tests.rs:463:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_reads_without_sampled_usage' (3577925) panicked at crates/macon-engine/src/gpu/plan/tests.rs:463:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 128 })
   right: Err(PlanError { kind: NotSampled, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3577938) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3577938) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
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
  thread 'gpu::plan::tests::validate_rejects_unused_transients' (3579627) panicked at crates/macon-engine/src/gpu/plan/tests.rs:485:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_unused_transients' (3579627) panicked at crates/macon-engine/src/gpu/plan/tests.rs:485:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 0)], peak_bytes: 128 })
   right: Err(PlanError { kind: UnusedTransient, pass: None })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3579644) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3579644) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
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
  thread 'gpu::plan::tests::validate_rejects_dead_targets' (3580434) panicked at crates/macon-engine/src/gpu/plan/tests.rs:511:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_dead_targets' (3580434) panicked at crates/macon-engine/src/gpu/plan/tests.rs:511:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 128 })
   right: Err(PlanError { kind: DeadTarget, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3580447) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3580447) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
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
  thread 'gpu::plan::tests::validate_rejects_unknown_target' (3580849) panicked at crates/macon-engine/src/gpu/plan/tests.rs:221:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_unknown_target' (3580849) panicked at crates/macon-engine/src/gpu/plan/tests.rs:221:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: DeadTarget, pass: Some(0) })
   right: Err(PlanError { kind: UnknownTarget, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3580872) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3580872) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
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
  thread 'gpu::targets::tests::s2_end_frame_measures_debt_then_settles' (3582046) panicked at crates/macon-engine/src/gpu/targets/tests.rs:381:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s2_end_frame_measures_debt_then_settles' (3582046) panicked at crates/macon-engine/src/gpu/targets/tests.rs:381:5:
  assertion `left == right` failed
    left: 1600
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3582076) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1923:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3582076) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1923:21:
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
  thread 'gpu::targets::tests::s1_end_frame_reserves_or_drops' (3583317) panicked at crates/macon-engine/src/gpu/targets/tests.rs:264:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s1_end_frame_reserves_or_drops' (3583317) panicked at crates/macon-engine/src/gpu/targets/tests.rs:264:5:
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
  thread 'gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot' (3588333) panicked at crates/macon-engine/src/gpu/targets/tests.rs:527:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot' (3588333) panicked at crates/macon-engine/src/gpu/targets/tests.rs:527:5:
  assertion `left == right` failed
    left: [true, true, true, false]
   right: [false, true, true, true]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3588366) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1752:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3588366) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1752:5:
  assertion `left == right` failed: seed 7 bước 20 End: tập ô
    left: [Some((TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1635593, tv_nsec: 535961122 }, reserved: true }))]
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
  thread 'gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot' (3593308) panicked at crates/macon-engine/src/gpu/targets/tests.rs:443:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot' (3593308) panicked at crates/macon-engine/src/gpu/targets/tests.rs:443:5:
  assertion `left == right` failed
    left: (PoolSlot(2), PoolSlot(1))
   right: (PoolSlot(0), PoolSlot(1))
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3593325) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1847:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3593325) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1847:21:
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
  thread 'gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock' (3597393) panicked at crates/macon-engine/src/gpu/targets/tests.rs:206:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock' (3597393) panicked at crates/macon-engine/src/gpu/targets/tests.rs:206:5:
  assertion `left == right` failed
    left: 1
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3597406) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1895:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3597406) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1895:21:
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
  thread 'gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned' (3598682) panicked at crates/macon-engine/src/gpu/targets/tests.rs:653:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned' (3598682) panicked at crates/macon-engine/src/gpu/targets/tests.rs:653:5:
  assertion `left == right` failed
    left: Dropped
   right: Deferred
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3598695) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1878:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.04s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3598695) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1878:21:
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
  thread 'gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned' (3598868) panicked at crates/macon-engine/src/gpu/targets/tests.rs:894:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned' (3598868) panicked at crates/macon-engine/src/gpu/targets/tests.rs:894:5:
  assertion `left == right` failed
    left: 45
   right: 5
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::frame_lifecycle_matches_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::frame_lifecycle_matches_the_model' (3598881) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2127:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::frame_lifecycle_matches_the_model' (3598881) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2127:13:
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
  thread 'gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest' (3600062) panicked at crates/macon-engine/src/gpu/targets/tests.rs:500:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest' (3600062) panicked at crates/macon-engine/src/gpu/targets/tests.rs:500:5:
  assertion `left == right` failed
    left: Some(Slot { desc: TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(3) }, kind: Viewport, state: Idle { idle: 1, since: Instant { tv_sec: 1635667, tv_nsec: 527300658 }, reserved: true } })
   right: None
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3600075) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1752:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3600075) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1752:5:
  assertion `left == right` failed: seed 8 bước 150 Fit: tập ô
    left: [Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1635671, tv_nsec: 811422050 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1635671, tv_nsec: 811422050 }, reserved: true }))]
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
  thread 'gpu::plan::tests::two_ids_on_one_slot_are_rejected' (3600422) panicked at crates/macon-engine/src/gpu/plan/tests.rs:548:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::two_ids_on_one_slot_are_rejected' (3600422) panicked at crates/macon-engine/src/gpu/plan/tests.rs:548:5:
  assertion `left == right` failed
    left: Ok(TargetId(1))
   right: Err(SlotShared)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3600435) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1119:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3600435) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1119:9:
  assertion `left == right` failed: declare 1
    left: Ok(TargetId(1))
   right: Err(SlotShared)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3600448) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1523:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3600448) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1523:13:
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
  thread 'gpu::plan::tests::two_ids_on_one_slot_are_rejected' (3603203) panicked at crates/macon-engine/src/gpu/plan/tests.rs:568:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::two_ids_on_one_slot_are_rejected' (3603203) panicked at crates/macon-engine/src/gpu/plan/tests.rs:568:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1), (1, 2)], peak_bytes: 256 })
   right: Err(PlanError { kind: ReadWriteSame, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3603332) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3603332) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  assertion `left == right` failed: seed 73: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(2)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: 
    left: Ok(Lifetimes { spans: [(0, 2), (1, 6), (2, 6), (3, 5), (4, 5), (5, 6)], peak_bytes: 8636 })
   right: Err(PlanError { kind: ReadWriteSame, pass: Some(5) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3603403) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3603403) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1558:9:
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
  thread 'gpu::plan::tests::partial_copy_into_a_new_target_leaves_it_unwritten' (3607008) panicked at crates/macon-engine/src/gpu/plan/tests.rs:608:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::partial_copy_into_a_new_target_leaves_it_unwritten' (3607008) panicked at crates/macon-engine/src/gpu/plan/tests.rs:608:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 512 })
   right: Err(PlanError { kind: ReadBeforeWrite, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3607021) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3607021) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1255:9:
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
  thread 'gpu::plan::tests::declare_stops_at_the_last_target_id' (3607647) panicked at crates/macon-engine/src/gpu/plan/tests.rs:644:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::declare_stops_at_the_last_target_id' (3607647) panicked at crates/macon-engine/src/gpu/plan/tests.rs:644:5:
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
  thread 'gpu::targets::tests::s4_pinned_scene_keeps_its_slot_when_the_desc_changes' (3611050) panicked at crates/macon-engine/src/gpu/targets/tests.rs:676:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s4_pinned_scene_keeps_its_slot_when_the_desc_changes' (3611050) panicked at crates/macon-engine/src/gpu/targets/tests.rs:676:5:
  assertion `left == right` failed
    left: Ok(Ready(Acquired { slot: PoolSlot(0), created: true }))
   right: Ok(Deferred { kept: PoolSlot(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3611180) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1868:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3611180) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1868:21:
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
  thread 'gpu::targets::tests::unrepresentable_descs_are_refused' (3613560) panicked at crates/macon-engine/src/gpu/targets/tests.rs:717:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::unrepresentable_descs_are_refused' (3613560) panicked at crates/macon-engine/src/gpu/targets/tests.rs:717:9:
  assertion `left == right` failed
    left: Ok(Acquired { slot: PoolSlot(0), created: true })
   right: Err(TooLarge)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3613573) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1847:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3613573) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1847:21:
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
  thread 'gpu::targets::tests::unrepresentable_descs_are_refused' (3613940) panicked at crates/macon-engine/src/gpu/targets/tests.rs:723:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::unrepresentable_descs_are_refused' (3613940) panicked at crates/macon-engine/src/gpu/targets/tests.rs:723:5:
  assertion `left == right` failed
    left: Ok(Ready(Acquired { slot: PoolSlot(0), created: true }))
   right: Err(TooLarge)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3613953) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1868:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3613953) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1868:21:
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
  thread 'gpu::targets::tests::byte_sums_of_two_large_slots_saturate' (3614399) panicked at crates/macon-engine/src/gpu/targets/tests.rs:779:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 944 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::byte_sums_of_two_large_slots_saturate' (3614399) panicked at crates/macon-engine/src/gpu/targets/tests.rs:779:5:
  assertion `left == right` failed
    left: 0
   right: 18446744073709551615
  ```

Dòng kết luận của lượt: `KIT_STATUS=0`.
