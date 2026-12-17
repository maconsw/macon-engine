# WP-MSAA: bảng đột biến (6.4, bước b1 đến b3 fix1)

Bảng đầy đủ cho `WP-MSAA.md` mục 6.4 và 10 (b1): mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay đúng
một lần khớp), lệnh chạy riêng từng oracle dự kiến (`--exact`) và kết quả thật của lượt. Bộ vá là
[`WP-MSAA-mutations/run.py`](WP-MSAA-mutations/run.py), chép từ kit RT1 (cùng luật phân loại: `KILLED` chỉ khi test
oracle panic ở một dòng `assert*!` của tệp test oracle). 19 đột biến ở b1, thêm 7 ở b2, 10 ở b3 và 5 ở b3 fix1 (các
mục "b2", "b2 fix1", "b3", "b3 fix1" cuối tệp):

- Mã của 6.4 kiểm được ở b1: MS-1 đến MS-8, MS-21 (MS-21 ở b1: byte đích của sổ; oracle GPU của 6.4,
  `wide_format_attachment_respects_the_hard_budget`, có từ b4). MS-9 đến MS-26 trừ MS-21 thuộc b2–b7.
- MS-27 đến MS-36: mỗi cái một hành vi của b1 mà 6.4 không liệt kê, đánh số sau mọi mã của 6.4 (lớn nhất MS-26): xin
  chỗ viewport theo định dạng (`draw.rs`, MS-33), byte `R` (`scene_bytes`, MS-34), `output_format` từ chối định dạng
  không có số byte (MS-35) và định dạng nén (MS-27), K7 cho `TRANSIENT` chỉ ở target nhiều mẫu (MS-28), K7 giới hạn
  usage của target 4 mẫu (MS-29), K10 của target nhiều mẫu đòi resolve (MS-30), K13 đòi `Clear` (MS-31), cờ
  `TRANSIENT` là bit riêng (MS-32), K6 từ chối `TRANSIENT` ở đích resolve (MS-36, b1 fix1).

**Đối chiếu mã cũ–mới (b1 fix1).** Tới lượt `msaab1-kit3-1217`, kit gọi ba đột biến là MS-24, MS-25, MS-26, trong khi
6.4 dùng ba mã đó cho đột biến khác (`content_samples`, tràn tổng attachment, số mẫu hiệu lực của pass gốc; b4/b5). Mỗi
mã nay chỉ một đột biến: MS-24 → **MS-33**, MS-25 → **MS-34**, MS-26 → **MS-35** (cùng điểm vá, cùng oracle). Số lớn
nhất đã dùng là MS-26 ở 6.4 và MS-32 ở kit, nên mã mới bắt đầu từ MS-33; MS-36 là đột biến mới. Log của ba lượt đầu
ghi mã cũ; `run.py --report` đọc mã cũ thành mã mới (`RENAMED`). Self-test đòi id thêm của kit không trùng và lớn hơn
mọi id của bảng 6.4.

Oracle là test của binary `lib`: CPU (`gpu/plan/tests.rs`, `gpu/targets/tests.rs`) và một test GPU trên adapter phần
mềm (`gpu/format_tests.rs`). Kit đặt `MACON_REQUIRE_GPU=1` cho mọi lần chạy và chạy từng oracle một.

## Bốn lượt

Lệnh trên home1 (qua `remote-check.sh`, thư mục chép không có `.git`):

```sh
python3 changes/WP-MSAA-mutations/run.py > mut.log; rc=$?; cat mut.log; exit $rc
```

| Lượt | Cây | Kết quả | Việc làm sau lượt |
|---|---|---|---|
| `msaab1-kit-1217` | `adc0970` | `KILLED` 25, `SURVIVED` 4, `INFRA_ERROR` 2; `KIT_STATUS=1` | xem dưới |
| `msaab1-kit2-1217` | cây làm việc: `adc0970` + bộ sinh mới của `a52cfe2` (chưa có `assert!` của lượt 3) + kit của `a6bbcbe` | `KILLED` 29, `INFRA_ERROR` 1; `KIT_STATUS=1` | xem dưới |
| `msaab1-kit3-1217` | `a6bbcbe` | **`KILLED` 30 / 30**, nền 11/11 `PASS`; `KIT_STATUS=0`, `REMOTE_EXIT=0` | mã cũ MS-24/25/26 (nay MS-33/34/35) |
| `msaab1-fix1-final-1217` | `9ffab48` (b1 fix1: mã mới, MS-36, oracle mới `validate_rejects_a_transient_resolve_target`) | **`KILLED` 32 / 32**, nền 12/12 `PASS`; `KIT_STATUS=0`, `REMOTE_EXIT=0` | bảng dưới |

Lượt 1, các lần chạy không `KILLED` (mọi đột biến vẫn bị ít nhất một oracle có tên bắt bằng khẳng định, trừ MS-30):

- `arbitrary_plans_match_the_reference_checker` **SURVIVED** với MS-1, MS-4, MS-31 và MS-30 (bản `false`): bộ sinh
  ngẫu nhiên chưa sinh số mẫu 2/8, pass nhiều mẫu không resolve, pass vào `R` 4 mẫu có resolve. Lỗ phủ của mô hình,
  không phải của luật: test có tên đều đỏ. Sửa ở `a52cfe2`: bộ sinh thêm ba ca đó và bộ đếm khẳng định mỗi ca có mặt
  (`odd_samples=102 unresolved=22 scene_load=4 scene_resolved=13` trên 2.000 seed; ba số đầu đếm theo loại lỗi của cả
  kế hoạch. Từ b1 fix1 bộ đếm xét chính pass bị từ chối: `odd_samples=77 unresolved=22 scene_load=4 scene_resolved=11
  transient_resolve=87`, bộ sinh có thêm ca đích resolve có `TRANSIENT`).
- MS-2 với `validate_rejects_unused_transients` và MS-30 (bản `false`) với `validate_limits_sample_counts_usage_and_format`:
  **INFRA_ERROR**, panic chỉ số ở `plan.rs:535` (`starts[first[id]]`, `first[id] = usize::MAX`): K10 là chốt chặn
  của phép tính thời gian sống, tắt K10 thì target khai mà không ghi làm `validate` panic trước khi tới khẳng định
  của test. MS-2 vẫn bị `arbitrary_plans_match_the_reference_checker` bắt (seed 242); bỏ dự đoán kia. MS-30 bản
  `false` chỉ lộ bằng panic đó (attachment được vẽ thì luôn đã resolve, K13), nên là khoảng trống kiểm chứng như
  M-19 của RT1, không tính; MS-30 đổi thành đột biến quan sát được: target nhiều mẫu dùng luật K10 của target 1 mẫu.

Lượt 2: MS-30 mới bị `arbitrary_plans_match_the_reference_checker` bắt; với
`validate_accepts_a_resolved_multisampled_pass` là **INFRA_ERROR** vì test đọc kế hoạch bằng `expect("hợp lệ")`.
`a52cfe2` (cùng commit) đổi thành `assert!(checked.is_ok(), ..)` trước `expect`; lượt 3 chạy lại cả kit.

Lượt 4 (b1 fix1) chạy lại cả kit sau khi đổi mã MS-24/25/26 thành MS-33/34/35, thêm MS-36 (K6 bỏ kiểm `TRANSIENT`
của đích resolve) và sửa K6, bộ đếm của mô hình kế hoạch: mọi lần chạy `KILLED`. MS-36 bị test có tên bắt ở
`plan/tests.rs:418` (kế hoạch được nhận: `left: Ok(..)`) và bị mô hình bắt ở seed 26.

## Kết quả lượt 4

Đếm theo loại (lần chạy oracle dự kiến trên đột biến): `KILLED` 32.

## Bảng tóm tắt

