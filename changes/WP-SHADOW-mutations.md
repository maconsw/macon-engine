# WP-SHADOW SHADOW-b: bảng đột biến (4.5)

Bảng đầy đủ cho `WP-SHADOW.md` mục 4.5 và 11: mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay đúng một
lần khớp), lệnh chạy riêng từng oracle dự kiến (`--exact`) và kết quả thật của lượt. Bộ vá là
[`WP-SHADOW-mutations/run.py`](WP-SHADOW-mutations/run.py) (danh sách `MUTANTS`; oracle dự kiến ghi trong kit TRƯỚC
khi chạy). 22 đột biến: H1 đến H19 của kế hoạch (H16 tách hai: H16a `effects_skipped`, H16b bộ đếm lùi
`budget_fallbacks`), thêm H20, H21 (cận kẹp tham số và cận miền hình, để thấy test ngẫu nhiên bắt được miền số).

Lượt: home1 `shb-mut2-1216` (2026-12-16), cây `f28ec34` của nhánh `feat/wp-shadow-b` cộng kit chưa commit (không
đổi mã engine), lệnh `bash remote-check.sh <worktree> shb-mut2-1216 "python3 changes/WP-SHADOW-mutations/run.py >
mut.log 2>&1; cat mut.log"`: kit chạy trong bản sao `~/macon-build/shb-mut2-1216` (ngoài repo, không có `.git`; kit
không xoá gì, `remote-check` xoá `target`), adapter llvmpipe, `MACON_REQUIRE_GPU=1`, timeout 1.200 s mỗi lần chạy.
Kết quả: `KIT_STATUS=0`, `REMOTE_EXIT=0`; lượt nền 18 oracle đều `PASS`; 22 đột biến, 47 lần chạy oracle dự kiến,
cả 47 `KILLED`; 0 `SURVIVED`, 0 `BUILD_ERROR`, 0 `TIMEOUT`, 0 `INFRA_ERROR`, 0 lỗi vá. 37 lần panic tại dòng
`assert*!`; 10 lần panic tại `panic!(` của hàm so sánh (9 lần `shadow_ref::assert_matches_reference`, dòng 1205,
thông báo dạng "lệch N/255 > dung sai M/255 tại ..."; 1 lần `check_case` của `gpu/shadow/tests.rs`, dòng 1871,
thông báo `<ca>: <lý do>` khi `plan_shadow` khác oracle). Định nghĩa từng loại: docstring của kit.

