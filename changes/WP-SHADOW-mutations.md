# WP-SHADOW SHADOW-b: bảng đột biến (4.5)

Bảng đầy đủ cho `WP-SHADOW.md` mục 4.5 và 11: mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay đúng một
lần khớp), lệnh chạy riêng từng oracle dự kiến (`--exact`) và kết quả thật của lượt. Bộ vá là
[`WP-SHADOW-mutations/run.py`](WP-SHADOW-mutations/run.py) (danh sách `MUTANTS`; oracle dự kiến ghi trong kit TRƯỚC
khi chạy). 23 đột biến: H1 đến H19 của kế hoạch (H16 tách hai: H16a `effects_skipped`, H16b bộ đếm lùi
`budget_fallbacks`), thêm H20, H21 (cận kẹp tham số và cận miền hình, để thấy test ngẫu nhiên bắt được miền số) và
H22 (GPU bỏ bóng tín hiệu thấp: bóng alpha `< 0,1` coi như trong suốt; Codex shadowb-r1 ý 5).

Lượt: home1 `shbfix1-mut1-1216` (2026-12-16), cây `7e9fe2b` của nhánh `feat/wp-shadow-b` cộng kit có H22 (commit sau
đó thành `a8748fe`, không đổi mã engine) và `examples/fx_gallery.rs` chưa commit (ví dụ, không thuộc binary `lib`).
Lệnh (giữ mã thoát của Python, Codex shadowb-r1 ý 3):

```sh
bash remote-check.sh <worktree> shbfix1-mut1-1216 "python3 changes/WP-SHADOW-mutations/run.py > mut.log 2>&1; rc=\$?; cat mut.log; echo KIT_EXIT=\$rc; exit \$rc"
```