| đột biến | mô tả | oracle | kết quả |
|---|---|---|---|
| MS-1 | K7 nhận mọi số mẫu (2, 8 như 4) | `gpu::plan::tests::validate_limits_sample_counts_usage_and_format` | `KILLED` |
| MS-1 | K7 nhận mọi số mẫu (2, 8 như 4) | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| MS-2 | K10 miễn luôn target 1 mẫu | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| MS-3 | K13 bỏ kiểm `Discard` | `gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled` | `KILLED` |
| MS-3 | K13 bỏ kiểm `Discard` | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| MS-4 | K13 bỏ kiểm resolve | `gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled` | `KILLED` |
| MS-4 | K13 bỏ kiểm resolve | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| MS-5 | K13 bỏ kiểm đọc (attachment trong `reads`) | `gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled` | `KILLED` |
| MS-5 | K13 bỏ kiểm đọc (attachment trong `reads`) | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| MS-6 | Byte của target tính như 1 mẫu (`TargetDesc::msaa` ở 1080p, 8 B/px phải là 66.355.200 B) | `gpu::targets::tests::output_bytes_follow_the_target_format` | `KILLED` |
| MS-6 | Byte của target tính như 1 mẫu (`TargetDesc::msaa` ở 1080p, 8 B/px phải là 66.355.200 B) | `gpu::targets::tests::target_bytes_follow_size_format_and_samples` | `KILLED` |
| MS-6 | Byte của target tính như 1 mẫu (`TargetDesc::msaa` ở 1080p, 8 B/px phải là 66.355.200 B) | `gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass` | `KILLED` |
| MS-7 | Thứ tự cắt: không ưu tiên attachment rảnh trước viewport | `gpu::targets::tests::idle_msaa_is_trimmed_before_viewports` | `KILLED` |
| MS-7 | Thứ tự cắt: không ưu tiên attachment rảnh trước viewport | `gpu::targets::tests::random_pool_operations_match_the_model` | `KILLED` |
| MS-8 | Khoá pool bỏ `samples` | `gpu::targets::tests::acquire_matches_the_full_key` | `KILLED` |
| MS-21 | Byte đích lấy hằng 4 B/px thay vì định dạng thật (sổ) | `gpu::targets::tests::output_bytes_follow_the_target_format` | `KILLED` |
| MS-21 | Byte đích lấy hằng 4 B/px thay vì định dạng thật (sổ) | `gpu::format_tests::wide_format_viewport_respects_the_hard_budget` | `KILLED` |
| MS-27 | `output_format` nhận định dạng nén (byte mỗi khối coi như mỗi pixel) | `gpu::targets::tests::output_bytes_follow_the_target_format` | `KILLED` |
| MS-28 | K7 cho `TRANSIENT` trên target 1 mẫu | `gpu::plan::tests::validate_limits_sample_counts_usage_and_format` | `KILLED` |
| MS-28 | K7 cho `TRANSIENT` trên target 1 mẫu | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| MS-29 | K7 cho target 4 mẫu mọi usage (vd. `SAMPLED`, `COPY_SRC`) | `gpu::plan::tests::validate_limits_sample_counts_usage_and_format` | `KILLED` |
| MS-29 | K7 cho target 4 mẫu mọi usage (vd. `SAMPLED`, `COPY_SRC`) | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| MS-30 | K10 của target nhiều mẫu dùng luật 1 mẫu (đòi được đọc thay vì được resolve) | `gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass` | `KILLED` |
| MS-30 | K10 của target nhiều mẫu dùng luật 1 mẫu (đòi được đọc thay vì được resolve) | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| MS-31 | K13 bỏ kiểm `Clear` (cho `Load` vào attachment nhiều mẫu) | `gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled` | `KILLED` |
| MS-31 | K13 bỏ kiểm `Clear` (cho `Load` vào attachment nhiều mẫu) | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |
| MS-32 | Cờ `TRANSIENT` trùng bit với `COPY_DST` | `gpu::targets::tests::target_usage_flags_are_distinct_bits` | `KILLED` |
| MS-33 | Phép xin chỗ viewport lấy hằng 4 B/px (`draw.rs`) | `gpu::format_tests::wide_format_viewport_respects_the_hard_budget` | `KILLED` |
| MS-34 | Byte của `R` lấy hằng 4 B/px (`scene_bytes`) | `gpu::targets::tests::output_bytes_follow_the_target_format` | `KILLED` |
| MS-35 | `output_format` lùi âm thầm về 4 B/px khi định dạng không có số byte | `gpu::targets::tests::output_bytes_follow_the_target_format` | `KILLED` |
| MS-36 | K6 cho `TRANSIENT` trên đích resolve 1 mẫu | `gpu::plan::tests::validate_rejects_a_transient_resolve_target` | `KILLED` |
| MS-36 | K6 cho `TRANSIENT` trên đích resolve 1 mẫu | `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `KILLED` |

## Lượt nền (cây không đột biến)

| oracle | nhị phân | exit | chạy 1 test | loại | dòng `test result` |
|---|---|---:|---|---|---|
| `gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s` |
| `gpu::plan::tests::validate_limits_sample_counts_usage_and_format` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s` |
| `gpu::plan::tests::arbitrary_plans_match_the_reference_checker` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.06s` |
| `gpu::plan::tests::validate_rejects_a_transient_resolve_target` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s` |
| `gpu::targets::tests::output_bytes_follow_the_target_format` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s` |
| `gpu::targets::tests::target_bytes_follow_size_format_and_samples` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s` |
| `gpu::targets::tests::acquire_matches_the_full_key` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s` |
| `gpu::targets::tests::target_usage_flags_are_distinct_bits` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s` |
| `gpu::targets::tests::idle_msaa_is_trimmed_before_viewports` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s` |
| `gpu::targets::tests::random_pool_operations_match_the_model` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 1.82s` |
| `gpu::format_tests::wide_format_viewport_respects_the_hard_budget` | `lib` | 0 | có | `PASS` | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.14s` |

## Đột biến

### MS-1: K7 nhận mọi số mẫu (2, 8 như 4)

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                _ => false,
-            };
+                _ => TargetUsage::ATTACHMENT
+                    .union(TargetUsage::TRANSIENT)
+                    .contains(target.usage),
+            };
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_limits_sample_counts_usage_and_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_limits_sample_counts_usage_and_format' (2820197) panicked at crates/macon-engine/src/gpu/plan/tests.rs:583:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_limits_sample_counts_usage_and_format' (2820197) panicked at crates/macon-engine/src/gpu/plan/tests.rs:583:9:
  assertion `left == right` failed: 2 mẫu, TargetUsage(1), Output { bytes_per_pixel: 4 }
    left: None
   right: Some(AttachmentMismatch)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2820210) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2820210) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  assertion `left == right` failed: seed 10: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(2)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: 
    left: Err(PlanError { kind: MultisampleMisuse, pass: Some(3) })
   right: Err(PlanError { kind: AttachmentMismatch, pass: Some(3) })
  ```

### MS-2: K10 miễn luôn target 1 mẫu

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                !written[id] || !read[id]
+                false
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2820370) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2820370) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  assertion `left == right` failed: seed 273: FramePlan { passes: [PassDesc { target: Transient(TargetId(5)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_to: Some(Transient(TargetId(0))), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(2)), load: Clear([0.0, 0.0, 0.0, 1.0]),
    left: Ok(Lifetimes { spans: [(0, 2), (1, 2), (2, 2), (3, 4), (4, 4), (0, 0)], peak_bytes: 8380 })
   right: Err(PlanError { kind: UnusedTransient, pass: None })
  ```

### MS-3: K13 bỏ kiểm `Discard`

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    && pass.store == Store::Discard
-                    && pass.resolve_to.is_some())
+                    && pass.resolve_to.is_some())
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled' (2820550) panicked at crates/macon-engine/src/gpu/plan/tests.rs:507:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled' (2820550) panicked at crates/macon-engine/src/gpu/plan/tests.rs:507:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 0), (0, 1)], peak_bytes: 640 })
   right: Err(PlanError { kind: MultisampleMisuse, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2820563) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2820563) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  assertion `left == right` failed: seed 66: FramePlan { passes: [PassDesc { target: Transient(TargetId(6)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_to: Some(Transient(TargetId(0))), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(7)), load: Clear([0.0, 0.0, 0.0, 1.0]), 
    left: Ok(Lifetimes { spans: [(0, 6), (1, 6), (2, 6), (3, 6), (4, 5), (5, 6), (0, 0), (2, 2)], peak_bytes: 8892 })
   right: Err(PlanError { kind: MultisampleMisuse, pass: Some(2) })
  ```

### MS-4: K13 bỏ kiểm resolve

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    && pass.store == Store::Discard
-                    && pass.resolve_to.is_some())
+                    && pass.store == Store::Discard)
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled' (2820725) panicked at crates/macon-engine/src/gpu/plan/tests.rs:512:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled' (2820725) panicked at crates/macon-engine/src/gpu/plan/tests.rs:512:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: ReadBeforeWrite, pass: Some(1) })
   right: Err(PlanError { kind: MultisampleMisuse, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2820738) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2820738) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  assertion `left == right` failed: seed 60: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(4)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_to
    left: Err(PlanError { kind: ReadBeforeWrite, pass: Some(4) })
   right: Err(PlanError { kind: MultisampleMisuse, pass: Some(2) })
  ```

### MS-5: K13 bỏ kiểm đọc (attachment trong `reads`)

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                .any(|&r| self.desc(r, env).is_some_and(|d| d.samples > 1))
+                .any(|_| false)
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled' (2820922) panicked at crates/macon-engine/src/gpu/plan/tests.rs:549:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled' (2820922) panicked at crates/macon-engine/src/gpu/plan/tests.rs:549:5:
  assertion `left == right` failed
    left: Err(PlanError { kind: ReadBeforeWrite, pass: Some(1) })
   right: Err(PlanError { kind: MultisampleMisuse, pass: Some(1) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2820935) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2820935) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  assertion `left == right` failed: seed 109: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [Transient(TargetId(2))], work: Draw(LayerIndex(0)), group: Scene }], transients: [TransientDecl { desc: TargetDesc { size: (8, 4), format: Output { bytes_per_pixel: 8 }, samples: 1, usage: TargetUsage(19) }, kind: Viewport, slot: PoolSlot(1) }, TransientDecl { desc: TargetDesc { size: (8, 4), format: Output { bytes_per_pixel: 8 }, samples: 1, usage: TargetUsage
    left: Err(PlanError { kind: ReadBeforeWrite, pass: Some(0) })
   right: Err(PlanError { kind: MultisampleMisuse, pass: Some(0) })
  ```

