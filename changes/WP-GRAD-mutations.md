# WP-GRAD GRAD-b: bảng đột biến (4.4)

Bảng đầy đủ cho `WP-GRAD.md` mục 12.3: mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay đúng một
lần khớp), lệnh chạy riêng từng oracle dự kiến (`--exact`) và kết quả thật của lượt. Bộ vá là
[`WP-GRAD-mutations/run.py`](WP-GRAD-mutations/run.py) (danh sách `MUTANTS`; oracle dự kiến ghi trong kit TRƯỚC
khi chạy).

Lượt: home1 `gradb-fix1-mut-1215` (2026-12-15), cây `f13039d` của nhánh `feat/wp-grad-b` (sau sửa Codex gradb-r1),
lệnh `bash remote-check.sh <worktree> gradb-fix1-mut-1215 "python3 changes/WP-GRAD-mutations/run.py"`: kit chạy
trong bản sao `~/macon-build/gradb-fix1-mut-1215` (ngoài repo, xoá mã nguồn ở cuối lượt), adapter llvmpipe,
`MACON_REQUIRE_GPU=1`. Kết quả: `KIT_STATUS=0`, `REMOTE_EXIT=0`; lượt nền 15 oracle xanh; 20 đột biến, 46 lần
chạy oracle dự kiến, cả 46 đỏ (exit 101, đúng một test chạy, đỏ vì khẳng định trong test; không lần nào đỏ vì lỗi
biên dịch).

Phần dưới đây sinh bằng `python3 changes/WP-GRAD-mutations/run.py --report <log của lượt>`, không sửa tay. Chi
tiết mỗi lần chạy là các dòng kit giữ lại từ đầu ra cargo (`MEASURED`, `panicked`, `test result`, `error`; kit
cắt dòng dài ở 400 ký tự) và tối đa ba dòng đầu của thông báo panic (dòng có `| ` trong log).

## Lượt nền (cây không đột biến)

| oracle | nhị phân | exit | chạy 1 test | dòng `test result` |
|---|---|---:|---|---|
| `gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly` | `lib` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s` |
| `gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases` | `lib` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.07s` |
| `gpu::paint::tests::dedupe_needs_the_same_arc_and_the_same_geometry` | `lib` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s` |
| `gpu::paint::tests::frame_cap_allows_exactly_the_cap` | `lib` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s` |
| `gpu::paint::tests::paint_instance_keeps_geometry_and_border_and_sets_the_paint_words` | `lib` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s` |
| `offscreen::paint_tests::device_without_storage_buffers_falls_back_to_fill` | `lib` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.23s` |
| `offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame` | `lib` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.27s` |
| `offscreen::paint_tests::stop_only_changes_are_damaged` | `lib` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.31s` |
| `offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged` | `lib` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.36s` |
| `paint::gradient_rects_match_the_cpu_golden_at_every_scale` | `offscreen` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.44s` |
| `paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale` | `offscreen` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.49s` |
| `paint::random::random_gradient_rects_match_the_cpu_reference` | `offscreen` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 3.59s` |
| `paint::gradients_over_the_frame_stop_cap_fall_back_to_fill` | `offscreen` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.36s` |
| `paint::gradient_over_budget_falls_back_and_recovers` | `offscreen` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.27s` |
| `paint::frame_stop_cap_is_exact_for_a_two_stop_gradient` | `offscreen` | 0 | có | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.46s` |

Các dòng `MEASURED` của lượt nền:

```
MEASURED paint model: 15972 điểm so, 28 loại (gần điểm gián đoạn)
MEASURED gradient_1_25x default: max channel diff 1/255, 0 pixels over 3, 4 pixels on a discontinuity not compared ["(169,6) gpu [255, 255, 255, 255] ref [0, 0, 0, 255]", "(165,13) gpu [0, 0, 0, 255] ref [255, 255, 255, 255]", "(161,20) gpu [0, 0, 0, 255] ref [255, 255, 255, 255]", "(157,27) gpu [0, 0, 0, 255] ref [0, 0, 0, 255]"]
MEASURED gradient_1_5x software: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
MEASURED gradient_1_5x default: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
MEASURED gradient_2x software: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
MEASURED gradient_2x default: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
MEASURED extra_1_25x default: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
MEASURED extra_1_5x software: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
MEASURED extra_1_5x default: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
MEASURED extra_2x software: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
MEASURED extra_2x default: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
MEASURED random gradients: seed 0x5eed001967ad0b01, 2000 ca hợp lệ (mỗi ca >= 1 pixel chạm gradient được so, ít nhất 72 mỗi ca; 2 ca sinh lại vì 0 mẫu), 2523 hình (583 ca xa, 335 ca dùng chung gradient, 188 ca gradient trong suốt chồng), 2537100 pixel so (1005454 có gradient), 900 loại (gần điểm gián đoạn), 0 ngoài |t| <= 9, lệch tối đa 2/255, 3.5 s
```

## Đột biến

### D1: Repeat làm như Clamp

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    if spread == 1u {
-        return t - floor(t);
-    }
+    if spread == 1u {
+        return clamp(t, 0.0, 1.0);
+    }
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 244/255, 1765 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1186474) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.20s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1186474) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 1765 pixel lệch quá 3/255: ["(120,0) gpu [255, 255, 255, 255] ref [58, 58, 58, 255]", "(121,0) gpu [255, 255, 255, 255] ref [87, 87, 87, 255]", "(122,0) gpu [255, 255, 255, 255] ref [108, 108, 108, 255]", "(123,0) gpu [255, 255, 255, 255] ref [125, 125, 125, 255]", "(124,0) gpu [255, 255, 255, 255] ref [139, 139, 139, 255]", "(125,0) gpu [255, 255, 255, 255] ref [151, 151, 151, 255]", "(126,0) gpu [255, 255, 255, 255] ref [163, 163, 163, 255]", "(127,0) gpu [255, 255, 255, 255] ref [173, 173, 173, 255]", "(128,0) gpu [255, 255, 255, 255] ref [183, 183, 183, 255]", "(129,0
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1186606) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.55s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1186606) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 15 (368,10) gpu [101, 112, 159, 255] ref [47, 114, 121, 255]", "ca 15 (369,10) gpu [192, 36, 237, 255] ref [30, 56, 69, 255]", "ca 15 (370,10) gpu [192, 36, 237, 255] ref [30, 56, 69, 255]", "ca 15 (371,10) gpu [192, 36, 237, 255] ref [30, 56, 69, 255]", "ca 15 (372,10) gpu [192, 36, 237, 255] ref [30, 56, 69, 255]", "ca 15 (373,10) gpu [192, 36, 237, 255] ref [30, 56, 69, 255]", "ca 15 (374,10) gpu [59, 122, 134, 255] ref [49, 122, 129, 255]", "ca 15 (368,11) gpu [101, 112, 159, 255] ref [47, 114, 121, 255]"]; ca đầu tiên lệch: Case
      index: 15,
  ```

