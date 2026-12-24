# WP-IMG i4: bảng đột biến Rust (issue #377)

Đột biến của `WP-IMG.md` mục 7: 20 đột biến khung, 6 đột biến gộp lượt, 4 đột biến lấy mẫu của
[`WP-IMG-model/model.py`](WP-IMG-model/model.py), và bốn đột biến thêm. Bộ vá là
[`WP-IMG-mutations/run.py`](WP-IMG-mutations/run.py): mỗi đột biến ghi tệp, chuỗi cũ và mới (thay đúng một lần khớp). Test
chạy: `cargo test -p macon-engine --lib --test image` lọc theo `image`, `damage`, `texture`, `batch`, `layer_bounds`,
`nearest`, `atlas`, với `MACON_REQUIRE_GPU=1`.

## Kết quả (2026-12-24, home1, llvmpipe)

- Lượt 1 (cây `97646ca5` cùng kit): 31 `KILLED`, `budget_no_drop` sống, `late_create_known` không biên dịch.
- Hai lỗi của kit ở lượt 1: `late_create_known` bỏ khối `if` mà để lại `#[cfg(test)]`; `extra_viewport_box` đỏ sai lý do
  (hộp còn lại từ khung trước, và bộ đếm hình học của mức `Off`). Đã sửa kit.
- Thêm hai test trong `offscreen/image_tests.rs`, rồi chạy lại ba đột biến trên (lượt nền xanh, 258 + 6 test): cả ba `KILLED`.

`budget_no_drop` là lỗ thật: ảnh bị bỏ vì ngân sách không làm hỏng toàn khung mà không test nào thấy.
`image_dropped_for_budget_is_followed_by_a_full_redraw` bắt nó.

`extra_viewport_box` (bản đã sửa) chỉ bị bắt bởi test mới `texture_change_damages_only_the_places_that_use_it`.

## Bảng

"Test bắt" nêu một test đại diện; log còn có test khác.

| Đột biến | Mã bị đổi | Test bắt |
|---|---|---|
| `no_settle` | `draw_frame` không lấy damage của kho | `window_gpu_settles_textures_before_it_builds` |
| `no_settle_anywhere` (biến thể thêm) | `take_texture_damage` không phân giải | `window_attempt_settles_then_takes_damage` |
| `dirty_lost` | lần thử mới xoá dấu của lần thử lỗi | `texture_change_survives_a_failed_attempt` |
| `viewport_own_box` | ảnh trong viewport ghi hộp của chính nó | `texture_damage_matches_the_contract` |
| `reuse_forgets` | nhánh dùng lại không ghi ảnh | `texture_update_redraws_an_unchanged_list` |
| `failed_silent` | `Failed` không ghi damage | `failure_bumps_the_revision_and_keeps_the_creation_bytes` |
| `destroy_silent` | huỷ không ghi damage | `texture_damage_matches_the_contract` |
| `ready_damages` | `Ready` ghi damage | `texture_damage_matches_the_contract` |
| `dead_over_budget` | ảnh chết cộng `over_budget` | `image_draw_matrix_matches_the_contract` |
| `dead_is_drop` | `images_skipped` vào `drop_mark` | `texture_damage_matches_the_contract` |
| `empty_source_silent` | vùng nguồn rỗng không đếm | `image_draw_matrix_matches_the_contract` |
| `draw_failed` | texture `Failed` vẫn vẽ được | `image_draw_matrix_matches_the_contract` |
| `hidden_counted` | ảnh không nhìn thấy bị đếm | `image_draw_matrix_matches_the_contract` |
| `redraw_counts_twice` | lần vẽ lại giữ số đếm lần trước | `atlas_redraw_counts_skipped_images_once` |
| `budget_no_drop` | bỏ vì ngân sách không vào `drop_mark` | `image_dropped_for_budget_is_followed_by_a_full_redraw` |
| `pending_skipped` | `Pending` không vẽ được | `image_draw_matrix_matches_the_contract` |
| `create_failure_lost` | lần tạo hỏng coi là thành công | `every_creation_result_settles_once_with_exact_accounting` |
| `late_create_known` | bỏ seam `withheld` (kết quả tới muộn) | `texture_damage_matches_the_contract` |
| `extra_viewport_box` | damage thêm hộp viewport khi có texture đổi | `texture_change_damages_only_the_places_that_use_it` |
| `ignore_texture` | gộp bỏ qua texture | `image_batches_merge_only_equal_neighbours` |
| `ignore_sampling` | gộp bỏ qua cách lấy mẫu | `image_batches_merge_only_equal_neighbours` |
| `ignore_scissor` | gộp ảnh bỏ qua scissor | `image_batches_merge_only_equal_neighbours` |
| `merge_across` | gộp với lượt không liền trước | `image_batches_merge_only_equal_neighbours` |
| `merge_viewports` | gộp các viewport | `viewports_are_never_merged_into_one_batch` |
| `no_merge` | không gộp | `image_batch_count_follows_texture_runs` |
| `no_bias` | `Nearest` không có độ dời | `nearest_bias_is_one_part_in_256` |
| `cut_keeps_start` | quad cắt giữ texel đầu | `cutting_the_image_quad_keeps_its_texels` |
| `cut_rounds_start` | làm tròn texel đầu | `cutting_the_image_quad_keeps_its_texels` (chỉ test này) |
| `cut_shifts_step` | cắt làm đổi bước | `image_texel_coordinates_match_exact_arithmetic` |
| bỏ kẹp nửa texel | shader không `clamp` | `atlas_sprites_never_leak_into_each_other` |
| nội suy UV từ đỉnh | shader dùng varying | `image_fragment_reads_no_interpolated_varying` |
| nhân alpha hai lần | shader nhân `rgb * a` | `image_pixels_match_the_cpu_reference` |
| đảo hai sampler | `ImageState::sampler` | `image_pixels_match_the_cpu_reference` |

## Không chạy

`shown_needs_profiler` và `shown_accumulates` (2 trong 20 đột biến khung): cả hai đổi tập "ảnh đã vẽ ở khung gần nhất" dùng
để xin khung khi ảnh hỏng (R1). R1 thuộc bước i5 và chưa có mã (I29–I31 cũng chưa có), nên không có gì để đột biến.
**Đề xuất, chưa duyệt:** i5 phải chạy hai đột biến này khi giao R1.

## Giới hạn

- Một adapter: llvmpipe trên home1. Mục 7 lưu ý đột biến nội suy UV có thể chỉ lộ khác đi trên WARP; ở đây nó bị bắt bởi test
  đọc mã shader và `image_msaa_equals_one_sample`, chưa chạy trên WARP.
- `late_create_known` đổi seam của test, không đổi mã sản phẩm: trên native kết quả GPU không tới muộn.
- Chạy lại: `python3 changes/WP-IMG-mutations/run.py [tên ...]` trên máy có adapter.
