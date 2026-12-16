# WP-RT1 RT1-a: bảng đột biến (7.4)

Bảng đầy đủ cho `WP-RT1.md` mục 7.4 và 10.4: mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay đúng một
lần khớp), lệnh chạy riêng từng oracle dự kiến (`--exact`) và kết quả thật của lượt. Bộ vá là
[`WP-RT1-mutations/run.py`](WP-RT1-mutations/run.py) (danh sách `MUTANTS`; oracle dự kiến ghi trong kit TRƯỚC khi
chạy). 30 đột biến: các mã RT1-a của 7.4 (M-1 đến M-9, M-21, M-22, M-23, M-25, M-26; M-24 là của RT1-b vì đồng hồ của
host nằm ở `context.rs`), thêm M-27 đến M-42 (mỗi luật K và mỗi bước của sổ mà 7.4 không liệt kê: K1, K5–K11, công
thức nợ, đặt trước ở bước 2, thứ tự cắt, thứ tự chọn của `acquire`, đọc đồng hồ ở `fit_to_quota`, pin của `R` khi
thả, phần `R` của nợ, `T_IDLE` ở `fit_to_quota`).

Lượt: home1 `rt1a-mut2-1216` (2026-12-16), cây của commit `d0ba0a8` (nhánh `feat/wp-rt1-a`, checkout sạch trong
worktree tạm ngoài repo). Lệnh (giữ mã thoát của Python):

```sh
bash remote-check.sh <worktree> rt1a-mut2-1216 "python3 changes/WP-RT1-mutations/run.py > mut.log; rc=\$?; cat mut.log; exit \$rc"
```

Lệnh chạy trên home1 là `python3 changes/WP-RT1-mutations/run.py > mut.log; rc=$?; cat mut.log; exit $rc`: mã thoát
của cả lệnh là mã của kit, không phải của `cat`. Kit chạy trong bản sao `~/macon-build/rt1a-mut2-1216` (không có
`.git`; kit không xoá gì, `remote-check` xoá `target`). Mọi oracle là test CPU của binary `lib`: không cần GPU, không
đặt `MACON_REQUIRE_GPU`. Timeout 1.200 s mỗi lần chạy.

Kết quả: `KIT_STATUS=0`, `REMOTE_EXIT=0`; lượt nền 37 oracle đều `PASS`; 30 đột biến, 59 lần chạy oracle dự kiến, cả 59
`KILLED`; 0 `SURVIVED`, 0 `BUILD_ERROR`, 0 `TIMEOUT`, 0 `INFRA_ERROR`, 0 lỗi vá. Cả 59 lần panic tại dòng `assert*!`
của mã test (24 ở `gpu/plan/tests.rs`, 35 ở `gpu/targets/tests.rs`); không có điểm so sánh `panic!` nào được chấp
nhận (kit không có danh sách `COMPARISON_PANICS`). Định nghĩa từng loại: docstring của kit. Self-test của bộ phân
loại và của mọi điểm vá trên cây thật: `python -m unittest discover -s changes/WP-RT1-mutations -p "test_*.py"`.

Lượt trước, `rt1a-mut1-1216` trên cây chưa commit (khác `d0ba0a8` ở một test đơn vị thêm sau,
`target_usage_flags_are_distinct_bits`, không phải oracle), cũng ra `KILLED=59`, `KIT_STATUS=0`.

Đếm theo loại (lần chạy oracle dự kiến trên đột biến): `KILLED` 59.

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

## Lượt nền (cây không đột biến)

| oracle | nhị phân | exit | chạy 1 test | loại | dòng `test result` |
|---|---|---:|---|---|---|
| `gpu::plan::tests::validate_rejects_read_before_write` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_read_write_same` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_load_without_content` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_surface_reads` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_checks_resolve_targets` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_draws_into_non_attachments` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_checks_copies` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_reads_without_sampled_usage` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_unused_transients` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_dead_targets` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_unknown_target` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.05s` |
| `gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.11s` |
| `gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.08s` |
| `gpu::targets::tests::acquire_matches_the_full_key` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::persistent_is_never_lent` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.01s` |
| `gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::idle_entries_expire_after_t_idle` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_idle_first_drops_at_frame_two` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::release_idle_never_frees_pinned_slots` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_idle_two_ages_drops_only_the_older` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s0_end_frame_does_not_read_the_clock` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s2_end_frame_measures_debt_then_settles` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s1_end_frame_reserves_or_drops` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s` |
| `gpu::targets::tests::random_pool_operations_match_the_model` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 1.45s` |
| `gpu::targets::tests::frame_lifecycle_matches_the_model` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.60s` |