### D2: Reflect làm như Repeat

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    return select(m, 2.0 - m, m > 1.0);
+    return t - floor(t);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 221/255, 952 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1186757) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.21s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1186757) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 952 pixel lệch quá 3/255: ["(0,24) gpu [255, 249, 63, 255] ref [255, 63, 249, 255]", "(1,24) gpu [255, 237, 108, 255] ref [255, 108, 237, 255]", "(2,24) gpu [255, 225, 137, 255] ref [255, 137, 225, 255]", "(3,24) gpu [255, 211, 160, 255] ref [255, 160, 211, 255]", "(4,24) gpu [255, 196, 179, 255] ref [255, 179, 196, 255]", "(5,24) gpu [255, 179, 196, 255] ref [255, 196, 179, 255]", "(6,24) gpu [255, 160, 211, 255] ref [255, 211, 160, 255]", "(7,24) gpu [255, 137, 225, 255] ref [255, 225, 137, 255]", "(8,24) gpu [255, 108, 237, 255] ref [255, 237, 108, 255]", "(9,24) gpu [
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1186888) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.60s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1186888) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 5 (126,11) gpu [219, 170, 147, 255] ref [224, 167, 156, 255]", "ca 5 (127,11) gpu [160, 149, 109, 255] ref [192, 130, 159, 255]", "ca 5 (126,12) gpu [219, 171, 147, 255] ref [223, 167, 157, 255]", "ca 5 (127,12) gpu [160, 158, 108, 255] ref [190, 128, 167, 255]", "ca 5 (126,13) gpu [219, 173, 147, 255] ref [223, 167, 159, 255]", "ca 5 (127,13) gpu [160, 165, 107, 255] ref [188, 127, 174, 255]", "ca 5 (126,14) gpu [219, 174, 147, 255] ref [223, 167, 160, 255]", "ca 5 (127,14) gpu [161, 171, 107, 255] ref [186, 126, 180, 255]"]; ca đầu
      index: 5,
  ```

### D3: chuyển cứng lấy stop trước (>= thay >)

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if paint_f32(first + i * STOP_WORDS) > t {
+        if paint_f32(first + i * STOP_WORDS) >= t {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED extra_1x software: max channel diff 255/255, 288 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1187057) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.25s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1187057) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  extra_1x software: 288 pixel lệch quá 3/255: ["(40,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(41,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(42,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(43,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(44,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(45,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(74,0) gpu [0, 0, 255, 255] ref [255, 255, 255, 255]", "(75,0) gpu [0, 0, 255, 255] ref [255, 255, 255, 255]", "(76,0) gpu [0, 0, 255, 255] ref [255, 255, 255, 255]", "(77,0) gpu [0, 0, 255, 255] ref [255, 255, 255, 255]", "(78,0) gpu 
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1187187) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.55s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1187187) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 9 (221,9) gpu [207, 174, 31, 255] ref [77, 175, 170, 255]", "ca 9 (222,9) gpu [207, 174, 31, 255] ref [77, 175, 170, 255]", "ca 9 (223,9) gpu [207, 174, 31, 255] ref [77, 175, 170, 255]", "ca 9 (224,9) gpu [207, 174, 31, 255] ref [77, 175, 170, 255]", "ca 9 (225,9) gpu [207, 174, 31, 255] ref [77, 175, 170, 255]", "ca 9 (226,9) gpu [207, 174, 31, 255] ref [77, 175, 170, 255]", "ca 9 (227,9) gpu [207, 174, 31, 255] ref [77, 175, 170, 255]", "ca 9 (228,9) gpu [207, 174, 31, 255] ref [77, 175, 170, 255]"]; ca đầu tiên lệch: Case {
      index: 9,
  ```