### MS-6: Byte của target tính như 1 mẫu (`TargetDesc::msaa` ở 1080p, 8 B/px phải là 66.355.200 B)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            .and_then(|b| b.checked_mul(u64::from(self.samples)))
+            .and_then(|b| b.checked_mul(1))
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::output_bytes_follow_the_target_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (2821117) panicked at crates/macon-engine/src/gpu/targets/tests.rs:985:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (2821117) panicked at crates/macon-engine/src/gpu/targets/tests.rs:985:5:
  assertion `left == right` failed
    left: 16588800
   right: 66355200
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::target_bytes_follow_size_format_and_samples --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::target_bytes_follow_size_format_and_samples' (2821130) panicked at crates/macon-engine/src/gpu/targets/tests.rs:950:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::target_bytes_follow_size_format_and_samples' (2821130) panicked at crates/macon-engine/src/gpu/targets/tests.rs:950:5:
  assertion `left == right` failed
    left: 1600
   right: 6400
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass' (2821143) panicked at crates/macon-engine/src/gpu/plan/tests.rs:447:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass' (2821143) panicked at crates/macon-engine/src/gpu/plan/tests.rs:447:5:
  assertion `left == right` failed
    left: 128
   right: 512
  ```

### MS-7: Thứ tự cắt: không ưu tiên attachment rảnh trước viewport

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                        Some((desc.samples > 1, *idle, Reverse(*since), i))
+                        Some((false, *idle, Reverse(*since), i))
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::idle_msaa_is_trimmed_before_viewports --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::idle_msaa_is_trimmed_before_viewports' (2821324) panicked at crates/macon-engine/src/gpu/targets/tests.rs:606:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::idle_msaa_is_trimmed_before_viewports' (2821324) panicked at crates/macon-engine/src/gpu/targets/tests.rs:606:5:
  viewport còn vừa hạn mức thì giữ
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::idle_msaa_is_trimmed_before_viewports ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (2821337) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2187:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.05s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' (2821337) panicked at crates/macon-engine/src/gpu/targets/tests.rs:2187:5:
  assertion `left == right` failed: seed 32 bước 138 End: tập ô
    left: [Some((TargetDesc { size: (20, 20), format: Output { bytes_per_pixel: 8 }, samples: 1, usage: TargetUsage(3) }, Scene, Idle { idle: 1, since: Instant { tv_sec: 1725891, tv_nsec: 800707084 }, reserved: true })), Some((TargetDesc { size: (24, 20), format: Output { bytes_per_pixel: 4 }, samples: 1, usage: TargetUsage(7) }, Scene, Persistent))]
   right: [Some((TargetDesc { size: (20, 20), format: Output { bytes_per_pixel: 8 }, samples: 1, usage: TargetUsage(3) }, Scene, Idle { idle: 1, since: Instant { tv_sec: 1725891, tv_nsec: 800707084 }, reserved: true })), Some((TargetDesc { size: (24, 20), format: Output { bytes_per_pixel: 4 }, samples: 1, usage: TargetUsage(7) }, MsaaAttachment, Idle { idle: 1, since: Instant { tv_sec: 1725891, tv_nsec: 800707084 }, reserved: true })), Some((TargetDesc { size: (24, 20), format: Output { bytes_per_pixel: 4 }, samples: 1, usage: TargetUsage(7) }, Scene, Persistent))]
  ```