## Đột biến

### M-1: K2 tắt: đọc target chưa có nội dung

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if pass.sources().any(|r| !content.has(r)) {
+            if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_read_before_write --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_read_before_write' (3435001) panicked at crates/macon-engine/src/gpu/plan/tests.rs:223:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_read_before_write' (3435001) panicked at crates/macon-engine/src/gpu/plan/tests.rs:223:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 128 })
   right: Err(PlanError { kind: ReadBeforeWrite, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3435014) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1041:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3435014) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1041:9:
  assertion `left == right` failed: seed 9: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(2)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_to:
    left: Err(PlanError { kind: CopyMismatch, pass: Some(4) })
   right: Err(PlanError { kind: ReadBeforeWrite, pass: Some(3) })
  ```

### M-2: K3 tắt: pass đọc chính target nó ghi

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                .any(|r| r == pass.target || Some(r) == pass.resolve_to)
+                .any(|_| false)
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_read_write_same --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_read_write_same' (3435186) panicked at crates/macon-engine/src/gpu/plan/tests.rs:246:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_read_write_same' (3435186) panicked at crates/macon-engine/src/gpu/plan/tests.rs:246:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: ReadBeforeWrite, pass: Some(0) })
   right: Err(PlanError { kind: ReadWriteSame, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3435199) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1318:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3435199) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1318:9:
  assertion `left == right` failed: seed 34: phép phá «đọc chính mình»
    left: Some((ReadBeforeWrite, Some(0)))
   right: Some((ReadWriteSame, Some(0)))
  ```