### D4: đảo thứ tự stop khi mã hoá

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        for (stop, color) in paint.stops.iter().zip(paint.colors) {
+        for (stop, color) in paint.stops.iter().rev().zip(paint.colors.iter().rev()) {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1187384) panicked at crates/macon-engine/src/gpu/paint.rs:465:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1187384) panicked at crates/macon-engine/src/gpu/paint.rs:465:9:
  assertion `left == right` failed
    left: [1020054733, 0, 3204448256, 1065353216, 1065353216, 0, 0, 1056964608, 1056964608, 0, 1065353216, 0, 0, 1065353216]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases' (1187397) panicked at crates/macon-engine/src/gpu/paint.rs:973:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases' (1187397) panicked at crates/macon-engine/src/gpu/paint.rs:973:17:
  seed 0x5eed001967ad0001 ca 0 điểm [976.5, 1016.5] (scale 1, t 4.216033106354708): model [0.054717638, 0.58556855, 0.2923984, 1.0] → [66, 201, 147, 255], sample [0.1035781, 0.0012304438, 0.6582909, 1.0] → [91, 4, 212, 255]; paint Radial(RadialGradient { center: Point { x: 1064.6501, y: 1044.853 }, radius: 21.96324, table: StopTable { stops: [GradientStop { offset: 0.18373466, color: Color { r: 0.2593925, g: 0.7891309, b: 0.5770363, a: 1.0 } }, GradientStop { offset: 0.18373466, color: Color { r: 0.5670684, g: 0.53139985, b: 0.19728523, a: 1.0 } }, GradientStop { offset: 0.3806829, color: Color 
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 255/255, 7325 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1187488) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.21s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1187488) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 7325 pixel lệch quá 3/255: ["(0,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(1,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(2,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(3,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(4,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(5,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(6,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(7,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(8,0) gpu [0, 0, 255, 255] ref [253, 0, 40, 255]", "(9,0) gpu [0, 0, 255, 255] ref [248, 0, 71, 255]", "(10,0) gpu [0, 0, 255, 255] ref [243,
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

### D5: tải màu thẳng, nhân alpha sau nội suy

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            for channel in color {
+            let a = color[3];
+            let straight = if a > 0.0 { [color[0] / a, color[1] / a, color[2] / a, a] } else { [0.0; 4] };
+            for channel in &straight {
```

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    var color = gradient_color(in.position.xy, in.paint);
+    var color = gradient_color(in.position.xy, in.paint);
+    color = vec4(color.rgb * color.a, color.a);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1187759) panicked at crates/macon-engine/src/gpu/paint.rs:467:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1187759) panicked at crates/macon-engine/src/gpu/paint.rs:467:9:
  assertion `left == right` failed
    left: [1020054733, 0, 3204448256, 1065353216, 0, 1065353216, 0, 0, 1065353216, 1065353216, 0, 0, 1065353216, 1056964608]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 64/255, 1660 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1187872) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.20s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1187872) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 1660 pixel lệch quá 3/255: ["(44,0) gpu [24, 24, 25, 255] ref [25, 25, 44, 255]", "(45,0) gpu [24, 24, 28, 255] ref [25, 25, 67, 255]", "(46,0) gpu [23, 23, 33, 255] ref [24, 24, 83, 255]", "(47,0) gpu [23, 23, 39, 255] ref [24, 24, 97, 255]", "(48,0) gpu [22, 22, 47, 255] ref [23, 23, 108, 255]", "(49,0) gpu [22, 22, 55, 255] ref [23, 23, 118, 255]", "(50,0) gpu [21, 21, 63, 255] ref [22, 22, 127, 255]", "(51,0) gpu [21, 21, 71, 255] ref [21, 21, 135, 255]", "(52,0) gpu [20, 20, 79, 255] ref [21, 21, 143, 255]", "(53,0) gpu [19, 19, 87, 255] ref [20, 20, 150, 255]", "(54
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1188002) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.58s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1188002) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 8 (208,2) gpu [159, 125, 70, 255] ref [163, 124, 76, 255]", "ca 8 (209,2) gpu [160, 124, 75, 255] ref [165, 122, 83, 255]", "ca 8 (210,2) gpu [162, 122, 80, 255] ref [167, 121, 89, 255]", "ca 8 (211,2) gpu [164, 120, 87, 255] ref [169, 119, 95, 255]", "ca 8 (205,3) gpu [178, 151, 86, 255] ref [178, 153, 90, 255]", "ca 8 (208,3) gpu [177, 138, 83, 255] ref [186, 136, 100, 255]", "ca 8 (209,3) gpu [180, 133, 96, 255] ref [193, 130, 119, 255]", "ca 8 (210,3) gpu [184, 128, 112, 255] ref [200, 123, 135, 255]"]; ca đầu tiên lệch: Case {
      index: 8,
  ```

### D6: nội suy trong sRGB

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let ca = stop_color(a);
-    return ca + (stop_color(b) - ca) * f;
+    let ca = mut_to_srgb(stop_color(a));
+    return mut_to_linear(ca + (mut_to_srgb(stop_color(b)) - ca) * f);
```

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-@fragment
-fn fs_paint
+
+fn mut_to_srgb(c: vec4<f32>) -> vec4<f32> {
+    return vec4(pow(max(c.rgb, vec3(0.0)), vec3(1.0 / 2.2)), c.a);
+}
+fn mut_to_linear(c: vec4<f32>) -> vec4<f32> {
+    return vec4(pow(max(c.rgb, vec3(0.0)), vec3(2.2)), c.a);
+}
+
+@fragment
+fn fs_paint
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 76/255, 5663 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1188169) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.29s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1188169) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 5663 pixel lệch quá 3/255: ["(8,0) gpu [250, 0, 1, 255] ref [253, 0, 40, 255]", "(9,0) gpu [240, 0, 7, 255] ref [248, 0, 71, 255]", "(10,0) gpu [229, 0, 20, 255] ref [243, 0, 91, 255]", "(11,0) gpu [219, 0, 32, 255] ref [238, 0, 107, 255]", "(12,0) gpu [208, 0, 44, 255] ref [233, 0, 120, 255]", "(13,0) gpu [198, 0, 56, 255] ref [227, 0, 132, 255]", "(14,0) gpu [187, 0, 67, 255] ref [222, 0, 142, 255]", "(15,0) gpu [177, 0, 79, 255] ref [216, 0, 152, 255]", "(16,0) gpu [166, 0, 90, 255] ref [210, 0, 161, 255]", "(17,0) gpu [155, 0, 101, 255] ref [204, 0, 169, 255]", "(18,0
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1188299) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.58s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1188299) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 4 (100,2) gpu [180, 201, 203, 255] ref [182, 203, 209, 255]", "ca 4 (101,2) gpu [200, 223, 224, 255] ref [203, 226, 233, 255]", "ca 4 (102,2) gpu [199, 223, 222, 255] ref [203, 226, 232, 255]", "ca 4 (103,2) gpu [198, 221, 220, 255] ref [202, 225, 231, 255]", "ca 4 (104,2) gpu [196, 220, 218, 255] ref [201, 224, 230, 255]", "ca 4 (105,2) gpu [195, 218, 215, 255] ref [200, 223, 228, 255]", "ca 4 (106,2) gpu [186, 209, 205, 255] ref [191, 214, 219, 255]", "ca 4 (107,2) gpu [145, 163, 159, 255] ref [150, 167, 171, 255]"]; ca đầu tiên lệ
      index: 4,
  ```

### D7: Clamp bỏ kẹp t

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        return clamp(t, 0.0, 1.0);
+        return t;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED extra_1x software: max channel diff 255/255, 144 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1188470) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.25s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1188470) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  extra_1x software: 144 pixel lệch quá 3/255: ["(40,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(41,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(42,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(43,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(44,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(45,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(40,1) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(41,1) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(42,1) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(43,1) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(44,1) gpu [255, 0, 0, 255] ref [
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

### D8: header_word lệch 1 từ

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    words[4..8].copy_from_slice(&[header_word, paint.stop_count(), flags, 0]);
+    words[4..8].copy_from_slice(&[header_word + 1, paint.stop_count(), flags, 0]);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::paint_instance_keeps_geometry_and_border_and_sets_the_paint_words --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::paint_instance_keeps_geometry_and_border_and_sets_the_paint_words' (1188743) panicked at crates/macon-engine/src/gpu/paint.rs:754:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::paint_instance_keeps_geometry_and_border_and_sets_the_paint_words' (1188743) panicked at crates/macon-engine/src/gpu/paint.rs:754:9:
  assertion `left == right` failed
    left: [45, 3, 11, 0]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 255/255, 7488 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1188833) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.29s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1188833) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 7488 pixel lệch quá 3/255: ["(0,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(1,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(2,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(3,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(4,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(5,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(6,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(7,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(8,0) gpu [0, 0, 255, 255] ref [253, 0, 40, 255]", "(9,0) gpu [0, 0, 255, 255] ref [248, 0, 71, 255]", "(10,0) gpu [0, 0, 255, 255] ref [243,
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1188963) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.62s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1188963) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 0 (5,16) gpu [149, 173, 154, 255] ref [126, 174, 108, 255]", "ca 0 (6,16) gpu [149, 173, 154, 255] ref [126, 174, 108, 255]", "ca 0 (7,16) gpu [149, 173, 154, 255] ref [126, 174, 108, 255]", "ca 0 (8,16) gpu [149, 173, 154, 255] ref [126, 174, 108, 255]", "ca 0 (9,16) gpu [149, 173, 154, 255] ref [126, 174, 108, 255]", "ca 0 (10,16) gpu [149, 173, 154, 255] ref [126, 174, 108, 255]", "ca 0 (11,16) gpu [149, 173, 154, 255] ref [126, 174, 108, 255]", "ca 0 (12,16) gpu [149, 173, 154, 255] ref [126, 174, 108, 255]"]; ca đầu tiên lệch: C
      index: 0,
  ```

### D9: stride stop 4 từ thay 5 (shader)

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-const STOP_WORDS: u32 = 5u;
+const STOP_WORDS: u32 = 4u;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 255/255, 6528 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1189135) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.28s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1189135) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 6528 pixel lệch quá 3/255: ["(8,0) gpu [255, 0, 0, 255] ref [253, 0, 40, 255]", "(9,0) gpu [255, 0, 0, 255] ref [248, 0, 71, 255]", "(10,0) gpu [255, 0, 0, 255] ref [243, 0, 91, 255]", "(11,0) gpu [255, 0, 0, 255] ref [238, 0, 107, 255]", "(12,0) gpu [255, 0, 0, 255] ref [233, 0, 120, 255]", "(13,0) gpu [255, 0, 0, 255] ref [227, 0, 132, 255]", "(14,0) gpu [255, 0, 0, 255] ref [222, 0, 142, 255]", "(15,0) gpu [255, 0, 0, 255] ref [216, 0, 152, 255]", "(16,0) gpu [255, 0, 0, 255] ref [210, 0, 161, 255]", "(17,0) gpu [255, 0, 0, 255] ref [204, 0, 169, 255]", "(18,0) gpu [25
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1189265) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.58s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1189265) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 0 (5,16) gpu [155, 204, 145, 255] ref [126, 174, 108, 255]", "ca 0 (6,16) gpu [155, 204, 145, 255] ref [126, 174, 108, 255]", "ca 0 (7,16) gpu [155, 204, 145, 255] ref [126, 174, 108, 255]", "ca 0 (8,16) gpu [155, 204, 145, 255] ref [126, 174, 108, 255]", "ca 0 (9,16) gpu [155, 204, 145, 255] ref [126, 174, 108, 255]", "ca 0 (10,16) gpu [155, 204, 145, 255] ref [126, 174, 108, 255]", "ca 0 (11,16) gpu [155, 204, 145, 255] ref [126, 174, 108, 255]", "ca 0 (12,16) gpu [155, 204, 145, 255] ref [126, 174, 108, 255]"]; ca đầu tiên lệch: C
      index: 0,
  ```

### D10: count - 1 (shader)

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let count = min(paint.y, MAX_STOPS);
+    let count = min(paint.y - 1u, MAX_STOPS);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 255/255, 5912 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1189432) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.23s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1189432) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 5912 pixel lệch quá 3/255: ["(8,0) gpu [255, 0, 0, 255] ref [253, 0, 40, 255]", "(9,0) gpu [255, 0, 0, 255] ref [248, 0, 71, 255]", "(10,0) gpu [255, 0, 0, 255] ref [243, 0, 91, 255]", "(11,0) gpu [255, 0, 0, 255] ref [238, 0, 107, 255]", "(12,0) gpu [255, 0, 0, 255] ref [233, 0, 120, 255]", "(13,0) gpu [255, 0, 0, 255] ref [227, 0, 132, 255]", "(14,0) gpu [255, 0, 0, 255] ref [222, 0, 142, 255]", "(15,0) gpu [255, 0, 0, 255] ref [216, 0, 152, 255]", "(16,0) gpu [255, 0, 0, 255] ref [210, 0, 161, 255]", "(17,0) gpu [255, 0, 0, 255] ref [204, 0, 169, 255]", "(18,0) gpu [25
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1189562) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.61s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1189562) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 0 (5,16) gpu [152, 184, 142, 255] ref [126, 174, 108, 255]", "ca 0 (6,16) gpu [152, 184, 142, 255] ref [126, 174, 108, 255]", "ca 0 (7,16) gpu [152, 184, 142, 255] ref [126, 174, 108, 255]", "ca 0 (8,16) gpu [152, 184, 142, 255] ref [126, 174, 108, 255]", "ca 0 (9,16) gpu [152, 184, 142, 255] ref [126, 174, 108, 255]", "ca 0 (10,16) gpu [152, 184, 142, 255] ref [126, 174, 108, 255]", "ca 0 (11,16) gpu [152, 184, 142, 255] ref [126, 174, 108, 255]", "ca 0 (12,16) gpu [152, 184, 142, 255] ref [126, 174, 108, 255]"]; ca đầu tiên lệch: C
      index: 0,
  ```

### D11: hình học tuyến tính không chia scale

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let per_px = scale * length_squared;
+    let per_px = length_squared;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1189777) panicked at crates/macon-engine/src/gpu/paint.rs:465:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1189777) panicked at crates/macon-engine/src/gpu/paint.rs:465:9:
  assertion `left == right` failed
    left: [1028443341, 0, 3204448256, 1065353216, 0, 1065353216, 0, 0, 1065353216, 1065353216, 0, 0, 1056964608, 1056964608]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases' (1189790) panicked at crates/macon-engine/src/gpu/paint.rs:973:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases' (1189790) panicked at crates/macon-engine/src/gpu/paint.rs:973:17:
  seed 0x5eed001967ad0001 ca 1 điểm [1079.5, 1167.5] (scale 1.25, t -1.1304066774291928): model [0.07540952, 0.22502968, 0.35550636, 0.8568407] → [78, 131, 161, 218], sample [0.14502795, 0.060906835, 0.288777, 0.76990896] → [107, 71, 147, 196]; paint Linear(LinearGradient { start: Point { x: 999.7329, y: 1035.0334 }, end: Point { x: 986.0827, y: 1066.8032 }, table: StopTable { stops: [GradientStop { offset: 0.054148197, color: Color { r: 0.030789614, g: 0.5737841, b: 0.44306052, a: 0.57039297 } }, GradientStop { offset: 0.054148197, color: Color { r: 0.13169545, g: 0.3087033, b: 0.7649629, a: 0.
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
  MEASURED gradient_1x default: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
  MEASURED gradient_1_25x software: max channel diff 255/255, 6180 pixels over 3, 4 pixels on a discontinuity not compared ["(169,6) gpu [239, 239, 239, 255] ref [0, 0, 0, 255]", "(165,13) gpu [239, 239, 239, 255] ref [255, 255, 255, 255]", "(161,20) gpu [239, 239, 239, 255] ref [255, 255, 255, 255]", "(157,27) gpu [239, 239, 239, 255] ref [0, 0, 0, 255]"]
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1189902) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.36s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1189902) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1_25x software: 6180 pixel lệch quá 3/255: ["(8,0) gpu [253, 0, 40, 255] ref [255, 0, 0, 255]", "(9,0) gpu [248, 0, 71, 255] ref [255, 0, 0, 255]", "(10,0) gpu [243, 0, 91, 255] ref [253, 0, 35, 255]", "(11,0) gpu [238, 0, 107, 255] ref [249, 0, 63, 255]", "(12,0) gpu [233, 0, 120, 255] ref [245, 0, 82, 255]", "(13,0) gpu [227, 0, 132, 255] ref [241, 0, 96, 255]", "(14,0) gpu [222, 0, 142, 255] ref [237, 0, 108, 255]", "(15,0) gpu [216, 0, 152, 255] ref [233, 0, 119, 255]", "(16,0) gpu [210, 0, 160, 255] ref [229, 0, 128, 255]", "(17,0) gpu [204, 0, 169, 255] ref [225, 0, 137, 255]", 
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1190032) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 1.20s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1190032) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1_25x: pixel lệch quá 3/255: ["ca 1 (34,8) gpu [65, 90, 69, 255] ref [116, 84, 109, 255]", "ca 1 (35,8) gpu [128, 142, 114, 255] ref [154, 99, 135, 255]", "ca 1 (36,8) gpu [156, 96, 132, 255] ref [153, 24, 144, 255]", "ca 1 (37,8) gpu [150, 113, 79, 255] ref [140, 98, 159, 255]", "ca 1 (38,8) gpu [104, 72, 59, 255] ref [121, 124, 157, 255]", "ca 1 (39,8) gpu [168, 160, 146, 255] ref [93, 138, 137, 255]", "ca 1 (40,8) gpu [54, 130, 23, 255] ref [48, 150, 112, 255]", "ca 1 (41,8) gpu [192, 140, 181, 255] ref [64, 151, 106, 255]"]; ca đầu tiên lệch: Case {
      index: 1,
  ```