Lệnh chạy trên home1 (sau khi shell cục bộ bỏ dấu `\`) là `python3 changes/WP-SHADOW-mutations/run.py > mut.log
2>&1; rc=$?; cat mut.log; echo KIT_EXIT=$rc; exit $rc`: mã thoát của cả lệnh là mã của kit, không phải của `cat`. Kit chạy
trong bản sao `~/macon-build/shbfix1-mut1-1216` (ngoài repo, không có `.git`; kit không xoá gì, `remote-check` xoá
`target`), adapter llvmpipe, `MACON_REQUIRE_GPU=1`, timeout 1.200 s mỗi lần chạy.

Kết quả: `KIT_STATUS=0`, `KIT_EXIT=0`, `REMOTE_EXIT=0`; lượt nền 18 oracle đều `PASS`; 23 đột biến, 48 lần chạy
oracle dự kiến, cả 48 `KILLED`; 0 `SURVIVED`, 0 `BUILD_ERROR`, 0 `TIMEOUT`, 0 `INFRA_ERROR`, 0 lỗi vá. 38 lần panic
tại dòng `assert*!` của mã test (17 `offscreen/shadow_random_tests.rs`, 11 `gpu/shadow/tests.rs`, 8
`offscreen/shadow_tests.rs`, 1 `mod tests` của `gpu/pipeline.rs`, 1 `mod tests` của `graphics/effect.rs`); 10 lần panic
tại điểm so sánh có trong danh sách `COMPARISON_PANICS` (9 lần `shadow_ref::assert_matches_reference` dòng 1205, thông
báo "lệch N/255 > dung sai M/255 tại ..."; 1 lần `check_case` của `gpu/shadow/tests.rs` dòng 1871, `plan_shadow` khác
oracle). H22 đỏ ở test ngẫu nhiên (assert cuối `failed.is_empty()`, lệch tới 94/255). Định nghĩa từng loại: docstring
của kit.

Bộ phân loại (Codex shadowb-r1 ý 2): `KILLED` chỉ khi luồng test panic tại một macro assert thật trong mã test, hoặc tại
một điểm `panic!` so sánh có tên trong `COMPARISON_PANICS` (tệp, hàm, chữ của thông báo). Lỗi dựng GPU (`NoAdapter`,
`Device`) là `INFRA_ERROR` ở bất kỳ đâu; `panic!` khác của tệp test (ví dụ nhánh `Err(e) => panic!("{e}")` của
`renderer()`, trước đây bị tính `KILLED`), `unwrap`/`expect` và assert ngoài mã test cũng là `INFRA_ERROR`. Self-test
không cần GPU: `python -m unittest discover -s changes/WP-SHADOW-mutations -p "test_*.py"` (cây giả cho từng nhánh và
kiểm các điểm của danh sách trên mã thật).

Các lượt trước: `shb-mut1-1216` (37 `KILLED`, 10 `INFRA_ERROR`, `KIT_STATUS=1`: 10 lần test đỏ thật qua `panic!` của
hàm so sánh mà bộ phân loại chép từ WP-GRAD chỉ nhận dòng chứa `assert`); `shb-mut2-1216` (22 đột biến, 47 `KILLED`,
`KIT_STATUS=0`, bộ phân loại rộng: mọi `panic!(` trong tệp test; lệnh khi đó `...; cat mut.log` trả mã của `cat`, nên
`REMOTE_EXIT=0` của lượt đó không xác nhận mã của kit, chỉ dòng `KIT_STATUS=0` trong log). Bảng dưới là lượt
`shbfix1-mut1-1216`, không sửa tay phán quyết nào.

Phần dưới đây sinh bằng `python3 changes/WP-SHADOW-mutations/run.py --report <log của lượt>`, không sửa tay. Chi
tiết mỗi lần chạy là các dòng kit giữ lại từ đầu ra cargo (`MEASURED`, `panicked`, `test result`, `error`; kit
cắt dòng dài ở 400 ký tự) và dòng panic của luồng test cùng tối đa ba dòng thông báo sau nó.

Đếm theo loại (lần chạy oracle dự kiến trên đột biến): `KILLED` 48.

## Lượt nền (cây không đột biến)

| oracle | nhị phân | exit | chạy 1 test | loại | dòng `test result` |
|---|---|---:|---|---|---|
| `gpu::shadow::tests::skip_conditions_follow_the_adr` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `gpu::shadow::tests::effect_chain_bounds_by_hand` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.48s` |
| `gpu::shadow::tests::codex_r2_extreme_offsets_draw_the_clamped_shadow` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `gpu::shadow::tests::out_of_domain_inputs_follow_the_table` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.14s` |
| `graphics::effect::tests::css_halves_the_blur_and_matches_new` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `gpu::pipeline::tests::shadow_fragment_reads_no_interpolated_varying` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `offscreen::shadow_tests::sharp_rect_outer_shadow_matches_the_closed_form` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.42s` |
| `offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 2.24s` |
| `offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.66s` |
| `offscreen::shadow_tests::inner_shadow_matches_the_reference` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 1.69s` |
| `offscreen::shadow_tests::x11_sharp_shadows_and_skips` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.21s` |
| `offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.64s` |
| `offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.21s` |
| `offscreen::shadow_tests::shadow_changes_are_damaged_and_r_matches_direct` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.43s` |
| `offscreen::shadow_tests::large_shapes_at_the_domain_edge_match_the_reference` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.32s` |
| `offscreen::shadow_random_tests::random_shadows_match_the_reference` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.10s` |

Các dòng `MEASURED` của lượt nền:

```
MEASURED bounds: 195804 pixel ngoài biên, bóng lớn nhất 0.202/255
MEASURED out-of-domain: 12000 ca, {"bỏ Empty": 852, "bỏ OutOfDomain": 5753, "bỏ Transparent": 129, "vẽ cắt qua": 2926, "vẽ hình ngoài mọi đích": 449, "vẽ lỗ rỗng": 896, "vẽ phủ kín": 103, "vẽ xa vùng vẽ": 892}; đã vẽ 5266 (chạm kẹp 1704); mã hoá f32 lệch lưới tối đa 1.953e-3 px (một số), 3.875e-3 px (biên); pixel: bão hoà 1 2617, bão hoà 0 22653, chính xác 6326, không biết 0; lệch lớn nhất 0.026/2
MEASURED sharp outer σ 48 dp scale 1: 1/255
MEASURED sharp outer σ 48 dp scale 1.25: 1/255
MEASURED sharp outer σ 48 dp scale 1.5: 1/255
MEASURED sharp outer σ 48 dp scale 2: 1/255
MEASURED sharp outer tối đa: 1/255
MEASURED rounded outer r 14 σ 48 dp scale 1: 1/255
MEASURED rounded outer r 14 σ 48 dp scale 1.25: 1/255
MEASURED rounded outer r 14 σ 48 dp scale 1.5: 1/255
MEASURED rounded outer r 14 σ 48 dp scale 2: 1/255
MEASURED rounded outer tối đa: 1/255
MEASURED outer variant r 10 Point { x: -7.0, y: -3.0 } σ 8 spread 0 scale 1: 1/255
MEASURED outer variant r 10 Point { x: -7.0, y: -3.0 } σ 8 spread 0 scale 1.25: 1/255
MEASURED outer variant r 10 Point { x: -7.0, y: -3.0 } σ 8 spread 0 scale 1.5: 1/255
MEASURED outer variant r 10 Point { x: -7.0, y: -3.0 } σ 8 spread 0 scale 2: 1/255
MEASURED outer variants tối đa: 1/255
MEASURED inner σ 48 spread -2 border 1 scale 1: 1/255
MEASURED inner σ 48 spread -2 border 1 scale 1.25: 1/255
MEASURED inner σ 48 spread -2 border 1 scale 1.5: 1/255
MEASURED inner σ 48 spread -2 border 1 scale 2: 1/255
MEASURED inner tối đa: 1/255
MEASURED x11 visible 0: 1/255
MEASURED x11 visible 1: 1/255
MEASURED x11 visible 2: 0/255
MEASURED (5) bo góc σ 0.25 trong false: 1/255
MEASURED (5) bo góc σ 0.25 trong true: 1/255
MEASURED (5) bo góc σ 1 trong false: 1/255
MEASURED (5) bo góc σ 1 trong true: 1/255
MEASURED hình lớn ở cận miền: tối đa 1/255
MEASURED random shadows scale 1.5x nền đục: mô hình 162000 px, lệch tối đa 2/255 (ca sắc 1/255, ca bo góc 2/255), phân bố {0:130765 1:31216 2:19}; CPU-REF 471744 px, lệch tối đa 2/255 (ca sắc 1/255, ca bo góc 2/255), phân bố {0:386981 1:84742 2:21}
MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 3/255 (ca sắc 3/255, ca bo góc 3/255), phân bố {0:117554 1:43680 2:763 3:3}; CPU-REF 471744 px, lệch tối đa 3/255 (ca sắc 3/255, ca bo góc 3/255), phân bố {0:342635 1:127048 2:2044 3:17}
MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 2/255 (ca sắc 1/255, ca bo góc 2/255), phân bố {0:229713 1:58224 2:63}; CPU-REF 778752 px, lệch tối đa 2/255 (ca sắc 1/255, ca bo góc 2/255), phân bố {0:641839 1:136778 2:135}
MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 3/255 (ca sắc 2/255, ca bo góc 3/255), phân bố {0:205791 1:80208 2:1977 3:24}; CPU-REF 778752 px, lệch tối đa 3/255 (ca sắc 2/255, ca bo góc 3/255), phân bố {0:551403 1:222273 2:5041 3:35}
MEASURED random shadows: seed 0x5eed00195ad0b002, 2000 ca (mỗi ca có pixel được so với tín hiệu bóng > 2 × dung sai: ít nhất 1 pixel mỗi ca, dư tối thiểu 1/255; 778 ca sinh lại: 8 vì ngoài miền, 770 vì tín hiệu yếu, 0 vì không bóng nào chắc chắn có instance), 634500 pixel so với mô hình (248712 có tín hiệu mạnh), 1385 ca / 1757952 pixel so với CPU-REF (615 ca ngoài khoảng σ, 0 ca CPU-REF từ chối),
```

## Đột biến

### H1: erf: bỏ hệ số 1/√2 (Φ sai thang)

Tệp `crates/macon-engine/src/gpu/shadow.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let x = min(abs(z), SHADOW_PHI_LIMIT) * 0.70710678;
+    let x = min(abs(z), SHADOW_PHI_LIMIT);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::sharp_rect_outer_shadow_matches_the_closed_form --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED sharp outer σ 0.5 dp scale 1: 2/255
  thread 'offscreen::shadow_tests::sharp_rect_outer_shadow_matches_the_closed_form' (2876269) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::sharp_rect_outer_shadow_matches_the_closed_form' (2876269) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 7/255 > dung sai 3/255 tại (21, 42) kênh 2: thật 126, kỳ vọng 133; 32 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::sharp_rect_outer_shadow_matches_the_closed_form ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 61/255 (ca sắc 51/255, ca bo góc 61/255), phân bố {0:84741 1:35138 2:6480 3:5311 4:4180 5:3261 6:2687 7:2398 8:2183 >=9:15621}; CPU-REF 471744 px, lệch tối đa 61/255 (ca sắc 52/255, ca bo góc 61/255), phân bố {0:259475 1:100638 2:15338 3:12145 4:10459 5:8514 6:7465 7:6701 8:6323 >=9:44686}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 37/255 (ca sắc 18/255, ca bo góc 37/255), phân bố {0:178305 1:60058 2:17537 3:9916 4:6776 5:4473 6:2782 7:1842 8:1246 >=9:5065}; CPU-REF 778752 px, lệch tối đa 37/255 (ca sắc 19/255, ca bo góc 37/255), phân bố {0:529701 1:137797 2:38138 3:24486 4:15022 5:9173 6:6339 7:4064 8:2514 >=9:11518}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 57/255 (ca sắc 43/255, ca bo góc 57/255), phân bố {0:145637 1:67230 2:11696 3:9471 4:7822 5:6420 6:5776 7:4898 8:4334 >=9:24716}; CPU-REF 778752 px, lệch tối đa 57/255 (ca sắc 43/255, ca bo góc 57/255), phân bố {0:427299 1:185617 2:25890 3:18575 4:16387 5:14852 6:13138 7:10693 8:9902 >=9:56399}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2876360) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.36s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2876360) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 7954 pixel trong 156 ca, scale 1x nền trong suốt: 32772 pixel trong 275 ca, scale 1.25x nền đục: 15210 pixel trong 177 ca, scale 1.25x nền trong suốt: 52951 pixel trong 287 ca, scale 1.5x nền đục: 25567 pixel trong 183 ca, scale 1.5x nền trong suốt: 81904 pixel trong 295 ca, scale 2x nền đục: 28202 pixel trong 161 ca, scale 2x nền trong suốt: 116382 pixel trong 288 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H2: σ không nhân scale

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let sigma = (shadow.sigma * scale).min(PARAM_CLAMP_PX as f32);
+    let sigma = shadow.sigma.min(PARAM_CLAMP_PX as f32);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2876733) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:650:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2876733) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:650:5:
  assertion `left == right` failed
    left: (4.0, 0.0)
   right: (8.0, 0.0)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 71/255 (ca sắc 59/255, ca bo góc 71/255), phân bố {0:84372 1:34291 2:5761 3:4958 4:4067 5:3330 6:2604 7:2277 8:2135 >=9:18205}; CPU-REF 471744 px, lệch tối đa 71/255 (ca sắc 59/255, ca bo góc 71/255), phân bố {0:258740 1:98879 2:14111 3:10910 4:9980 5:8189 6:7140 7:6616 8:5576 >=9:51603}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 69/255 (ca sắc 37/255, ca bo góc 69/255), phân bố {0:172251 1:51000 2:12789 3:10448 4:8112 5:6342 6:4696 7:3333 8:3241 >=9:15788}; CPU-REF 778752 px, lệch tối đa 69/255 (ca sắc 38/255, ca bo góc 69/255), phân bố {0:523478 1:119014 2:26186 3:21565 4:17834 5:14232 6:9746 7:8147 8:7052 >=9:31498}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 117/255 (ca sắc 92/255, ca bo góc 117/255), phân bố {0:141184 1:61917 2:10369 3:7067 4:5050 5:4297 6:4231 7:3940 8:3631 >=9:46314}; CPU-REF 778752 px, lệch tối đa 117/255 (ca sắc 93/255, ca bo góc 117/255), phân bố {0:423756 1:176165 2:21104 3:14385 4:10656 5:9791 6:8774 7:7691 8:7899 >=9:98531}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2876746) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 20.99s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2876746) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1.25x nền đục: 7471 pixel trong 108 ca, scale 1.25x nền trong suốt: 33672 pixel trong 240 ca, scale 1.5x nền đục: 32450 pixel trong 202 ca, scale 1.5x nền trong suốt: 90367 pixel trong 303 ca, scale 2x nền đục: 72863 pixel trong 254 ca, scale 2x nền trong suốt: 171167 pixel trong 338 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H3: offset đảo dấu

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let (dx, dy) = (param(shadow.offset.x), param(shadow.offset.y));
+    let (dx, dy) = (-param(shadow.offset.x), -param(shadow.offset.y));
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2877118) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:645:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2877118) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:645:5:
  assertion `left == right` failed
    left: [10.0, 38.0, 88.0, 68.0]
   right: [22.0, 34.0, 88.0, 68.0]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2877151) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.25s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2877151) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 75/255 > dung sai 6/255 tại (66, 29) kênh 2: thật 87, kỳ vọng 162; 1797 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:71977 1:24976 2:3024 3:2047 4:1626 5:1458 6:1187 7:1109 8:1051 >=9:53545}; CPU-REF 471744 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:212491 1:65853 2:7315 3:4939 4:4324 5:3827 6:3317 7:3083 8:2871 >=9:163724}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 207/255 (ca sắc 153/255, ca bo góc 207/255), phân bố {0:140547 1:40094 2:7914 3:4877 4:3617 5:3257 6:3300 7:2939 8:2366 >=9:79089}; CPU-REF 778752 px, lệch tối đa 188/255 (ca sắc 153/255, ca bo góc 188/255), phân bố {0:389197 1:82057 2:18835 3:13915 4:9106 5:7759 6:6419 7:5741 8:5388 >=9:240335}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 254/255, ca bo góc 255/255), phân bố {0:122718 1:45148 2:5973 3:4469 4:3595 5:3218 6:2429 7:2086 8:2152 >=9:96212}; CPU-REF 778752 px, lệch tối đa 255/255 (ca sắc 254/255, ca bo góc 255/255), phân bố {0:334949 1:112007 2:11316 3:8657 4:7035 5:6665 6:6190 7:5630 8:6254 >=9:280049}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2877224) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.63s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2877224) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 80942 pixel trong 371 ca, scale 1x nền trong suốt: 96761 pixel trong 386 ca, scale 1.25x nền đục: 130992 pixel trong 391 ca, scale 1.25x nền trong suốt: 157780 pixel trong 406 ca, scale 1.5x nền đục: 194970 pixel trong 383 ca, scale 1.5x nền trong suốt: 227559 pixel trong 394 ca, scale 2x nền đục: 338502 pixel trong 363 ca, scale 2x nền trong suốt: 395108 pixel trong 379 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H4: spread bóng ngoài đảo dấu

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        ShadowKind::Outer => param(shadow.spread),
+        ShadowKind::Outer => -param(shadow.spread),
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2877598) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:645:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2877598) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:645:5:
  assertion `left == right` failed
    left: [30.0, 42.0, 72.0, 52.0]
   right: [22.0, 34.0, 88.0, 68.0]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2877611) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2877611) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 78/255 > dung sai 6/255 tại (25, 32) kênh 2: thật 162, kỳ vọng 84; 1323 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 247/255, ca bo góc 255/255), phân bố {0:78254 1:27958 2:2938 3:2179 4:1228 5:1181 6:842 7:888 8:862 >=9:45670}; CPU-REF 471744 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:232483 1:75876 2:5784 3:3545 4:2845 5:2692 6:2734 7:2095 8:1994 >=9:141696}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 224/255 (ca sắc 79/255, ca bo góc 224/255), phân bố {0:146639 1:42721 2:7764 3:5229 4:4012 5:3478 6:3110 7:2696 8:2338 >=9:70013}; CPU-REF 778752 px, lệch tối đa 167/255 (ca sắc 79/255, ca bo góc 167/255), phân bố {0:427724 1:95768 2:11427 3:10829 4:8819 5:7414 6:6285 7:5147 8:4499 >=9:200840}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:131209 1:46752 2:4719 3:3377 4:3510 5:2845 6:1822 7:2161 8:1783 >=9:89822}; CPU-REF 778752 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:383159 1:120580 2:9804 3:4931 4:4239 5:4026 6:3623 7:3406 8:3334 >=9:241650}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2877683) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.71s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2877683) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 67253 pixel trong 277 ca, scale 1x nền trong suốt: 84005 pixel trong 306 ca, scale 1.25x nền đục: 112215 pixel trong 276 ca, scale 1.25x nền trong suốt: 133707 pixel trong 299 ca, scale 1.5x nền đục: shadows 787 ngoài [788, 922], scale 1.5x nền đục: 161857 pixel trong 277 ca, scale 1.5x nền trong suốt: shadows 787 ngoài [788, 922], scale 1.5x nền trong suốt: 195145 pixel trong 299 ca, scale 2x nền đục: shadows 782 ngoài [801, 933], scale 2x nền đục: 286351 pixel trong 280 ca, scale 2x nền trong suốt: shadows 782 ngoài [801, 93
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H5: bóng ngoài không bị cắt trong hình

Tệp `crates/macon-engine/src/gpu/shadow.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        clip = 1.0 - clamp(0.5 - d, 0.0, 1.0);
+        clip = 1.0;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 175/255, ca bo góc 255/255), phân bố {0:110546 1:31925 2:1414 3:679 4:566 5:412 6:423 7:882 8:653 >=9:14500}; CPU-REF 471744 px, lệch tối đa 255/255 (ca sắc 175/255, ca bo góc 255/255), phân bố {0:326499 1:94166 2:3016 3:1569 4:1043 5:944 6:790 7:1224 8:1825 >=9:40668}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 133/255 (ca sắc 51/255, ca bo góc 133/255), phân bố {0:213268 1:53023 2:2556 3:1915 4:1318 5:1120 6:1486 7:700 8:1635 >=9:10979}; CPU-REF 778752 px, lệch tối đa 133/255 (ca sắc 51/255, ca bo góc 133/255), phân bố {0:591793 1:124792 2:5722 3:5799 4:4065 5:2811 6:3223 7:1924 8:3568 >=9:35055}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 192/255, ca bo góc 255/255), phân bố {0:195054 1:66833 2:2904 3:735 4:549 5:1141 6:731 7:1004 8:309 >=9:18740}; CPU-REF 778752 px, lệch tối đa 255/255 (ca sắc 192/255, ca bo góc 255/255), phân bố {0:522804 1:184370 2:6095 3:1231 4:1033 5:1287 6:1415 7:3341 8:760 >=9:56416}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2878057) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.36s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2878057) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 14936 pixel trong 156 ca, scale 1x nền trong suốt: 20963 pixel trong 206 ca, scale 1.25x nền đục: 23691 pixel trong 172 ca, scale 1.25x nền trong suốt: 32367 pixel trong 220 ca, scale 1.5x nền đục: 43730 pixel trong 175 ca, scale 1.5x nền trong suốt: 60278 pixel trong 228 ca, scale 2x nền đục: 54280 pixel trong 146 ca, scale 2x nền trong suốt: 81307 pixel trong 201 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H6: bóng trong dùng mặt nạ thay phần bù

Tệp `crates/macon-engine/src/gpu/shadow.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        cover = (1.0 - mask) * clip;
+        cover = mask * clip;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::inner_shadow_matches_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2878450) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2878450) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 63/255 > dung sai 6/255 tại (13, 7) kênh 1: thật 90, kỳ vọng 153; 1100 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::inner_shadow_matches_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:102477 1:23600 2:557 3:122 4:122 5:115 6:169 7:113 8:139 >=9:34586}; CPU-REF 471744 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:306688 1:74341 2:1381 3:257 4:272 5:295 6:422 7:278 8:305 >=9:87505}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 239/255 (ca sắc 168/255, ca bo góc 239/255), phân bố {0:192506 1:31507 2:424 3:295 4:344 5:379 6:315 7:292 8:322 >=9:61616}; CPU-REF 778752 px, lệch tối đa 239/255 (ca sắc 168/255, ca bo góc 239/255), phân bố {0:547505 1:72210 2:1218 3:846 4:890 5:903 6:841 7:636 8:936 >=9:152767}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 249/255, ca bo góc 255/255), phân bố {0:179199 1:43205 2:1609 3:208 4:175 5:158 6:244 7:159 8:156 >=9:62887}; CPU-REF 778752 px, lệch tối đa 255/255 (ca sắc 221/255, ca bo góc 255/255), phân bố {0:487881 1:127515 2:4431 3:667 4:571 5:500 6:442 7:491 8:465 >=9:155789}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2878522) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.42s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2878522) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 54589 pixel trong 357 ca, scale 1x nền trong suốt: 56146 pixel trong 357 ca, scale 1.25x nền đục: 88830 pixel trong 354 ca, scale 1.25x nền trong suốt: 91127 pixel trong 356 ca, scale 1.5x nền đục: 120791 pixel trong 338 ca, scale 1.5x nền trong suốt: 123053 pixel trong 339 ca, scale 2x nền đục: 216928 pixel trong 341 ca, scale 2x nền trong suốt: 220098 pixel trong 341 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H7: bỏ dải góc (điều kiện r đảo)