### M-3: K4 tắt: Load khi chưa có nội dung

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if is_draw && pass.load == Load::Load && !content.has(pass.target) {
+            if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_load_without_content --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_load_without_content' (3435335) panicked at crates/macon-engine/src/gpu/plan/tests.rs:272:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_load_without_content' (3435335) panicked at crates/macon-engine/src/gpu/plan/tests.rs:272:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Err(PlanError { kind: LoadWithoutContent, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene' (3435366) panicked at crates/macon-engine/src/gpu/plan/tests.rs:520:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::partial_and_cached_plans_need_a_valid_scene' (3435366) panicked at crates/macon-engine/src/gpu/plan/tests.rs:520:9:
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
  thread 'gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it' (3435544) panicked at crates/macon-engine/src/gpu/plan/tests.rs:164:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::viewport_passes_precede_the_root_and_live_until_it' (3435544) panicked at crates/macon-engine/src/gpu/plan/tests.rs:164:5:
  assertion `left == right` failed
    left: Some((0, 0))
   right: Some((0, 2))
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are' (3435557) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1144:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::scene_plans_are_valid_exactly_when_their_inputs_are' (3435557) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1144:9:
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
  thread 'gpu::targets::tests::acquire_matches_the_full_key' (3435713) panicked at crates/macon-engine/src/gpu/targets/tests.rs:394:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::acquire_matches_the_full_key' (3435713) panicked at crates/macon-engine/src/gpu/targets/tests.rs:394:5:
  assertion `left == right` failed
    left: [false, true, true]
   right: [true, true, false]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3435726) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1623:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3435726) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1623:21:
  assertion `left == right` failed: seed 0 bước 19 Acquire(TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport)
    left: (2, false)
   right: (3, true)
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
  thread 'gpu::targets::tests::persistent_is_never_lent' (3435861) panicked at crates/macon-engine/src/gpu/targets/tests.rs:559:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::persistent_is_never_lent' (3435861) panicked at crates/macon-engine/src/gpu/targets/tests.rs:559:5:
  assertion failed: got.created
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::persistent_is_never_lent ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3435874) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1623:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3435874) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1623:21:
  assertion `left == right` failed: seed 2 bước 6 Acquire(TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport)
    left: (1, false)
   right: (3, true)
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
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (3436044) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1309:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (3436044) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1309:9:
  assertion `left == right` failed: adr, hạn mức đủ: cài đặt
    left: [1, 2, 60, 60, 60, 1, 20, 15]
   right: [1, 2, 3, 60, 60, 1, 1, 15]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle' (3436057) panicked at crates/macon-engine/src/gpu/targets/tests.rs:437:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s3_unused_slot_ages_keeps_since_and_drops_after_n_idle' (3436057) panicked at crates/macon-engine/src/gpu/targets/tests.rs:437:9:
  assertion `left == right` failed
    left: None
   right: Some(Idle { idle: 2, since: Instant { tv_sec: 1632319, tv_nsec: 222679510 }, reserved: true })
  ```

### M-8: T_IDLE ở end_frame: tuổi không bao giờ hết hạn

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if idle > self.policy.n_idle || age >= self.policy.t_idle {
+            if idle > self.policy.n_idle || false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::idle_entries_expire_after_t_idle --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::idle_entries_expire_after_t_idle' (3436195) panicked at crates/macon-engine/src/gpu/targets/tests.rs:452:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::idle_entries_expire_after_t_idle' (3436195) panicked at crates/macon-engine/src/gpu/targets/tests.rs:452:5:
  assertion `left == right` failed
    left: 1
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::t_idle_first_drops_at_frame_two --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (3436208) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1336:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (3436208) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1336:9:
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
  thread 'gpu::targets::tests::release_idle_never_frees_pinned_slots' (3436384) panicked at crates/macon-engine/src/gpu/targets/tests.rs:643:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::release_idle_never_frees_pinned_slots' (3436384) panicked at crates/macon-engine/src/gpu/targets/tests.rs:643:5:
  assertion `left == right` failed
    left: None
   right: Some(InUse { reserved: true })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3436397) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1681:25:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3436397) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1681:25:
  seed 0 bước 90 ReleaseIdle: P-9 release_idle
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
  thread 'gpu::targets::tests::t_idle_two_ages_drops_only_the_older' (3436551) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1381:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_two_ages_drops_only_the_older' (3436551) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1381:9:
  assertion `left == right` failed
    left: 2
   right: 1
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3436564) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1699:29:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.08s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3436564) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1699:29:
  seed 84 bước 33 End: P-4 tuổi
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
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (3436736) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1336:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_first_drops_at_frame_two' (3436736) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1336:9:
  assertion `left == right` failed
    left: (1, 1600, 1, 1)
   right: (0, 0, 2, 1)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3436749) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1532:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3436749) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1532:5:
  assertion `left == right` failed: seed 0 bước 30 End: tập ô
    left: [Some((TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, Idle { idle: 2, since: Instant { tv_sec: 1632375, tv_nsec: 964065717 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(3) }, Scene, Idle { idle: 1, since: Instant { tv_sec: 1632375, tv_nsec: 964065717 }, reserved: true }))]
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
  thread 'gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds' (3436906) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1408:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_idle_reuse_keeps_a_slot_used_for_five_seconds' (3436906) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1408:9:
  assertion `left == right` failed
    left: 2
   right: 1
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3436919) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1699:29:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3436919) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1699:29:
  seed 1 bước 41 End: P-4 tuổi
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
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (3437073) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1309:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::table_c_matches_the_plan_in_the_model_and_the_book' (3437073) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1309:9:
  assertion `left == right` failed: adr, hạn mức đủ: cài đặt
    left: [1, 2, 60, 60, 60, 1, 20, 15]
   right: [1, 2, 3, 60, 60, 1, 1, 15]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3437086) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1532:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3437086) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1532:5:
  assertion `left == right` failed: seed 0 bước 17 End: tập ô
    left: [Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(3) }, Scene, Idle { idle: 1, since: Instant { tv_sec: 1632399, tv_nsec: 417131822 }, reserved: true })), Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1632399, tv_nsec: 417131822 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1632399, tv_nsec: 417131822 }, reserved: true }))]
   right: [Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(3) }, Scene, Idle { idle: 0, since: Instant { tv_sec: 1632399, tv_nsec: 417131822 }, reserved: true })), Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1632399, tv_nsec: 417131822 }, reserved: true })), Some((TargetDesc { size: (20, 20), format: Output, samples: 4, usage: TargetUsage(1) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1632399, tv_nsec: 417131822 }, reserved: true }))]
  ```