### D12: tâm pixel lệch 0,5

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    var color = gradient_color(in.position.xy, in.paint);
+    var color = gradient_color(in.position.xy - vec2(0.5), in.paint);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 246/255, 4959 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1190201) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.28s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1190201) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 4959 pixel lệch quá 3/255: ["(8,0) gpu [255, 0, 0, 255] ref [253, 0, 40, 255]", "(9,0) gpu [250, 0, 58, 255] ref [248, 0, 71, 255]", "(10,0) gpu [245, 0, 82, 255] ref [243, 0, 91, 255]", "(11,0) gpu [240, 0, 99, 255] ref [238, 0, 107, 255]", "(12,0) gpu [235, 0, 113, 255] ref [233, 0, 120, 255]", "(13,0) gpu [230, 0, 126, 255] ref [227, 0, 132, 255]", "(14,0) gpu [225, 0, 137, 255] ref [222, 0, 142, 255]", "(15,0) gpu [219, 0, 147, 255] ref [216, 0, 152, 255]", "(16,0) gpu [213, 0, 156, 255] ref [210, 0, 161, 255]", "(17,0) gpu [207, 0, 165, 255] ref [204, 0, 169, 255]", 
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1190331) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.63s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1190331) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 5 (127,12) gpu [191, 129, 163, 255] ref [190, 128, 167, 255]", "ca 8 (208,3) gpu [183, 138, 94, 255] ref [186, 136, 100, 255]", "ca 8 (209,3) gpu [190, 132, 114, 255] ref [193, 130, 119, 255]", "ca 8 (210,3) gpu [197, 125, 130, 255] ref [200, 123, 135, 255]", "ca 8 (207,4) gpu [177, 146, 79, 255] ref [177, 144, 74, 255]", "ca 8 (208,4) gpu [180, 140, 85, 255] ref [183, 137, 93, 255]", "ca 8 (209,4) gpu [188, 134, 107, 255] ref [190, 131, 114, 255]", "ca 8 (210,4) gpu [195, 127, 125, 255] ref [197, 124, 131, 255]"]; ca đầu tiên lệch: 
      index: 5,
  ```

### D13: xuyên tâm dùng khoảng cách bình phương

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        t = length(p * h.z - h.xy) * h.w;
+        t = dot(p * h.z - h.xy, p * h.z - h.xy) * h.w;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 222/255, 2344 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1190482) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.20s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1190482) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 2344 pixel lệch quá 3/255: ["(52,24) gpu [0, 0, 0, 255] ref [38, 38, 38, 255]", "(53,24) gpu [0, 0, 0, 255] ref [67, 67, 67, 255]", "(54,24) gpu [0, 0, 0, 255] ref [84, 84, 84, 255]", "(55,24) gpu [0, 0, 0, 255] ref [96, 96, 96, 255]", "(56,24) gpu [0, 0, 0, 255] ref [105, 105, 105, 255]", "(57,24) gpu [0, 0, 0, 255] ref [111, 111, 111, 255]", "(58,24) gpu [0, 0, 0, 255] ref [115, 115, 115, 255]", "(59,24) gpu [0, 0, 0, 255] ref [117, 117, 117, 255]", "(60,24) gpu [0, 0, 0, 255] ref [117, 117, 117, 255]", "(61,24) gpu [0, 0, 0, 255] ref [115, 115, 115, 255]", "(62,24) gpu
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1190612) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.62s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1190612) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 4 (99,2) gpu [116, 129, 134, 255] ref [113, 126, 130, 255]", "ca 4 (100,2) gpu [187, 208, 216, 255] ref [182, 203, 209, 255]", "ca 4 (101,2) gpu [210, 233, 242, 255] ref [203, 226, 233, 255]", "ca 4 (102,2) gpu [210, 234, 242, 255] ref [203, 226, 232, 255]", "ca 4 (103,2) gpu [210, 234, 242, 255] ref [202, 225, 231, 255]", "ca 4 (104,2) gpu [210, 234, 242, 255] ref [201, 224, 230, 255]", "ca 4 (105,2) gpu [210, 234, 242, 255] ref [200, 223, 228, 255]", "ca 4 (106,2) gpu [202, 225, 233, 255] ref [191, 214, 219, 255]"]; ca đầu tiên lệc
      index: 4,
  ```