Tệp `crates/macon-engine/src/gpu/shadow.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    if r > 0.0 {
-        v = v + shadow_band(
+    if r < 0.0 {
+        v = v + shadow_band(
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference' (2878896) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.28s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference' (2878896) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 53/255 > dung sai 6/255 tại (19, 44) kênh 1: thật 153, kỳ vọng 100; 216 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 3/255, ca bo góc 255/255), phân bố {0:93427 1:31175 2:2892 3:2493 4:1465 5:1133 6:963 7:1035 8:1006 >=9:26411}; CPU-REF 471744 px, lệch tối đa 255/255 (ca sắc 3/255, ca bo góc 255/255), phân bố {0:279673 1:89313 2:6202 3:3969 4:3351 5:3112 6:2651 7:2641 8:2272 >=9:78560}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 207/255 (ca sắc 1/255, ca bo góc 207/255), phân bố {0:172968 1:45439 2:7365 3:4177 4:3098 5:1836 6:1530 7:1488 8:1634 >=9:48465}; CPU-REF 778752 px, lệch tối đa 200/255 (ca sắc 1/255, ca bo góc 200/255), phân bố {0:498003 1:104679 2:12495 3:7631 4:6296 5:4718 6:4204 7:3799 8:4230 >=9:132697}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:153743 1:53988 2:5751 3:3884 4:3203 5:2758 6:1956 7:1580 8:1606 >=9:59531}; CPU-REF 778752 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:437206 1:141864 2:12796 3:6733 4:5616 5:4688 6:3521 7:2996 8:3441 >=9:159891}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2878968) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.45s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2878968) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 41326 pixel trong 210 ca, scale 1x nền trong suốt: 53247 pixel trong 240 ca, scale 1.25x nền đục: 63689 pixel trong 214 ca, scale 1.25x nền trong suốt: 83617 pixel trong 248 ca, scale 1.5x nền đục: 87539 pixel trong 213 ca, scale 1.5x nền trong suốt: 111925 pixel trong 241 ca, scale 2x nền đục: 192313 pixel trong 234 ca, scale 2x nền trong suốt: 229045 pixel trong 262 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H8: cầu phương 1 đoạn thay 8

Tệp `crates/macon-engine/src/gpu/shadow.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-const SHADOW_SEGMENTS: u32 = 8u;
+const SHADOW_SEGMENTS: u32 = 1u;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference' (2879341) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference' (2879341) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 17/255 > dung sai 6/255 tại (55, 20) kênh 1: thật 132, kỳ vọng 115; 14 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 127/255 (ca sắc 3/255, ca bo góc 127/255), phân bố {0:107949 1:45051 2:3164 3:1470 4:903 5:563 6:375 7:320 8:292 >=9:1913}; CPU-REF 471744 px, lệch tối đa 133/255 (ca sắc 3/255, ca bo góc 133/255), phân bố {0:317624 1:126091 2:8895 3:4862 4:2556 5:1955 6:1379 7:1104 8:1027 >=9:6251}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 63/255 (ca sắc 1/255, ca bo góc 63/255), phân bố {0:216393 1:62651 2:3521 3:1320 4:1021 5:545 6:500 7:443 8:251 >=9:1355}; CPU-REF 778752 px, lệch tối đa 92/255 (ca sắc 1/255, ca bo góc 92/255), phân bố {0:611650 1:142893 2:8892 3:3482 4:2308 5:1637 6:1548 7:1359 8:848 >=9:4135}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 138/255 (ca sắc 2/255, ca bo góc 138/255), phân bố {0:186382 1:83958 2:6631 3:2547 4:1450 5:1273 6:1233 7:770 8:555 >=9:3201}; CPU-REF 778752 px, lệch tối đa 144/255 (ca sắc 2/255, ca bo góc 144/255), phân bố {0:511578 1:222224 2:15318 3:6362 4:4390 5:2904 6:2346 7:1721 8:1449 >=9:10460}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2879413) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 20.75s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2879413) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 1761 pixel trong 63 ca, scale 1x nền trong suốt: 5330 pixel trong 104 ca, scale 1.25x nền đục: 2932 pixel trong 68 ca, scale 1.25x nền trong suốt: 6080 pixel trong 93 ca, scale 1.5x nền đục: 2945 pixel trong 74 ca, scale 1.5x nền trong suốt: 10907 pixel trong 107 ca, scale 2x nền đục: 8391 pixel trong 85 ca, scale 2x nền trong suốt: 18156 pixel trong 119 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H9: css: σ = blur thay blur / 2