### M-26: end_frame đọc đồng hồ cả khi không có ô tạm

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.has_transient() {
+        if true {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots' (3437239) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1421:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::t_no_clock_reads_nothing_without_transient_slots' (3437239) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1421:13:
  assertion `left == right` failed
    left: (0, 1)
   right: (0, 0)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s0_end_frame_does_not_read_the_clock --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s0_end_frame_does_not_read_the_clock' (3437252) panicked at crates/macon-engine/src/gpu/targets/tests.rs:175:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s0_end_frame_does_not_read_the_clock' (3437252) panicked at crates/macon-engine/src/gpu/targets/tests.rs:175:5:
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
  thread 'gpu::plan::tests::validate_rejects_surface_reads' (3437389) panicked at crates/macon-engine/src/gpu/plan/tests.rs:308:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_surface_reads' (3437389) panicked at crates/macon-engine/src/gpu/plan/tests.rs:308:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: ReadWriteSame, pass: Some(1) })
   right: Err(PlanError { kind: SurfaceRead, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3437402) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1318:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3437402) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1318:9:
  assertion `left == right` failed: seed 5: phép phá «Surface thành nguồn»
    left: Some((ReadWriteSame, Some(12)))
   right: Some((SurfaceRead, Some(12)))
  ```

### M-28: K6 tắt: resolve sai vẫn qua

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    return fail(PlanErrorKind::ResolveMismatch);
+                    let _ = ok;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_checks_resolve_targets --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_checks_resolve_targets' (3437573) panicked at crates/macon-engine/src/gpu/plan/tests.rs:329:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_checks_resolve_targets' (3437573) panicked at crates/macon-engine/src/gpu/plan/tests.rs:329:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Err(PlanError { kind: ResolveMismatch, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3437588) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1318:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3437588) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1318:9:
  assertion `left == right` failed: seed 4: phép phá «resolve_to với 1 mẫu»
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
  thread 'gpu::plan::tests::validate_rejects_draws_into_non_attachments' (3437745) panicked at crates/macon-engine/src/gpu/plan/tests.rs:375:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_draws_into_non_attachments' (3437745) panicked at crates/macon-engine/src/gpu/plan/tests.rs:375:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Err(PlanError { kind: AttachmentMismatch, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3437758) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1041:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3437758) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1041:9:
  assertion `left == right` failed: seed 334: FramePlan { passes: [PassDesc { target: Transient(TargetId(4)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: Some(Surface), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [Persistent(Scene)], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Load, store: Store, resolve_to: Some(Transient(TargetId(2))), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [Transient(TargetId(3)), Transient(TargetId(0)), Persistent(Scene)], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { 
    left: Err(PlanError { kind: ReadBeforeWrite, pass: Some(1) })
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
  thread 'gpu::plan::tests::validate_checks_copies' (3437931) panicked at crates/macon-engine/src/gpu/plan/tests.rs:399:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_checks_copies' (3437931) panicked at crates/macon-engine/src/gpu/plan/tests.rs:399:5:
  assertion `left == right` failed
    left: None
   right: Some(CopyMismatch)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3437944) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1318:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3437944) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1318:9:
  assertion `left == right` failed: seed 44: phép phá «Copy thiếu usage»
    left: None
   right: Some((CopyMismatch, Some(9)))
  ```

### M-31: K9 tắt: lấy mẫu target thiếu SAMPLED

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                return fail(PlanErrorKind::NotSampled);
+                let _ = is_draw;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_reads_without_sampled_usage --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_reads_without_sampled_usage' (3438099) panicked at crates/macon-engine/src/gpu/plan/tests.rs:448:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_reads_without_sampled_usage' (3438099) panicked at crates/macon-engine/src/gpu/plan/tests.rs:448:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 128 })
   right: Err(PlanError { kind: NotSampled, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3438112) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1041:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3438112) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1041:9:
  assertion `left == right` failed: seed 146: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(2)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to:
    left: Ok(Lifetimes { spans: [(0, 3), (1, 4), (2, 4), (3, 5), (4, 5)], peak_bytes: 24636 })
   right: Err(PlanError { kind: NotSampled, pass: Some(5) })
  ```

### M-32: K10 chỉ đòi được ghi, không đòi được đọc

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if (0..n).any(|id| !written[id] || !read[id]) {
+        if (0..n).any(|id| !written[id]) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_unused_transients --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_unused_transients' (3438264) panicked at crates/macon-engine/src/gpu/plan/tests.rs:469:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_unused_transients' (3438264) panicked at crates/macon-engine/src/gpu/plan/tests.rs:469:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 0)], peak_bytes: 128 })
   right: Err(PlanError { kind: UnusedTransient, pass: None })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3438277) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1041:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3438277) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1041:9:
  assertion `left == right` failed: seed 550: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }], transients: [TransientDecl { desc: TargetDesc { size: (64, 32), format: Output, samples: 1, usage: Tar
    left: Ok(Lifetimes { spans: [(0, 0), (1, 1)], peak_bytes: 8192 })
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
  thread 'gpu::plan::tests::validate_rejects_dead_targets' (3438434) panicked at crates/macon-engine/src/gpu/plan/tests.rs:489:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_dead_targets' (3438434) panicked at crates/macon-engine/src/gpu/plan/tests.rs:489:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 128 })
   right: Err(PlanError { kind: DeadTarget, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3438466) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1318:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::broken_scene_plans_are_rejected_with_the_right_rule' (3438466) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1318:9:
  assertion `left == right` failed: seed 107: phép phá «ô chết»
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
  thread 'gpu::plan::tests::validate_rejects_unknown_target' (3438601) panicked at crates/macon-engine/src/gpu/plan/tests.rs:206:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_unknown_target' (3438601) panicked at crates/macon-engine/src/gpu/plan/tests.rs:206:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: DeadTarget, pass: Some(0) })
   right: Err(PlanError { kind: UnknownTarget, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3438614) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1041:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (3438614) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1041:9:
  assertion `left == right` failed: seed 7: FramePlan { passes: [PassDesc { target: Transient(TargetId(6)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_to: Some(Transient(TargetId(2))), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [Transient(TargetId(1)), Transient(TargetId(3))], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Persistent(Scene), load: Load, store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [Persistent(Scene), Surface, Persistent(Scene)], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { targe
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
  thread 'gpu::targets::tests::s2_end_frame_measures_debt_then_settles' (3438789) panicked at crates/macon-engine/src/gpu/targets/tests.rs:348:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s2_end_frame_measures_debt_then_settles' (3438789) panicked at crates/macon-engine/src/gpu/targets/tests.rs:348:5:
  assertion `left == right` failed
    left: 1600
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3438802) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1690:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3438802) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1690:21:
  assertion `left == right` failed: seed 0 bước 113 End: nợ, P-11
    left: (7680, 1)
   right: (6080, 1)
  ```