### D14: khoá dedupe bỏ hình học (header)

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.index.get(&paint.key).copied()
+        self.index.get(&PaintKey { header: [0; HEADER_WORDS], ..paint.key }).copied()
```

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.index.insert(paint.key, word);
+        self.index.insert(PaintKey { header: [0; HEADER_WORDS], ..paint.key }, word);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::dedupe_needs_the_same_arc_and_the_same_geometry --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::dedupe_needs_the_same_arc_and_the_same_geometry' (1190825) panicked at crates/macon-engine/src/gpu/paint.rs:669:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::dedupe_needs_the_same_arc_and_the_same_geometry' (1190825) panicked at crates/macon-engine/src/gpu/paint.rs:669:9:
  assertion `left == right` failed
    left: Some(0)
  ```

### D15: lùi vẽ trong suốt thay fill

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            write_floats(&solid, &mut build.rect_bytes);
-            build.plan.push(BatchKind::Rect, 1, clip);
-        } else {
+            let mut clear = solid;
+            clear[4..12].copy_from_slice(&[0.0; 8]);
+            write_floats(&clear, &mut build.rect_bytes);
+            build.plan.push(BatchKind::Rect, 1, clip);
+        } else {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::paint_tests::device_without_storage_buffers_falls_back_to_fill --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::paint_tests::device_without_storage_buffers_falls_back_to_fill' (1190984) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:106:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.15s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::paint_tests::device_without_storage_buffers_falls_back_to_fill' (1190984) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:106:5:
  assertion `left == right` failed
    left: Some(230)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradients_over_the_frame_stop_cap_fall_back_to_fill --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1191152) panicked at crates/macon-engine/tests/offscreen/paint.rs:959:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.40s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1191152) panicked at crates/macon-engine/tests/offscreen/paint.rs:959:5:
  assertion `left == right` failed
    left: Some(230)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_over_budget_falls_back_and_recovers --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::gradient_over_budget_falls_back_and_recovers' (1191227) panicked at crates/macon-engine/tests/offscreen/paint.rs:1045:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.21s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_over_budget_falls_back_and_recovers' (1191227) panicked at crates/macon-engine/tests/offscreen/paint.rs:1045:5:
  assertion `left == right` failed
    left: Some(230)
  ```

### D16a: trần lệch một (thấp: 65.535)

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS
+    frame_stops.saturating_add(new_stops) >= MAX_FRAME_PAINT_STOPS
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::frame_cap_allows_exactly_the_cap --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::frame_cap_allows_exactly_the_cap' (1191480) panicked at crates/macon-engine/src/gpu/paint.rs:675:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::frame_cap_allows_exactly_the_cap' (1191480) panicked at crates/macon-engine/src/gpu/paint.rs:675:9:
  assertion failed: !exceeds_frame_cap(0, MAX_FRAME_PAINT_STOPS)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame' (1191493) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:192:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.21s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame' (1191493) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:192:5:
  assertion `left == right` failed
    left: 1
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradients_over_the_frame_stop_cap_fall_back_to_fill --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1191642) panicked at crates/macon-engine/tests/offscreen/paint.rs:937:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.30s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1191642) panicked at crates/macon-engine/tests/offscreen/paint.rs:937:5:
  assertion `left == right` failed: đúng bằng trần: vẽ hết
    left: 1
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::frame_stop_cap_is_exact_for_a_two_stop_gradient --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::frame_stop_cap_is_exact_for_a_two_stop_gradient' (1191714) panicked at crates/macon-engine/tests/offscreen/paint.rs:988:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::frame_stop_cap_is_exact_for_a_two_stop_gradient' (1191714) panicked at crates/macon-engine/tests/offscreen/paint.rs:988:5:
  assertion `left == right` failed: 65.534 + 2 = trần: vẽ hết
    left: 1
  ```