### MS-8: Khoá pool bỏ `samples`

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                if slot.desc != desc {
+                if (slot.desc.size, slot.desc.format, slot.desc.usage) != (desc.size, desc.format, desc.usage) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::acquire_matches_the_full_key --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::acquire_matches_the_full_key' (2821499) panicked at crates/macon-engine/src/gpu/targets/tests.rs:431:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::acquire_matches_the_full_key' (2821499) panicked at crates/macon-engine/src/gpu/targets/tests.rs:431:5:
  assertion `left == right` failed
    left: [true, false, true]
   right: [true, true, false]
  ```

### MS-21: Byte đích lấy hằng 4 B/px thay vì định dạng thật (sổ)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            Self::Output { bytes_per_pixel } => bytes_per_pixel as u64,
+            Self::Output { .. } => 4,
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::output_bytes_follow_the_target_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (2821679) panicked at crates/macon-engine/src/gpu/targets/tests.rs:985:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (2821679) panicked at crates/macon-engine/src/gpu/targets/tests.rs:985:5:
  assertion `left == right` failed
    left: 33177600
   right: 66355200
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::format_tests::wide_format_viewport_respects_the_hard_budget --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::format_tests::wide_format_viewport_respects_the_hard_budget' (2821692) panicked at crates/macon-engine/src/gpu/format_tests.rs:58:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.09s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::format_tests::wide_format_viewport_respects_the_hard_budget' (2821692) panicked at crates/macon-engine/src/gpu/format_tests.rs:58:5:
  assertion `left == right` failed
    left: 4
   right: 8
  ```

### MS-27: `output_format` nhận định dạng nén (byte mỗi khối coi như mỗi pixel)

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        Some(bytes_per_pixel) if bytes_per_pixel > 0 && format.block_dimensions() == (1, 1) => {
+        Some(bytes_per_pixel) if bytes_per_pixel > 0 => {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::output_bytes_follow_the_target_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (2821912) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1000:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (2821912) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1000:9:
  Bc1RgbaUnormSrgb: Ok(Output { bytes_per_pixel: 8 })
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::output_bytes_follow_the_target_format ... FAILED
  ```

### MS-28: K7 cho `TRANSIENT` trên target 1 mẫu

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                1 => !target.usage.contains(TargetUsage::TRANSIENT),
+                1 => true,
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_limits_sample_counts_usage_and_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_limits_sample_counts_usage_and_format' (2822115) panicked at crates/macon-engine/src/gpu/plan/tests.rs:595:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_limits_sample_counts_usage_and_format' (2822115) panicked at crates/macon-engine/src/gpu/plan/tests.rs:595:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 1)], peak_bytes: 128 })
   right: Err(PlanError { kind: AttachmentMismatch, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2822128) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.02s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2822128) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  assertion `left == right` failed: seed 473: FramePlan { passes: [PassDesc { target: Transient(TargetId(3)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }], transients: [TransientDecl { desc: TargetDesc { size: (64, 32), format: Output { bytes_per_pixel: 8 }, samples: 1, usage: TargetUsage(1) }, kind: Viewport, slot: PoolSlot(0) }, TransientDecl { desc: TargetDesc { size: (5, 3), format: Output { bytes_per_pixel: 4 }, samples: 1, usage: TargetUsage(3) }, kind: Viewport, 
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Err(PlanError { kind: AttachmentMismatch, pass: Some(0) })
  ```

### MS-29: K7 cho target 4 mẫu mọi usage (vd. `SAMPLED`, `COPY_SRC`)

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                MSAA_SAMPLES => TargetUsage::ATTACHMENT
-                    .union(TargetUsage::TRANSIENT)
-                    .contains(target.usage),
+                MSAA_SAMPLES => true,
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_limits_sample_counts_usage_and_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_limits_sample_counts_usage_and_format' (2822269) panicked at crates/macon-engine/src/gpu/plan/tests.rs:583:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_limits_sample_counts_usage_and_format' (2822269) panicked at crates/macon-engine/src/gpu/plan/tests.rs:583:9:
  assertion `left == right` failed: 4 mẫu, TargetUsage(3), Output { bytes_per_pixel: 4 }
    left: None
   right: Some(AttachmentMismatch)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2822282) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2822282) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  assertion `left == right` failed: seed 238: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Surface, load: Load, store: Store, resolve_to: Some(Persistent(Scene)), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [Surface], work: Copy { src: Surface, rect: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 } }, group: Scene }, PassDesc { target: Persistent(Scene), load: Clear([0.0, 0.0, 0.
    left: Err(PlanError { kind: MultisampleMisuse, pass: Some(0) })
   right: Err(PlanError { kind: AttachmentMismatch, pass: Some(0) })
  ```

### MS-30: K10 của target nhiều mẫu dùng luật 1 mẫu (đòi được đọc thay vì được resolve)

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                !resolved[id]
+                !written[id] || !read[id]
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass' (2822446) panicked at crates/macon-engine/src/gpu/plan/tests.rs:442:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass' (2822446) panicked at crates/macon-engine/src/gpu/plan/tests.rs:442:5:
  hợp lệ: Err(PlanError { kind: UnusedTransient, pass: None })
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2822459) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2822459) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  assertion `left == right` failed: seed 8: FramePlan { passes: [PassDesc { target: Transient(TargetId(6)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_to: Some(Transient(TargetId(0))), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(7)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_to: Some(Transient(TargetId(1))), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(6)), load: Clea
    left: Err(PlanError { kind: UnusedTransient, pass: None })
   right: Ok(Lifetimes { spans: [(0, 5), (1, 2), (2, 3), (3, 4), (4, 6), (5, 6), (0, 2), (1, 3), (4, 4)], peak_bytes: 41148 })
  ```

### MS-31: K13 bỏ kiểm `Clear` (cho `Load` vào attachment nhiều mẫu)

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                && !(matches!(pass.load, Load::Clear(_))
-                    && pass.store == Store::Discard
-                    && pass.resolve_to.is_some())
+                && !(pass.store == Store::Discard
+                    && pass.resolve_to.is_some())
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled' (2822636) panicked at crates/macon-engine/src/gpu/plan/tests.rs:534:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled' (2822636) panicked at crates/macon-engine/src/gpu/plan/tests.rs:534:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [], peak_bytes: 0 })
   right: Err(PlanError { kind: MultisampleMisuse, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2822649) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2822649) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  assertion `left == right` failed: seed 214: FramePlan { passes: [PassDesc { target: Transient(TargetId(0)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(5)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_t
    left: Ok(Lifetimes { spans: [(0, 2), (1, 4), (2, 3), (3, 4), (4, 5), (2, 2), (3, 3), (4, 4)], peak_bytes: 41148 })
   right: Err(PlanError { kind: MultisampleMisuse, pass: Some(5) })
  ```

### MS-32: Cờ `TRANSIENT` trùng bit với `COPY_DST`

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    pub(crate) const TRANSIENT: Self = Self(16);
+    pub(crate) const TRANSIENT: Self = Self(8);
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::target_usage_flags_are_distinct_bits --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::target_usage_flags_are_distinct_bits' (2822829) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1031:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::target_usage_flags_are_distinct_bits' (2822829) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1031:13:
  assertion `left == right` failed: cờ 3 chứa cờ 4
    left: true
   right: false
  ```

### MS-33: Phép xin chỗ viewport lấy hằng 4 B/px (`draw.rs`)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    let new_bytes = desc.bytes();
+                    let new_bytes = u64::from(size.0) * u64::from(size.1) * 4;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::format_tests::wide_format_viewport_respects_the_hard_budget --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::format_tests::wide_format_viewport_respects_the_hard_budget' (2823009) panicked at crates/macon-engine/src/gpu/format_tests.rs:102:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.12s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::format_tests::wide_format_viewport_respects_the_hard_budget' (2823009) panicked at crates/macon-engine/src/gpu/format_tests.rs:102:5:
  assertion `left == right` failed: thiếu 1 byte: viewport bị bỏ
    left: 0
   right: 1
  ```

### MS-34: Byte của `R` lấy hằng 4 B/px (`scene_bytes`)

Tệp `crates/macon-engine/src/gpu/retained/policy.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    TargetDesc::scene(size, format).bytes()
+    let _ = format;
+    TargetDesc::scene(size, TargetFormat::Output { bytes_per_pixel: 4 }).bytes()
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::output_bytes_follow_the_target_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (2823211) panicked at crates/macon-engine/src/gpu/targets/tests.rs:992:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (2823211) panicked at crates/macon-engine/src/gpu/targets/tests.rs:992:5:
  assertion `left == right` failed
    left: 8294400
   right: 16588800
  ```

### MS-35: `output_format` lùi âm thầm về 4 B/px khi định dạng không có số byte

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        Some(bytes_per_pixel) if bytes_per_pixel > 0 && format.block_dimensions() == (1, 1) => {
+        None => Ok(TargetFormat::Output { bytes_per_pixel: 4 }),
+        Some(bytes_per_pixel) if bytes_per_pixel > 0 && format.block_dimensions() == (1, 1) => {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::output_bytes_follow_the_target_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (2823390) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1000:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (2823390) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1000:9:
  Depth24PlusStencil8: Ok(Output { bytes_per_pixel: 4 })
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::output_bytes_follow_the_target_format ... FAILED
  ```

### MS-36: K6 cho `TRANSIENT` trên đích resolve 1 mẫu

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                            && !r.usage.contains(TargetUsage::TRANSIENT)
+
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::validate_rejects_a_transient_resolve_target --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::validate_rejects_a_transient_resolve_target' (2823572) panicked at crates/macon-engine/src/gpu/plan/tests.rs:418:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::validate_rejects_a_transient_resolve_target' (2823572) panicked at crates/macon-engine/src/gpu/plan/tests.rs:418:5:
  assertion `left == right` failed
    left: Ok(Lifetimes { spans: [(0, 0), (0, 1)], peak_bytes: 640 })
   right: Err(PlanError { kind: ResolveMismatch, pass: Some(0) })
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2823585) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::plan::tests::arbitrary_plans_match_the_reference_checker' (2823585) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1610:9:
  assertion `left == right` failed: seed 26: FramePlan { passes: [PassDesc { target: Transient(TargetId(2)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Discard, resolve_to: Some(Transient(TargetId(0))), region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(1)), load: Clear([0.0, 0.0, 0.0, 1.0]), store: Store, resolve_to: None, region: PixelRect { x0: 0, y0: 0, x1: 64, y1: 32 }, reads: [], work: Draw(LayerIndex(0)), group: Scene }, PassDesc { target: Transient(TargetId(3)), load: Load, store: Store, resolve_t
    left: Err(PlanError { kind: ReadBeforeWrite, pass: Some(2) })
   right: Err(PlanError { kind: ResolveMismatch, pass: Some(0) })
  ```

Dòng kết luận của lượt: `KIT_STATUS=0`.

## b2: pipeline theo số mẫu

Sáu đột biến của b2 (`PerSamples`, tham số `samples` của `create_*_pipeline`, biến thể lười tạo ở `encode_pass`):

- **MS-18** là mã của 6.4 ("`Off` vẫn tạo pipeline 4x", oracle `off_creates_only_single_sample_pipelines`): dùng đúng
  mã đã định cho phép đó, không phải mã tái dùng. Self-test nay đòi mã của 6.4 có trong kit đúng là MS-1..MS-8, MS-18,
  MS-21.
- **MS-37 đến MS-41**: mỗi cái một hành vi của b2 mà 6.4 không liệt kê; mã tiếp liền sau số lớn nhất đã dùng (MS-36
  của kit b1 fix1; lớn nhất của 6.4 là MS-26). Self-test `test_b2_extra_ids_follow_every_id_of_b1` đòi dãy liền.

Oracle mới, cùng binary `lib`, tệp test riêng `gpu/pipeline_tests.rs` (thêm vào `TEST_FILES`, `ORACLE_SOURCES`):
`per_samples_creates_each_variant_once` (CPU), `off_creates_only_single_sample_pipelines` và
`each_pipeline_builds_for_one_and_four_samples` (GPU, adapter phần mềm). Kit thêm tuỳ chọn `--only <mã,...>`: chỉ chạy
các đột biến đó và lượt nền của đúng các oracle chúng dự đoán (`select`; mã lạ ⇒ `INFRA_ERROR`, không chạy gì).

Lượt `msaab2-kit-1217` ở `4f64ff4` (home1, Python 3.10.12):

```sh
python3 -m unittest discover -s changes/WP-MSAA-mutations -p test_*.py
python3 changes/WP-MSAA-mutations/run.py --only MS-18,MS-37,MS-38,MS-39,MS-40,MS-41 > mut.log
```

Self-test 24/24 qua. Nền 3/3 `PASS`; **7/7 lần chạy oracle `KILLED`**; `KIT_STATUS=0`, `REMOTE_EXIT=0`.

| đột biến | mô tả | oracle | kết quả |
|---|---|---|---|
| MS-18 | `Off` vẫn tạo pipeline 4x (bộ vẽ tạo thêm biến thể 4 mẫu của pipeline hình) | `off_creates_only_single_sample_pipelines` | `KILLED` (`:200`, nhiều mẫu 1 ≠ 0) |
| MS-37 | `PerSamples::ensure` tạo lại biến thể ở mỗi lần hỏi | `per_samples_creates_each_variant_once` | `KILLED` (`:45`, 3 ≠ 1) |
| MS-37 | như trên | `off_creates_only_single_sample_pipelines` | `KILLED` (`:201`, 10 ≠ 6) |
| MS-38 | `ensure` 4 mẫu dùng ô của 1 mẫu | `per_samples_creates_each_variant_once` | `KILLED` (`:48`, `Some(10)` ≠ `Some(40)`) |
| MS-39 | trạng thái multisample bỏ qua số mẫu | `each_pipeline_builds_for_one_and_four_samples` | `KILLED` (`:299`, wgpu: "Incompatible sample count", pipeline `rect`) |
| MS-40 | pipeline quad có texture bỏ qua số mẫu | `each_pipeline_builds_for_one_and_four_samples` | `KILLED` (`:299`, như trên, pipeline `text`) |
| MS-41 | pass có bóng không tạo biến thể pipeline bóng | `off_creates_only_single_sample_pipelines` | `KILLED` (`:201`, 5 ≠ 6) |

Lỗi validation của MS-39, MS-40 do chính test bắt bằng error scope rồi đòi bằng `assert_eq!`, nên là `KILLED` (panic ở
dòng khẳng định của tệp test), không phải `INFRA_ERROR`. Đây là trường hợp thứ hai của quy tắc 6.4 (`changes/WP-MSAA.md`,
đồng bộ ở msaab2-fix1 sau Codex b2 vòng 1): lỗi validation thoát ra trực tiếp mới là `INFRA_ERROR`.

**Khoảng trống (không tính vào con số).** Số mẫu mà `encode_plan` đọc từ mô tả đích của kế hoạch (`TargetDesc::samples`
của target tạm, của `R`, hằng `SURFACE_SAMPLES`) chưa có đột biến: ở b2 mọi đích đều 1 mẫu, nên thay bằng hằng 1 không
đổi gì quan sát được. b3 (đích 4 mẫu đầu tiên) có test bắt được.

### MS-18: `Off` vẫn tạo pipeline 4x (bộ vẽ tạo thêm biến thể 4 mẫu của pipeline hình)

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        rect_pipelines.ensure(1, |samples| create_rect_pipeline(&device, format, samples));
+        rect_pipelines.ensure(1, |samples| create_rect_pipeline(&device, format, samples));
+        rect_pipelines.ensure(super::targets::book::MSAA_SAMPLES, |samples| {
+            create_rect_pipeline(&device, format, samples)
+        });
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::pipeline_tests::off_creates_only_single_sample_pipelines --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::pipeline_tests::off_creates_only_single_sample_pipelines' (2862450) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:200:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 993 filtered out; finished in 0.30s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::pipeline_tests::off_creates_only_single_sample_pipelines' (2862450) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:200:5:
  assertion `left == right` failed: Off: không tạo pipeline nhiều mẫu
    left: 1
   right: 0
  ```

### MS-37: `PerSamples::ensure` tạo lại biến thể ở mỗi lần hỏi (không nhớ)

Tệp `crates/macon-engine/src/gpu/pipeline.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        Some(slot.get_or_insert_with(|| create(samples)))
+        *slot = Some(create(samples));
+        slot.as_ref()
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::pipeline_tests::per_samples_creates_each_variant_once --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::pipeline_tests::per_samples_creates_each_variant_once' (2862692) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:45:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 993 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::pipeline_tests::per_samples_creates_each_variant_once' (2862692) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:45:5:
  assertion `left == right` failed: 1 mẫu: tạo đúng một lần
    left: 3
   right: 1
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::pipeline_tests::off_creates_only_single_sample_pipelines --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::pipeline_tests::off_creates_only_single_sample_pipelines' (2862705) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:201:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 993 filtered out; finished in 0.34s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::pipeline_tests::off_creates_only_single_sample_pipelines' (2862705) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:201:5:
  assertion `left == right` failed: Off: mỗi loại pipeline đúng một lần
    left: 10
   right: 6
  ```

### MS-38: `PerSamples::ensure` 4 mẫu dùng ô của 1 mẫu

Tệp `crates/macon-engine/src/gpu/pipeline.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            MSAA_SAMPLES => Some(&mut self.four),
+            MSAA_SAMPLES => Some(&mut self.one),
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::pipeline_tests::per_samples_creates_each_variant_once --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::pipeline_tests::per_samples_creates_each_variant_once' (2862947) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:48:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 993 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::pipeline_tests::per_samples_creates_each_variant_once' (2862947) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:48:9:
  assertion `left == right` failed
    left: Some(10)
   right: Some(40)
  ```

### MS-39: Trạng thái multisample bỏ qua số mẫu (mọi pipeline 1 mẫu)

Tệp `crates/macon-engine/src/gpu/pipeline.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        count: samples,
+        count: 1,
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::pipeline_tests::each_pipeline_builds_for_one_and_four_samples --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::pipeline_tests::each_pipeline_builds_for_one_and_four_samples' (2863127) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:299:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 993 filtered out; finished in 0.35s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::pipeline_tests::each_pipeline_builds_for_one_and_four_samples' (2863127) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:299:9:
  assertion `left == right` failed: pipeline 4 mẫu trong pass 4 mẫu
    left: Some("Validation Error\n\nCaused by:\n  In CommandEncoder::finish\n    In a set_pipeline command\n      Render pipeline targets are incompatible with render pass\n        Incompatible sample count: the RenderPass uses textures with sample count 4 but the RenderPipeline with 'rect' label uses attachments with format 1\n")
   right: None
  ```

### MS-40: Pipeline quad có texture (chữ, chữ màu, ghép) bỏ qua số mẫu

Tệp `crates/macon-engine/src/gpu/pipeline.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    wgsl: &str,
-    samples: u32,
-) -> wgpu::RenderPipeline {
+    wgsl: &str,
+    samples: u32,
+) -> wgpu::RenderPipeline {
+    let _ = samples;
+    let samples = 1;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::pipeline_tests::each_pipeline_builds_for_one_and_four_samples --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::pipeline_tests::each_pipeline_builds_for_one_and_four_samples' (2863369) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:299:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 993 filtered out; finished in 0.27s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::pipeline_tests::each_pipeline_builds_for_one_and_four_samples' (2863369) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:299:9:
  assertion `left == right` failed: pipeline 4 mẫu trong pass 4 mẫu
    left: Some("Validation Error\n\nCaused by:\n  In CommandEncoder::finish\n    In a set_pipeline command\n      Render pipeline targets are incompatible with render pass\n        Incompatible sample count: the RenderPass uses textures with sample count 4 but the RenderPipeline with 'text' label uses attachments with format 1\n")
   right: None
  ```

### MS-41: Pass có bóng không tạo biến thể pipeline bóng của số mẫu của nó

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if !shadow_bytes.is_empty() {
-            self.shadow.ensure_pipeline(&self.core.device, samples);
-        }
+
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::pipeline_tests::off_creates_only_single_sample_pipelines --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::pipeline_tests::off_creates_only_single_sample_pipelines' (2863590) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:201:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 993 filtered out; finished in 0.17s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::pipeline_tests::off_creates_only_single_sample_pipelines' (2863590) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:201:5:
  assertion `left == right` failed: Off: mỗi loại pipeline đúng một lần
    left: 5
   right: 6
  ```

Các dòng `:200`, `:201` ở trên là của oracle lúc `4f64ff4`; msaab2-fix1 viết lại oracle này (mục dưới).

## b2 fix1: oracle đếm theo thời điểm, MS-42

Codex b2 vòng 1: `off_creates_only_single_sample_pipelines` chỉ đếm sau ba khung (6 pipeline 1 mẫu, 0 nhiều mẫu), nên
vẫn qua nếu gradient và bóng bị chuyển sang tạo ngay khi dựng bộ vẽ (tổng cuối vẫn 6). Oracle nay khẳng định ngay sau
`Gpu::new` đúng `(4, 0)` và ô gradient, bóng còn rỗng; sau mỗi khung (khung đầu có gradient và bóng) hai biến thể đó đã
có và số đếm là `(6, 0)`. Đột biến mới **MS-42** ("gradient và bóng tạo biến thể 1 mẫu ngay khi dựng bộ vẽ"): mã kế
tiếp liền sau MS-41, số lớn nhất ở 6.4 (MS-26) và kit; self-test `test_b2_extra_ids_follow_every_id_of_b1` đòi dãy liền.

Kit cũng từ chối `--only` không nêu mã nào (`--only ""`, `--only ",,,"`): `INFRA_ERROR: --only names no mutant id`,
`KIT_STATUS=1`, mã thoát 1, không chạy lượt nền (trước đó: 0 oracle, 0 đột biến, `KIT_STATUS=0`).

Lượt `msaab2-fix1-a-1217` (home1, Python 3.10.12; bản sao không `.git`, trùng từng tệp với `9e969df`, cộng tệp đo tạm của A/B ở
`tests/offscreen/rt1_ab.rs` và bản kit bỏ phép kiểm, cả hai chỉ ở bản sao):

```sh
python3 -B -m unittest discover -s changes/WP-MSAA-mutations -p test_*.py
python3 changes/WP-MSAA-mutations/run.py --only ""     # và --only ",,,"
python3 changes/WP-MSAA-mutations/run.py --only MS-18,MS-37,MS-41,MS-42 > kit-new.log
# oracle cũ: gpu/pipeline_tests.rs của 475c392 đặt vào bản sao, rồi
python3 changes/WP-MSAA-mutations/run.py --only MS-42 > kit-old.log
```

Self-test 25/25 qua (24 + `test_main_rejects_an_only_list_without_ids`). Cùng self-test trên bản kit bỏ phép kiểm danh
sách rỗng: **đỏ**, `FAIL: test_main_rejects_an_only_list_without_ids`, `AssertionError: ValueError not raised : ''`.
Hai lệnh `--only` rỗng: mỗi lệnh in `INFRA_ERROR: --only names no mutant id`, `KIT_STATUS=1`, mã thoát 1.

Oracle mới: nền 2/2 `PASS`; **5/5 lần chạy oracle `KILLED`**; `KIT_STATUS=0`. Chạy lại MS-18, MS-37, MS-41 vì oracle
của chúng đổi. Oracle cũ (`475c392`): nền `PASS`, MS-42 **`SURVIVED`**, `KIT_STATUS=1`: đúng lỗ hổng Codex nêu.

| đột biến | oracle | oracle cũ | oracle mới |
|---|---|---|---|
| MS-18 | `off_creates_only_single_sample_pipelines` | `KILLED` (`:200`) | `KILLED` (`:169`, ngay sau `Gpu::new`: `(4, 1)` ≠ `(4, 0)`) |
| MS-37 | `per_samples_creates_each_variant_once` | `KILLED` (`:45`) | `KILLED` (`:45`, 3 ≠ 1) |
| MS-37 | `off_creates_only_single_sample_pipelines` | `KILLED` (`:201`) | `KILLED` (`:215`, sau khung 1: `(8, 0)` ≠ `(6, 0)`) |
| MS-41 | `off_creates_only_single_sample_pipelines` | `KILLED` (`:201`) | `KILLED` (`:206`, sau khung 0: `(true, false)` ≠ `(true, true)`) |
| MS-42 | `off_creates_only_single_sample_pipelines` | **`SURVIVED`** | `KILLED` (`:169`, ngay sau `Gpu::new`: `(6, 0)` ≠ `(4, 0)`) |

### MS-42: Gradient và bóng tạo biến thể 1 mẫu ngay khi dựng bộ vẽ (không chờ khung đầu cần chúng)

Tệp `crates/macon-engine/src/gpu/context.rs`, hai điểm vá, mỗi điểm thay đúng một lần khớp:

```diff
-        let paint = PaintState::new(&device, format);
+        let mut paint = PaintState::new(&device, format);
+        paint.ensure_pipeline(&device, 1);
+        let mut shadow = ShadowState::new(format);
+        shadow.ensure_pipeline(&device, 1);
```

```diff
-            shadow: ShadowState::new(format),
+            shadow,
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::pipeline_tests::off_creates_only_single_sample_pipelines --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::pipeline_tests::off_creates_only_single_sample_pipelines' (2954620) panicked at crates/macon-engine/src/gpu/pipeline_tests.rs:169:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 993 filtered out; finished in 0.22s
  assertion `left == right` failed: ngay sau Gpu::new: đúng bốn pipeline 1 mẫu (hình, chữ, chữ màu, ghép), không pipeline nhiều mẫu
    left: (6, 0)
   right: (4, 0)
  ```

- Cùng lệnh, oracle cũ của `475c392`: **SURVIVED**, exit 0, `test result: ok. 1 passed`.

## b3: vẽ 4x offscreen trên đường D

Mười đột biến mới, **MS-43 đến MS-52**: mã liền sau số lớn nhất đã dùng (MS-42 của kit b2 fix1; lớn nhất của bảng 6.4 là
MS-26). Không mã nào của 6.4 tới bước ở b3 (MS-9 đến MS-17, MS-19, MS-20, MS-22 đến MS-26 cần ngân sách, viewport, `R`
hoặc API công khai: b4 đến b7).

Oracle mới: tám test. CPU: `gpu::plan::tests::root_draws_into_the_attachment_and_resolves`,
`gpu::targets::tests::transient_attachments_need_a_certain_saving`. GPU (adapter phần mềm), tệp `offscreen/msaa_tests.rs`:
`x4_draws_into_one_attachment_and_matches_off`, `x4_resolves_and_stays_valid_on_a_transparent_target`,
`x4_keeps_passes_and_submits`, `x4_frames_with_viewports_or_a_scene_stay_single_sampled`,
`x4_rejected_root_falls_back_to_one_sample`, `x4_attachment_is_transient_only_when_it_saves_memory`. Hai test clip không
làm oracle: trên adapter lọt scissor, `x4_clips_are_exact_on_the_direct_path` in `SKIPPED-CAPABILITY`, và bộ phân loại
coi đó là `INFRA_ERROR`.

Lượt `msaab3-kit2-1217` (home1; mã của `3bf8a5c`):

```sh
python3 -m unittest discover -s changes/WP-MSAA-mutations -p test_*.py
python3 changes/WP-MSAA-mutations/run.py --only MS-43,MS-44,MS-45,MS-46,MS-47,MS-48,MS-49,MS-50,MS-51,MS-52
```

Self-test 25/25 qua. Nền 8/8 `PASS`; **10 đột biến, 12/12 lần chạy oracle `KILLED`**; `KIT_STATUS=0`, `REMOTE_EXIT=0`.

| đột biến | mô tả | oracle | kết quả |
|---|---|---|---|
| MS-43 | pass 4 mẫu không resolve | `x4_resolves_and_stays_valid_on_a_transparent_target` | `KILLED` (`:214`, pixel (9, 4) là `[0, 0, 0, 0]`) |
| MS-44 | khung có viewport vẽ lớp chính 4 mẫu | `x4_frames_with_viewports_or_a_scene_stay_single_sampled` | `KILLED` (`:370`, `[1, 4]` ≠ `[1, 1]`) |
| MS-44 | như trên | `x4_keeps_passes_and_submits` | `KILLED` (`:348`, `[1, 1, 1, 1, 4]`) |
| MS-45 | khung có `R` vẽ lớp chính 4 mẫu | `x4_frames_with_viewports_or_a_scene_stay_single_sampled` | `KILLED` (`:378`, `[4]` ≠ `[1]`) |
| MS-45 | như trên | `x4_keeps_passes_and_submits` | `KILLED` (`:348`, `[4]` ≠ `[1]`) |
| MS-46 | kế hoạch lùi giữ attachment | `x4_rejected_root_falls_back_to_one_sample` | `KILLED` (`:407`, `[4]` ≠ `[1]`) |
| MS-47 | attachment `Store` thay vì `Discard` | `root_draws_into_the_attachment_and_resolves` | `KILLED` (`:1016`) |
| MS-48 | kế hoạch bỏ đích resolve | `root_draws_into_the_attachment_and_resolves` | `KILLED` (`:1011`, `None` ≠ `Some(Surface)`) |
| MS-49 | `TRANSIENT` cả khi adapter không biết | `transient_attachments_need_a_certain_saving` | `KILLED` (`:577`) |
| MS-50 | attachment không bao giờ `TRANSIENT` | `x4_attachment_is_transient_only_when_it_saves_memory` | `KILLED` (`:606`) |
| MS-51 | pipeline theo số mẫu xin, không theo đích của pass (I-8) | `x4_resolves_and_stays_valid_on_a_transparent_target` | `KILLED` (`:85`, wgpu: "Incompatible sample count", pipeline `rect`) |
| MS-52 | attachment cấp dưới loại `Viewport` | `x4_draws_into_one_attachment_and_matches_off` | `KILLED` (`:273`, `(1, 1)` ≠ `(0, 0)`) |

MS-51 lấp khoảng trống mà b2 ghi lại: số mẫu `encode_plan` đọc từ kế hoạch nay phân biệt được. Lỗi wgpu ra khỏi `render`
dưới dạng `Err` (error scope của khung) và test đòi `is_ok()` bằng `assert!`: trường hợp thứ hai của quy tắc 6.4.

**Lượt đầu không đạt** (`msaab3-kit1-1217`, `KIT_STATUS=1`): MS-43 và MS-51 là `INFRA_ERROR`. Oracle khi đó chỉ dùng nền
đục; đích không được vẽ làm `debug_assert` "nền xoá đục nhưng ảnh có pixel không đục" của `read_back`
(`offscreen.rs:768`) panic trước khẳng định của test. Sửa ở test, không ở bộ phân loại: thêm
`x4_resolves_and_stays_valid_on_a_transparent_target` (nền trong suốt, `debug_assert` đó không chạy).

### MS-43: Pass vẽ vào attachment mà không resolve (`resolve_target: None`)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                    resolve_target: target.resolve.as_ref(),
+                    resolve_target: None,
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_resolves_and_stays_valid_on_a_transparent_target --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_resolves_and_stays_valid_on_a_transparent_target' (3141291) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:214:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.44s
  đường D, 4 mẫu: pixel (9, 4) lệch hơn một mã texel: Off [241, 229, 77, 45], 4 mẫu [0, 0, 0, 0]
  test offscreen::msaa_tests::x4_resolves_and_stays_valid_on_a_transparent_target ... FAILED
  ```

### MS-44: Khung có viewport cũng vẽ lớp chính 4 mẫu (phạm vi b5)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.samples != MSAA_SAMPLES || retained || !children.is_empty() {
+        let _ = children;
+        if self.samples != MSAA_SAMPLES || retained {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_frames_with_viewports_or_a_scene_stay_single_sampled --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_frames_with_viewports_or_a_scene_stay_single_sampled' (3141563) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:370:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.34s
  assertion `left == right` failed: R=false M=1
    left: [1, 4]
   right: [1, 1]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_keeps_passes_and_submits --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_keeps_passes_and_submits' (3141693) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:348:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.93s
  assertion `left == right` failed: 4 viewport Off: số mẫu
    left: [1, 1, 1, 1, 4]
   right: [1, 1, 1, 1, 1]
  ```

### MS-45: Khung có `R` cũng vẽ lớp chính 4 mẫu (phạm vi b5)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.samples != MSAA_SAMPLES || retained || !children.is_empty() {
+        let _ = retained;
+        if self.samples != MSAA_SAMPLES || !children.is_empty() {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_frames_with_viewports_or_a_scene_stay_single_sampled --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_frames_with_viewports_or_a_scene_stay_single_sampled' (3142291) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:378:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 1.44s
  assertion `left == right` failed: R=true, không viewport
    left: [4]
   right: [1]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_keeps_passes_and_submits --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_keeps_passes_and_submits' (3142973) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:348:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 1.37s
  assertion `left == right` failed: R Off: số mẫu
    left: [4]
   right: [1]
  ```

### MS-46: Kế hoạch lùi vì lỗi ở lớp chính vẫn giữ attachment (3.4: D và 1 mẫu)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let attachment = attachment.filter(|_| child.is_some());
+
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_rejected_root_falls_back_to_one_sample --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_rejected_root_falls_back_to_one_sample' (3143551) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:407:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.52s
  assertion `left == right` failed: kế hoạch lùi vẽ 1 mẫu
    left: [4]
   right: [1]
  ```

### MS-47: Pass lớp chính lưu attachment (`Store`) thay vì `Discard`

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-(TargetRef::Transient(id), Store::Discard, Some(output))
+(TargetRef::Transient(id), Store::Store, Some(output))
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::root_draws_into_the_attachment_and_resolves --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::root_draws_into_the_attachment_and_resolves' (3143880) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1016:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.00s
  assertion `left == right` failed: Direct
    left: (Clear([0.0, 0.0, 0.0, 1.0]), Store)
   right: (Clear([0.0, 0.0, 0.0, 1.0]), Discard)
  ```

### MS-48: Kế hoạch bỏ đích resolve của pass lớp chính

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-(TargetRef::Transient(id), Store::Discard, Some(output))
+(TargetRef::Transient(id), Store::Discard, Some(output).filter(|_| false))
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::plan::tests::root_draws_into_the_attachment_and_resolves --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::plan::tests::root_draws_into_the_attachment_and_resolves' (3144678) panicked at crates/macon-engine/src/gpu/plan/tests.rs:1011:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.00s
  assertion `left == right` failed: Direct
    left: (Transient(TargetId(0)), None)
   right: (Transient(TargetId(0)), Some(Surface))
  ```

### MS-49: Adapter không biết cờ có tiết kiệm không (`None`) vẫn đặt `TRANSIENT`

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    transient_saves_memory == Some(true)
+    transient_saves_memory != Some(false)
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::transient_attachments_need_a_certain_saving --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::transient_attachments_need_a_certain_saving' (3144871) panicked at crates/macon-engine/src/gpu/targets/tests.rs:577:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.00s
  không biết: không đặt cờ
  test gpu::targets::tests::transient_attachments_need_a_certain_saving ... FAILED
  ```

### MS-50: Attachment không bao giờ mang `TRANSIENT`

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.transient_attachments {
+        if self.transient_attachments && cfg!(any()) {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory' (3145128) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:606:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.64s
  Some(true): [TargetDesc { size: (160, 96), format: Output { bytes_per_pixel: 4 }, samples: 4, usage: TargetUsage(1) }]
  test offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory ... FAILED
  ```

### MS-51: Pipeline theo số mẫu bộ vẽ xin, không theo đích của pass trong kế hoạch (I-8)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let samples = target.samples;
+        let samples = self.samples;
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_resolves_and_stays_valid_on_a_transparent_target --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_resolves_and_stays_valid_on_a_transparent_target' (3145997) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:85:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.53s
  render: Some(Device("GPU validation error: Validation Error\n\nCaused by:\n  In CommandEncoder::finish, label = 'frame'\n    In a set_pipeline command\n      Render pipeline targets are incompatible with render pass\n        Incompatible sample count: the RenderPass uses textures with sample count 1 but the RenderPipeline with 'rect' label uses attachments with format 4\n"))
  test offscreen::msaa_tests::x4_resolves_and_stays_valid_on_a_transparent_target ... FAILED
  ```

### MS-52: Attachment cấp dưới loại `Viewport` (sai thống kê)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                TargetKind::MsaaAttachment,
-                &mut self.frame_pins,
+                TargetKind::Viewport,
+                &mut self.frame_pins,
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_draws_into_one_attachment_and_matches_off --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_draws_into_one_attachment_and_matches_off' (3146273) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:273:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.53s
  assertion `left == right` failed: scale 1 khung 0: attachment không tính là texture viewport
    left: (1, 1)
   right: (0, 0)
  ```

## b3 fix1: texture thật của từng lần vẽ

Codex b3 vòng 1 chỉ ra hai oracle yếu: test `TRANSIENT` nhận bất kỳ ô nào của pool có đúng cờ, và test vẽ lại chỉ thấy số
mẫu của lần vẽ cuối. Hai test nay đọc `Gpu::attempt_draws` (chỉ có ở bản test): với **từng lần vẽ** của lần thử, số mẫu và
usage của chính texture wgpu mà pass gắn vào, cùng ô của pool sở hữu nó.

Năm đột biến mới, **MS-53 đến MS-57** (mã lớn nhất đã dùng là MS-52 của kit; 6.4 là MS-26). Lượt `msaab3-fix1-kit1-1217`
(home1, một lời gọi) chạy kit hai lần: với oracle mới, rồi với `offscreen/msaa_tests.rs` của `1b99344` chép đè (mã engine,
kit và điểm vá như nhau). MS-50 chạy lại vì oracle của nó đổi. Lệnh của mỗi lần:

```sh
python3 changes/WP-MSAA-mutations/run.py --only MS-50,MS-53,MS-54,MS-55,MS-56,MS-57
```

Self-test 25/25 qua. Oracle mới: nền 2/2 `PASS`, **6/6 `KILLED`**, `KIT_STATUS=0`. Oracle cũ: nền 2/2 `PASS`, 3 `KILLED`,
**3 `SURVIVED`**, `KIT_STATUS=1`.

| đột biến | mô tả | oracle | oracle cũ | oracle mới |
|---|---|---|---|---|
| MS-50 | attachment không bao giờ `TRANSIENT` | `x4_attachment_is_transient_only_when_it_saves_memory` | `KILLED` (`:606`) | `KILLED` (`:635`, lượt `true`) |
| MS-53 | giữ ô có cờ `TRANSIENT` của lượt trước | như trên | **`SURVIVED`** | `KILLED` (`:635`, lượt `true` → `false`) |
| MS-54 | texture không nhận `TRANSIENT_ATTACHMENT` dù mô tả có cờ | như trên | **`SURVIVED`** | `KILLED` (`:635`, lượt `true`) |
| MS-55 | lần vẽ lại rơi về 1 mẫu | `x4_redraw_after_a_full_atlas_reuses_the_attachment` | `KILLED` (`:435`) | `KILLED` (`:441`, `[[4], [1]]`) |
| MS-56 | lần vẽ đầu (bị bỏ) 1 mẫu, lần vẽ lại 4 mẫu | như trên | **`SURVIVED`** | `KILLED` (`:441`, `[[1], [4]]`) |
| MS-57 | lần vẽ lại tạo attachment mới thay vì dùng ô vừa rảnh | như trên | `KILLED` (`:434`, 2 ≠ 1) | `KILLED` (`:448`, ô 0 ≠ ô 1) |

MS-53, MS-54, MS-56 là ba lỗi mà oracle cũ để lọt. MS-55, MS-57 oracle cũ đã bắt; giữ lại vì chúng kiểm hai khẳng định
mới (số mẫu từng lần vẽ, cùng một ô).

### MS-50 (chạy lại): Attachment không bao giờ mang `TRANSIENT`

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.transient_attachments {
+        if self.transient_attachments && cfg!(any()) {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory' (3240786) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:635:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.53s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory' (3240786) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:635:9:
  assertion `left == right` failed: Some(true): texture thật của pass
    left: (4, TextureUsages(RENDER_ATTACHMENT))
   right: (4, TextureUsages(RENDER_ATTACHMENT | TRANSIENT_ATTACHMENT))
  ```

### MS-53: Attachment giữ cờ `TRANSIENT` của lượt trước: dùng lại ô cũ có cờ khi lượt này không xin cờ

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let desc = self.targets.msaa_desc(physical);
+        let desc = self.targets.msaa_desc(physical);
+        let book = self.targets.book();
+        let desc = (0..book.slot_count())
+            .filter_map(|i| book.slot(PoolSlot(i as u32)))
+            .map(|slot| slot.desc)
+            .find(|old| {
+                (old.size, old.samples) == (desc.size, desc.samples)
+                    && old.usage.contains(TargetUsage::TRANSIENT)
+            })
+            .unwrap_or(desc);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory' (3241085) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:635:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.55s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory' (3241085) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:635:9:
  assertion `left == right` failed: Some(false): texture thật của pass
    left: (4, TextureUsages(RENDER_ATTACHMENT | TRANSIENT_ATTACHMENT))
   right: (4, TextureUsages(RENDER_ATTACHMENT))
  ```

### MS-54: Texture của ô không nhận cờ `TRANSIENT_ATTACHMENT` dù mô tả có cờ

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
+                wgpu::TextureUsages::empty(),
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory' (3241382) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:635:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.52s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_tests::x4_attachment_is_transient_only_when_it_saves_memory' (3241382) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:635:9:
  assertion `left == right` failed: Some(true): texture thật của pass
    left: (4, TextureUsages(RENDER_ATTACHMENT))
   right: (4, TextureUsages(RENDER_ATTACHMENT | TRANSIENT_ATTACHMENT))
  ```

### MS-55: Lần vẽ lại vì atlas đầy rơi về 1 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let attachment = self.msaa_attachment(&children, retained, physical);
+        let attachment = if atlas_reset {
+            None
+        } else {
+            self.msaa_attachment(&children, retained, physical)
+        };
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_redraw_after_a_full_atlas_reuses_the_attachment --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_redraw_after_a_full_atlas_reuses_the_attachment' (3241679) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:441:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.52s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_tests::x4_redraw_after_a_full_atlas_reuses_the_attachment' (3241679) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:441:5:
  assertion `left == right` failed: cả lần vẽ bị bỏ lẫn lần vẽ lại ở 4 mẫu
    left: [[4], [1]]
   right: [[4], [4]]
  ```

### MS-56: Lần vẽ đầu (atlas đầy giữa khung, bị bỏ) vẽ 1 mẫu, lần vẽ lại 4 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.samples != MSAA_SAMPLES || retained || !children.is_empty() {
+        if self.samples != MSAA_SAMPLES || retained || !children.is_empty() || self.text.overflowed() {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_redraw_after_a_full_atlas_reuses_the_attachment --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_redraw_after_a_full_atlas_reuses_the_attachment' (3241957) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:441:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.73s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_tests::x4_redraw_after_a_full_atlas_reuses_the_attachment' (3241957) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:441:5:
  assertion `left == right` failed: cả lần vẽ bị bỏ lẫn lần vẽ lại ở 4 mẫu
    left: [[1], [4]]
   right: [[4], [4]]
  ```

### MS-57: Lần vẽ lại không dùng lại ô vừa rảnh mà tạo attachment mới

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let attachment = self.msaa_attachment(&children, retained, physical);
+        if atlas_reset {
+            self.targets.release_idle(&self.frame_pins);
+        }
+        let attachment = self.msaa_attachment(&children, retained, physical);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_tests::x4_redraw_after_a_full_atlas_reuses_the_attachment --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_tests::x4_redraw_after_a_full_atlas_reuses_the_attachment' (3242257) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:448:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1006 filtered out; finished in 0.54s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_tests::x4_redraw_after_a_full_atlas_reuses_the_attachment' (3242257) panicked at crates/macon-engine/src/offscreen/msaa_tests.rs:448:5:
  assertion `left == right` failed: lần vẽ lại dùng ô đã cấp
    left: Some((0, TargetDesc { size: (160, 96), format: Output { bytes_per_pixel: 4 }, samples: 4, usage: TargetUsage(1) }))
   right: Some((1, TargetDesc { size: (160, 96), format: Output { bytes_per_pixel: 4 }, samples: 4, usage: TargetUsage(1) }))
  ```
