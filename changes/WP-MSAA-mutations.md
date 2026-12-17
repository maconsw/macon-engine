# WP-MSAA: bảng đột biến (6.4, bước b1)

Bảng đầy đủ cho `WP-MSAA.md` mục 6.4 và 10 (b1): mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay đúng
một lần khớp), lệnh chạy riêng từng oracle dự kiến (`--exact`) và kết quả thật của lượt. Bộ vá là
[`WP-MSAA-mutations/run.py`](WP-MSAA-mutations/run.py), chép từ kit RT1 (cùng luật phân loại: `KILLED` chỉ khi test
oracle panic ở một dòng `assert*!` của tệp test oracle). 19 đột biến:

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