Tệp `crates/macon-engine/src/graphics/effect.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            sigma: blur / 2.0,
+            sigma: blur,
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact graphics::effect::tests::css_halves_the_blur_and_matches_new --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'graphics::effect::tests::css_halves_the_blur_and_matches_new' (2879804) panicked at crates/macon-engine/src/graphics/effect.rs:157:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::effect::tests::css_halves_the_blur_and_matches_new' (2879804) panicked at crates/macon-engine/src/graphics/effect.rs:157:9:
  assertion `left == right` failed
    left: 9.0
   right: 4.5
  ```

### H10: tầm quad 1σ thay 3σ

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-const REACH_SIGMAS: f32 = 3.0;
+const REACH_SIGMAS: f32 = 1.0;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::effect_chain_bounds_by_hand --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::effect_chain_bounds_by_hand' (2879961) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:773:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::effect_chain_bounds_by_hand' (2879961) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:773:13:
  scale 1 BoxShadow { offset: Point { x: 3.0, y: 5.0 }, sigma: 2.0, spread: 0.0, color: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.5 } }: [10.0, 22.0, 46.0, 36.0] ≠ [6.0, 18.0, 54.0, 44.0]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::shadow::tests::effect_chain_bounds_by_hand ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level' (2879974) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:849:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level' (2879974) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:849:13:
  seed 0x5eed00195ad00001 ca 0: pixel (-1, 27) ngoài biên PixelBox { x0: -2, y0: 28, x1: 29, y1: 90 } có bóng 0.004770821640538018; BoxShadow { offset: Point { x: -4.3251824, y: 8.411372 }, sigma: 5.889684, spread: 4.518414, color: Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 } } scale 1
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 34/255 (ca sắc 24/255, ca bo góc 34/255), phân bố {0:111524 1:44992 2:1732 3:705 4:594 5:449 6:305 7:218 8:228 >=9:1253}; CPU-REF 471744 px, lệch tối đa 36/255 (ca sắc 27/255, ca bo góc 36/255), phân bố {0:323023 1:131261 2:5237 3:2266 4:1749 5:1337 6:884 7:817 8:781 >=9:4389}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 36/255 (ca sắc 7/255, ca bo góc 36/255), phân bố {0:225116 1:58756 2:1739 3:1012 4:495 5:337 6:260 7:106 8:34 >=9:145}; CPU-REF 778752 px, lệch tối đa 32/255 (ca sắc 8/255, ca bo góc 32/255), phân bố {0:626293 1:138725 2:5705 3:3186 4:1742 5:1118 6:876 7:498 8:249 >=9:360}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 36/255 (ca sắc 23/255, ca bo góc 36/255), phân bố {0:195524 1:82436 2:3526 3:1342 4:875 5:744 6:519 7:481 8:438 >=9:2115}; CPU-REF 778752 px, lệch tối đa 32/255 (ca sắc 26/255, ca bo góc 32/255), phân bố {0:518615 1:228601 2:10076 3:3732 4:2825 5:2600 6:1949 7:1546 8:1469 >=9:7339}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2879987) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.06s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2879987) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 598 pixel trong 13 ca, scale 1x nền trong suốt: 2303 pixel trong 52 ca, scale 1.25x nền đục: 705 pixel trong 12 ca, scale 1.25x nền trong suốt: 4896 pixel trong 72 ca, scale 1.5x nền đục: 1751 pixel trong 26 ca, scale 1.5x nền trong suốt: 8166 pixel trong 90 ca, scale 2x nền đục: 1785 pixel trong 24 ca, scale 2x nền trong suốt: 14467 pixel trong 83 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H11: bán kính bóng ngoài bỏ spread (r thay r + s)

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let rho2 = (2 * (r + grow)).max(0).min(tw.min(th));
+        let rho2 = (2 * (r + if kind == ShadowKind::Outer { 0 } else { grow })).max(0).min(tw.min(th));
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2880361) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:649:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2880361) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:649:5:
  assertion `left == right` failed
    left: (12.0, 12.0)
   right: (12.0, 16.0)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 3/255, ca bo góc 255/255), phân bố {0:109227 1:45677 2:2658 3:1181 4:631 5:394 6:303 7:268 8:219 >=9:1442}; CPU-REF 471744 px, lệch tối đa 255/255 (ca sắc 3/255, ca bo góc 255/255), phân bố {0:320587 1:129246 2:7766 3:3494 4:1853 5:1425 6:1204 7:991 8:788 >=9:4390}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 224/255 (ca sắc 1/255, ca bo góc 224/255), phân bố {0:220842 1:61933 2:1882 3:850 4:471 5:291 6:175 7:155 8:106 >=9:1295}; CPU-REF 778752 px, lệch tối đa 149/255 (ca sắc 1/255, ca bo góc 149/255), phân bố {0:619653 1:142953 2:5516 3:2955 4:1682 5:992 6:539 7:509 8:377 >=9:3576}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:189687 1:84288 2:6064 3:2084 4:1179 5:676 6:454 7:344 8:325 >=9:2899}; CPU-REF 778752 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:517770 1:224747 2:12623 3:5197 4:3258 5:2181 6:1567 7:1153 8:1112 >=9:9144}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2880374) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2880374) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 1258 pixel trong 73 ca, scale 1x nền trong suốt: 3234 pixel trong 105 ca, scale 1.25x nền đục: 2026 pixel trong 85 ca, scale 1.25x nền trong suốt: 4521 pixel trong 105 ca, scale 1.5x nền đục: 3228 pixel trong 77 ca, scale 1.5x nền trong suốt: 8098 pixel trong 103 ca, scale 2x nền đục: 6018 pixel trong 70 ca, scale 2x nền trong suốt: 14977 pixel trong 95 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H12: bán kính lỗ r + s thay r − s

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let rho2 = (2 * (r + grow)).max(0).min(tw.min(th));
+        let rho2 = (2 * (r + if kind == ShadowKind::Inner { -grow } else { grow })).max(0).min(tw.min(th));
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2880724) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:657:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2880724) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:657:5:
  assertion `left == right` failed
    left: (16.0, 4.0)
   right: (8.0, 4.0)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::inner_shadow_matches_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2880776) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2880776) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 32/255 > dung sai 6/255 tại (8, 7) kênh 1: thật 153, kỳ vọng 121; 11 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::inner_shadow_matches_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 9/255, ca bo góc 255/255), phân bố {0:116152 1:42077 2:1292 3:376 4:196 5:120 6:82 7:57 8:66 >=9:1582}; CPU-REF 471744 px, lệch tối đa 201/255 (ca sắc 47/255, ca bo góc 201/255), phân bố {0:338379 1:120912 2:3757 3:1047 4:695 5:371 6:259 7:191 8:222 >=9:5911}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 130/255 (ca sắc 5/255, ca bo góc 130/255), phân bố {0:223965 1:56546 2:1167 3:555 4:370 5:371 6:440 7:320 8:276 >=9:3990}; CPU-REF 778752 px, lệch tối đa 136/255 (ca sắc 6/255, ca bo góc 136/255), phân bố {0:630501 1:135708 2:2777 3:1135 4:564 5:491 6:1048 7:564 8:347 >=9:5617}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 225/255 (ca sắc 8/255, ca bo góc 225/255), phân bố {0:201857 1:76231 2:3081 3:689 4:374 5:330 6:338 7:184 8:145 >=9:4771}; CPU-REF 778752 px, lệch tối đa 225/255 (ca sắc 17/255, ca bo góc 225/255), phân bố {0:545330 1:214618 2:7986 3:1704 4:643 5:463 6:1026 7:515 8:272 >=9:6195}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2880848) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.18s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2880848) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 2759 pixel trong 47 ca, scale 1x nền trong suốt: 3265 pixel trong 53 ca, scale 1.25x nền đục: 6251 pixel trong 47 ca, scale 1.25x nền trong suốt: 7392 pixel trong 52 ca, scale 1.5x nền đục: 6707 pixel trong 50 ca, scale 1.5x nền trong suốt: 8048 pixel trong 53 ca, scale 2x nền đục: 11319 pixel trong 57 ca, scale 2x nền trong suốt: 12327 pixel trong 62 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H13: màu bóng không nhân alpha

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        color: [cr * ca, cg * ca, cb * ca, ca],
+        color: [cr, cg, cb, ca],
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2881202) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:651:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2881202) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:651:5:
  assertion `left == right` failed
    left: [1.0, 0.0, 0.0, 0.5]
   right: [0.5, 0.0, 0.0, 0.5]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2881215) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2881215) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 21/255 > dung sai 6/255 tại (26, 31) kênh 0: thật 235, kỳ vọng 214; 957 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 151/255 (ca sắc 122/255, ca bo góc 151/255), phân bố {0:100424 1:11414 2:1560 3:798 4:1115 5:501 6:1372 7:1319 8:1626 >=9:41871}; CPU-REF 471744 px, lệch tối đa 151/255 (ca sắc 123/255, ca bo góc 151/255), phân bố {0:296404 1:33240 2:4938 3:2670 4:3935 5:1605 6:4556 7:3605 8:3133 >=9:117658}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 154/255 (ca sắc 154/255, ca bo góc 151/255), phân bố {0:138280 1:24564 2:8188 3:8060 4:4575 5:3311 6:3930 7:4617 8:2623 >=9:89852}; CPU-REF 778752 px, lệch tối đa 151/255 (ca sắc 121/255, ca bo góc 151/255), phân bố {0:409086 1:50296 2:15688 3:23919 4:8818 5:8247 6:6009 7:9760 8:5907 >=9:241022}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 154/255 (ca sắc 154/255, ca bo góc 151/255), phân bố {0:176889 1:16875 2:2182 3:5160 4:2614 5:1629 6:2511 7:2094 8:1596 >=9:76450}; CPU-REF 778752 px, lệch tối đa 177/255 (ca sắc 121/255, ca bo góc 177/255), phân bố {0:478549 1:47647 2:5408 3:14684 4:7775 5:5492 6:1945 7:4739 8:5280 >=9:207233}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2881287) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.90s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2881287) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 92648 pixel trong 415 ca, scale 1x nền trong suốt: 74430 pixel trong 414 ca, scale 1.25x nền đục: 143123 pixel trong 398 ca, scale 1.25x nền trong suốt: 117789 pixel trong 388 ca, scale 1.5x nền đục: 205737 pixel trong 400 ca, scale 1.5x nền trong suốt: 170995 pixel trong 390 ca, scale 2x nền đục: 357828 pixel trong 407 ca, scale 2x nền trong suốt: 299695 pixel trong 391 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H14: không bỏ bóng đồng nhất (Identity)

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    if sharp && shadow.offset.x == 0.0 && shadow.offset.y == 0.0 && shadow.spread <= 0.0 {
+    if false && sharp && shadow.offset.x == 0.0 && shadow.offset.y == 0.0 && shadow.spread <= 0.0 {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::skip_conditions_follow_the_adr --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::skip_conditions_follow_the_adr' (2881682) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:180:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::skip_conditions_follow_the_adr' (2881682) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:180:13:
  assertion `left == right` failed: BoxShadow { offset: Point { x: -0.0, y: 0.0 }, sigma: 0.0, spread: 0.0, color: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.5 } }
    left: None
   right: Some(Identity)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::x11_sharp_shadows_and_skips --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED x11 visible 0: 1/255
  MEASURED x11 visible 1: 1/255
  MEASURED x11 visible 2: 0/255
  thread 'offscreen::shadow_tests::x11_sharp_shadows_and_skips' (2881695) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:623:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.25s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::x11_sharp_shadows_and_skips' (2881695) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:623:9:
  assertion `left == right` failed: ca bỏ 2
    left: Some(14)
   right: Some(0)
  ```

### H15: bỏ cả bóng mờ không offset/spread (thiếu `sharp &&`)

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    if sharp && shadow.offset.x == 0.0 && shadow.offset.y == 0.0 && shadow.spread <= 0.0 {
+    if shadow.offset.x == 0.0 && shadow.offset.y == 0.0 && shadow.spread <= 0.0 {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::skip_conditions_follow_the_adr --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::skip_conditions_follow_the_adr' (2881947) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:173:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::skip_conditions_follow_the_adr' (2881947) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:173:5:
  assertion `left == right` failed
    left: Some(Identity)
   right: Some(Empty)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::x11_sharp_shadows_and_skips --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED x11 visible 0: 1/255
  MEASURED x11 visible 1: 1/255
  MEASURED x11 visible 2: 0/255
  thread 'offscreen::shadow_tests::x11_sharp_shadows_and_skips' (2881961) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:636:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::x11_sharp_shadows_and_skips' (2881961) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:636:5:
  assertion `left == right` failed
    left: 0
   right: 1
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 227/255 (ca sắc 187/255, ca bo góc 227/255), phân bố {0:116758 1:43607 2:858 3:49 4:70 5:40 6:25 7:20 8:36 >=9:537}; CPU-REF 471744 px, lệch tối đa 227/255 (ca sắc 40/255, ca bo góc 227/255), phân bố {0:339850 1:126835 2:2375 3:261 4:191 5:130 6:115 7:98 8:94 >=9:1795}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 175/255 (ca sắc 20/255, ca bo góc 175/255), phân bố {0:229109 1:57846 2:175 3:114 4:64 5:66 6:32 7:32 8:25 >=9:537}; CPU-REF 778752 px, lệch tối đa 153/255 (ca sắc 21/255, ca bo góc 153/255), phân bố {0:639638 1:135863 2:533 3:312 4:268 5:199 6:137 7:122 8:108 >=9:1572}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 216/255 (ca sắc 216/255, ca bo góc 175/255), phân bố {0:204866 1:79957 2:2025 3:128 4:36 5:55 6:22 7:47 8:25 >=9:839}; CPU-REF 778752 px, lệch tối đa 216/255 (ca sắc 216/255, ca bo góc 153/255), phân bố {0:548058 1:221652 2:5307 3:302 4:136 5:199 6:110 7:105 8:115 >=9:2768}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2882033) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.06s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2882033) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 646 pixel trong 8 ca, scale 1x nền trong suốt: 1104 pixel trong 11 ca, scale 1.25x nền đục: 877 pixel trong 6 ca, scale 1.25x nền trong suốt: 1331 pixel trong 7 ca, scale 1.5x nền đục: 2154 pixel trong 9 ca, scale 1.5x nền trong suốt: 2774 pixel trong 9 ca, scale 2x nền đục: 2979 pixel trong 9 ca, scale 2x nền trong suốt: 4291 pixel trong 12 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H16a: lùi ngân sách không đếm effects_skipped

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                self.acct.diagnostics.effects_skipped += count;
+
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape' (2882388) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:727:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.40s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape' (2882388) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:727:9:
  assertion `left == right` failed: R false
    left: 0
   right: 2
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge' (2882518) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1477:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge' (2882518) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1477:17:
  assertion `left == right` failed: chỗ instance 351
    left: (0, 0)
   right: (0, 2)
  ```

### H16b: lùi ngân sách không đếm budget_fallbacks

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                self.shadow.record_budget_fallback(count);
+
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape' (2882732) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:740:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.45s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape' (2882732) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:740:9:
  assertion `left == right` failed
    left: 0
   right: 2
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge' (2882862) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1489:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.20s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge' (2882862) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1489:9:
  assertion `left == right` failed: chỗ instance 351
    left: (0, 0, 0, 0)
   right: (2, 0, 0, 0)
  ```

### H17: damage của hình có bóng chỉ phủ hình

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                (Some(_), true) => bounds.paint(clip_box),
+                (Some(_), true) => quad_box(bounds.shape, clip_box),
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::shadow_changes_are_damaged_and_r_matches_direct --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::shadow_changes_are_damaged_and_r_matches_direct' (2883076) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:885:25:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.33s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::shadow_changes_are_damaged_and_r_matches_direct' (2883076) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:885:25:
  σ: pixel (92, 26) đổi ngoài damage
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::shadow_changes_are_damaged_and_r_matches_direct ... FAILED
  ```

### H18: toạ độ cục bộ nội suy từ đỉnh (varying)

Tệp `crates/macon-engine/src/gpu/shadow.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    @location(4) @interpolate(flat) kind: f32,
-};
+    @location(4) @interpolate(flat) kind: f32,
+    @location(5) local: vec2<f32>,
+};
```

Tệp `crates/macon-engine/src/gpu/shadow.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    out.kind = inst.extra.z;
+    out.kind = inst.extra.z;
+    out.local = pos - (inst.shape.xy + inst.shape.zw * 0.5);
```

Tệp `crates/macon-engine/src/gpu/shadow.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let local_shape = p - (in.shape.xy + shape_half);
+    let local_shape = in.local;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::pipeline::tests::shadow_fragment_reads_no_interpolated_varying --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::pipeline::tests::shadow_fragment_reads_no_interpolated_varying' (2883348) panicked at crates/macon-engine/src/gpu/pipeline.rs:337:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::pipeline::tests::shadow_fragment_reads_no_interpolated_varying' (2883348) panicked at crates/macon-engine/src/gpu/pipeline.rs:337:9:
  assertion `left == right` failed: ShadowOut: 5 biến liên giai đoạn
    left: 6
   right: 5
  ```

### H19: bóng trong không chừa viền

Tệp `crates/macon-engine/src/gpu/shadow.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        clip = clamp(0.5 - (d + in.params.w), 0.0, 1.0);
+        clip = clamp(0.5 - d, 0.0, 1.0);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::inner_shadow_matches_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED inner σ 0.5 spread 3 border 0 scale 1.25: 1/255
  MEASURED inner σ 0.5 spread 3 border 0 scale 1.5: 1/255
  MEASURED inner σ 0.5 spread 3 border 0 scale 2: 1/255
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2883502) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.66s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2883502) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 63/255 > dung sai 6/255 tại (12, 6) kênh 1: thật 90, kỳ vọng 153; 269 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::inner_shadow_matches_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 230/255 (ca sắc 150/255, ca bo góc 230/255), phân bố {0:116468 1:42275 2:742 3:23 4:23 5:22 6:56 7:23 8:50 >=9:2318}; CPU-REF 471744 px, lệch tối đa 230/255 (ca sắc 150/255, ca bo góc 230/255), phân bố {0:339953 1:123245 2:2023 3:60 4:43 5:45 6:180 7:90 8:41 >=9:6064}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 190/255 (ca sắc 157/255, ca bo góc 190/255), phân bố {0:226884 1:56674 2:152 3:137 4:126 5:71 6:85 7:104 8:35 >=9:3732}; CPU-REF 778752 px, lệch tối đa 170/255 (ca sắc 157/255, ca bo góc 170/255), phân bố {0:635241 1:133999 2:396 3:218 4:143 5:141 6:205 7:347 8:103 >=9:7959}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 250/255 (ca sắc 221/255, ca bo góc 250/255), phân bố {0:203992 1:77590 2:1899 3:98 4:89 5:70 6:51 7:37 8:43 >=9:4131}; CPU-REF 778752 px, lệch tối đa 250/255 (ca sắc 221/255, ca bo góc 250/255), phân bố {0:547360 1:216916 2:4855 3:162 4:151 5:75 6:114 7:114 8:122 >=9:8883}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2883574) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.30s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2883574) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 3875 pixel trong 76 ca, scale 1x nền trong suốt: 4107 pixel trong 81 ca, scale 1.25x nền đục: 6286 pixel trong 85 ca, scale 1.25x nền trong suốt: 6915 pixel trong 86 ca, scale 1.5x nền đục: 8153 pixel trong 75 ca, scale 1.5x nền trong suốt: 8720 pixel trong 76 ca, scale 2x nền đục: 12336 pixel trong 81 ca, scale 2x nền trong suốt: 13394 pixel trong 82 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H20: cận kẹp tham số 2^15 thay 2^14

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-pub(super) const PARAM_CLAMP_PX: f64 = 16_384.0;
+pub(super) const PARAM_CLAMP_PX: f64 = 32_768.0;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::codex_r2_extreme_offsets_draw_the_clamped_shadow --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::codex_r2_extreme_offsets_draw_the_clamped_shadow' (2883946) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:309:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::codex_r2_extreme_offsets_draw_the_clamped_shadow' (2883946) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:309:5:
  assertion `left == right` failed
    left: [10.0, -32758.0, 65576.0, 65566.0]
   right: [10.0, -16374.0, 32808.0, 32798.0]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 251/255 (ca sắc 3/255, ca bo góc 251/255), phân bố {0:112478 1:39367 2:802 3:96 4:75 5:78 6:54 7:4 8:72 >=9:8974}; CPU-REF 471744 px, lệch tối đa 251/255 (ca sắc 3/255, ca bo góc 251/255), phân bố {0:326637 1:115800 2:2313 3:427 4:300 5:197 6:221 7:121 8:182 >=9:25546}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 79/255 (ca sắc 1/255, ca bo góc 79/255), phân bố {0:211073 1:53837 2:544 3:522 4:514 5:728 6:910 7:1000 8:919 >=9:17953}; CPU-REF 778752 px, lệch tối đa 79/255 (ca sắc 1/255, ca bo góc 79/255), phân bố {0:591313 1:127218 2:1896 3:1430 4:1274 5:1443 6:1216 7:1296 8:1219 >=9:50447}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:194808 1:68348 2:1405 3:199 4:214 5:193 6:177 7:179 8:218 >=9:22259}; CPU-REF 778752 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:524247 1:189311 2:3638 3:780 4:700 5:542 6:704 7:524 8:683 >=9:57623}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2883959) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.10s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2883959) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 16896 pixel trong 33 ca, scale 1x nền trong suốt: 18600 pixel trong 34 ca, scale 1.25x nền đục: 22515 pixel trong 35 ca, scale 1.25x nền trong suốt: 23774 pixel trong 35 ca, scale 1.5x nền đục: 33219 pixel trong 37 ca, scale 1.5x nền trong suốt: 34899 pixel trong 37 ca, scale 2x nền đục: 72834 pixel trong 49 ca, scale 2x nền trong suốt: 81486 pixel trong 51 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

### H21: cận miền hình 2^14 thay 2^15

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-pub(super) const SHAPE_DOMAIN_PX: f64 = 32_768.0;
+pub(super) const SHAPE_DOMAIN_PX: f64 = 16_384.0;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::out_of_domain_inputs_follow_the_table --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::out_of_domain_inputs_follow_the_table' (2884372) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:1871:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::out_of_domain_inputs_follow_the_table' (2884372) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:1871:9:
  seed 0x5eed00195ad00004 ca 11: RectPrimitive { rect: Rect { origin: Point { x: -8192.039, y: 142.9126 }, size: Size { width: 16.826416, height: 381.64142 } }, fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, corner_radius: 6.841465, border: None, paint: None, shadow: None, inner_shadow: None } BoxShadow { offset: Point { x: 0.005943455, y: 225.67052 }, sigma: 64.0, spread: 1.3920318e-5, color: Color { r: 0.19571619, g: 0.5584568, b: 0.37711528, a: 0.65169287 } } scale 2 Outer: plan_shadow Err(OutOfDomain) ≠ oracle Draw(Exact { kind: Outer, shape: [-16384.078, 285.8252, 33.652832, 763.28284], sh
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::shadow::tests::out_of_domain_inputs_follow_the_table ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::large_shapes_at_the_domain_edge_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::large_shapes_at_the_domain_edge_match_the_reference' (2884385) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1791:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.16s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::large_shapes_at_the_domain_edge_match_the_reference' (2884385) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1791:9:
  assertion `left == right` failed: (1) Codex r4 ở cận mới, σ 0
    left: (0, 1)
   right: (1, 0)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2884457) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1234:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 2.53s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2884457) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1234:13:
  assertion `left == right` failed: scale 1x nền đục: không bóng nào lùi hay ngoài miền
    left: 55
   right: 0
  ```

### H22: bỏ bóng tín hiệu thấp: alpha < 0,1 coi như trong suốt

Tệp `crates/macon-engine/src/gpu/shadow.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    if alpha.is_nan() || alpha <= 0.0 {
+    if alpha.is_nan() || alpha < 0.1 {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 40/255 (ca sắc 3/255, ca bo góc 40/255), phân bố {0:116771 1:43622 2:807 3:53 4:62 5:54 6:50 7:46 8:45 >=9:490}; CPU-REF 471744 px, lệch tối đa 40/255 (ca sắc 3/255, ca bo góc 40/255), phân bố {0:340072 1:127171 2:2179 3:142 4:214 5:214 6:194 7:167 8:170 >=9:1221}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 25/255 (ca sắc 1/255, ca bo góc 25/255), phân bố {0:228823 1:58257 2:143 3:97 4:265 5:310 6:20 7:31 8:4 >=9:50}; CPU-REF 778752 px, lệch tối đa 8/255 (ca sắc 1/255, ca bo góc 8/255), phân bố {0:639622 1:137332 2:319 3:192 4:198 5:886 6:86 7:110 8:7}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 25/255 (ca sắc 2/255, ca bo góc 25/255), phân bố {0:203592 1:80680 2:2406 3:132 4:147 5:165 6:118 7:52 8:27 >=9:681}; CPU-REF 778752 px, lệch tối đa 94/255 (ca sắc 2/255, ca bo góc 94/255), phân bố {0:545407 1:223531 2:6526 3:481 4:454 5:529 6:176 7:73 8:54 >=9:1521}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2884670) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 20.76s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2884670) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1337:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 676 pixel trong 8 ca, scale 1x nền trong suốt: 1219 pixel trong 12 ca, scale 1.25x nền đục: 1206 pixel trong 12 ca, scale 1.25x nền trong suốt: 1772 pixel trong 18 ca, scale 1.5x nền đục: 232 pixel trong 3 ca, scale 1.5x nền trong suốt: 2139 pixel trong 8 ca, scale 2x nền đục: 202 pixel trong 2 ca, scale 2x nền trong suốt: 2408 pixel trong 9 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_random_tests::random_shadows_match_the_reference ... FAILED
  ```

Dòng kết luận của lượt: `KIT_STATUS=0`.