### M-36: bước 2 giữ ô mà không đặt trước ở sổ

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                (Some(memory), false) => memory.try_reserve(slot.desc.bytes()).then_some(true),
+                (Some(_), false) => Some(true),
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s1_end_frame_reserves_or_drops --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s1_end_frame_reserves_or_drops' (3438940) panicked at crates/macon-engine/src/gpu/targets/tests.rs:241:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s1_end_frame_reserves_or_drops' (3438940) panicked at crates/macon-engine/src/gpu/targets/tests.rs:241:5:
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
  thread 'gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot' (3439113) panicked at crates/macon-engine/src/gpu/targets/tests.rs:491:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s3_trim_drops_most_idle_then_highest_slot' (3439113) panicked at crates/macon-engine/src/gpu/targets/tests.rs:491:5:
  assertion `left == right` failed
    left: [true, true, true, false]
   right: [false, true, true, true]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3439126) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1532:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3439126) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1532:5:
  assertion `left == right` failed: seed 12 bước 63 End: tập ô
    left: [Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, Idle { idle: 1, since: Instant { tv_sec: 1632556, tv_nsec: 835759052 }, reserved: true })), Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(3) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1632556, tv_nsec: 835759052 }, reserved: true }))]
   right: [Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(3) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1632556, tv_nsec: 835759052 }, reserved: true })), Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(3) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1632556, tv_nsec: 835759052 }, reserved: true }))]
  ```

### M-38: acquire chọn idle lớn nhất, chỉ số lớn nhất

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            .min();
+            .max();
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot' (3439282) panicked at crates/macon-engine/src/gpu/targets/tests.rs:408:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::acquire_prefers_the_least_idle_then_the_lowest_slot' (3439282) panicked at crates/macon-engine/src/gpu/targets/tests.rs:408:5:
  assertion `left == right` failed
    left: (PoolSlot(2), PoolSlot(1))
   right: (PoolSlot(0), PoolSlot(1))
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3439295) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1623:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3439295) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1623:21:
  assertion `left == right` failed: seed 3 bước 110 Acquire(TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport)
    left: (4, false)
   right: (1, false)
  ```