### D16b: trần lệch một (cao: 65.537)

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS
+    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS + 1
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::frame_cap_allows_exactly_the_cap --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::frame_cap_allows_exactly_the_cap' (1191948) panicked at crates/macon-engine/src/gpu/paint.rs:677:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::frame_cap_allows_exactly_the_cap' (1191948) panicked at crates/macon-engine/src/gpu/paint.rs:677:9:
  assertion failed: exceeds_frame_cap(MAX_FRAME_PAINT_STOPS, 1)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::frame_stop_cap_is_exact_for_a_two_stop_gradient --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::frame_stop_cap_is_exact_for_a_two_stop_gradient' (1192040) panicked at crates/macon-engine/tests/offscreen/paint.rs:996:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.48s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::frame_stop_cap_is_exact_for_a_two_stop_gradient' (1192040) panicked at crates/macon-engine/tests/offscreen/paint.rs:996:5:
  assertion `left == right` failed: 65.535 + 2 = trần + 1: gradient 2 stop cuối lùi
    left: 0
  ```

### D17: viền bị gradient đè ở dải viền

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        color = mix(border, color, inner_cover);
+        color = mix(border, color, 1.0);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  MEASURED extra_1x software: max channel diff 245/255, 356 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1192207) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1192207) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  extra_1x software: 356 pixel lệch quá 3/255: ["(125,24) gpu [152, 19, 76, 255] ref [22, 78, 130, 255]", "(126,24) gpu [210, 11, 105, 255] ref [17, 107, 179, 255]", "(127,24) gpu [240, 4, 120, 255] ref [13, 123, 205, 255]", "(128,24) gpu [253, 0, 127, 255] ref [10, 130, 217, 255]", "(129,24) gpu [255, 0, 127, 255] ref [10, 131, 218, 255]", "(130,24) gpu [255, 0, 127, 255] ref [10, 131, 218, 255]", "(131,24) gpu [255, 0, 127, 255] ref [10, 131, 218, 255]", "(132,24) gpu [255, 0, 127, 255] ref [10, 131, 218, 255]", "(133,24) gpu [255, 0, 127, 255] ref [10, 131, 218, 255]", "(134,24) gpu [255, 0, 
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1192337) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.54s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1192337) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:622:13:
  seed 0x5eed001967ad0b01 scale 1x: pixel lệch quá 3/255: ["ca 0 (2,13) gpu [26, 35, 52, 255] ref [107, 146, 88, 255]", "ca 0 (3,13) gpu [26, 35, 52, 255] ref [107, 146, 88, 255]", "ca 0 (4,13) gpu [26, 35, 52, 255] ref [107, 146, 88, 255]", "ca 0 (5,13) gpu [26, 35, 52, 255] ref [107, 146, 88, 255]", "ca 0 (6,13) gpu [26, 35, 52, 255] ref [107, 146, 88, 255]", "ca 0 (7,13) gpu [26, 35, 52, 255] ref [107, 146, 88, 255]", "ca 0 (8,13) gpu [26, 35, 52, 255] ref [107, 146, 88, 255]", "ca 0 (9,13) gpu [26, 35, 52, 255] ref [107, 146, 88, 255]"]; ca đầu tiên lệch: Case {
      index: 0,
  ```

