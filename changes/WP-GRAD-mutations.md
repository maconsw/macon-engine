# WP-GRAD GRAD-b: bảng đột biến (4.4)

Bảng đầy đủ cho `WP-GRAD.md` mục 12.3: mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay đúng một
lần khớp), lệnh chạy riêng từng oracle dự kiến (`--exact`) và kết quả thật của lượt. Bộ vá là
[`WP-GRAD-mutations/run.py`](WP-GRAD-mutations/run.py) (danh sách `MUTANTS`; oracle dự kiến ghi trong kit TRƯỚC
khi chạy).

Lượt: home1 `gradb-r2-mut1` (2026-12-15), cây `46bee5d` của nhánh `feat/wp-grad-b` (sau sửa Codex gradb-r2, mục 15
của `WP-GRAD.md`; lúc gửi cây có thêm sửa tài liệu `WP-GRAD.md` chưa commit, không đổi mã), lệnh
`bash remote-check.sh <worktree> gradb-r2-mut1 "python3 changes/WP-GRAD-mutations/run.py"`: kit chạy trong bản sao
`~/macon-build/gradb-r2-mut1` (ngoài repo, không có `.git`; kit không xoá gì, `remote-check` xoá `target`), adapter
llvmpipe, `MACON_REQUIRE_GPU=1`, timeout 1.800 s mỗi lần chạy. Kết quả: `KIT_STATUS=0`, `REMOTE_EXIT=0`; lượt nền 15
oracle đều `PASS`; 20 đột biến, 46 lần chạy oracle dự kiến, cả 46 `KILLED` (exit 101, đúng test đó chạy và `FAILED`,
luồng test panic tại một dòng `assert*!` trong mã macon-engine); 0 `SURVIVED`, 0 `BUILD_ERROR`, 0 `TIMEOUT`, 0
`INFRA_ERROR`, 0 lỗi vá. Định nghĩa từng loại: docstring của kit.

Lượt trước, kit bản cũ (`gradb-fix1-mut-1215`, cây `f13039d`): cũng 46/46 đỏ, nhưng kit lúc đó tính mọi mã thoát
khác 0 là bắt được (không phân loại lỗi biên dịch, hạ tầng, timeout); bảng dưới đây thay bảng đó.

Phần dưới đây sinh bằng `python3 changes/WP-GRAD-mutations/run.py --report <log của lượt>`, không sửa tay. Chi
tiết mỗi lần chạy là các dòng kit giữ lại từ đầu ra cargo (`MEASURED`, `panicked`, `test result`, `error`; kit
cắt dòng dài ở 400 ký tự) và dòng panic của luồng test cùng tối đa ba dòng thông báo sau nó (dòng có `| ` trong log).

Đếm theo loại (lần chạy oracle dự kiến trên đột biến): `KILLED` 46.

## Lượt nền (cây không đột biến)

| oracle | nhị phân | exit | chạy 1 test | loại | dòng `test result` |
|---|---|---:|---|---|---|
| `gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s` |
| `gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.07s` |
| `gpu::paint::tests::dedupe_needs_the_same_arc_and_the_same_geometry` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s` |
| `gpu::paint::tests::frame_cap_allows_exactly_the_cap` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s` |
| `gpu::paint::tests::paint_instance_keeps_geometry_and_border_and_sets_the_paint_words` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s` |
| `offscreen::paint_tests::device_without_storage_buffers_falls_back_to_fill` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.26s` |
| `offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.26s` |
| `offscreen::paint_tests::stop_only_changes_are_damaged` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.34s` |
| `offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.36s` |
| `paint::gradient_rects_match_the_cpu_golden_at_every_scale` | `offscreen` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.40s` |
| `paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale` | `offscreen` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.53s` |
| `paint::random::random_gradient_rects_match_the_cpu_reference` | `offscreen` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.11s` |
| `paint::gradients_over_the_frame_stop_cap_fall_back_to_fill` | `offscreen` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.38s` |
| `paint::gradient_over_budget_falls_back_and_recovers` | `offscreen` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.26s` |
| `paint::frame_stop_cap_is_exact_for_a_two_stop_gradient` | `offscreen` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.52s` |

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
MEASURED random gradients scale 1x theo vùng: [nội thất] 244557 px, lệch tối đa 1/255, phân bố {0:45917 1:198640}, tệ nhất: ca 0 (0,0) gpu [25, 25, 25, 255] ref [26, 26, 26, 255] lệch [1, 1, 1, 0] [nội thất]  | [nối viền-nền] 8078 px, lệch tối đa 1/255, phân bố {0:6298 1:1780}, tệ nhất: ca 1 (31,10) gpu [114, 69, 74, 255] ref [114, 70, 74, 255] lệch [0, 1, 0, 0] [nối viền-nền] h1 phủ ngoài 4.4443 
MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 1/255, phân bố {0:73417 1:319678}, tệ nhất: ca 0 (0,0) gpu [25, 25, 25, 255] ref [26, 26, 26, 255] lệch [1, 1, 1, 0] [nội thất]  | [nối viền-nền] 12097 px, lệch tối đa 1/255, phân bố {0:9105 1:2992}, tệ nhất: ca 0 (15,13) gpu [133, 140, 85, 255] ref [134, 140, 85, 255] lệch [1, 0, 0, 0] [nối viền-nền] h1 phủ ngoài 1
MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 1/255, phân bố {0:117091 1:462440}, tệ nhất: ca 0 (0,0) gpu [25, 25, 25, 255] ref [26, 26, 26, 255] lệch [1, 1, 1, 0] [nội thất]  | [nối viền-nền] 13577 px, lệch tối đa 1/255, phân bố {0:10228 1:3349}, tệ nhất: ca 0 (16,8) gpu [82, 208, 100, 255] ref [82, 208, 99, 255] lệch [0, 0, 1, 0] [nối viền-nền] h1 phủ ngoài 5.
MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 2/255, phân bố {0:223227 1:836287 2:506}, tệ nhất: ca 124 (1167,204) gpu [25, 84, 23, 255] ref [25, 84, 25, 255] lệch [0, 0, 2, 0] [nội thất] h2 phủ ngoài 5.4393 phủ trong 1.7853 cách gián đoạn 77.420 px; h1 phủ ngoài 3.3437 cách gián đoạn 77.420 px | [nối viền-nền] 19284 px, lệch tối đa 1/255, phân bố {0:14611 1:4673
MEASURED random gradients: seed 0x5eed001967ad0b01, 2000 ca hợp lệ (mỗi ca >= 1 pixel chạm gradient được so, ít nhất 72 mỗi ca; 2 ca sinh lại vì 0 mẫu), 2523 hình (583 ca xa, 335 ca dùng chung gradient, 188 ca gradient trong suốt chồng), 2537100 pixel so (1005454 có gradient), 900 loại (gần điểm gián đoạn), 0 ngoài |t| <= 9, lệch tối đa 2/255, 4.0 s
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

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 244/255, 1765 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1572568) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.28s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1572568) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 1765 pixel lệch quá 3/255: ["(120,0) gpu [255, 255, 255, 255] ref [58, 58, 58, 255]", "(121,0) gpu [255, 255, 255, 255] ref [87, 87, 87, 255]", "(122,0) gpu [255, 255, 255, 255] ref [108, 108, 108, 255]", "(123,0) gpu [255, 255, 255, 255] ref [125, 125, 125, 255]", "(124,0) gpu [255, 255, 255, 255] ref [139, 139, 139, 255]", "(125,0) gpu [255, 255, 255, 255] ref [151, 151, 151, 255]", "(126,0) gpu [255, 255, 255, 255] ref [163, 163, 163, 255]", "(127,0) gpu [255, 255, 255, 255] ref [173, 173, 173, 255]", "(128,0) gpu [255, 255, 255, 255] ref [183, 183, 183, 255]", "(129,0
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 250/255, phân bố {0:62917 1:315647 2:2 3:1 5:2 6:1 8:1 >=9:14524}, tệ nhất: ca 233 (245,287) gpu [252, 130, 3, 255] ref [166, 207, 253, 255] lệch [86, 77, 250, 0] [nội thất] h1 phủ ngoài 2.9962 phủ trong 1.4405 cách gián đoạn 32.269 px | [nối viền-nền] 12097 px, lệch tối đa 208/255, phân bố {0:7485 1:2502 2:26 3:33 
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 243/255, phân bố {0:102249 1:458404 2:13 3:8 4:9 5:5 6:9 7:9 8:7 >=9:18818}, tệ nhất: ca 207 (275,296) gpu [244, 79, 42, 255] ref [1, 220, 8, 255] lệch [243, 141, 34, 0] [nội thất] h1 phủ ngoài 2.9666 phủ trong 1.1669 cách gián đoạn 1.215 px | [nối viền-nền] 13577 px, lệch tối đa 216/255, phân bố {0:8340 1:2882 2:8 3
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 247/255, phân bố {0:192352 1:826094 2:510 3:1 4:6 5:8 6:10 7:14 8:11 >=9:41014}, tệ nhất: ca 20 (975,20) gpu [83, 24, 2, 255] ref [156, 80, 249, 255] lệch [73, 56, 247, 0] [nội thất] h1 phủ ngoài 7.7751 phủ trong 3.9223 cách gián đoạn 4.997 px | [nối viền-nền] 19284 px, lệch tối đa 233/255, phân bố {0:12110 1:3824 2:5
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1572698) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.15s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1572698) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 13763 pixel trong 104 ca, scale 1_25x: 21811 pixel trong 115 ca, scale 1_5x: 27926 pixel trong 106 ca, scale 2x: 53951 pixel trong 106 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
  ```