### M-39: fit_to_quota đọc đồng hồ cả khi không có ô Idle

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if has_idle {
+        if true {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock' (3439449) panicked at crates/macon-engine/src/gpu/targets/tests.rs:187:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.02s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s0_fit_to_quota_does_not_read_the_clock' (3439449) panicked at crates/macon-engine/src/gpu/targets/tests.rs:187:5:
  assertion `left == right` failed
    left: 1
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3439462) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1662:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3439462) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1662:21:
  assertion `left == right` failed: seed 0 bước 11 Fit: P-11
    left: 1
   right: 0
  ```

### M-40: drop_persistent bỏ qua pin của R

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if owner == TargetOwner::Scene && pins.scene() {
+        if false {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned' (3439636) panicked at crates/macon-engine/src/gpu/targets/tests.rs:615:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s4_drop_persistent_is_deferred_while_pinned' (3439636) panicked at crates/macon-engine/src/gpu/targets/tests.rs:615:5:
  assertion `left == right` failed
    left: Dropped
   right: Deferred
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3439649) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1645:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3439649) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1645:21:
  assertion `left == right` failed: seed 2 bước 122 DropPersistent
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
  thread 'gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned' (3439782) panicked at crates/macon-engine/src/gpu/targets/tests.rs:715:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::pinned_over_quota_adds_the_scene_part_only_when_pinned' (3439782) panicked at crates/macon-engine/src/gpu/targets/tests.rs:715:5:
  assertion `left == right` failed
    left: 45
   right: 5
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::frame_lifecycle_matches_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::frame_lifecycle_matches_the_model' (3439797) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1881:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::frame_lifecycle_matches_the_model' (3439797) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1881:13:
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
  thread 'gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest' (3439967) panicked at crates/macon-engine/src/gpu/targets/tests.rs:464:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::s3_fit_to_quota_drops_expired_slots_without_aging_the_rest' (3439967) panicked at crates/macon-engine/src/gpu/targets/tests.rs:464:5:
  assertion `left == right` failed
    left: Some(Slot { desc: TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(3) }, kind: Viewport, state: Idle { idle: 1, since: Instant { tv_sec: 1632618, tv_nsec: 916775612 }, reserved: true } })
   right: None
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3439980) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1532:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 937 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (3439980) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1532:5:
  assertion `left == right` failed: seed 4 bước 35 Fit: tập ô
    left: [Some((TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(3) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1632620, tv_nsec: 275216668 }, reserved: false })), Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Scene, Idle { idle: 0, since: Instant { tv_sec: 1632620, tv_nsec: 275216668 }, reserved: false })), Some((TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(3) }, Viewport, Idle { idle: 0, since: Instant { tv_sec: 1632620, tv_nsec: 275216668 }, reserved: false })), Some((TargetDesc { si
   right: [None, None, None, None, None, Some((TargetDesc { size: (24, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Scene, Persistent)), None, Some((TargetDesc { size: (20, 20), format: Output, samples: 1, usage: TargetUsage(7) }, Viewport, InUse { reserved: false }))]
  ```

Dòng kết luận của lượt: `KIT_STATUS=0`.