### D18: damage: loose_eq bỏ paint

Tệp `crates/macon-engine/src/damage.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            (Some(x), Some(y)) => {
-                if x != y {
+            (Some(x), Some(y)) => {
+                let strip = |p: &Primitive| match p {
+                    Primitive::Rect(r) => {
+                        let mut r = r.clone();
+                        r.paint = None;
+                        Primitive::Rect(r)
+                    }
+                    other => other.clone(),
+                };
+                if strip(x) != strip(y) {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::paint_tests::stop_only_changes_are_damaged --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::paint_tests::stop_only_changes_are_damaged' (1192554) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:471:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.34s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::paint_tests::stop_only_changes_are_damaged' (1192554) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:471:13:
  gốc: đổi màu stop: damage rỗng dù gradient đổi
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged' (1192703) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:601:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.30s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged' (1192703) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:601:13:
  gốc: đổi số stop 3 → 5: damage rỗng dù ảnh đổi
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  ```

### D19: trần stop không đặt lại đầu khung

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.paint.begin_frame();
+
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame' (1192967) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:194:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 812 filtered out; finished in 0.23s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame' (1192967) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:194:5:
  assertion `left == right` failed
    left: 2052
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradients_over_the_frame_stop_cap_fall_back_to_fill --nocapture`: **KILLED (đỏ)**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1193134) panicked at crates/macon-engine/tests/offscreen/paint.rs:952:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.25s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1193134) panicked at crates/macon-engine/tests/offscreen/paint.rs:952:5:
  assertion `left == right` failed
    left: 2051
  ```

Dòng kết luận của lượt: `KIT_STATUS=0`.