Lượt trước, cùng cây và cùng đột biến (`shb-mut1-1216`): 37 `KILLED`, 10 `INFRA_ERROR`, `KIT_STATUS=1`. Cả 10
`INFRA_ERROR` là chính 10 lần chạy nói trên: test chạy đúng một lần, `FAILED`, exit 101, luồng test panic với
thông báo so sánh ảnh/plan (ví dụ H1 trên golden sắc: "lệch 7/255 > dung sai 3/255 tại (21, 42) kênh 2: thật 126,
kỳ vọng 133; 32 pixel quá dung sai"), nhưng bộ phân loại chép từ WP-GRAD chỉ nhận dòng chứa `assert`. Đã thêm
đúng một trường hợp cho `KILLED` (dòng `panic!(` trong hàm tên `assert_*` hoặc trong tệp test; `unwrap`/`expect`
và panic của mã sản phẩm vẫn là `INFRA_ERROR`) rồi chạy lại cả kit; bảng dưới là lượt chạy lại, không sửa tay
phán quyết nào.

Phần dưới đây sinh bằng `python3 changes/WP-SHADOW-mutations/run.py --report <log của lượt>`, không sửa tay. Chi
tiết mỗi lần chạy là các dòng kit giữ lại từ đầu ra cargo (`MEASURED`, `panicked`, `test result`, `error`; kit
cắt dòng dài ở 400 ký tự) và dòng panic của luồng test cùng tối đa ba dòng thông báo sau nó.

Đếm theo loại (lần chạy oracle dự kiến trên đột biến): `KILLED` 47.

## Lượt nền (cây không đột biến)

| oracle | nhị phân | exit | chạy 1 test | loại | dòng `test result` |
|---|---|---:|---|---|---|
| `gpu::shadow::tests::skip_conditions_follow_the_adr` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `gpu::shadow::tests::effect_chain_bounds_by_hand` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.56s` |
| `gpu::shadow::tests::codex_r2_extreme_offsets_draw_the_clamped_shadow` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `gpu::shadow::tests::out_of_domain_inputs_follow_the_table` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.15s` |
| `graphics::effect::tests::css_halves_the_blur_and_matches_new` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `gpu::pipeline::tests::shadow_fragment_reads_no_interpolated_varying` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s` |
| `offscreen::shadow_tests::sharp_rect_outer_shadow_matches_the_closed_form` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.43s` |
| `offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 2.34s` |
| `offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.68s` |
| `offscreen::shadow_tests::inner_shadow_matches_the_reference` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 1.68s` |
| `offscreen::shadow_tests::x11_sharp_shadows_and_skips` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.21s` |
| `offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.68s` |
| `offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.21s` |
| `offscreen::shadow_tests::shadow_changes_are_damaged_and_r_matches_direct` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.42s` |
| `offscreen::shadow_tests::large_shapes_at_the_domain_edge_match_the_reference` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.34s` |
| `offscreen::shadow_random_tests::random_shadows_match_the_reference` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 864 filtered out; finished in 18.43s` |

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
MEASURED random shadows scale 1.5x nền đục: mô hình 162000 px, lệch tối đa 2/255 (ca sắc 1/255, ca bo góc 2/255), phân bố {0:131507 1:30485 2:8}; CPU-REF 449712 px, lệch tối đa 2/255 (ca sắc 1/255, ca bo góc 2/255), phân bố {0:376464 1:73218 2:30}
MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 3/255 (ca sắc 2/255, ca bo góc 3/255), phân bố {0:120268 1:40552 2:1169 3:11}; CPU-REF 449712 px, lệch tối đa 3/255 (ca sắc 2/255, ca bo góc 3/255), phân bố {0:331411 1:114841 2:3419 3:41}
MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 2/255 (ca sắc 1/255, ca bo góc 2/255), phân bố {0:235221 1:52736 2:43}; CPU-REF 790272 px, lệch tối đa 2/255 (ca sắc 1/255, ca bo góc 2/255), phân bố {0:663003 1:127254 2:15}
MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 3/255 (ca sắc 3/255, ca bo góc 3/255), phân bố {0:216856 1:68691 2:2424 3:29}; CPU-REF 790272 px, lệch tối đa 3/255 (ca sắc 3/255, ca bo góc 3/255), phân bố {0:606898 1:178546 2:4777 3:51}
MEASURED random shadows: seed 0x5eed00195ad0b002, 2000 ca (mỗi ca >= 1 pixel có bóng nhìn thấy được so, ít nhất 1 mỗi ca; 442 ca sinh lại: 12 vì ngoài miền, 430 vì không thấy bóng), 634500 pixel so với mô hình (326321 có bóng nhìn thấy), 1414 ca / 1776240 pixel so với CPU-REF (582 ca ngoài khoảng σ, 4 ca CPU-REF từ chối), 7036 bóng vẽ (cả hai nền), tham chiếu mô hình 5.9 s, CPU-REF 10.0 s, cả test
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
  thread 'offscreen::shadow_tests::sharp_rect_outer_shadow_matches_the_closed_form' (2686545) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::sharp_rect_outer_shadow_matches_the_closed_form' (2686545) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 7/255 > dung sai 3/255 tại (21, 42) kênh 2: thật 126, kỳ vọng 133; 32 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::sharp_rect_outer_shadow_matches_the_closed_form ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 55/255 (ca sắc 31/255, ca bo góc 55/255), phân bố {0:84335 1:35188 2:7943 3:5217 4:4179 5:3331 6:2672 7:2502 8:2123 >=9:14510}; CPU-REF 449712 px, lệch tối đa 53/255 (ca sắc 32/255, ca bo góc 53/255), phân bố {0:252923 1:92051 2:17282 3:11946 4:9975 5:7927 6:7515 7:5958 8:5180 >=9:38955}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 32/255 (ca sắc 11/255, ca bo góc 32/255), phân bố {0:184596 1:57451 2:15100 3:8573 4:5788 5:3828 6:3068 7:2056 8:1275 >=9:6265}; CPU-REF 790272 px, lệch tối đa 33/255 (ca sắc 11/255, ca bo góc 33/255), phân bố {0:560737 1:129019 2:32417 3:19175 4:13153 5:8077 6:6436 7:3604 8:2816 >=9:14838}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 62/255 (ca sắc 32/255, ca bo góc 62/255), phân bố {0:156694 1:58130 2:13184 3:8820 4:7633 5:6418 6:5151 7:4164 8:3258 >=9:24548}; CPU-REF 790272 px, lệch tối đa 63/255 (ca sắc 35/255, ca bo góc 63/255), phân bố {0:487368 1:149889 2:24063 3:18110 4:15990 5:13155 6:11059 7:8834 8:6800 >=9:55004}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2686621) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 18.40s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2686621) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 8081 pixel trong 134 ca, scale 1x nền trong suốt: 35356 pixel trong 253 ca, scale 1.25x nền đục: 14392 pixel trong 153 ca, scale 1.25x nền trong suốt: 49061 pixel trong 278 ca, scale 1.5x nền đục: 18346 pixel trong 146 ca, scale 1.5x nền trong suốt: 70840 pixel trong 279 ca, scale 2x nền đục: 33602 pixel trong 163 ca, scale 2x nền trong suốt: 104393 pixel trong 276 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2687664) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:650:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2687664) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:650:5:
  assertion `left == right` failed
    left: (4.0, 0.0)
   right: (8.0, 0.0)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 66/255 (ca sắc 36/255, ca bo góc 66/255), phân bố {0:83839 1:33744 2:7871 3:4978 4:4000 5:3223 6:2773 7:2436 8:1939 >=9:17197}; CPU-REF 449712 px, lệch tối đa 60/255 (ca sắc 37/255, ca bo góc 60/255), phân bố {0:252090 1:90248 2:15973 3:11228 4:9416 5:7748 6:6864 7:6311 8:4975 >=9:44859}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 67/255 (ca sắc 18/255, ca bo góc 67/255), phân bố {0:179669 1:46130 2:13738 3:9645 4:6915 5:5170 6:3610 7:3694 8:2596 >=9:16833}; CPU-REF 790272 px, lệch tối đa 68/255 (ca sắc 22/255, ca bo góc 68/255), phân bố {0:554215 1:109195 2:25769 3:19739 4:14715 5:11183 6:8154 7:8069 8:5355 >=9:33878}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 114/255 (ca sắc 55/255, ca bo góc 114/255), phân bố {0:153655 1:52318 2:10257 3:6764 4:5469 5:4597 6:4070 7:3693 8:3652 >=9:43525}; CPU-REF 790272 px, lệch tối đa 115/255 (ca sắc 58/255, ca bo góc 115/255), phân bố {0:483635 1:142036 2:18299 3:12530 4:9983 5:8373 6:8649 7:8245 8:8514 >=9:90008}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2687677) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 18.52s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2687677) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1.25x nền đục: 6509 pixel trong 90 ca, scale 1.25x nền trong suốt: 32857 pixel trong 234 ca, scale 1.5x nền đục: 23579 pixel trong 168 ca, scale 1.5x nền trong suốt: 79292 pixel trong 285 ca, scale 2x nền đục: 71842 pixel trong 241 ca, scale 2x nền trong suốt: 159533 pixel trong 321 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2688178) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:645:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2688178) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:645:5:
  assertion `left == right` failed
    left: [10.0, 38.0, 88.0, 68.0]
   right: [22.0, 34.0, 88.0, 68.0]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2688191) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2688191) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 75/255 > dung sai 6/255 tại (66, 29) kênh 2: thật 87, kỳ vọng 162; 1797 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:71788 1:23330 2:3724 3:2172 4:2032 5:1771 6:1463 7:1393 8:1213 >=9:53114}; CPU-REF 449712 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:207372 1:55317 2:9262 3:5018 4:4070 5:3902 6:3590 7:3729 8:2987 >=9:154465}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 194/255 (ca sắc 144/255, ca bo góc 194/255), phân bố {0:156951 1:38046 2:7810 3:4646 4:3984 5:3713 6:3288 7:2773 8:2379 >=9:64410}; CPU-REF 790272 px, lệch tối đa 197/255 (ca sắc 144/255, ca bo góc 197/255), phân bố {0:451079 1:80255 2:17654 3:12011 4:11289 5:9282 6:8101 7:7066 8:6481 >=9:187054}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:136120 1:43952 2:8731 3:4917 4:3701 5:2792 6:2348 7:2155 8:1974 >=9:81310}; CPU-REF 790272 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:404596 1:98269 2:14637 3:9790 4:8103 5:6976 6:6404 7:5207 8:4697 >=9:231593}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2688263) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 19.78s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2688263) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 81103 pixel trong 362 ca, scale 1x nền trong suốt: 99063 pixel trong 388 ca, scale 1.25x nền đục: 121161 pixel trong 356 ca, scale 1.25x nền trong suốt: 145958 pixel trong 383 ca, scale 1.5x nền đục: 178804 pixel trong 366 ca, scale 1.5x nền trong suốt: 218726 pixel trong 388 ca, scale 2x nền đục: 272114 pixel trong 358 ca, scale 2x nền trong suốt: 329638 pixel trong 383 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2690952) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:645:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2690952) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:645:5:
  assertion `left == right` failed
    left: [30.0, 42.0, 72.0, 52.0]
   right: [22.0, 34.0, 88.0, 68.0]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2690975) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.21s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2690975) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 78/255 > dung sai 6/255 tại (25, 32) kênh 2: thật 162, kỳ vọng 84; 1323 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 250/255, ca bo góc 255/255), phân bố {0:80343 1:24684 2:2844 3:2014 4:1864 5:1551 6:997 7:868 8:636 >=9:46199}; CPU-REF 449712 px, lệch tối đa 255/255 (ca sắc 250/255, ca bo góc 255/255), phân bố {0:227017 1:66026 2:7347 3:3589 4:2852 5:3372 6:2776 7:2208 8:1618 >=9:132907}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 203/255 (ca sắc 87/255, ca bo góc 203/255), phân bố {0:160972 1:38617 2:7059 3:5004 4:4547 5:4052 6:3230 7:2759 8:2470 >=9:59290}; CPU-REF 790272 px, lệch tối đa 195/255 (ca sắc 87/255, ca bo góc 195/255), phân bố {0:479006 1:85135 2:10491 3:9477 4:9494 5:8239 6:7610 7:7476 8:7147 >=9:166197}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 225/255, ca bo góc 255/255), phân bố {0:141771 1:45671 2:6171 3:2840 4:3301 5:2475 6:1791 7:1722 8:1554 >=9:80704}; CPU-REF 790272 px, lệch tối đa 255/255 (ca sắc 226/255, ca bo góc 255/255), phân bố {0:429284 1:114110 2:9855 3:5038 4:4200 5:3770 6:3806 7:3481 8:3581 >=9:213147}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2691057) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 19.95s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2691057) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 70294 pixel trong 265 ca, scale 1x nền trong suốt: 86380 pixel trong 297 ca, scale 1.25x nền đục: 105695 pixel trong 275 ca, scale 1.25x nền trong suốt: 129475 pixel trong 303 ca, scale 1.5x nền đục: 152751 pixel trong 262 ca, scale 1.5x nền trong suốt: 184766 pixel trong 288 ca, scale 2x nền đục: 247248 pixel trong 272 ca, scale 2x nền trong suốt: 305407 pixel trong 302 ca; xem các dòng LỆCH và MEASURED ở trên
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
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:112728 1:32465 2:1329 3:373 4:297 5:245 6:528 7:564 8:270 >=9:13201}; CPU-REF 449712 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:311553 1:93355 2:2820 3:746 4:600 5:615 6:1936 7:1826 8:649 >=9:35612}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 131/255 (ca sắc 77/255, ca bo góc 131/255), phân bố {0:216444 1:48515 2:1694 3:2560 4:1261 5:1028 6:1062 7:1709 8:2055 >=9:11672}; CPU-REF 790272 px, lệch tối đa 129/255 (ca sắc 77/255, ca bo góc 129/255), phân bố {0:618591 1:114963 2:3339 3:3495 4:2765 5:2490 6:2255 7:6309 8:5960 >=9:30105}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 177/255, ca bo góc 255/255), phân bố {0:206387 1:54506 2:1890 3:1595 4:997 5:420 6:995 7:405 8:483 >=9:20322}; CPU-REF 790272 px, lệch tối đa 255/255 (ca sắc 177/255, ca bo góc 255/255), phân bố {0:583764 1:143201 2:3976 3:1420 4:890 5:731 6:2991 7:663 8:773 >=9:51863}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2692822) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.17s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2692822) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 19864 pixel trong 161 ca, scale 1x nền trong suốt: 28005 pixel trong 224 ca, scale 1.25x nền đục: 21016 pixel trong 153 ca, scale 1.25x nền trong suốt: 29987 pixel trong 206 ca, scale 1.5x nền đục: 42397 pixel trong 162 ca, scale 1.5x nền trong suốt: 52287 pixel trong 211 ca, scale 2x nền đục: 58052 pixel trong 171 ca, scale 2x nền trong suốt: 77710 pixel trong 221 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2696240) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.29s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2696240) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 63/255 > dung sai 6/255 tại (13, 7) kênh 1: thật 90, kỳ vọng 153; 1100 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::inner_shadow_matches_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 227/255, ca bo góc 255/255), phân bố {0:105316 1:21947 2:611 3:138 4:95 5:150 6:172 7:263 8:159 >=9:33149}; CPU-REF 449712 px, lệch tối đa 255/255 (ca sắc 228/255, ca bo góc 255/255), phân bố {0:288931 1:65746 2:1581 3:545 4:260 5:502 6:297 7:804 8:504 >=9:90542}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 224/255 (ca sắc 143/255, ca bo góc 224/255), phân bố {0:198825 1:32594 2:531 3:486 4:553 5:563 6:695 7:393 8:749 >=9:52611}; CPU-REF 790272 px, lệch tối đa 224/255 (ca sắc 143/255, ca bo góc 224/255), phân bố {0:570394 1:76742 2:1438 3:1175 4:1791 5:1721 6:2125 7:1171 8:2101 >=9:131614}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:192803 1:37582 2:938 3:249 4:252 5:256 6:522 7:240 8:377 >=9:54781}; CPU-REF 790272 px, lệch tối đa 255/255 (ca sắc 255/255, ca bo góc 255/255), phân bố {0:545552 1:99420 2:2093 3:738 4:720 5:783 6:1705 7:717 8:1153 >=9:137391}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2696332) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 18.51s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2696332) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 56804 pixel trong 320 ca, scale 1x nền trong suốt: 58637 pixel trong 322 ca, scale 1.25x nền đục: 78219 pixel trong 321 ca, scale 1.25x nền trong suốt: 80347 pixel trong 324 ca, scale 1.5x nền đục: 122292 pixel trong 320 ca, scale 1.5x nền trong suốt: 125728 pixel trong 325 ca, scale 2x nền đục: 190475 pixel trong 321 ca, scale 2x nền trong suốt: 196224 pixel trong 330 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference' (2696810) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.27s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference' (2696810) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 53/255 > dung sai 6/255 tại (19, 44) kênh 1: thật 153, kỳ vọng 100; 216 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:89795 1:29984 2:3820 3:2923 4:2241 5:1784 6:1472 7:1106 8:856 >=9:28019}; CPU-REF 449712 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:258596 1:78713 2:8780 3:4812 4:3953 5:3393 6:2647 7:2871 8:2536 >=9:83411}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 160/255 (ca sắc 1/255, ca bo góc 160/255), phân bố {0:183335 1:43372 2:7689 3:4520 4:3692 5:2580 6:2442 7:2134 8:1959 >=9:36277}; CPU-REF 790272 px, lệch tối đa 197/255 (ca sắc 1/255, ca bo góc 197/255), phân bố {0:540021 1:98905 2:13980 3:9658 4:7560 5:5877 6:5134 7:4768 8:4853 >=9:99516}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 3/255, ca bo góc 255/255), phân bố {0:162606 1:49259 2:7603 3:5058 4:3479 5:3123 6:2672 7:2313 8:2124 >=9:49763}; CPU-REF 790272 px, lệch tối đa 255/255 (ca sắc 3/255, ca bo góc 255/255), phân bố {0:494517 1:122045 2:12781 3:7754 4:5756 5:4925 6:4372 7:3654 8:3428 >=9:131040}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2696882) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 18.57s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2696882) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 33887 pixel trong 190 ca, scale 1x nền trong suốt: 49211 pixel trong 234 ca, scale 1.25x nền đục: 61457 pixel trong 200 ca, scale 1.25x nền trong suốt: 80961 pixel trong 246 ca, scale 1.5x nền đục: 90089 pixel trong 211 ca, scale 1.5x nền trong suốt: 118799 pixel trong 245 ca, scale 2x nền đục: 149507 pixel trong 211 ca, scale 2x nền trong suốt: 192322 pixel trong 258 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference' (2698088) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.26s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference' (2698088) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 17/255 > dung sai 6/255 tại (55, 20) kênh 1: thật 132, kỳ vọng 115; 14 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 113/255 (ca sắc 2/255, ca bo góc 113/255), phân bố {0:108888 1:42225 2:3605 3:1542 4:979 5:735 6:640 7:456 8:393 >=9:2537}; CPU-REF 449712 px, lệch tối đa 120/255 (ca sắc 2/255, ca bo góc 120/255), phân bố {0:303116 1:114085 2:11209 3:5109 4:3083 5:2086 6:1623 7:1154 8:864 >=9:7383}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 79/255 (ca sắc 1/255, ca bo góc 79/255), phân bố {0:220174 1:58092 2:4050 3:1860 4:848 5:628 6:449 7:434 8:293 >=9:1172}; CPU-REF 790272 px, lệch tối đa 81/255 (ca sắc 1/255, ca bo góc 81/255), phân bố {0:627628 1:136600 2:7703 3:5488 4:2828 5:2183 6:1532 7:1429 8:954 >=9:3927}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 148/255 (ca sắc 3/255, ca bo góc 148/255), phân bố {0:193398 1:73720 2:8103 3:3367 4:1828 5:1140 6:1030 7:719 8:667 >=9:4028}; CPU-REF 790272 px, lệch tối đa 146/255 (ca sắc 3/255, ca bo góc 146/255), phân bố {0:561364 1:179242 2:15735 3:6867 4:3907 5:2389 6:2277 7:2328 8:2191 >=9:13972}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2698160) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 17.99s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2698160) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 1853 pixel trong 52 ca, scale 1x nền trong suốt: 4885 pixel trong 89 ca, scale 1.25x nền đục: 2720 pixel trong 84 ca, scale 1.25x nền trong suốt: 6869 pixel trong 115 ca, scale 1.5x nền đục: 4643 pixel trong 71 ca, scale 1.5x nền trong suốt: 12787 pixel trong 114 ca, scale 2x nền đục: 8209 pixel trong 72 ca, scale 2x nền trong suốt: 23905 pixel trong 112 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'graphics::effect::tests::css_halves_the_blur_and_matches_new' (2698942) panicked at crates/macon-engine/src/graphics/effect.rs:157:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::effect::tests::css_halves_the_blur_and_matches_new' (2698942) panicked at crates/macon-engine/src/graphics/effect.rs:157:9:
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
  thread 'gpu::shadow::tests::effect_chain_bounds_by_hand' (2699094) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:773:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::effect_chain_bounds_by_hand' (2699094) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:773:13:
  scale 1 BoxShadow { offset: Point { x: 3.0, y: 5.0 }, sigma: 2.0, spread: 0.0, color: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.5 } }: [10.0, 22.0, 46.0, 36.0] ≠ [6.0, 18.0, 54.0, 44.0]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::shadow::tests::effect_chain_bounds_by_hand ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level' (2699107) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:849:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level' (2699107) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:849:13:
  seed 0x5eed00195ad00001 ca 0: pixel (-1, 27) ngoài biên PixelBox { x0: -2, y0: 28, x1: 29, y1: 90 } có bóng 0.004770821640538018; BoxShadow { offset: Point { x: -4.3251824, y: 8.411372 }, sigma: 5.889684, spread: 4.518414, color: Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 } } scale 1
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 52/255 (ca sắc 7/255, ca bo góc 52/255), phân bố {0:113806 1:42076 2:2405 3:762 4:533 5:458 6:329 7:325 8:178 >=9:1128}; CPU-REF 449712 px, lệch tối đa 62/255 (ca sắc 7/255, ca bo góc 62/255), phân bố {0:311312 1:119404 2:6740 3:2396 4:1710 5:1368 6:1033 7:1105 8:620 >=9:4024}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 21/255 (ca sắc 7/255, ca bo góc 21/255), phân bố {0:230084 1:53553 2:1967 3:979 4:545 5:283 6:174 7:116 8:121 >=9:178}; CPU-REF 790272 px, lệch tối đa 22/255 (ca sắc 7/255, ca bo góc 22/255), phân bố {0:648353 1:128874 2:5431 3:3080 4:1689 5:975 6:527 7:457 8:322 >=9:564}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 79/255 (ca sắc 18/255, ca bo góc 79/255), phân bố {0:205656 1:71247 2:4530 3:1384 4:1047 5:683 6:587 7:483 8:374 >=9:2009}; CPU-REF 790272 px, lệch tối đa 80/255 (ca sắc 19/255, ca bo góc 80/255), phân bố {0:573396 1:187010 2:10278 3:3844 4:2954 5:2140 6:1918 7:1439 8:1253 >=9:6040}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2699120) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 20.12s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2699120) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 264 pixel trong 7 ca, scale 1x nền trong suốt: 2479 pixel trong 54 ca, scale 1.25x nền đục: 215 pixel trong 14 ca, scale 1.25x nền trong suốt: 3730 pixel trong 61 ca, scale 1.5x nền đục: 792 pixel trong 11 ca, scale 1.5x nền trong suốt: 7532 pixel trong 69 ca, scale 2x nền đục: 1926 pixel trong 19 ca, scale 2x nền trong suốt: 12117 pixel trong 81 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2701844) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:649:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2701844) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:649:5:
  assertion `left == right` failed
    left: (12.0, 12.0)
   right: (12.0, 16.0)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:111902 1:41608 2:3079 3:1255 4:866 5:478 6:344 7:314 8:293 >=9:1861}; CPU-REF 449712 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:307092 1:115359 2:9960 3:4195 4:2798 5:1476 6:1048 7:926 8:759 >=9:6099}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 157/255 (ca sắc 1/255, ca bo góc 157/255), phân bố {0:225282 1:55813 2:2610 3:1231 4:642 5:484 6:314 7:206 8:188 >=9:1230}; CPU-REF 790272 px, lệch tối đa 157/255 (ca sắc 1/255, ca bo góc 157/255), phân bố {0:637308 1:133166 2:6642 3:4157 4:2005 5:1473 6:1102 7:649 8:545 >=9:3225}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 3/255, ca bo góc 255/255), phân bố {0:199732 1:72091 2:6164 3:2144 4:1358 5:1070 6:699 7:643 8:422 >=9:3677}; CPU-REF 790272 px, lệch tối đa 255/255 (ca sắc 3/255, ca bo góc 255/255), phân bố {0:570004 1:179426 2:12759 3:4922 4:3395 5:2404 6:2390 7:2239 8:1491 >=9:11242}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2701859) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 20.70s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2701859) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 1007 pixel trong 48 ca, scale 1x nền trong suốt: 2922 pixel trong 74 ca, scale 1.25x nền đục: 2501 pixel trong 72 ca, scale 1.25x nền trong suốt: 5704 pixel trong 105 ca, scale 1.5x nền đục: 3646 pixel trong 79 ca, scale 1.5x nền trong suốt: 10252 pixel trong 99 ca, scale 2x nền đục: 6043 pixel trong 87 ca, scale 2x nền trong suốt: 19714 pixel trong 115 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2704007) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:657:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2704007) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:657:5:
  assertion `left == right` failed
    left: (16.0, 4.0)
   right: (8.0, 4.0)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::inner_shadow_matches_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2704020) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2704020) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 32/255 > dung sai 6/255 tại (8, 7) kênh 1: thật 153, kỳ vọng 121; 11 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::inner_shadow_matches_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 33/255, ca bo góc 255/255), phân bố {0:118118 1:38176 2:1187 3:273 4:247 5:150 6:150 7:146 8:140 >=9:3413}; CPU-REF 449712 px, lệch tối đa 255/255 (ca sắc 36/255, ca bo góc 255/255), phân bố {0:324578 1:107661 2:3509 3:818 4:714 5:536 6:471 7:448 8:380 >=9:10597}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 167/255 (ca sắc 69/255, ca bo góc 167/255), phân bố {0:231828 1:52772 2:1080 3:451 4:322 5:146 6:121 7:117 8:109 >=9:1054}; CPU-REF 790272 px, lệch tối đa 120/255 (ca sắc 75/255, ca bo góc 120/255), phân bố {0:655394 1:126657 2:2843 3:1498 4:951 5:394 6:289 7:344 8:222 >=9:1680}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 255/255 (ca sắc 158/255, ca bo góc 255/255), phân bố {0:214516 1:67517 2:2954 3:447 4:241 5:185 6:232 7:95 8:109 >=9:1704}; CPU-REF 790272 px, lệch tối đa 219/255 (ca sắc 167/255, ca bo góc 219/255), phân bố {0:600782 1:176879 2:5011 3:1110 4:613 5:611 6:915 7:405 8:380 >=9:3566}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2704092) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 21.81s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2704092) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 2690 pixel trong 32 ca, scale 1x nền trong suốt: 3036 pixel trong 39 ca, scale 1.25x nền đục: 3011 pixel trong 43 ca, scale 1.25x nền trong suốt: 3651 pixel trong 47 ca, scale 1.5x nền đục: 13814 pixel trong 55 ca, scale 1.5x nền trong suốt: 15171 pixel trong 64 ca, scale 2x nền đục: 3558 pixel trong 46 ca, scale 2x nền trong suốt: 6307 pixel trong 59 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2707118) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:651:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius' (2707118) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:651:5:
  assertion `left == right` failed
    left: [1.0, 0.0, 0.0, 0.5]
   right: [0.5, 0.0, 0.0, 0.5]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2707131) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference' (2707131) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 21/255 > dung sai 6/255 tại (26, 31) kênh 0: thật 235, kỳ vọng 214; 957 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 173/255 (ca sắc 130/255, ca bo góc 173/255), phân bố {0:105444 1:9258 2:1336 3:1076 4:1273 5:1137 6:1994 7:985 8:418 >=9:39079}; CPU-REF 449712 px, lệch tối đa 159/255 (ca sắc 117/255, ca bo góc 159/255), phân bố {0:287221 1:25337 2:5082 3:2349 4:3003 5:2863 6:7324 7:3618 8:1388 >=9:111527}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 149/255 (ca sắc 127/255, ca bo góc 149/255), phân bố {0:154505 1:24514 2:7091 3:5571 4:4606 5:4789 6:3589 7:3445 8:2776 >=9:77114}; CPU-REF 790272 px, lệch tối đa 149/255 (ca sắc 107/255, ca bo góc 149/255), phân bố {0:461492 1:53745 2:12447 3:10878 4:11116 5:10402 6:6501 7:8005 8:7607 >=9:208079}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 162/255 (ca sắc 162/255, ca bo góc 155/255), phân bố {0:193923 1:19508 2:2750 3:2090 4:1801 5:1485 6:1029 7:976 8:965 >=9:63473}; CPU-REF 790272 px, lệch tối đa 162/255 (ca sắc 162/255, ca bo góc 154/255), phân bố {0:541979 1:44711 2:5624 3:6725 4:6555 5:4059 6:2668 7:3445 8:3113 >=9:171393}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2707222) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 19.32s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2707222) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 99407 pixel trong 406 ca, scale 1x nền trong suốt: 78753 pixel trong 378 ca, scale 1.25x nền đục: 128769 pixel trong 377 ca, scale 1.25x nền trong suốt: 98784 pixel trong 352 ca, scale 1.5x nền đục: 194669 pixel trong 394 ca, scale 1.5x nền trong suốt: 159354 pixel trong 373 ca, scale 2x nền đục: 308319 pixel trong 386 ca, scale 2x nền trong suốt: 244673 pixel trong 357 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'gpu::shadow::tests::skip_conditions_follow_the_adr' (2708067) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:180:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::skip_conditions_follow_the_adr' (2708067) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:180:13:
  assertion `left == right` failed: BoxShadow { offset: Point { x: -0.0, y: 0.0 }, sigma: 0.0, spread: 0.0, color: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.5 } }
    left: None
   right: Some(Identity)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::x11_sharp_shadows_and_skips --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED x11 visible 0: 1/255
  MEASURED x11 visible 1: 1/255
  MEASURED x11 visible 2: 0/255
  thread 'offscreen::shadow_tests::x11_sharp_shadows_and_skips' (2708080) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:623:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.20s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::x11_sharp_shadows_and_skips' (2708080) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:623:9:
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
  thread 'gpu::shadow::tests::skip_conditions_follow_the_adr' (2708580) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:173:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::skip_conditions_follow_the_adr' (2708580) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:173:5:
  assertion `left == right` failed
    left: Some(Identity)
   right: Some(Empty)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::x11_sharp_shadows_and_skips --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED x11 visible 0: 1/255
  MEASURED x11 visible 1: 1/255
  MEASURED x11 visible 2: 0/255
  thread 'offscreen::shadow_tests::x11_sharp_shadows_and_skips' (2708593) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:636:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.25s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::x11_sharp_shadows_and_skips' (2708593) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:636:5:
  assertion `left == right` failed
    left: 0
   right: 1
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 145/255 (ca sắc 2/255, ca bo góc 145/255), phân bố {0:119921 1:40645 2:1191 3:50 4:33 5:19 6:12 7:4 >=9:125}; CPU-REF 449712 px, lệch tối đa 28/255 (ca sắc 2/255, ca bo góc 28/255), phân bố {0:330247 1:115282 2:3685 3:192 4:110 5:67 6:40 7:17 8:4 >=9:68}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 105/255 (ca sắc 1/255, ca bo góc 105/255), phân bố {0:233675 1:52516 2:173 3:54 4:43 5:75 6:67 7:51 8:61 >=9:1285}; CPU-REF 790272 px, lệch tối đa 31/255 (ca sắc 1/255, ca bo góc 31/255), phân bố {0:661581 1:126714 2:340 3:254 4:210 5:142 6:141 7:89 8:67 >=9:734}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 244/255 (ca sắc 3/255, ca bo góc 244/255), phân bố {0:214888 1:68319 2:2738 3:263 4:77 5:29 6:46 7:34 8:38 >=9:1568}; CPU-REF 790272 px, lệch tối đa 251/255 (ca sắc 3/255, ca bo góc 251/255), phân bố {0:604194 1:178608 2:5081 3:277 4:166 5:129 6:126 7:95 8:88 >=9:1508}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2708684) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 17.95s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2708684) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 325 pixel trong 4 ca, scale 1x nền trong suốt: 1194 pixel trong 10 ca, scale 1.25x nền đục: 1323 pixel trong 9 ca, scale 1.25x nền trong suốt: 2250 pixel trong 10 ca, scale 1.5x nền đục: 91 pixel trong 4 ca, scale 1.5x nền trong suốt: 218 pixel trong 7 ca, scale 2x nền đục: 2287 pixel trong 10 ca, scale 2x nền trong suốt: 3331 pixel trong 13 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape' (2709568) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:727:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.36s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape' (2709568) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:727:9:
  assertion `left == right` failed: R false
    left: 0
   right: 2
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge' (2709698) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1477:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.20s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge' (2709698) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1477:17:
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
  thread 'offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape' (2709950) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:740:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.40s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape' (2709950) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:740:9:
  assertion `left == right` failed
    left: 0
   right: 2
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge' (2710082) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1489:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.23s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge' (2710082) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1489:9:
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
  thread 'offscreen::shadow_tests::shadow_changes_are_damaged_and_r_matches_direct' (2710311) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:885:25:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.33s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::shadow_changes_are_damaged_and_r_matches_direct' (2710311) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:885:25:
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
  thread 'gpu::pipeline::tests::shadow_fragment_reads_no_interpolated_varying' (2710630) panicked at crates/macon-engine/src/gpu/pipeline.rs:337:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::pipeline::tests::shadow_fragment_reads_no_interpolated_varying' (2710630) panicked at crates/macon-engine/src/gpu/pipeline.rs:337:9:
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
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2712671) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.78s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::inner_shadow_matches_the_reference' (2712671) panicked at crates/macon-engine/src/graphics/shadow_ref.rs:1205:9:
  lệch 63/255 > dung sai 6/255 tại (12, 6) kênh 1: thật 90, kỳ vọng 153; 269 pixel quá dung sai
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::shadow_tests::inner_shadow_matches_the_reference ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 229/255 (ca sắc 218/255, ca bo góc 229/255), phân bố {0:119295 1:38973 2:1128 3:57 4:29 5:30 6:29 7:33 8:37 >=9:2389}; CPU-REF 449712 px, lệch tối đa 229/255 (ca sắc 218/255, ca bo góc 229/255), phân bố {0:328662 1:111564 2:3392 3:134 4:96 5:84 6:99 7:105 8:68 >=9:5508}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 180/255 (ca sắc 114/255, ca bo góc 180/255), phân bố {0:232615 1:51318 2:73 3:102 4:100 5:89 6:59 7:53 8:69 >=9:3522}; CPU-REF 790272 px, lệch tối đa 172/255 (ca sắc 114/255, ca bo góc 172/255), phân bố {0:656154 1:123875 2:190 3:175 4:306 5:328 6:250 7:262 8:177 >=9:8555}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 235/255 (ca sắc 199/255, ca bo góc 235/255), phân bố {0:215026 1:66503 2:2377 3:65 4:12 5:26 6:24 7:16 8:7 >=9:3944}; CPU-REF 790272 px, lệch tối đa 235/255 (ca sắc 199/255, ca bo góc 235/255), phân bố {0:602072 1:173182 2:4667 3:168 4:24 5:52 6:52 7:98 8:31 >=9:9926}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2712822) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 22.90s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2712822) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 3572 pixel trong 70 ca, scale 1x nền trong suốt: 3823 pixel trong 72 ca, scale 1.25x nền đục: 4826 pixel trong 69 ca, scale 1.25x nền trong suốt: 5302 pixel trong 70 ca, scale 1.5x nền đục: 7371 pixel trong 77 ca, scale 1.5x nền trong suốt: 8148 pixel trong 80 ca, scale 2x nền đục: 12638 pixel trong 80 ca, scale 2x nền trong suốt: 14022 pixel trong 82 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'gpu::shadow::tests::codex_r2_extreme_offsets_draw_the_clamped_shadow' (2714655) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:309:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::codex_r2_extreme_offsets_draw_the_clamped_shadow' (2714655) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:309:5:
  assertion `left == right` failed
    left: [10.0, -32758.0, 65576.0, 65566.0]
   right: [10.0, -16374.0, 32808.0, 32798.0]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random shadows scale 1.5x nền trong suốt: mô hình 162000 px, lệch tối đa 255/255 (ca sắc 2/255, ca bo góc 255/255), phân bố {0:114504 1:36575 2:1280 3:144 4:125 5:96 6:78 7:72 8:126 >=9:9000}; CPU-REF 449712 px, lệch tối đa 254/255 (ca sắc 2/255, ca bo góc 254/255), phân bố {0:313582 1:103705 2:3944 3:559 4:466 5:407 6:301 7:468 8:298 >=9:25982}
  MEASURED random shadows scale 2x nền đục: mô hình 288000 px, lệch tối đa 121/255 (ca sắc 1/255, ca bo góc 121/255), phân bố {0:223191 1:49970 2:583 3:317 4:443 5:334 6:373 7:554 8:1507 >=9:10728}; CPU-REF 790272 px, lệch tối đa 121/255 (ca sắc 1/255, ca bo góc 121/255), phân bố {0:625075 1:119799 2:2051 3:1321 4:1698 5:1512 6:1490 7:1636 8:1864 >=9:33826}
  MEASURED random shadows scale 2x nền trong suốt: mô hình 288000 px, lệch tối đa 253/255 (ca sắc 3/255, ca bo góc 253/255), phân bố {0:207769 1:62281 2:2681 3:245 4:251 5:133 6:149 7:120 8:198 >=9:14173}; CPU-REF 790272 px, lệch tối đa 253/255 (ca sắc 3/255, ca bo góc 253/255), phân bố {0:579249 1:157838 2:6080 3:1049 4:861 5:604 6:483 7:607 8:682 >=9:42819}
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2714671) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 22.63s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2714671) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1084:5:
  seed 0x5eed00195ad0b002: pixel lệch quá dung sai: scale 1x nền đục: 19290 pixel trong 38 ca, scale 1x nền trong suốt: 21554 pixel trong 39 ca, scale 1.25x nền đục: 16706 pixel trong 26 ca, scale 1.25x nền trong suốt: 18894 pixel trong 27 ca, scale 1.5x nền đục: 32018 pixel trong 35 ca, scale 1.5x nền trong suốt: 35946 pixel trong 36 ca, scale 2x nền đục: 50115 pixel trong 32 ca, scale 2x nền trong suốt: 58599 pixel trong 34 ca; xem các dòng LỆCH và MEASURED ở trên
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
  thread 'gpu::shadow::tests::out_of_domain_inputs_follow_the_table' (2717438) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:1871:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::shadow::tests::out_of_domain_inputs_follow_the_table' (2717438) panicked at crates/macon-engine/src/gpu/shadow/tests.rs:1871:9:
  seed 0x5eed00195ad00004 ca 11: RectPrimitive { rect: Rect { origin: Point { x: -8192.039, y: 142.9126 }, size: Size { width: 16.826416, height: 381.64142 } }, fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, corner_radius: 6.841465, border: None, paint: None, shadow: None, inner_shadow: None } BoxShadow { offset: Point { x: 0.005943455, y: 225.67052 }, sigma: 64.0, spread: 1.3920318e-5, color: Color { r: 0.19571619, g: 0.5584568, b: 0.37711528, a: 0.65169287 } } scale 2 Outer: plan_shadow Err(OutOfDomain) ≠ oracle Draw(Exact { kind: Outer, shape: [-16384.078, 285.8252, 33.652832, 763.28284], sh
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::shadow::tests::out_of_domain_inputs_follow_the_table ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_tests::large_shapes_at_the_domain_edge_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_tests::large_shapes_at_the_domain_edge_match_the_reference' (2717460) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1791:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 0.14s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_tests::large_shapes_at_the_domain_edge_match_the_reference' (2717460) panicked at crates/macon-engine/src/offscreen/shadow_tests.rs:1791:9:
  assertion `left == right` failed: (1) Codex r4 ở cận mới, σ 0
    left: (0, 1)
   right: (1, 0)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2717636) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1004:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out; finished in 2.84s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::shadow_random_tests::random_shadows_match_the_reference' (2717636) panicked at crates/macon-engine/src/offscreen/shadow_random_tests.rs:1004:13:
  assertion `left == right` failed: scale 1x nền đục: không bóng nào lùi hay ngoài miền
    left: 57
   right: 0
  ```

Dòng kết luận của lượt: `KIT_STATUS=0`.