### D2: Reflect làm như Repeat

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    return select(m, 2.0 - m, m > 1.0);
+    return t - floor(t);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 221/255, 952 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1572887) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.42s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1572887) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 952 pixel lệch quá 3/255: ["(0,24) gpu [255, 249, 63, 255] ref [255, 63, 249, 255]", "(1,24) gpu [255, 237, 108, 255] ref [255, 108, 237, 255]", "(2,24) gpu [255, 225, 137, 255] ref [255, 137, 225, 255]", "(3,24) gpu [255, 211, 160, 255] ref [255, 160, 211, 255]", "(4,24) gpu [255, 196, 179, 255] ref [255, 179, 196, 255]", "(5,24) gpu [255, 179, 196, 255] ref [255, 196, 179, 255]", "(6,24) gpu [255, 160, 211, 255] ref [255, 211, 160, 255]", "(7,24) gpu [255, 137, 225, 255] ref [255, 225, 137, 255]", "(8,24) gpu [255, 108, 237, 255] ref [255, 237, 108, 255]", "(9,24) gpu [
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 233/255, phân bố {0:66677 1:316951 2:19 3:15 4:22 5:21 6:19 7:17 8:23 >=9:9331}, tệ nhất: ca 477 (68,587) gpu [75, 250, 119, 255] ref [156, 17, 148, 255] lệch [81, 233, 29, 0] [nội thất] h1 phủ ngoài 4.5319 cách gián đoạn 4.491 px | [nối viền-nền] 12097 px, lệch tối đa 182/255, phân bố {0:7879 1:2627 2:13 3:7 4:18 5
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 237/255, phân bố {0:104498 1:457921 2:15 3:3 4:15 5:10 6:18 7:6 8:17 >=9:17028}, tệ nhất: ca 119 (703,170) gpu [137, 3, 10, 255] ref [2, 240, 116, 255] lệch [135, 237, 106, 0] [nội thất] h1 phủ ngoài 6.9150 phủ trong 3.3589 cách gián đoạn 1.437 px | [nối viền-nền] 13577 px, lệch tối đa 186/255, phân bố {0:9271 1:3035
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 244/255, phân bố {0:205718 1:829676 2:518 3:14 4:22 5:17 6:29 7:26 8:21 >=9:23979}, tệ nhất: ca 110 (496,210) gpu [5, 128, 212, 255] ref [249, 47, 73, 255] lệch [244, 81, 139, 0] [nội thất] h1 phủ ngoài 4.4038 phủ trong 1.1105 cách gián đoạn 31.724 px | [nối viền-nền] 19284 px, lệch tối đa 186/255, phân bố {0:12776 1:
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1573017) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.16s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1573017) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 11376 pixel trong 91 ca, scale 1_25x: 14552 pixel trong 80 ca, scale 1_5x: 23745 pixel trong 85 ca, scale 2x: 31035 pixel trong 79 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
  ```

### D3: chuyển cứng lấy stop trước (>= thay >)

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if paint_f32(first + i * STOP_WORDS) > t {
+        if paint_f32(first + i * STOP_WORDS) >= t {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED extra_1x software: max channel diff 255/255, 288 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1573226) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.46s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1573226) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  extra_1x software: 288 pixel lệch quá 3/255: ["(40,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(41,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(42,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(43,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(44,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(45,0) gpu [25, 25, 25, 255] ref [0, 255, 0, 255]", "(74,0) gpu [0, 0, 255, 255] ref [255, 255, 255, 255]", "(75,0) gpu [0, 0, 255, 255] ref [255, 255, 255, 255]", "(76,0) gpu [0, 0, 255, 255] ref [255, 255, 255, 255]", "(77,0) gpu [0, 0, 255, 255] ref [255, 255, 255, 255]", "(78,0) gpu 
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 235/255, phân bố {0:70425 1:318702 >=9:3968}, tệ nhất: ca 416 (485,485) gpu [211, 245, 101, 255] ref [91, 10, 93, 255] lệch [120, 235, 8, 0] [nội thất] h1 phủ ngoài 1.6062 cách gián đoạn 25.788 px | [nối viền-nền] 12097 px, lệch tối đa 164/255, phân bố {0:8766 1:2912 2:8 6:15 >=9:396}, tệ nhất: ca 258 (246,317) gpu 
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 213/255, phân bố {0:114519 1:460650 >=9:4362}, tệ nhất: ca 245 (731,331) gpu [25, 25, 25, 255] ref [238, 63, 149, 255] lệch [213, 38, 124, 0] [nội thất] h1 phủ ngoài 1.1814 cách gián đoạn 118.008 px | [nối viền-nền] 13577 px, lệch tối đa 156/255, phân bố {0:9807 1:3234 2:7 4:1 5:1 6:5 8:1 >=9:521}, tệ nhất: ca 200 (6
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 213/255, phân bố {0:217541 1:831610 2:506 >=9:10363}, tệ nhất: ca 118 (874,197) gpu [25, 25, 25, 255] ref [132, 238, 109, 255] lệch [107, 213, 84, 0] [nội thất] h1 phủ ngoài 1.6586 phủ trong -1.8138 cách gián đoạn 79.899 px | [nối viền-nền] 19284 px, lệch tối đa 193/255, phân bố {0:13841 1:4397 2:16 3:7 4:36 5:10 6:7 
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1573356) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.12s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1573356) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 1612 pixel trong 16 ca, scale 1_25x: 5426 pixel trong 20 ca, scale 1_5x: 5890 pixel trong 22 ca, scale 2x: 12981 pixel trong 21 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
  ```

### D4: đảo thứ tự stop khi mã hoá

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        for (stop, color) in paint.stops.iter().zip(paint.colors) {
+        for (stop, color) in paint.stops.iter().rev().zip(paint.colors.iter().rev()) {
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1573595) panicked at crates/macon-engine/src/gpu/paint.rs:465:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1573595) panicked at crates/macon-engine/src/gpu/paint.rs:465:9:
  assertion `left == right` failed
    left: [1020054733, 0, 3204448256, 1065353216, 1065353216, 0, 0, 1056964608, 1056964608, 0, 1065353216, 0, 0, 1065353216]
   right: [1020054733, 0, 3204448256, 1065353216, 0, 1065353216, 0, 0, 1065353216, 1065353216, 0, 0, 1056964608, 1056964608]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases' (1573608) panicked at crates/macon-engine/src/gpu/paint.rs:973:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases' (1573608) panicked at crates/macon-engine/src/gpu/paint.rs:973:17:
  seed 0x5eed001967ad0001 ca 0 điểm [976.5, 1016.5] (scale 1, t 4.216033106354708): model [0.054717638, 0.58556855, 0.2923984, 1.0] → [66, 201, 147, 255], sample [0.1035781, 0.0012304438, 0.6582909, 1.0] → [91, 4, 212, 255]; paint Radial(RadialGradient { center: Point { x: 1064.6501, y: 1044.853 }, radius: 21.96324, table: StopTable { stops: [GradientStop { offset: 0.18373466, color: Color { r: 0.2593925, g: 0.7891309, b: 0.5770363, a: 1.0 } }, GradientStop { offset: 0.18373466, color: Color { r: 0.5670684, g: 0.53139985, b: 0.19728523, a: 1.0 } }, GradientStop { offset: 0.3806829, color: Color 
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 255/255, 7325 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1573698) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.20s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1573698) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 7325 pixel lệch quá 3/255: ["(0,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(1,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(2,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(3,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(4,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(5,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(6,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(7,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(8,0) gpu [0, 0, 255, 255] ref [253, 0, 40, 255]", "(9,0) gpu [0, 0, 255, 255] ref [248, 0, 71, 255]", "(10,0) gpu [0, 0, 255, 255] ref [243,
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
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

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1573969) panicked at crates/macon-engine/src/gpu/paint.rs:467:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1573969) panicked at crates/macon-engine/src/gpu/paint.rs:467:9:
  assertion `left == right` failed
    left: [1020054733, 0, 3204448256, 1065353216, 0, 1065353216, 0, 0, 1065353216, 1065353216, 0, 0, 1065353216, 1056964608]
   right: [1020054733, 0, 3204448256, 1065353216, 0, 1065353216, 0, 0, 1065353216, 1065353216, 0, 0, 1056964608, 1056964608]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 64/255, 1660 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1574083) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.43s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1574083) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 1660 pixel lệch quá 3/255: ["(44,0) gpu [24, 24, 25, 255] ref [25, 25, 44, 255]", "(45,0) gpu [24, 24, 28, 255] ref [25, 25, 67, 255]", "(46,0) gpu [23, 23, 33, 255] ref [24, 24, 83, 255]", "(47,0) gpu [23, 23, 39, 255] ref [24, 24, 97, 255]", "(48,0) gpu [22, 22, 47, 255] ref [23, 23, 108, 255]", "(49,0) gpu [22, 22, 55, 255] ref [23, 23, 118, 255]", "(50,0) gpu [21, 21, 63, 255] ref [22, 22, 127, 255]", "(51,0) gpu [21, 21, 71, 255] ref [21, 21, 135, 255]", "(52,0) gpu [20, 20, 79, 255] ref [21, 21, 143, 255]", "(53,0) gpu [19, 19, 87, 255] ref [20, 20, 150, 255]", "(54
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 86/255, phân bố {0:56134 1:314305 2:2144 3:1798 4:1849 5:1905 6:1060 7:934 8:831 >=9:12135}, tệ nhất: ca 226 (45,294) gpu [129, 79, 109, 255] ref [43, 84, 62, 255] lệch [86, 5, 47, 0] [nội thất] h1 phủ ngoài 2.6638 cách gián đoạn 1.030 px | [nối viền-nền] 12097 px, lệch tối đa 75/255, phân bố {0:6416 1:2802 2:571 3:
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 96/255, phân bố {0:83924 1:453602 2:2583 3:2846 4:2734 5:2980 6:2546 7:1235 8:1238 >=9:25843}, tệ nhất: ca 36 (414,46) gpu [186, 167, 80, 255] ref [161, 71, 91, 255] lệch [25, 96, 11, 0] [nội thất] h2 phủ ngoài 4.0062 phủ trong 1.6660 cách gián đoạn 46.251 px; h1 phủ ngoài 7.6990 cách gián đoạn 46.251 px | [nối viền-
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 91/255, phân bố {0:172115 1:820590 2:7221 3:4181 4:4220 5:3460 6:4022 7:3731 8:2294 >=9:38186}, tệ nhất: ca 417 (836,788) gpu [73, 108, 131, 255] ref [31, 102, 40, 255] lệch [42, 6, 91, 0] [nội thất] h2 phủ ngoài 7.6034 cách gián đoạn 31.691 px; h1 phủ ngoài 5.9433 phủ trong 1.8823 cách gián đoạn 31.691 px | [nối viền
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1574213) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.25s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1574213) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 21040 pixel trong 240 ca, scale 1_25x: 26092 pixel trong 216 ca, scale 1_5x: 47708 pixel trong 234 ca, scale 2x: 68491 pixel trong 218 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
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

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 76/255, 5663 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1574406) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.38s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1574406) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 5663 pixel lệch quá 3/255: ["(8,0) gpu [250, 0, 1, 255] ref [253, 0, 40, 255]", "(9,0) gpu [240, 0, 7, 255] ref [248, 0, 71, 255]", "(10,0) gpu [229, 0, 20, 255] ref [243, 0, 91, 255]", "(11,0) gpu [219, 0, 32, 255] ref [238, 0, 107, 255]", "(12,0) gpu [208, 0, 44, 255] ref [233, 0, 120, 255]", "(13,0) gpu [198, 0, 56, 255] ref [227, 0, 132, 255]", "(14,0) gpu [187, 0, 67, 255] ref [222, 0, 142, 255]", "(15,0) gpu [177, 0, 79, 255] ref [216, 0, 152, 255]", "(16,0) gpu [166, 0, 90, 255] ref [210, 0, 161, 255]", "(17,0) gpu [155, 0, 101, 255] ref [204, 0, 169, 255]", "(18,0
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 66/255, phân bố {0:38137 1:308436 2:2080 3:2877 4:1709 5:2256 6:1846 7:2226 8:1515 >=9:32013}, tệ nhất: ca 331 (184,405) gpu [60, 228, 237, 255] ref [126, 235, 237, 255] lệch [66, 7, 0, 0] [nội thất] h1 phủ ngoài 1.8034 cách gián đoạn 86.136 px | [nối viền-nền] 12097 px, lệch tối đa 62/255, phân bố {0:3824 1:2194 2:
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 85/255, phân bố {0:59479 1:447751 2:2872 3:3901 4:3319 5:2900 6:3188 7:2613 8:2527 >=9:50981}, tệ nhất: ca 476 (63,709) gpu [55, 50, 78, 255] ref [89, 99, 163, 255] lệch [34, 49, 85, 0] [nội thất] h2 phủ ngoài 1.2877 cách gián đoạn 22.762 px; h1 phủ ngoài 2.3149 cách gián đoạn 22.762 px | [nối viền-nền] 13577 px, lệc
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 82/255, phân bố {0:128603 1:808904 2:7062 3:4252 4:6137 5:5784 6:5686 7:5884 8:4488 >=9:83220}, tệ nhất: ca 110 (508,210) gpu [88, 63, 46, 255] ref [170, 63, 56, 255] lệch [82, 0, 10, 0] [nội thất] h2 phủ ngoài 1.9090 cách gián đoạn 22.219 px; h1 phủ ngoài 4.3879 phủ trong 1.0946 cách gián đoạn 22.219 px | [nối viền-n
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1574536) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.19s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1574536) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 43491 pixel trong 341 ca, scale 1_25x: 58122 pixel trong 326 ca, scale 1_5x: 87269 pixel trong 326 ca, scale 2x: 136587 pixel trong 302 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
  ```

### D7: Clamp bỏ kẹp t

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        return clamp(t, 0.0, 1.0);
+        return t;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED extra_1x software: max channel diff 255/255, 144 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1574728) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.42s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1574728) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  extra_1x software: 144 pixel lệch quá 3/255: ["(40,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(41,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(42,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(43,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(44,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(45,0) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(40,1) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(41,1) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(42,1) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(43,1) gpu [255, 0, 0, 255] ref [0, 255, 0, 255]", "(44,1) gpu [255, 0, 0, 255] ref [
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale ... FAILED
  ```

### D8: header_word lệch 1 từ

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    words[4..8].copy_from_slice(&[header_word, paint.stop_count(), flags, 0]);
+    words[4..8].copy_from_slice(&[header_word + 1, paint.stop_count(), flags, 0]);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::paint_instance_keeps_geometry_and_border_and_sets_the_paint_words --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::paint_instance_keeps_geometry_and_border_and_sets_the_paint_words' (1575000) panicked at crates/macon-engine/src/gpu/paint.rs:754:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::paint_instance_keeps_geometry_and_border_and_sets_the_paint_words' (1575000) panicked at crates/macon-engine/src/gpu/paint.rs:754:9:
  assertion `left == right` failed
    left: [45, 3, 11, 0]
   right: [44, 3, 11, 0]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 255/255, 7488 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1575091) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.20s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1575091) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 7488 pixel lệch quá 3/255: ["(0,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(1,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(2,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(3,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(4,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(5,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(6,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(7,0) gpu [0, 0, 255, 255] ref [255, 0, 0, 255]", "(8,0) gpu [0, 0, 255, 255] ref [253, 0, 40, 255]", "(9,0) gpu [0, 0, 255, 255] ref [248, 0, 71, 255]", "(10,0) gpu [0, 0, 255, 255] ref [243,
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 254/255, phân bố {0:14887 1:293609 5:1 6:3 7:1 8:1 >=9:84593}, tệ nhất: ca 30 (161,47) gpu [145, 7, 255, 255] ref [112, 145, 1, 255] lệch [33, 138, 254, 0] [nội thất] h2 phủ ngoài -0.4005 cách gián đoạn 51.590 px; h1 phủ ngoài 3.3130 phủ trong 1.9141 cách gián đoạn 30.852 px | [nối viền-nền] 12097 px, lệch tối đa 25
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 254/255, phân bố {0:22714 1:431261 6:102 8:273 >=9:125181}, tệ nhất: ca 441 (588,617) gpu [161, 79, 255, 255] ref [78, 154, 1, 255] lệch [83, 75, 254, 0] [nội thất] h1 phủ ngoài 2.9713 phủ trong 1.6967 cách gián đoạn 4935341814.705 px | [nối viền-nền] 13577 px, lệch tối đa 243/255, phân bố {0:133 1:94 2:125 3:132 4:6
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 255/255, phân bố {0:53995 1:771528 6:1 8:34 >=9:234462}, tệ nhất: ca 315 (737,589) gpu [49, 214, 255, 255] ref [137, 100, 0, 255] lệch [88, 114, 255, 0] [nội thất] h1 phủ ngoài 5.0592 phủ trong 1.3807 cách gián đoạn 10.794 px | [nối viền-nền] 19284 px, lệch tối đa 250/255, phân bố {0:275 1:185 2:227 3:110 4:123 5:78 6
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1575221) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.33s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1575221) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 79519 pixel trong 500 ca, scale 1_25x: 122585 pixel trong 499 ca, scale 1_5x: 171776 pixel trong 500 ca, scale 2x: 295349 pixel trong 499 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
  ```

### D9: stride stop 4 từ thay 5 (shader)

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-const STOP_WORDS: u32 = 5u;
+const STOP_WORDS: u32 = 4u;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 255/255, 6528 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1575432) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.43s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1575432) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 6528 pixel lệch quá 3/255: ["(8,0) gpu [255, 0, 0, 255] ref [253, 0, 40, 255]", "(9,0) gpu [255, 0, 0, 255] ref [248, 0, 71, 255]", "(10,0) gpu [255, 0, 0, 255] ref [243, 0, 91, 255]", "(11,0) gpu [255, 0, 0, 255] ref [238, 0, 107, 255]", "(12,0) gpu [255, 0, 0, 255] ref [233, 0, 120, 255]", "(13,0) gpu [255, 0, 0, 255] ref [227, 0, 132, 255]", "(14,0) gpu [255, 0, 0, 255] ref [222, 0, 142, 255]", "(15,0) gpu [255, 0, 0, 255] ref [216, 0, 152, 255]", "(16,0) gpu [255, 0, 0, 255] ref [210, 0, 161, 255]", "(17,0) gpu [255, 0, 0, 255] ref [204, 0, 169, 255]", "(18,0) gpu [25
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 254/255, phân bố {0:23747 1:299786 2:29 3:32 4:30 5:24 6:34 7:30 8:36 >=9:69347}, tệ nhất: ca 208 (251,249) gpu [255, 255, 255, 255] ref [4, 161, 1, 255] lệch [251, 94, 254, 0] [nội thất] h2 phủ ngoài 5.4679 phủ trong 1.7375 cách gián đoạn 41.883 px; h1 phủ ngoài 3.5861 phủ trong 1.3196 cách gián đoạn 41.883 px | [n
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 255/255, phân bố {0:38154 1:433010 2:115 3:63 4:44 5:99 6:86 7:46 8:53 >=9:107861}, tệ nhất: ca 166 (592,223) gpu [255, 21, 80, 255] ref [0, 212, 48, 255] lệch [255, 191, 32, 0] [nội thất] h1 phủ ngoài 1.0709 cách gián đoạn 113916960621564.328 px | [nối viền-nền] 13577 px, lệch tối đa 229/255, phân bố {0:1876 1:625 2
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 251/255, phân bố {0:79764 1:780917 2:79 3:81 4:78 5:66 6:110 7:116 8:100 >=9:198709}, tệ nhất: ca 443 (890,826) gpu [37, 228, 252, 255] ref [99, 47, 1, 255] lệch [62, 181, 251, 0] [nội thất] h1 phủ ngoài 1.1648 cách gián đoạn 46.397 px | [nối viền-nền] 19284 px, lệch tối đa 212/255, phân bố {0:2652 1:1183 2:128 3:119 
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1575562) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.27s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1575562) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 69018 pixel trong 446 ca, scale 1_25x: 101268 pixel trong 430 ca, scale 1_5x: 148387 pixel trong 440 ca, scale 2x: 251516 pixel trong 439 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
  ```

### D10: count - 1 (shader)

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let count = min(paint.y, MAX_STOPS);
+    let count = min(paint.y - 1u, MAX_STOPS);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 255/255, 5912 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1575771) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.31s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1575771) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 5912 pixel lệch quá 3/255: ["(8,0) gpu [255, 0, 0, 255] ref [253, 0, 40, 255]", "(9,0) gpu [255, 0, 0, 255] ref [248, 0, 71, 255]", "(10,0) gpu [255, 0, 0, 255] ref [243, 0, 91, 255]", "(11,0) gpu [255, 0, 0, 255] ref [238, 0, 107, 255]", "(12,0) gpu [255, 0, 0, 255] ref [233, 0, 120, 255]", "(13,0) gpu [255, 0, 0, 255] ref [227, 0, 132, 255]", "(14,0) gpu [255, 0, 0, 255] ref [222, 0, 142, 255]", "(15,0) gpu [255, 0, 0, 255] ref [216, 0, 152, 255]", "(16,0) gpu [255, 0, 0, 255] ref [210, 0, 161, 255]", "(17,0) gpu [255, 0, 0, 255] ref [204, 0, 169, 255]", "(18,0) gpu [25
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 226/255, phân bố {0:56000 1:311506 2:31 3:35 4:32 5:40 6:31 7:135 8:34 >=9:25251}, tệ nhất: ca 302 (71,369) gpu [26, 25, 25, 255] ref [216, 190, 251, 255] lệch [190, 165, 226, 0] [nội thất] h1 phủ ngoài 6.0091 phủ trong 1.4735 cách gián đoạn 135.640 px | [nối viền-nền] 12097 px, lệch tối đa 223/255, phân bố {0:6653 
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 243/255, phân bố {0:92790 1:450251 2:23 3:28 4:26 5:29 6:35 7:42 8:40 >=9:36267}, tệ nhất: ca 207 (272,298) gpu [1, 220, 8, 255] ref [244, 79, 42, 255] lệch [243, 141, 34, 0] [nội thất] h1 phủ ngoài 3.6432 phủ trong 1.8435 cách gián đoạn 1.653 px | [nối viền-nền] 13577 px, lệch tối đa 227/255, phân bố {0:7414 1:2122 
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 232/255, phân bố {0:168222 1:813424 2:82 3:80 4:69 5:49 6:965 7:128 8:107 >=9:76894}, tệ nhất: ca 97 (1068,167) gpu [248, 200, 141, 255] ref [16, 175, 60, 255] lệch [232, 25, 81, 0] [nội thất] h1 phủ ngoài 1.2610 cách gián đoạn 311.673 px | [nối viền-nền] 19284 px, lệch tối đa 211/255, phân bố {0:10266 1:3213 2:65 3:5
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1575901) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.22s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1575901) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 21069 pixel trong 183 ca, scale 1_25x: 35850 pixel trong 176 ca, scale 1_5x: 48447 pixel trong 185 ca, scale 2x: 96620 pixel trong 202 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
  ```

### D11: hình học tuyến tính không chia scale

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let per_px = scale * length_squared;
+    let per_px = length_squared;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1576117) panicked at crates/macon-engine/src/gpu/paint.rs:465:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly' (1576117) panicked at crates/macon-engine/src/gpu/paint.rs:465:9:
  assertion `left == right` failed
    left: [1028443341, 0, 3204448256, 1065353216, 0, 1065353216, 0, 0, 1065353216, 1065353216, 0, 0, 1056964608, 1056964608]
   right: [1020054733, 0, 3204448256, 1065353216, 0, 1065353216, 0, 0, 1065353216, 1065353216, 0, 0, 1056964608, 1056964608]
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases' (1576130) panicked at crates/macon-engine/src/gpu/paint.rs:973:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases' (1576130) panicked at crates/macon-engine/src/gpu/paint.rs:973:17:
  seed 0x5eed001967ad0001 ca 1 điểm [1079.5, 1167.5] (scale 1.25, t -1.1304066774291928): model [0.07540952, 0.22502968, 0.35550636, 0.8568407] → [78, 131, 161, 218], sample [0.14502795, 0.060906835, 0.288777, 0.76990896] → [107, 71, 147, 196]; paint Linear(LinearGradient { start: Point { x: 999.7329, y: 1035.0334 }, end: Point { x: 986.0827, y: 1066.8032 }, table: StopTable { stops: [GradientStop { offset: 0.054148197, color: Color { r: 0.030789614, g: 0.5737841, b: 0.44306052, a: 0.57039297 } }, GradientStop { offset: 0.054148197, color: Color { r: 0.13169545, g: 0.3087033, b: 0.7649629, a: 0.
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
  MEASURED gradient_1x default: max channel diff 1/255, 0 pixels over 3, 0 pixels on a discontinuity not compared []
  MEASURED gradient_1_25x software: max channel diff 255/255, 6180 pixels over 3, 4 pixels on a discontinuity not compared ["(169,6) gpu [239, 239, 239, 255] ref [0, 0, 0, 255]", "(165,13) gpu [239, 239, 239, 255] ref [255, 255, 255, 255]", "(161,20) gpu [239, 239, 239, 255] ref [255, 255, 255, 255]", "(157,27) gpu [239, 239, 239, 255] ref [0, 0, 0, 255]"]
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1576244) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.28s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1576244) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1_25x software: 6180 pixel lệch quá 3/255: ["(8,0) gpu [253, 0, 40, 255] ref [255, 0, 0, 255]", "(9,0) gpu [248, 0, 71, 255] ref [255, 0, 0, 255]", "(10,0) gpu [243, 0, 91, 255] ref [253, 0, 35, 255]", "(11,0) gpu [238, 0, 107, 255] ref [249, 0, 63, 255]", "(12,0) gpu [233, 0, 120, 255] ref [245, 0, 82, 255]", "(13,0) gpu [227, 0, 132, 255] ref [241, 0, 96, 255]", "(14,0) gpu [222, 0, 142, 255] ref [237, 0, 108, 255]", "(15,0) gpu [216, 0, 152, 255] ref [233, 0, 119, 255]", "(16,0) gpu [210, 0, 160, 255] ref [229, 0, 128, 255]", "(17,0) gpu [204, 0, 169, 255] ref [225, 0, 137, 255]", 
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 233/255, phân bố {0:58294 1:313981 2:71 3:97 4:87 5:429 6:144 7:82 8:89 >=9:19821}, tệ nhất: ca 477 (72,591) gpu [77, 242, 115, 255] ref [115, 9, 157, 255] lệch [38, 233, 42, 0] [nội thất] h1 phủ ngoài 6.0054 cách gián đoạn 1.207 px | [nối viền-nền] 12097 px, lệch tối đa 205/255, phân bố {0:7099 1:2401 2:47 3:32 4:4
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 249/255, phân bố {0:91420 1:454088 2:133 3:38 4:40 5:166 6:326 7:91 8:47 >=9:33182}, tệ nhất: ca 267 (617,390) gpu [4, 250, 126, 255] ref [253, 79, 182, 255] lệch [249, 171, 56, 0] [nội thất] h2 phủ ngoài 1.6027 cách gián đoạn 1.012 px | [nối viền-nền] 13577 px, lệch tối đa 198/255, phân bố {0:7588 1:2478 2:42 3:39 4
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 244/255, phân bố {0:168204 1:819992 2:716 3:289 4:813 5:102 6:99 7:92 8:90 >=9:69623}, tệ nhất: ca 110 (494,210) gpu [5, 128, 212, 255] ref [249, 47, 73, 255] lệch [244, 81, 139, 0] [nội thất] h1 phủ ngoài 4.4037 phủ trong 1.1104 cách gián đoạn 31.072 px | [nối viền-nền] 19284 px, lệch tối đa 229/255, phân bố {0:10485
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1576393) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.15s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1576393) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1_25x: 31945 pixel trong 147 ca, scale 1_5x: 49283 pixel trong 156 ca, scale 2x: 90962 pixel trong 165 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
  ```

### D12: tâm pixel lệch 0,5

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    var color = gradient_color(in.position.xy, in.paint);
+    var color = gradient_color(in.position.xy - vec2(0.5), in.paint);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 246/255, 4959 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1576583) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.34s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1576583) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 4959 pixel lệch quá 3/255: ["(8,0) gpu [255, 0, 0, 255] ref [253, 0, 40, 255]", "(9,0) gpu [250, 0, 58, 255] ref [248, 0, 71, 255]", "(10,0) gpu [245, 0, 82, 255] ref [243, 0, 91, 255]", "(11,0) gpu [240, 0, 99, 255] ref [238, 0, 107, 255]", "(12,0) gpu [235, 0, 113, 255] ref [233, 0, 120, 255]", "(13,0) gpu [230, 0, 126, 255] ref [227, 0, 132, 255]", "(14,0) gpu [225, 0, 137, 255] ref [222, 0, 142, 255]", "(15,0) gpu [219, 0, 147, 255] ref [216, 0, 152, 255]", "(16,0) gpu [213, 0, 156, 255] ref [210, 0, 161, 255]", "(17,0) gpu [207, 0, 165, 255] ref [204, 0, 169, 255]", 
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 183/255, phân bố {0:49134 1:317155 2:4410 3:3141 4:2405 5:2167 6:1799 7:1469 8:1175 >=9:10240}, tệ nhất: ca 226 (47,292) gpu [94, 201, 186, 255] ref [77, 18, 27, 255] lệch [17, 183, 159, 0] [nội thất] h1 phủ ngoài 4.6638 cách gián đoạn 1.774 px | [nối viền-nền] 12097 px, lệch tối đa 148/255, phân bố {0:5782 1:3343 2
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 194/255, phân bố {0:77103 1:457506 2:7938 3:6006 4:4510 5:3446 6:2564 7:2013 8:1755 >=9:16690}, tệ nhất: ca 30 (202,50) gpu [49, 32, 27, 255] ref [144, 226, 109, 255] lệch [95, 194, 82, 0] [nội thất] h2 phủ ngoài 5.8289 cách gián đoạn 1.067 px; h1 phủ ngoài 10.6873 phủ trong 7.2084 cách gián đoạn 1.067 px | [nối viền
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 158/255, phân bố {0:153699 1:832598 2:13217 3:9173 4:7827 5:6343 6:5446 7:4172 8:3324 >=9:24221}, tệ nhất: ca 452 (119,889) gpu [208, 198, 149, 255] ref [64, 40, 31, 255] lệch [144, 158, 118, 0] [nội thất] h1 phủ ngoài 5.7951 phủ trong 2.9464 cách gián đoạn 5.153 px | [nối viền-nền] 19284 px, lệch tối đa 132/255, phân
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1576713) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.24s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1576713) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 25770 pixel trong 236 ca, scale 1_25x: 28364 pixel trong 207 ca, scale 1_5x: 43551 pixel trong 229 ca, scale 2x: 65409 pixel trong 208 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
  ```

### D13: xuyên tâm dùng khoảng cách bình phương

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        t = length(p * h.z - h.xy) * h.w;
+        t = dot(p * h.z - h.xy, p * h.z - h.xy) * h.w;
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_rects_match_the_cpu_golden_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED gradient_1x software: max channel diff 222/255, 2344 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1576926) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.35s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_rects_match_the_cpu_golden_at_every_scale' (1576926) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  gradient_1x software: 2344 pixel lệch quá 3/255: ["(52,24) gpu [0, 0, 0, 255] ref [38, 38, 38, 255]", "(53,24) gpu [0, 0, 0, 255] ref [67, 67, 67, 255]", "(54,24) gpu [0, 0, 0, 255] ref [84, 84, 84, 255]", "(55,24) gpu [0, 0, 0, 255] ref [96, 96, 96, 255]", "(56,24) gpu [0, 0, 0, 255] ref [105, 105, 105, 255]", "(57,24) gpu [0, 0, 0, 255] ref [111, 111, 111, 255]", "(58,24) gpu [0, 0, 0, 255] ref [115, 115, 115, 255]", "(59,24) gpu [0, 0, 0, 255] ref [117, 117, 117, 255]", "(60,24) gpu [0, 0, 0, 255] ref [117, 117, 117, 255]", "(61,24) gpu [0, 0, 0, 255] ref [115, 115, 115, 255]", "(62,24) gpu
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::gradient_rects_match_the_cpu_golden_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 243/255, phân bố {0:52775 1:311821 2:45 3:55 4:41 5:64 6:70 7:68 8:54 >=9:28102}, tệ nhất: ca 324 (735,370) gpu [144, 246, 166, 255] ref [187, 3, 211, 255] lệch [43, 243, 45, 0] [nội thất] h2 phủ ngoài 6.0310 phủ trong 1.6924 cách gián đoạn 3.945 px; h1 phủ ngoài 3.1815 cách gián đoạn 3.945 px | [nối viền-nền] 12097
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 243/255, phân bố {0:81105 1:452252 2:140 3:68 4:63 5:49 6:64 7:70 8:83 >=9:45637}, tệ nhất: ca 207 (272,298) gpu [1, 220, 8, 255] ref [244, 79, 42, 255] lệch [243, 141, 34, 0] [nội thất] h1 phủ ngoài 3.6432 phủ trong 1.8435 cách gián đoạn 1.653 px | [nối viền-nền] 13577 px, lệch tối đa 226/255, phân bố {0:6373 1:2274
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 239/255, phân bố {0:166079 1:818467 2:630 3:176 4:145 5:124 6:161 7:147 8:132 >=9:73959}, tệ nhất: ca 320 (980,611) gpu [192, 246, 56, 255] ref [211, 7, 142, 255] lệch [19, 239, 86, 0] [nội thất] h2 phủ ngoài 1.8850 cách gián đoạn 5.690 px | [nối viền-nền] 19284 px, lệch tối đa 222/255, phân bố {0:9390 1:3147 2:61 3:7
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1577056) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.12s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1577056) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 29056 pixel trong 201 ca, scale 1_25x: 40920 pixel trong 202 ca, scale 1_5x: 62559 pixel trong 209 ca, scale 2x: 94923 pixel trong 196 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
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

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::dedupe_needs_the_same_arc_and_the_same_geometry --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::dedupe_needs_the_same_arc_and_the_same_geometry' (1577271) panicked at crates/macon-engine/src/gpu/paint.rs:669:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::dedupe_needs_the_same_arc_and_the_same_geometry' (1577271) panicked at crates/macon-engine/src/gpu/paint.rs:669:9:
  assertion `left == right` failed
    left: Some(0)
   right: None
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

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::paint_tests::device_without_storage_buffers_falls_back_to_fill --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::paint_tests::device_without_storage_buffers_falls_back_to_fill' (1577425) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:106:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.12s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::paint_tests::device_without_storage_buffers_falls_back_to_fill' (1577425) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:106:5:
  assertion `left == right` failed
    left: Some(230)
   right: Some(0)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradients_over_the_frame_stop_cap_fall_back_to_fill --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1577598) panicked at crates/macon-engine/tests/offscreen/paint.rs:959:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.36s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1577598) panicked at crates/macon-engine/tests/offscreen/paint.rs:959:5:
  assertion `left == right` failed
    left: Some(230)
   right: Some(0)
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradient_over_budget_falls_back_and_recovers --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::gradient_over_budget_falls_back_and_recovers' (1577670) panicked at crates/macon-engine/tests/offscreen/paint.rs:1045:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.21s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradient_over_budget_falls_back_and_recovers' (1577670) panicked at crates/macon-engine/tests/offscreen/paint.rs:1045:5:
  assertion `left == right` failed
    left: Some(230)
   right: Some(0)
  ```

### D16a: trần lệch một (thấp: 65.535)

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS
+    frame_stops.saturating_add(new_stops) >= MAX_FRAME_PAINT_STOPS
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::frame_cap_allows_exactly_the_cap --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::frame_cap_allows_exactly_the_cap' (1577926) panicked at crates/macon-engine/src/gpu/paint.rs:675:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::frame_cap_allows_exactly_the_cap' (1577926) panicked at crates/macon-engine/src/gpu/paint.rs:675:9:
  assertion failed: !exceeds_frame_cap(0, MAX_FRAME_PAINT_STOPS)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::paint::tests::frame_cap_allows_exactly_the_cap ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame' (1577939) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:192:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.21s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame' (1577939) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:192:5:
  assertion `left == right` failed
    left: 1
   right: 2
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradients_over_the_frame_stop_cap_fall_back_to_fill --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1578088) panicked at crates/macon-engine/tests/offscreen/paint.rs:937:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.29s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1578088) panicked at crates/macon-engine/tests/offscreen/paint.rs:937:5:
  assertion `left == right` failed: đúng bằng trần: vẽ hết
    left: 1
   right: 0
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::frame_stop_cap_is_exact_for_a_two_stop_gradient --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::frame_stop_cap_is_exact_for_a_two_stop_gradient' (1578160) panicked at crates/macon-engine/tests/offscreen/paint.rs:988:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.26s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::frame_stop_cap_is_exact_for_a_two_stop_gradient' (1578160) panicked at crates/macon-engine/tests/offscreen/paint.rs:988:5:
  assertion `left == right` failed: 65.534 + 2 = trần: vẽ hết
    left: 1
   right: 0
  ```

### D16b: trần lệch một (cao: 65.537)

Tệp `crates/macon-engine/src/gpu/paint.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS
+    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS + 1
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact gpu::paint::tests::frame_cap_allows_exactly_the_cap --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::paint::tests::frame_cap_allows_exactly_the_cap' (1578393) panicked at crates/macon-engine/src/gpu/paint.rs:677:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::paint::tests::frame_cap_allows_exactly_the_cap' (1578393) panicked at crates/macon-engine/src/gpu/paint.rs:677:9:
  assertion failed: exceeds_frame_cap(MAX_FRAME_PAINT_STOPS, 1)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::paint::tests::frame_cap_allows_exactly_the_cap ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::frame_stop_cap_is_exact_for_a_two_stop_gradient --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::frame_stop_cap_is_exact_for_a_two_stop_gradient' (1578487) panicked at crates/macon-engine/tests/offscreen/paint.rs:996:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.44s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::frame_stop_cap_is_exact_for_a_two_stop_gradient' (1578487) panicked at crates/macon-engine/tests/offscreen/paint.rs:996:5:
  assertion `left == right` failed: 65.535 + 2 = trần + 1: gradient 2 stop cuối lùi
    left: 0
   right: 1
  ```

### D17: viền bị gradient đè ở dải viền

Tệp `crates/macon-engine/src/gpu/paint_rect.wgsl`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        color = mix(border, color, inner_cover);
+        color = mix(border, color, 1.0);
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED extra_1x software: max channel diff 245/255, 356 pixels over 3, 0 pixels on a discontinuity not compared []
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1578636) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.33s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale' (1578636) panicked at crates/macon-engine/tests/offscreen/paint.rs:356:5:
  extra_1x software: 356 pixel lệch quá 3/255: ["(125,24) gpu [152, 19, 76, 255] ref [22, 78, 130, 255]", "(126,24) gpu [210, 11, 105, 255] ref [17, 107, 179, 255]", "(127,24) gpu [240, 4, 120, 255] ref [13, 123, 205, 255]", "(128,24) gpu [253, 0, 127, 255] ref [10, 130, 217, 255]", "(129,24) gpu [255, 0, 127, 255] ref [10, 131, 218, 255]", "(130,24) gpu [255, 0, 127, 255] ref [10, 131, 218, 255]", "(131,24) gpu [255, 0, 127, 255] ref [10, 131, 218, 255]", "(132,24) gpu [255, 0, 127, 255] ref [10, 131, 218, 255]", "(133,24) gpu [255, 0, 127, 255] ref [10, 131, 218, 255]", "(134,24) gpu [255, 0, 
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::random::random_gradient_rects_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  MEASURED random gradients scale 1_25x theo vùng: [nội thất] 393095 px, lệch tối đa 248/255, phân bố {0:57236 1:313185 2:7 3:1 4:2 5:4 6:21 7:36 8:9 >=9:22594}, tệ nhất: ca 208 (247,245) gpu [4, 161, 1, 255] ref [15, 167, 249, 255] lệch [11, 6, 248, 0] [nội thất] h2 phủ ngoài 1.4679 phủ trong -2.2625 cách gián đoạn 40.133 px; h1 phủ ngoài -0.4271 phủ trong -2.6936 cách gián đoạn 40.133 px | [nối vi
  MEASURED random gradients scale 1_5x theo vùng: [nội thất] 579531 px, lệch tối đa 237/255, phân bố {0:92846 1:453408 2:31 3:26 4:42 5:84 6:66 7:22 8:17 >=9:32989}, tệ nhất: ca 181 (221,257) gpu [240, 122, 74, 255] ref [3, 105, 117, 255] lệch [237, 17, 43, 0] [nội thất] h1 phủ ngoài 1.1341 phủ trong -2.6054 cách gián đoạn 90.518 px | [nối viền-nền] 13577 px, lệch tối đa 246/255, phân bố {0:333 1:41
  MEASURED random gradients scale 2x theo vùng: [nội thất] 1060020 px, lệch tối đa 243/255, phân bố {0:165770 1:816289 2:525 3:34 4:31 5:35 6:657 7:24 8:17 >=9:76638}, tệ nhất: ca 139 (682,253) gpu [227, 2, 147, 255] ref [169, 245, 162, 255] lệch [58, 243, 15, 0] [nội thất] h1 phủ ngoài 1.1320 phủ trong -2.7385 cách gián đoạn 305.283 px | [nối viền-nền] 19284 px, lệch tối đa 242/255, phân bố {0:612 
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1578767) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 4.30s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::random::random_gradient_rects_match_the_cpu_reference' (1578767) panicked at crates/macon-engine/tests/offscreen/paint_random.rs:866:5:
  seed 0x5eed001967ad0b01: pixel lệch quá 3/255: scale 1x: 36052 pixel trong 268 ca, scale 1_25x: 55293 pixel trong 294 ca, scale 1_5x: 70382 pixel trong 276 ca, scale 2x: 129274 pixel trong 284 ca; xem các dòng LỆCH và MEASURED ở trên
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test paint::random::random_gradient_rects_match_the_cpu_reference ... FAILED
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

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::paint_tests::stop_only_changes_are_damaged --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::paint_tests::stop_only_changes_are_damaged' (1579023) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:471:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.36s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::paint_tests::stop_only_changes_are_damaged' (1579023) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:471:13:
  gốc: đổi màu stop: damage rỗng dù gradient đổi
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::paint_tests::stop_only_changes_are_damaged ... FAILED
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged' (1579153) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:601:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.28s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged' (1579153) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:601:13:
  gốc: đổi số stop 3 → 5: damage rỗng dù ảnh đổi
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged ... FAILED
  ```

### D19: trần stop không đặt lại đầu khung

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.paint.begin_frame();
+
```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- --exact offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame' (1579425) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:194:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 813 filtered out; finished in 0.31s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame' (1579425) panicked at crates/macon-engine/src/offscreen/paint_tests.rs:194:5:
  assertion `left == right` failed
    left: 2052
   right: 4
  ```

- `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --exact paint::gradients_over_the_frame_stop_cap_fall_back_to_fill --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1579599) panicked at crates/macon-engine/tests/offscreen/paint.rs:952:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.32s
  error: test failed, to rerun pass `-p macon-engine --test offscreen`
  thread 'paint::gradients_over_the_frame_stop_cap_fall_back_to_fill' (1579599) panicked at crates/macon-engine/tests/offscreen/paint.rs:952:5:
  assertion `left == right` failed
    left: 2051
   right: 3
  ```

Dòng kết luận của lượt: `KIT_STATUS=0`.
