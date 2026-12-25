# WP-MSAA: bảng đột biến (6.4, bước b1 đến b8)

Bảng đầy đủ cho `WP-MSAA.md` mục 6.4 và 10 (b1): mỗi đột biến, tệp, chuỗi thay thế CHÍNH XÁC (cũ → mới, thay đúng
một lần khớp), lệnh chạy riêng từng oracle dự kiến (`--exact`) và kết quả thật của lượt. Bộ vá là
[`WP-MSAA-mutations/run.py`](WP-MSAA-mutations/run.py), chép từ kit RT1 (cùng luật phân loại: `KILLED` chỉ khi test
oracle panic ở một dòng `assert*!` của tệp test oracle). 19 đột biến ở b1, thêm 7 ở b2, 10 ở b3, 5 ở b3 fix1, 32 ở
b4, 9 ở b4 fix1, 21 ở b5, 5 ở b5 fix1, 20 ở b6, 4 ở b6 fix1 và 11 ở b7 (các mục "b2", "b2 fix1", "b3", "b3 fix1", "b4", "b4 fix1", "b5", "b5 fix1", "b6", "b6 fix1", "b7" cuối tệp; MS-44, MS-45 của b3 đã
bỏ ở b5):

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
ghi mã cũ; `run.py --report` đọc mã cũ thành mã mới (`RENAMED`; từ b4 chỉ với log không có dòng `KIT_IDS=6.4`, mục "b4"). Self-test đòi id thêm của kit không trùng và lớn hơn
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

## b4: ngân sách cho 4x

32 đột biến mới: chín mã của bảng 6.4 nay kiểm được (**MS-9 đến MS-13, MS-15, MS-22, MS-23, MS-25**) và **MS-58 đến
MS-80**, liền sau số lớn nhất đã dùng (MS-57). MS-21 có thêm oracle mà 6.4 đòi. Bảy mã 6.4 còn lại chờ: MS-14, MS-16,
MS-17, MS-24, MS-26 cần khung 4 mẫu có viewport hoặc `R` (b5), MS-19 là b6, MS-20 là b7.

Bốn đột biến của b3 (MS-44, MS-45, MS-55, MS-57) được chạy lại vì dòng chúng vá đã đổi; MS-55 và MS-57 có điểm vá mới.

Oracle: 23 test. CPU: `gpu/samples/tests.rs`, `gpu/admit/attachment_tests.rs`, `gpu/targets/tests.rs`. GPU (adapter phần
mềm): `offscreen/msaa_budget_tests.rs`, `gpu/format_tests.rs`, `offscreen/msaa_tests.rs`. Chúng gồm các test viết **sau**
mã, nên đây là bằng chứng chúng biết đỏ: `release_idle_msaa_frees_only_unpinned_attachments` (MS-61, MS-63, MS-80),
`idle_viewports_yield_to_a_rect_only_when_msaa_is_requested` (MS-73, MS-74), `a_viewport_takes_the_room_of_idle_msaa_first`
(MS-76, MS-77).

Bốn lượt ngắn trên home1, mỗi lượt một lệnh `python3 changes/WP-MSAA-mutations/run.py --only <mã>`:

| Lượt | Mã | Nền | Lần chạy oracle | `KIT_STATUS` |
|---|---|---|---|---|
| `msaab4-kitcpu-1217` | MS-9, 10, 25, 59–63, 72, 80 | 5/5 `PASS` | 15/15 `KILLED` | 0 |
| `msaab4-kitgpu1-1217` | MS-11, 12, 13, 15, 21, 22, 23, 58, 64–67 | 9/9 `PASS` | 16 `KILLED`, **1 `SURVIVED`** (MS-58) | 1 |
| `msaab4-kitgpu2-1217` | MS-44, 45, 55, 57, 68–71, 73–79 | 15/15 `PASS` | 25/25 `KILLED` | 0 |
| `msaab4-kitgpu3-1217` | MS-13, 15, 58, 75, 78 | 3/3 `PASS` | 10/10 `KILLED` | 0 |

Lấy lượt sau cùng của mỗi cặp: **37 đột biến, 57/57 cặp đột biến và oracle `KILLED`**; riêng phần mới 32 đột biến, 48/48.
Mã engine giống nhau ở cả bốn lượt và ở HEAD; chỉ oracle `a_short_budget_draws_single_sample_and_counts_once` đổi trước
lượt thứ tư, và lượt đó chạy lại đủ năm đột biến dùng oracle này.

**MS-58 sống ở lượt thứ hai.** Đột biến đếm hạ mẫu ở mỗi lần vẽ thay vì mỗi khung. Ca vẽ lại vì atlas đầy khi đó đặt ngân
sách theo lần vẽ sau. Lần vẽ đầu bị bỏ giữa chừng nên thiếu sáu glyph và cần ít chỗ hơn: suy ra từ số byte, nó vẫn vừa ở 4
mẫu nên chỉ lần sau đếm. Sửa ở test, không ở mã: hạ ngân sách thêm `6 × QUAD` để cả hai lần vẽ đều thiếu, và đòi số mẫu của
hai lần vẽ là `[[1], [1]]`, để tiền đề của ca cũng được kiểm.

**Dòng `KIT_IDS=6.4`.** Trước b4, kit từng gọi ba đột biến khác là MS-24 đến MS-26 và `--report` đổi tên chúng. Nay MS-25 là
đột biến của 6.4, nên log mới ghi `KIT_IDS=6.4` và `--report` chỉ đổi tên ở log không có dòng này. Self-test kiểm cả hai.

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-9 | `choose_samples` chỉ tính attachment đầu tiên (quên cỡ của viewport) | `choose_samples_matches_the_model_around_every_threshold` | `KILLED` (`gpu/samples/tests.rs:204`) |
| MS-9 | `choose_samples` chỉ tính attachment đầu tiên (quên cỡ của viewport) | `choose_samples_overflow_falls_back_to_one_sample` | `KILLED` (`gpu/samples/tests.rs:245`) |
| MS-10 | `choose_samples` đếm cỡ trùng nhiều lần | `choose_samples_matches_the_model_around_every_threshold` | `KILLED` (`gpu/samples/tests.rs:204`) |
| MS-10 | `choose_samples` đếm cỡ trùng nhiều lần | `choose_samples_overflow_falls_back_to_one_sample` | `KILLED` (`gpu/samples/tests.rs:238`) |
| MS-11 | Attachment rảnh không được thả khi dựng hình | `idle_msaa_never_drops_a_primitive` | `KILLED` (`offscreen/msaa_budget_tests.rs:74`) |
| MS-12 | Chuỗi chữ dài bị cắt trước khi thả attachment rảnh | `idle_msaa_never_drops_a_primitive` | `KILLED` (`offscreen/msaa_budget_tests.rs:74`), ở ca **glyph**, không phải ca chuỗi dài: xem "b4 fix1" |
| MS-13 | Hạ mẫu không đếm | `a_short_budget_draws_single_sample_and_counts_once` | `KILLED` (`offscreen/msaa_budget_tests.rs:204`) |
| MS-13 | Hạ mẫu không đếm | `wide_format_attachment_respects_the_hard_budget` | `KILLED` (`gpu/format_tests.rs:148`) |
| MS-15 | Hạ mẫu nhưng vẫn tạo attachment | `a_short_budget_draws_single_sample_and_counts_once` | `KILLED` (`offscreen/msaa_budget_tests.rs:205`) |
| MS-15 | Hạ mẫu nhưng vẫn tạo attachment | `wide_format_attachment_respects_the_hard_budget` | `KILLED` (`gpu/format_tests.rs:145`) |
| MS-21 | Byte đích lấy hằng 4 B/px thay vì định dạng thật (sổ) | `output_bytes_follow_the_target_format` | `KILLED` (`gpu/targets/tests.rs:1037`) |
| MS-21 | Byte đích lấy hằng 4 B/px thay vì định dạng thật (sổ) | `wide_format_viewport_respects_the_hard_budget` | `KILLED` (`gpu/format_tests.rs:79`) |
| MS-21 | Byte đích lấy hằng 4 B/px thay vì định dạng thật (sổ) | `wide_format_attachment_respects_the_hard_budget` | `KILLED` (`gpu/format_tests.rs:145`) |
| MS-22 | Nhánh N4 thả `R` | `a_refused_attachment_keeps_the_scene_target_and_other_idle_slots` | `KILLED` (`offscreen/msaa_budget_tests.rs:572`) |
| MS-23 | Nhánh N3 không thả `R` | `an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough` | `KILLED` (`offscreen/msaa_budget_tests.rs:595`) |
| MS-25 | Tổng attachment của `choose_samples` cộng quấn vòng | `choose_samples_overflow_falls_back_to_one_sample` | `KILLED` (`gpu/samples/tests.rs:245`) |
| MS-58 | Hạ mẫu đếm mỗi lần vẽ: lần vẽ lại vì atlas đầy đếm hai | `a_short_budget_draws_single_sample_and_counts_once` | `KILLED` (`offscreen/msaa_budget_tests.rs:223`) |
| MS-59 | Phép so của số mẫu cộng bão hoà (bỏ kiểm tràn của `checked_admission`) | `choose_samples_overflow_falls_back_to_one_sample` | `KILLED` (`gpu/samples/tests.rs:246`) |
| MS-60 | N1 đếm cả attachment đã có ô rảnh cùng khoá | `choose_samples_matches_the_model_around_every_threshold` | `KILLED` (`gpu/samples/tests.rs:204`) |
| MS-61 | Ô đang cấp (bị pin) tính như ô rảnh dùng lại được | `choose_samples_matches_the_model_around_every_threshold` | `KILLED` (`gpu/samples/tests.rs:204`) |
| MS-61 | Ô đang cấp (bị pin) tính như ô rảnh dùng lại được | `release_idle_msaa_frees_only_unpinned_attachments` | `KILLED` (`gpu/targets/tests.rs:954`) |
| MS-62 | N2 và N3 không trừ ô rảnh | `choose_samples_matches_the_model_around_every_threshold` | `KILLED` (`gpu/samples/tests.rs:204`) |
| MS-63 | Phần rảnh gồm cả ô bị pin | `choose_samples_matches_the_model_around_every_threshold` | `KILLED` (`gpu/samples/tests.rs:204`) |
| MS-63 | Phần rảnh gồm cả ô bị pin | `release_idle_msaa_frees_only_unpinned_attachments` | `KILLED` (`gpu/targets/tests.rs:947`) |
| MS-64 | N2 chỉ thả attachment rảnh, không thả ô rảnh khác | `an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough` | `KILLED` (`offscreen/msaa_budget_tests.rs:590`) |
| MS-65 | N4 thả mọi ô rảnh, không chỉ attachment | `a_refused_attachment_keeps_the_scene_target_and_other_idle_slots` | `KILLED` (`offscreen/msaa_budget_tests.rs:572`) |
| MS-66 | N4 giữ attachment rảnh | `a_refused_attachment_keeps_the_scene_target_and_other_idle_slots` | `KILLED` (`offscreen/msaa_budget_tests.rs:572`) |
| MS-67 | Cấp attachment lỗi thì khung sau thử lại ngay | `a_failed_attachment_blocks_a_fixed_number_of_frames` | `KILLED` (`gpu/samples/tests.rs:289`) |
| MS-67 | Cấp attachment lỗi thì khung sau thử lại ngay | `a_failed_attachment_waits_before_it_is_retried` | `KILLED` (`offscreen/msaa_budget_tests.rs:519`) |
| MS-68 | Attachment của lần cấp lỗi được giữ để dùng lại | `a_failed_attachment_waits_before_it_is_retried` | `KILLED` (`offscreen/msaa_budget_tests.rs:517`) |
| MS-69 | Mọi lỗi scope đều tính là lỗi cấp attachment | `a_failed_attachment_blocks_a_fixed_number_of_frames` | `KILLED` (`gpu/samples/tests.rs:275`) |
| MS-69 | Mọi lỗi scope đều tính là lỗi cấp attachment | `a_failed_attachment_waits_before_it_is_retried` | `KILLED` (`offscreen/msaa_budget_tests.rs:524`) |
| MS-70 | Ngân sách đổi không kết thúc thời gian chờ | `a_failed_attachment_blocks_a_fixed_number_of_frames` | `KILLED` (`gpu/samples/tests.rs:295`) |
| MS-70 | Ngân sách đổi không kết thúc thời gian chờ | `a_failed_attachment_waits_before_it_is_retried` | `KILLED` (`offscreen/msaa_budget_tests.rs:531`) |
| MS-71 | `R` đang giữ: thả `R` mà không thử ô rảnh trước | `idle_attachments_are_released_before_the_scene_target` | `KILLED` (`gpu/admit/attachment_tests.rs:78`) |
| MS-71 | `R` đang giữ: thả `R` mà không thử ô rảnh trước | `random_sessions_release_attachments_then_the_scene_target` | `KILLED` (`gpu/admit/attachment_tests.rs:183`) |
| MS-71 | `R` đang giữ: thả `R` mà không thử ô rảnh trước | `idle_msaa_is_released_before_the_scene_target` | `KILLED` (`offscreen/msaa_budget_tests.rs:319`) |
| MS-72 | Chỉ thiếu CPU cũng thả attachment rảnh | `idle_attachments_stay_when_releasing_them_cannot_help` | `KILLED` (`gpu/admit/attachment_tests.rs:106`) |
| MS-72 | Chỉ thiếu CPU cũng thả attachment rảnh | `random_sessions_release_attachments_then_the_scene_target` | `KILLED` (`gpu/admit/attachment_tests.rs:183`) |
| MS-73 | `Off` cũng thả texture viewport rảnh khi thiếu chỗ cho một hình (đổi hành vi `Off`) | `idle_viewports_yield_to_a_rect_only_when_msaa_is_requested` | `KILLED` (`offscreen/msaa_budget_tests.rs:349`) |
| MS-74 | Bộ vẽ 4 mẫu bỏ hình thay vì thả texture viewport rảnh | `idle_viewports_yield_to_a_rect_only_when_msaa_is_requested` | `KILLED` (`offscreen/msaa_budget_tests.rs:349`) |
| MS-75 | Instance đã dựng không tính vào chỗ của attachment | `a_short_budget_draws_single_sample_and_counts_once` | `KILLED` (`offscreen/msaa_budget_tests.rs:203`) |
| MS-75 | Instance đã dựng không tính vào chỗ của attachment | `wide_format_attachment_respects_the_hard_budget` | `KILLED` (`gpu/format_tests.rs:144`) |
| MS-76 | `R` vắng: viewport thả mọi ô rảnh ngay, không thử attachment trước | `a_viewport_takes_the_room_of_idle_msaa_first` | `KILLED` (`offscreen/msaa_budget_tests.rs:377`) |
| MS-77 | `R` còn: viewport thả mọi ô rảnh ngay, không thử attachment trước | `a_viewport_takes_the_room_of_idle_msaa_first` | `KILLED` (`offscreen/msaa_budget_tests.rs:377`) |
| MS-78 | Attachment được cấp dù phép chọn từ chối (b3: không xin chỗ) | `hard_budget_is_never_exceeded_mid_frame` | `KILLED` (`offscreen/msaa_budget_tests.rs:450`) |
| MS-78 | Attachment được cấp dù phép chọn từ chối (b3: không xin chỗ) | `a_short_budget_draws_single_sample_and_counts_once` | `KILLED` (`offscreen/msaa_budget_tests.rs:203`) |
| MS-78 | Attachment được cấp dù phép chọn từ chối (b3: không xin chỗ) | `wide_format_attachment_respects_the_hard_budget` | `KILLED` (`gpu/format_tests.rs:144`) |
| MS-79 | Phiên chữ không tính lại chỗ sau khi thả ô rảnh | `reclaiming_attachments_widens_the_room_before_text_is_cut` | `KILLED` (`gpu/admit/attachment_tests.rs:120`) |
| MS-79 | Phiên chữ không tính lại chỗ sau khi thả ô rảnh | `idle_msaa_never_drops_a_primitive` | `KILLED` (`offscreen/msaa_budget_tests.rs:74`), ở ca **glyph**: xem "b4 fix1" |
| MS-80 | `release_idle_msaa` thả cả attachment đang bị pin | `release_idle_msaa_frees_only_unpinned_attachments` | `KILLED` (`gpu/targets/tests.rs:955`) |
| MS-44 | Khung có viewport cũng vẽ lớp chính 4 mẫu (phạm vi b5) | `x4_frames_with_viewports_or_a_scene_stay_single_sampled` | `KILLED` (`offscreen/msaa_tests.rs:370`) |
| MS-44 | Khung có viewport cũng vẽ lớp chính 4 mẫu (phạm vi b5) | `x4_keeps_passes_and_submits` | `KILLED` (`offscreen/msaa_tests.rs:348`) |
| MS-45 | Khung có `R` cũng vẽ lớp chính 4 mẫu (phạm vi b5) | `x4_frames_with_viewports_or_a_scene_stay_single_sampled` | `KILLED` (`offscreen/msaa_tests.rs:378`) |
| MS-45 | Khung có `R` cũng vẽ lớp chính 4 mẫu (phạm vi b5) | `x4_keeps_passes_and_submits` | `KILLED` (`offscreen/msaa_tests.rs:348`) |
| MS-55 | Lần vẽ lại vì atlas đầy rơi về 1 mẫu | `x4_redraw_after_a_full_atlas_reuses_the_attachment` | `KILLED` (`offscreen/msaa_tests.rs:441`) |
| MS-57 | Lần vẽ lại không dùng lại ô vừa rảnh mà tạo attachment mới | `x4_redraw_after_a_full_atlas_reuses_the_attachment` | `KILLED` (`offscreen/msaa_tests.rs:448`) |

Khoảng trống: MS-9 bị mô hình CPU bắt, không bị `hard_budget_is_never_exceeded_mid_frame` như 6.4 dự kiến, vì ở b4 mỗi
khung 4 mẫu chỉ có một cỡ attachment. Oracle GPU của nó có từ b5. MS-1 đến MS-8, MS-18, MS-27 đến MS-43, MS-46 đến MS-54 và
MS-56 không chạy lại; self-test kiểm mọi điểm vá của chúng vẫn khớp đúng một lần.

### MS-9: `choose_samples` chỉ tính attachment đầu tiên (quên cỡ của viewport)

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    for (i, desc) in attachments.iter().enumerate() {
+    for (i, desc) in attachments.iter().enumerate().take(1) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3352742) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3352742) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  assertion `left == right` failed: idle [] R false xin [TargetDesc { size: (4, 4), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }, TargetDesc { size: (8, 5), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }] reserved 0 pending 0 ngoài 0 live 0 trần 1791 ngưỡng [1792, 1792, 1792]
    left: Keep
   right: Single
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample' (3352755) panicked at crates/macon-engine/src/gpu/samples/tests.rs:245:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample' (3352755) panicked at crates/macon-engine/src/gpu/samples/tests.rs:245:5:
  assertion `left == right` failed: tổng attachment
    left: Keep
   right: Single
  ```

### MS-10: `choose_samples` đếm cỡ trùng nhiều lần

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if attachments[..i].contains(desc) {
+        if attachments[..i].contains(desc) && cfg!(any()) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3352916) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3352916) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  assertion `left == right` failed: idle [] R false xin [TargetDesc { size: (4, 4), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }, TargetDesc { size: (4, 4), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }] reserved 0 pending 0 ngoài 0 live 0 trần 512 ngưỡng [512, 512, 512]
    left: Single
   right: Keep
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample' (3352948) panicked at crates/macon-engine/src/gpu/samples/tests.rs:238:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample' (3352948) panicked at crates/macon-engine/src/gpu/samples/tests.rs:238:5:
  assertion `left == right` failed: cỡ trùng
    left: Single
   right: Keep
  ```

### MS-11: Attachment rảnh không được thả khi dựng hình

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                if !self.acct.gpu_short(held, 0, here, demand)
+                if cfg!(all())
+                    || !self.acct.gpu_short(held, 0, here, demand)
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive' (3360142) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.32s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive' (3360142) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  hình, attachment rảnh (160, 96): Some(Budget("1 primitives/glyphs/viewports dropped: scene exceeds the resource budget"))
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive ... FAILED
  ```

### MS-12: Chuỗi chữ dài bị cắt trước khi thả attachment rảnh

Tệp `crates/macon-engine/src/gpu/text_render.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if cut.is_some() && admit.reclaim(past(fits)) {
+        if cut.is_some() && cfg!(any()) && admit.reclaim(past(fits)) {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive' (3360419) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.93s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive' (3360419) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  glyph, attachment rảnh (160, 96): Some(Budget("1 primitives/glyphs/viewports dropped: scene exceeds the resource budget"))
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive ... FAILED
  ```

### MS-13: Hạ mẫu không đếm

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                self.work.effects_degraded = 1;
+
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once' (3379586) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:204:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.74s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once' (3379586) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:204:17:
  assertion `left == right` failed: thiếu 1 byte, khung 1
    left: (0, 0)
   right: (1, 1)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::format_tests::wide_format_attachment_respects_the_hard_budget --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::format_tests::wide_format_attachment_respects_the_hard_budget' (3379832) panicked at crates/macon-engine/src/gpu/format_tests.rs:148:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::format_tests::wide_format_attachment_respects_the_hard_budget' (3379832) panicked at crates/macon-engine/src/gpu/format_tests.rs:148:9:
  assertion `left == right` failed: thiếu 1 byte
    left: 0
   right: 1
  ```

### MS-15: Hạ mẫu nhưng vẫn tạo attachment

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if !self.grant_attachments(&[desc], live) {
-            return None;
+        if !self.grant_attachments(&[desc], live) {
+            let _ = self.targets.acquire(
+                &self.core.device,
+                desc,
+                TargetKind::MsaaAttachment,
+                &mut self.frame_pins,
+            );
+            return None;
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once' (3380053) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:205:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.67s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once' (3380053) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:205:17:
  assertion `left == right` failed: thiếu 1 byte, khung 1: không tạo attachment
    left: 1
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::format_tests::wide_format_attachment_respects_the_hard_budget --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::format_tests::wide_format_attachment_respects_the_hard_budget' (3380319) panicked at crates/macon-engine/src/gpu/format_tests.rs:145:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.29s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::format_tests::wide_format_attachment_respects_the_hard_budget' (3380319) panicked at crates/macon-engine/src/gpu/format_tests.rs:145:9:
  assertion `left == right` failed: thiếu 1 byte: byte pool
    left: 32768
   right: 0
  ```

### MS-21 (chạy lại, thêm oracle): Byte đích lấy hằng 4 B/px thay vì định dạng thật (sổ)

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            Self::Output { bytes_per_pixel } => bytes_per_pixel as u64,
+            Self::Output { .. } => 4,
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::output_bytes_follow_the_target_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (3359794) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1037:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::output_bytes_follow_the_target_format' (3359794) panicked at crates/macon-engine/src/gpu/targets/tests.rs:1037:5:
  assertion `left == right` failed
    left: 33177600
   right: 66355200
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::format_tests::wide_format_viewport_respects_the_hard_budget --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::format_tests::wide_format_viewport_respects_the_hard_budget' (3359807) panicked at crates/macon-engine/src/gpu/format_tests.rs:79:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.09s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::format_tests::wide_format_viewport_respects_the_hard_budget' (3359807) panicked at crates/macon-engine/src/gpu/format_tests.rs:79:5:
  assertion `left == right` failed
    left: 4
   right: 8
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::format_tests::wide_format_attachment_respects_the_hard_budget --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::format_tests::wide_format_attachment_respects_the_hard_budget' (3359879) panicked at crates/macon-engine/src/gpu/format_tests.rs:145:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.20s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::format_tests::wide_format_attachment_respects_the_hard_budget' (3359879) panicked at crates/macon-engine/src/gpu/format_tests.rs:145:9:
  assertion `left == right` failed: thiếu 0 byte: byte pool
    left: 16384
   right: 32768
  ```

### MS-22: Nhánh N4 thả `R`

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            SampleChoice::Single => {
+            SampleChoice::Single => {
+                self.scene_hold().shed_scene();
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots' (3361958) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:572:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots' (3361958) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:572:5:
  assertion `left == right` failed
    left: (0, 4800, 4800)
   right: (61440, 4800, 66240)
  ```

### MS-23: Nhánh N3 không thả `R`

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                self.release_idle_viewports();
-                self.scene_hold().shed_scene();
+                self.release_idle_viewports();
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough' (3362160) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:595:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.54s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough' (3362160) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:595:5:
  assertion `left == right` failed: N3 thả ô rảnh và R
    left: (61440, 0, 61440)
   right: (0, 0, 0)
  ```

### MS-25: Tổng attachment của `choose_samples` cộng quấn vòng

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        all = all.checked_add(bytes)?;
+        all = all.wrapping_add(bytes);
```

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            missing = missing.checked_add(bytes)?;
+            missing = missing.wrapping_add(bytes);
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample' (3353110) panicked at crates/macon-engine/src/gpu/samples/tests.rs:245:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample' (3353110) panicked at crates/macon-engine/src/gpu/samples/tests.rs:245:5:
  assertion `left == right` failed: tổng attachment
    left: Keep
   right: Single
  ```

### MS-58: Hạ mẫu đếm mỗi lần vẽ: lần vẽ lại vì atlas đầy đếm hai

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.work.effects_degraded = 0;
+
```

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                self.work.effects_degraded = 1;
+                self.work.effects_degraded += 1;
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once' (3380558) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:223:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.69s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once' (3380558) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:223:13:
  assertion `left == right` failed: vẽ lại: đếm một lần
    left: (2, 4)
   right: (1, 3)
  ```

### MS-59: Phép so của số mẫu cộng bão hoà (bỏ kiểm tràn của `checked_admission`)

Tệp `crates/macon-engine/src/resource/mod.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.reserved_cpu.checked_add(live)?;
-        self.reserved_gpu
-            .checked_add(held)?
-            .checked_add(scene)?
-            .checked_add(live)?
-            .checked_add(demand.gpu)?;
+        let _ = live;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample' (3353292) panicked at crates/macon-engine/src/gpu/samples/tests.rs:246:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::choose_samples_overflow_falls_back_to_one_sample' (3353292) panicked at crates/macon-engine/src/gpu/samples/tests.rs:246:5:
  assertion `left == right` failed: phần giữ
    left: Keep
   right: Single
  ```

### MS-60: N1 đếm cả attachment đã có ô rảnh cùng khoá

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if !book.has_idle(desc) {
+        if !book.has_idle(desc) || cfg!(all()) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3353455) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.02s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3353455) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  assertion `left == right` failed: idle [TargetDesc { size: (4, 4), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }] R false xin [TargetDesc { size: (4, 4), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }] reserved 0 pending 0 ngoài 0 live 0 trần 512 ngưỡng [512, 512, 512]
    left: ReleaseIdle
   right: Keep
  ```

### MS-61: Ô đang cấp (bị pin) tính như ô rảnh dùng lại được

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            .any(|slot| slot.desc == *desc && matches!(slot.state, SlotState::Idle { .. }))
+            .any(|slot| slot.desc == *desc)
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3353652) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3353652) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  assertion `left == right` failed: idle [] R false xin [TargetDesc { size: (4, 4), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }] reserved 0 pending 0 ngoài 0 live 0 trần 1023 ngưỡng [1024, 1024, 1024]
    left: Keep
   right: Single
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments' (3353665) panicked at crates/macon-engine/src/gpu/targets/tests.rs:954:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments' (3353665) panicked at crates/macon-engine/src/gpu/targets/tests.rs:954:5:
  assertion failed: book.has_idle(&m) && !book.has_idle(&other)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments ... FAILED
  ```

### MS-62: N2 và N3 không trừ ô rảnh

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    let held = held.checked_sub(transient.idle)?;
+
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3353828) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.02s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3353828) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  assertion `left == right` failed: idle [TargetDesc { size: (4, 4), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }] R false xin [TargetDesc { size: (8, 5), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }] reserved 0 pending 0 ngoài 0 live 0 trần 1791 ngưỡng [1792, 1280, 1280]
    left: Single
   right: ReleaseIdle
  ```

### MS-63: Phần rảnh gồm cả ô bị pin

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if !pins.contains(PoolSlot::at(i)) {
-                out.idle
+            if !pins.contains(PoolSlot::at(i)) || cfg!(all()) {
+                out.idle
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3354024) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.01s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::choose_samples_matches_the_model_around_every_threshold' (3354024) panicked at crates/macon-engine/src/gpu/samples/tests.rs:204:13:
  assertion `left == right` failed: idle [] R false xin [TargetDesc { size: (4, 4), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }] reserved 0 pending 0 ngoài 0 live 0 trần 599 ngưỡng [600, 600, 600]
    left: ReleaseIdle
   right: Single
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments' (3354038) panicked at crates/macon-engine/src/gpu/targets/tests.rs:947:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments' (3354038) panicked at crates/macon-engine/src/gpu/targets/tests.rs:947:5:
  assertion `left == right` failed
    left: Some(TransientBytes { total: 5280, idle: 5280 })
   right: Some(TransientBytes { total: 5280, idle: 3200 })
  ```

### MS-64: N2 chỉ thả attachment rảnh, không thả ô rảnh khác

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            SampleChoice::ReleaseIdle => self.release_idle_viewports(),
+            SampleChoice::ReleaseIdle => {
+                self.release_idle_attachments();
+            }
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough' (3362871) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:590:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.29s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough' (3362871) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:590:5:
  assertion `left == right` failed: N2 giữ R
    left: (61440, 4800, 66240)
   right: (61440, 0, 61440)
  ```

### MS-65: N4 thả mọi ô rảnh, không chỉ attachment

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                self.release_idle_attachments();
-                self.work
+                self.release_idle_viewports();
+                self.work
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots' (3363131) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:572:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots' (3363131) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:572:5:
  assertion `left == right` failed
    left: (61440, 0, 61440)
   right: (61440, 4800, 66240)
  ```

### MS-66: N4 giữ attachment rảnh

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                self.release_idle_attachments();
-                self.work
+                self.work
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots' (3363351) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:572:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots' (3363351) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:572:5:
  assertion `left == right` failed
    left: (61440, 388800, 450240)
   right: (61440, 4800, 66240)
  ```

### MS-67: Cấp attachment lỗi thì khung sau thử lại ngay

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            self.wait = RETRY_AFTER_FRAMES;
+            self.wait = RETRY_AFTER_FRAMES - RETRY_AFTER_FRAMES;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames' (3363572) panicked at crates/macon-engine/src/gpu/samples/tests.rs:289:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames' (3363572) panicked at crates/macon-engine/src/gpu/samples/tests.rs:289:9:
  khung 0
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' (3363586) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:519:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' (3363586) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:519:9:
  assertion `left == right` failed: khung chờ 0
    left: ([4], 0)
   right: ([1], 1)
  ```

### MS-68: Attachment của lần cấp lỗi được giữ để dùng lại

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.attachment_retry.end_attempt(scope_error, budget) {
+        if self.attachment_retry.end_attempt(scope_error, budget) && cfg!(any()) {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' (3371966) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:517:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.21s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' (3371966) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:517:5:
  attachment lỗi bị thả
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried ... FAILED
  ```

### MS-69: Mọi lỗi scope đều tính là lỗi cấp attachment

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let failed = std::mem::take(&mut self.fresh) && scope_error;
+        let failed = (std::mem::take(&mut self.fresh) || cfg!(all())) && scope_error;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames' (3372231) panicked at crates/macon-engine/src/gpu/samples/tests.rs:275:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames' (3372231) panicked at crates/macon-engine/src/gpu/samples/tests.rs:275:5:
  không tạo gì: không phải lỗi cấp
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' (3372262) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:524:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.28s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' (3372262) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:524:5:
  assertion `left == right` failed
    left: ([1], 1)
   right: ([4], 0)
  ```

### MS-70: Ngân sách đổi không kết thúc thời gian chờ

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if budget != self.failed_budget {
+        if budget != self.failed_budget && cfg!(any()) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames' (3372447) panicked at crates/macon-engine/src/gpu/samples/tests.rs:295:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames' (3372447) panicked at crates/macon-engine/src/gpu/samples/tests.rs:295:5:
  ngân sách đổi
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' (3372460) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:531:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.30s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' (3372460) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:531:5:
  assertion `left == right` failed
    left: ([1], 1)
   right: ([4], 0)
  ```

### MS-71: `R` đang giữ: thả `R` mà không thử ô rảnh trước

Tệp `crates/macon-engine/src/gpu/admit.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if verdict != Admission::Fits && self.reclaim(demand) {
+        if verdict != Admission::Fits && cfg!(any()) && self.reclaim(demand) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::admit::attachment_tests::idle_attachments_are_released_before_the_scene_target --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::admit::attachment_tests::idle_attachments_are_released_before_the_scene_target' (3372739) panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:78:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::admit::attachment_tests::idle_attachments_are_released_before_the_scene_target' (3372739) panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:78:5:
  assertion `left == right` failed
    left: (0, 300)
   right: (300, 0)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::admit::attachment_tests::random_sessions_release_attachments_then_the_scene_target --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::admit::attachment_tests::random_sessions_release_attachments_then_the_scene_target' (3372752) panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:183:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::admit::attachment_tests::random_sessions_release_attachments_then_the_scene_target' (3372752) panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:183:13:
  assertion `left == right` failed: seed 1 bước 1 Demand { gpu: 980, instance: 320 }
    left: 1145
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_msaa_is_released_before_the_scene_target --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_msaa_is_released_before_the_scene_target' (3372765) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:319:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.22s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::idle_msaa_is_released_before_the_scene_target' (3372765) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:319:5:
  assertion `left == right` failed: Log { steps: [(Shed, 0, 4639231), (Grant(Frame), 4577792, 4639231)], peak_with_scene: Some((4639168, 4639231)), over: 0 }
    left: 1
   right: 0
  ```

### MS-72: Chỉ thiếu CPU cũng thả attachment rảnh

Tệp `crates/macon-engine/src/resource/mod.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        gpu.saturating_add(scene) > self.budget.max_gpu_bytes
-    }
+        gpu.saturating_add(scene) > self.budget.max_gpu_bytes
+            || self.headroom_split(held, used_here).1 < demand.instance
+    }
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::admit::attachment_tests::idle_attachments_stay_when_releasing_them_cannot_help --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::admit::attachment_tests::idle_attachments_stay_when_releasing_them_cannot_help' (3354161) panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:106:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::admit::attachment_tests::idle_attachments_stay_when_releasing_them_cannot_help' (3354161) panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:106:9:
  assertion `left == right` failed
    left: (0, 2)
   right: (300, 0)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::admit::attachment_tests::random_sessions_release_attachments_then_the_scene_target --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::admit::attachment_tests::random_sessions_release_attachments_then_the_scene_target' (3354174) panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:183:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::admit::attachment_tests::random_sessions_release_attachments_then_the_scene_target' (3354174) panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:183:13:
  assertion `left == right` failed: seed 12 bước 4 Demand { gpu: 0, instance: 512 }
    left: 0
   right: 1383
  ```

### MS-73: `Off` cũng thả texture viewport rảnh khi thiếu chỗ cho một hình (đổi hành vi `Off`)

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            0 if samples > 1 => self.release_idle(pins),
+            0 if samples > 0 => self.release_idle(pins),
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_viewports_yield_to_a_rect_only_when_msaa_is_requested --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_viewports_yield_to_a_rect_only_when_msaa_is_requested' (3372967) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:349:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.12s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::idle_viewports_yield_to_a_rect_only_when_msaa_is_requested' (3372967) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:349:9:
  assertion `left == right` failed: 1 mẫu
    left: (true, 0, 0, 0)
   right: (false, 1, 4800, 0)
  ```

### MS-74: Bộ vẽ 4 mẫu bỏ hình thay vì thả texture viewport rảnh

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            0 if samples > 1 => self.release_idle(pins),
+            0 if samples > 4 => self.release_idle(pins),
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_viewports_yield_to_a_rect_only_when_msaa_is_requested --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_viewports_yield_to_a_rect_only_when_msaa_is_requested' (3373246) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:349:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::idle_viewports_yield_to_a_rect_only_when_msaa_is_requested' (3373246) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:349:9:
  assertion `left == right` failed: 4 mẫu
    left: (false, 1, 4800, 1)
   right: (true, 0, 0, 1)
  ```

### MS-75: Instance đã dựng không tính vào chỗ của attachment

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                live,
-                attachments,
+                live - live,
+                attachments,
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once' (3380974) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:203:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.77s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once' (3380974) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:203:17:
  assertion `left == right` failed: thiếu 1 byte, khung 1
    left: [4]
   right: [1]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::format_tests::wide_format_attachment_respects_the_hard_budget --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::format_tests::wide_format_attachment_respects_the_hard_budget' (3381223) panicked at crates/macon-engine/src/gpu/format_tests.rs:144:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::format_tests::wide_format_attachment_respects_the_hard_budget' (3381223) panicked at crates/macon-engine/src/gpu/format_tests.rs:144:9:
  assertion `left == right` failed: thiếu 1 byte
    left: [4]
   right: [1]
  ```

### MS-76: `R` vắng: viewport thả mọi ô rảnh ngay, không thử attachment trước

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                        fits(self) || (self.release_idle_attachments() > 0 && fits(self)) || {
+                        fits(self) || {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_viewport_takes_the_room_of_idle_msaa_first --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_viewport_takes_the_room_of_idle_msaa_first' (3374031) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:377:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_viewport_takes_the_room_of_idle_msaa_first' (3374031) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:377:9:
  assertion `left == right` failed: R false
    left: (0, 6000, 6000)
   right: (0, 10800, 10800)
  ```

### MS-77: `R` còn: viewport thả mọi ô rảnh ngay, không thử attachment trước

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                            && (self.release_idle_attachments() == 0
+                            && (cfg!(all())
+                                || self.release_idle_attachments() == 0
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_viewport_takes_the_room_of_idle_msaa_first --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_viewport_takes_the_room_of_idle_msaa_first' (3374234) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:377:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.51s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_viewport_takes_the_room_of_idle_msaa_first' (3374234) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:377:9:
  assertion `left == right` failed: R true
    left: (61440, 6000, 67440)
   right: (61440, 10800, 72240)
  ```

### MS-78: Attachment được cấp dù phép chọn từ chối (b3: không xin chỗ)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if !self.grant_attachments(&[desc], live) {
+        if !self.grant_attachments(&[desc], live) && cfg!(any()) {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::hard_budget_is_never_exceeded_mid_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::hard_budget_is_never_exceeded_mid_frame' (3381463) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:450:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.52s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::hard_budget_is_never_exceeded_mid_frame' (3381463) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:450:9:
  assertion `left == right` failed: khung 4 cỡ (96, 64) trần 4350851 nhu cầu 960: vượt trần giữa khung
    left: 1
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once' (3381593) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:203:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.71s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::a_short_budget_draws_single_sample_and_counts_once' (3381593) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:203:17:
  assertion `left == right` failed: thiếu 1 byte, khung 1
    left: [4]
   right: [1]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::format_tests::wide_format_attachment_respects_the_hard_budget --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::format_tests::wide_format_attachment_respects_the_hard_budget' (3381839) panicked at crates/macon-engine/src/gpu/format_tests.rs:144:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::format_tests::wide_format_attachment_respects_the_hard_budget' (3381839) panicked at crates/macon-engine/src/gpu/format_tests.rs:144:9:
  assertion `left == right` failed: thiếu 1 byte
    left: [4]
   right: [1]
  ```

### MS-79: Phiên chữ không tính lại chỗ sau khi thả ô rảnh

Tệp `crates/macon-engine/src/gpu/admit.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if released {
-            self.room = session_room(self.acct, self.held, self.used_here);
-        }
+
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::admit::attachment_tests::reclaiming_attachments_widens_the_room_before_text_is_cut --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::admit::attachment_tests::reclaiming_attachments_widens_the_room_before_text_is_cut' (3375149) panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:120:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::admit::attachment_tests::reclaiming_attachments_widens_the_room_before_text_is_cut' (3375149) panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:120:5:
  assertion `left == right` failed
    left: (200, 9900)
   right: (800, 9900)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive' (3375162) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.95s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive' (3375162) panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  glyph, attachment rảnh (160, 96): Some(Budget("1 primitives/glyphs/viewports dropped: scene exceeds the resource budget"))
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive ... FAILED
  ```

### MS-80: `release_idle_msaa` thả cả attachment đang bị pin

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            if transient && !pins.contains(PoolSlot::at(i)) {
+            let pinned = pins.contains(PoolSlot::at(i));
+            let multisampled = self.slots[i].is_some_and(|slot| slot.desc.samples > 1);
+            if transient && (!pinned || multisampled) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments' (3354395) panicked at crates/macon-engine/src/gpu/targets/tests.rs:955:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1024 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments' (3354395) panicked at crates/macon-engine/src/gpu/targets/tests.rs:955:5:
  assertion `left == right` failed
    left: 3680
   right: 1600
  ```

## b4 fix1: khung chờ theo lần thử, ca chữ dài riêng, từng bộ đếm

Chín đột biến mới **MS-81 đến MS-89**, liền sau số lớn nhất đã dùng (MS-80; 6.4 dừng ở MS-26), mỗi phép một mã. Chạy lại
sáu đột biến của b4 có oracle hay đoạn mã quanh điểm vá vừa đổi: MS-11, MS-12, MS-67, MS-69, MS-70, MS-79.

| Lượt | Mã | Nền | Lần chạy oracle | `KIT_STATUS` |
|---|---|---|---|---|
| `msaab4f1-kit1` | MS-81 đến MS-88 | 12/12 `PASS` | 18 `KILLED`, **1 `SURVIVED`** (MS-84) | 1 |
| `msaab4f1-kit2` | MS-11, 12, 67, 69, 70, 79, 84, 89 | 10/10 `PASS` | 17/17 `KILLED` | 0 |

Lấy lượt sau cùng của mỗi cặp: **15 đột biến, 32/32 cặp `KILLED`**; riêng phần mới 9 đột biến, 20/20. Mã engine và test giống
nhau ở hai lượt (giữa hai lượt chỉ dời một dòng chú thích của `gpu/samples.rs`).

**MS-84 sống ở lượt đầu với `idle_msaa_never_drops_a_primitive`: dự đoán sai, không phải lỗ phủ.** Bộ đếm luôn 0 thì bậc
"attachment" trả 0, và bộ vẽ 4 mẫu đi tiếp bậc "mọi ô rảnh", vốn gồm cả attachment: không primitive nào bị bỏ, chỉ THỨ TỰ thả
sai. Oracle GPU đúng là `a_refused_attachment_keeps_the_scene_target_and_other_idle_slots` (attachment phải bị thả riêng).

**MS-12 (Codex b4 vòng 1, đúng).** Ở b4 nó chỉ bị `idle_msaa_never_drops_a_primitive` bắt, và bắt ở ca **glyph** (10 glyph,
thiếu 1: chuỗi ngắn cũng bị cắt), nên ca chuỗi dài chưa từng có bằng chứng. Ca chuỗi dài nay là test riêng
`idle_msaa_never_cuts_a_long_text`; MS-12 và MS-79 đều bị bắt ở đó với "300 primitives/glyphs/viewports dropped".

Bằng chứng đỏ của từng ca trong `idle_msaa_never_drops_a_primitive` (test dừng ở ca đỏ đầu tiên, theo thứ tự hình, glyph,
glyph màu, viewport):

| Ca | Đột biến làm đỏ đúng ca này |
|---|---|
| hình | MS-11 |
| glyph | MS-12, MS-79: đường cắt chuỗi. Đường xin chỗ từng glyph trong chuỗi **không** bị cắt không có bằng chứng ở ca này; nó được kiểm ở ca glyph màu và ở mô hình CPU `random_sessions_release_attachments_then_the_scene_target` (MS-83) |
| glyph màu | MS-83 (chỗ của atlas màu) |
| viewport | không có. Thứ tự thả trước viewport có test riêng `a_viewport_takes_the_room_of_idle_msaa_first` (MS-76, MS-77) |

**MS-88, MS-89 và phép so từng bộ đếm.** MS-88 bị phép so ảnh bắt, và bị `hard_budget_is_never_exceeded_mid_frame` bắt ở khung
`Off` không bỏ gì, nên chưa chứng minh phép so từng loại. MS-89 giữ nguyên tổng: thông báo là "bỏ (17, 17, 0, 17), Off (17, 0,
0, 17)" (tổng, hình, viewport, glyph), phép so cũ trên tổng không thấy được.

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-81 | Mỗi lượt vẽ bớt một khung chờ: lượt vẽ lại của lần thử quyết lại | `every_draw_of_an_attempt_shares_one_waiting_decision` | `KILLED` (`gpu/samples/tests.rs:319`) |
| MS-81 | Mỗi lượt vẽ bớt một khung chờ: lượt vẽ lại của lần thử quyết lại | `a_redraw_spends_one_waiting_frame` | `KILLED` (`offscreen/msaa_budget_tests.rs:802`) |
| MS-82 | Quyết định chờ của lần thử trước không bị xoá ở đầu lần thử | `a_failed_attachment_blocks_a_fixed_number_of_frames` | `KILLED` (`gpu/samples/tests.rs:294`) |
| MS-82 | Quyết định chờ của lần thử trước không bị xoá ở đầu lần thử | `every_draw_of_an_attempt_shares_one_waiting_decision` | `KILLED` (`gpu/samples/tests.rs:319`) |
| MS-82 | Quyết định chờ của lần thử trước không bị xoá ở đầu lần thử | `a_failed_attachment_waits_before_it_is_retried` | `KILLED` (`offscreen/msaa_budget_tests.rs:756`) |
| MS-83 | `R` vắng: phép nhận chỗ bỏ glyph mà không thả ô rảnh | `random_sessions_release_attachments_then_the_scene_target` | `KILLED` (`gpu/admit/attachment_tests.rs:179`) |
| MS-83 | `R` vắng: phép nhận chỗ bỏ glyph mà không thả ô rảnh | `idle_msaa_never_drops_a_primitive` | `KILLED` (`offscreen/msaa_budget_tests.rs:74`) |
| MS-84 | Bộ đếm ô nhiều mẫu luôn 0: attachment rảnh không bao giờ được thả riêng | `release_idle_msaa_frees_only_unpinned_attachments` | `KILLED` (`gpu/targets/tests.rs:955`) |
| MS-84 | Bộ đếm ô nhiều mẫu luôn 0: attachment rảnh không bao giờ được thả riêng | `release_idle_msaa_scans_nothing_without_attachments` | `KILLED` (`gpu/targets/tests.rs:979`) |
| MS-84 | Bộ đếm ô nhiều mẫu luôn 0: attachment rảnh không bao giờ được thả riêng | `random_pool_operations_match_the_model` | `KILLED` (`gpu/targets/tests.rs:2274`) |
| MS-84 | Bộ đếm ô nhiều mẫu luôn 0: attachment rảnh không bao giờ được thả riêng | `a_refused_attachment_keeps_the_scene_target_and_other_idle_slots` | `KILLED` (`offscreen/msaa_budget_tests.rs:856`) |
| MS-85 | Thả ô nhiều mẫu không trừ bộ đếm | `release_idle_msaa_scans_nothing_without_attachments` | `KILLED` (`gpu/targets/tests.rs:982`) |
| MS-85 | Thả ô nhiều mẫu không trừ bộ đếm | `random_pool_operations_match_the_model` | `KILLED` (`gpu/targets/tests.rs:2274`) |
| MS-86 | Ô bị hạn mức từ chối cuối khung bị bỏ mà không qua `free` | `release_idle_msaa_scans_nothing_without_attachments` | `KILLED` (`gpu/targets/tests.rs:987`) |
| MS-86 | Ô bị hạn mức từ chối cuối khung bị bỏ mà không qua `free` | `random_pool_operations_match_the_model` | `KILLED` (`gpu/targets/tests.rs:2274`) |
| MS-87 | `release_idle_msaa` luôn duyệt mọi ô, kể cả ở `Off` | `release_idle_msaa_scans_nothing_without_attachments` | `KILLED` (`gpu/targets/tests.rs:977`) |
| MS-87 | `release_idle_msaa` luôn duyệt mọi ô, kể cả ở `Off` | `idle_viewports_yield_to_a_rect_only_when_msaa_is_requested` | `KILLED` (`offscreen/msaa_budget_tests.rs:385`) |
| MS-88 | Bộ vẽ 4 mẫu đòi dư một quad cho mỗi hình: bỏ một hình để vẽ một glyph sau nó | `x4_drops_the_primitives_that_off_drops` | `KILLED` (`offscreen/msaa_budget_tests.rs:715`) |
| MS-88 | Bộ vẽ 4 mẫu đòi dư một quad cho mỗi hình: bỏ một hình để vẽ một glyph sau nó | `hard_budget_is_never_exceeded_mid_frame` | `KILLED` (`offscreen/msaa_budget_tests.rs:507`) |
| MS-89 | Bộ vẽ 4 mẫu đếm glyph bị bỏ vì ngân sách vào cả bộ đếm hình (tổng không đổi) | `hard_budget_is_never_exceeded_mid_frame` | `KILLED` (`offscreen/msaa_budget_tests.rs:507`) |
| MS-12 | Chuỗi chữ dài bị cắt trước khi thả attachment rảnh | `idle_msaa_never_cuts_a_long_text` | `KILLED` (`offscreen/msaa_budget_tests.rs:74`) |
| MS-12 | Chuỗi chữ dài bị cắt trước khi thả attachment rảnh | `idle_msaa_never_drops_a_primitive` | `KILLED` (`offscreen/msaa_budget_tests.rs:74`) |
| MS-79 | Phiên chữ không tính lại chỗ sau khi thả ô rảnh | `reclaiming_attachments_widens_the_room_before_text_is_cut` | `KILLED` (`gpu/admit/attachment_tests.rs:120`) |
| MS-79 | Phiên chữ không tính lại chỗ sau khi thả ô rảnh | `idle_msaa_never_cuts_a_long_text` | `KILLED` (`offscreen/msaa_budget_tests.rs:74`) |
| MS-79 | Phiên chữ không tính lại chỗ sau khi thả ô rảnh | `idle_msaa_never_drops_a_primitive` | `KILLED` (`offscreen/msaa_budget_tests.rs:74`) |
| MS-11 | Attachment rảnh không được thả khi dựng hình | `idle_msaa_never_drops_a_primitive` | `KILLED` (`offscreen/msaa_budget_tests.rs:74`) |
| MS-67 | Cấp attachment lỗi thì khung sau thử lại ngay | `a_failed_attachment_blocks_a_fixed_number_of_frames` | `KILLED` (`gpu/samples/tests.rs:294`) |
| MS-67 | Cấp attachment lỗi thì khung sau thử lại ngay | `a_failed_attachment_waits_before_it_is_retried` | `KILLED` (`offscreen/msaa_budget_tests.rs:756`) |
| MS-69 | Mọi lỗi scope đều tính là lỗi cấp attachment | `a_failed_attachment_blocks_a_fixed_number_of_frames` | `KILLED` (`gpu/samples/tests.rs:280`) |
| MS-69 | Mọi lỗi scope đều tính là lỗi cấp attachment | `a_failed_attachment_waits_before_it_is_retried` | `KILLED` (`offscreen/msaa_budget_tests.rs:761`) |
| MS-70 | Ngân sách đổi không kết thúc thời gian chờ | `a_failed_attachment_blocks_a_fixed_number_of_frames` | `KILLED` (`gpu/samples/tests.rs:300`) |
| MS-70 | Ngân sách đổi không kết thúc thời gian chờ | `a_failed_attachment_waits_before_it_is_retried` | `KILLED` (`offscreen/msaa_budget_tests.rs:768`) |

### MS-81: Mỗi lượt vẽ bớt một khung chờ: lượt vẽ lại của lần thử quyết lại

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.decided = Some(waiting);
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::every_draw_of_an_attempt_shares_one_waiting_decision --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::every_draw_of_an_attempt_shares_one_waiting_decision' panicked at crates/macon-engine/src/gpu/samples/tests.rs:319:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: vẽ lại ở khung 0, khung 7, lượt 0
    left: false
   right: true
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_redraw_spends_one_waiting_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_redraw_spends_one_waiting_frame' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:802:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.27s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: vẽ lại ở khung chờ 7, khung chờ 7
    left: [[1], [4]]
   right: [[1], [1]]
  ```

### MS-82: Quyết định chờ của lần thử trước không bị xoá ở đầu lần thử

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.decided = None;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames' panicked at crates/macon-engine/src/gpu/samples/tests.rs:294:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  khung 0
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::every_draw_of_an_attempt_shares_one_waiting_decision --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::every_draw_of_an_attempt_shares_one_waiting_decision' panicked at crates/macon-engine/src/gpu/samples/tests.rs:319:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: vẽ lại ở khung 0, khung 8, lượt 0
    left: true
   right: false
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:756:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.21s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: khung chờ 0
    left: ([4], 0)
   right: ([1], 1)
  ```

### MS-83: `R` vắng: phép nhận chỗ bỏ glyph mà không thả ô rảnh

Tệp `crates/macon-engine/src/gpu/admit.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-(self.reclaim(demand) && self.fits_room(demand))
+(cfg!(any()) && self.reclaim(demand) && self.fits_room(demand))
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::admit::attachment_tests::random_sessions_release_attachments_then_the_scene_target --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::admit::attachment_tests::random_sessions_release_attachments_then_the_scene_target' panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:179:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: seed 6 bước 2 Demand { gpu: 2020, instance: 192 }
    left: false
   right: true
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 1.65s
  error: test failed, to rerun pass `-p macon-engine --lib`
  glyph màu, attachment rảnh (160, 96): Some(Budget("1 primitives/glyphs/viewports dropped: scene exceeds the resource budget"))
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive ... FAILED
  ```

### MS-84: Bộ đếm ô nhiều mẫu luôn 0: attachment rảnh không bao giờ được thả riêng

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.msaa_slots += usize::from(slot.desc.samples > 1);
```

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            self.msaa_slots -= usize::from(slot.desc.samples > 1);
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::release_idle_msaa_frees_only_unpinned_attachments' panicked at crates/macon-engine/src/gpu/targets/tests.rs:955:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed
    left: 0
   right: 1600
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::release_idle_msaa_scans_nothing_without_attachments --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::release_idle_msaa_scans_nothing_without_attachments' panicked at crates/macon-engine/src/gpu/targets/tests.rs:979:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed
    left: 0
   right: 1600
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' panicked at crates/macon-engine/src/gpu/targets/tests.rs:2274:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: seed 0 bước 39 Acquire(TargetDesc { size: (20, 20), format: Output { bytes_per_pixel: 8 }, samples: 4, usage: TargetUsage(1) }, MsaaAttachment): số ô nhiều mẫu
    left: 0
   right: 1
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_refused_attachment_keeps_the_scene_target_and_other_idle_slots' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:856:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed
    left: (61440, 388800, 450240)
   right: (61440, 4800, 66240)
  ```

### MS-85: Thả ô nhiều mẫu không trừ bộ đếm

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            self.msaa_slots -= usize::from(slot.desc.samples > 1);
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::release_idle_msaa_scans_nothing_without_attachments --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::release_idle_msaa_scans_nothing_without_attachments' panicked at crates/macon-engine/src/gpu/targets/tests.rs:982:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: attachment đã thả
    left: 8
   right: 4
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' panicked at crates/macon-engine/src/gpu/targets/tests.rs:2274:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: seed 0 bước 41 End: số ô nhiều mẫu
    left: 1
   right: 0
  ```

### MS-86: Ô bị hạn mức từ chối cuối khung bị bỏ mà không qua `free`

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                None => self.free(i),
+                None => self.slots[i] = None,
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::release_idle_msaa_scans_nothing_without_attachments --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::release_idle_msaa_scans_nothing_without_attachments' panicked at crates/macon-engine/src/gpu/targets/tests.rs:987:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: attachment bị từ chối
    left: 7
   right: 4
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::random_pool_operations_match_the_model --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::random_pool_operations_match_the_model' panicked at crates/macon-engine/src/gpu/targets/tests.rs:2274:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: seed 0 bước 41 End: số ô nhiều mẫu
    left: 1
   right: 0
  ```

### MS-87: `release_idle_msaa` luôn duyệt mọi ô, kể cả ở `Off`

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if self.msaa_slots == 0 {
+        if self.msaa_slots == 0 && cfg!(any()) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::targets::tests::release_idle_msaa_scans_nothing_without_attachments --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::targets::tests::release_idle_msaa_scans_nothing_without_attachments' panicked at crates/macon-engine/src/gpu/targets/tests.rs:977:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: chỉ có viewport
    left: 3
   right: 0
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_viewports_yield_to_a_rect_only_when_msaa_is_requested --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_viewports_yield_to_a_rect_only_when_msaa_is_requested' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:385:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.13s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: Off: không duyệt ô
    left: 1
   right: 0
  ```

### MS-88: Bộ vẽ 4 mẫu đòi dư một quad cho mỗi hình: bỏ một hình để vẽ một glyph sau nó

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                if self.acct.headroom(held, here) >= bytes {
+                if self.acct.headroom(held, here) >= bytes + u64::from(self.samples - 1) * 22 {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::x4_drops_the_primitives_that_off_drops --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::x4_drops_the_primitives_that_off_drops' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:715:21:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.36s
  error: test failed, to rerun pass `-p macon-engine --lib`
  viewport trước false, viewport rảnh None, dư 0: X4 bỏ ["hình 0.0", "hình 1.0", "hình 0.1", "hình 1.1", "hình 0.2", "hình 1.2", "glyph 2", "hình 0.3", "hình 1.3", "glyph 3", "hình 0.4", "hình 1.4", "glyph 4", "viewport 0", "hình trong viewport 0", "viewport 1", "hình trong viewport 1", "hình 0.5", "h
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::x4_drops_the_primitives_that_off_drops ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::hard_budget_is_never_exceeded_mid_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::hard_budget_is_never_exceeded_mid_frame' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:507:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.27s
  error: test failed, to rerun pass `-p macon-engine --lib`
  khung 0 cỡ (128, 64) trần 4265536 nhu cầu 5696: bỏ (1, 1, 0, 0), Off (0, 0, 0, 0)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::hard_budget_is_never_exceeded_mid_frame ... FAILED
  ```

### MS-89: Bộ vẽ 4 mẫu đếm glyph bị bỏ vì ngân sách vào cả bộ đếm hình (tổng không đổi)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                        self.acct.diagnostics.over_budget += queued.over_budget;
+                        self.acct.diagnostics.over_budget += queued.over_budget;
+                        if self.samples > 1 {
+                            self.acct.diagnostics.rects_dropped += queued.over_budget;
+                        }
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::hard_budget_is_never_exceeded_mid_frame --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::hard_budget_is_never_exceeded_mid_frame' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:507:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.62s
  error: test failed, to rerun pass `-p macon-engine --lib`
  khung 12 cỡ (64, 48) trần 4222211 nhu cầu 4416: bỏ (17, 17, 0, 17), Off (17, 0, 0, 17)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::hard_budget_is_never_exceeded_mid_frame ... FAILED
  ```

### MS-12 (chạy lại): Chuỗi chữ dài bị cắt trước khi thả attachment rảnh

Điểm vá như mục "b4".

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_msaa_never_cuts_a_long_text --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_cuts_a_long_text' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.38s
  error: test failed, to rerun pass `-p macon-engine --lib`
  chuỗi chữ dài, attachment rảnh (160, 96): Some(Budget("300 primitives/glyphs/viewports dropped: scene exceeds the resource budget"))
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::idle_msaa_never_cuts_a_long_text ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 1.02s
  error: test failed, to rerun pass `-p macon-engine --lib`
  glyph, attachment rảnh (160, 96): Some(Budget("1 primitives/glyphs/viewports dropped: scene exceeds the resource budget"))
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive ... FAILED
  ```

### MS-79 (chạy lại): Phiên chữ không tính lại chỗ sau khi thả ô rảnh

Điểm vá như mục "b4".

- `cargo test -p macon-engine --locked --lib -- --exact gpu::admit::attachment_tests::reclaiming_attachments_widens_the_room_before_text_is_cut --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::admit::attachment_tests::reclaiming_attachments_widens_the_room_before_text_is_cut' panicked at crates/macon-engine/src/gpu/admit/attachment_tests.rs:120:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed
    left: (200, 9900)
   right: (800, 9900)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_msaa_never_cuts_a_long_text --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_cuts_a_long_text' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.42s
  error: test failed, to rerun pass `-p macon-engine --lib`
  chuỗi chữ dài, attachment rảnh (160, 96): Some(Budget("300 primitives/glyphs/viewports dropped: scene exceeds the resource budget"))
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::idle_msaa_never_cuts_a_long_text ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.96s
  error: test failed, to rerun pass `-p macon-engine --lib`
  glyph, attachment rảnh (160, 96): Some(Budget("1 primitives/glyphs/viewports dropped: scene exceeds the resource budget"))
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive ... FAILED
  ```

### MS-11 (chạy lại): Attachment rảnh không được thả khi dựng hình

Điểm vá như mục "b4".

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:74:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.38s
  error: test failed, to rerun pass `-p macon-engine --lib`
  hình, attachment rảnh (160, 96): Some(Budget("1 primitives/glyphs/viewports dropped: scene exceeds the resource budget"))
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_budget_tests::idle_msaa_never_drops_a_primitive ... FAILED
  ```

### MS-67 (chạy lại): Cấp attachment lỗi thì khung sau thử lại ngay

Điểm vá như mục "b4".

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames' panicked at crates/macon-engine/src/gpu/samples/tests.rs:294:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  khung 0
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:756:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.24s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed: khung chờ 0
    left: ([4], 0)
   right: ([1], 1)
  ```

### MS-69 (chạy lại): Mọi lỗi scope đều tính là lỗi cấp attachment

Điểm vá như mục "b4".

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames' panicked at crates/macon-engine/src/gpu/samples/tests.rs:280:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  không tạo gì: không phải lỗi cấp
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:761:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.23s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed
    left: ([1], 1)
   right: ([4], 0)
  ```

### MS-70 (chạy lại): Ngân sách đổi không kết thúc thời gian chờ

Điểm vá như mục "b4".

- `cargo test -p macon-engine --locked --lib -- --exact gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames' panicked at crates/macon-engine/src/gpu/samples/tests.rs:300:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  ngân sách đổi
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::samples::tests::a_failed_attachment_blocks_a_fixed_number_of_frames ... FAILED
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_budget_tests::a_failed_attachment_waits_before_it_is_retried' panicked at crates/macon-engine/src/offscreen/msaa_budget_tests.rs:768:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1029 filtered out; finished in 0.30s
  error: test failed, to rerun pass `-p macon-engine --lib`
  assertion `left == right` failed
    left: ([1], 1)
   right: ([4], 0)
  ```

## b5: viewport và `R` ở 4 mẫu

**21 đột biến mới**: MS-14, MS-16, MS-17, MS-24, MS-26 của 6.4, và **MS-90 đến MS-105**, liền sau số lớn nhất đã dùng (MS-89),
mỗi phép một mã. 18 đột biến cũ chạy lại vì điểm vá hay oracle đổi. Hai đột biến **bỏ, mã không dùng lại**: MS-44 và MS-45 ("khung có
viewport" và "khung có `R`" cũng vẽ 4 mẫu) nay là hành vi đúng; oracle của chúng,
`x4_frames_with_viewports_or_a_scene_stay_single_sampled`, đã xoá (`RETIRED` trong `run.py`; self-test kiểm).

| Lượt | Mã | Nền | Lần chạy oracle | `KIT_STATUS` |
|---|---|---|---|---|
| `b5-kit-1` | MS-14, 16, 17, 24, 26, MS-90 đến MS-104 | 22/22 `PASS` | 34 `KILLED`, 3 `INFRA_ERROR`, 1 `SURVIVED` | 1 |
| `b5-kit-2` | MS-105; chạy lại MS-9, 10, 13, 15, 22, 23, 24, 46, 47, 48, 52, 53, 55, 56, 57, 58, 78, 87, 90, 92 | 25/25 `PASS` | 39 `KILLED`, 1 `SURVIVED` (MS-22) | 1 |
| `b5-kit-3` | MS-22, MS-66 | 2/2 `PASS` | 3/3 `KILLED` | 0 |

Lấy lượt sau cùng của mỗi cặp: phần mới **21 đột biến, 38/38 cặp `KILLED`**; phần chạy lại 18 đột biến, 31/31 cặp. Mã engine
giống nhau ở ba lượt; giữa các lượt chỉ test và kit đổi. Các đột biến khác của kit không chạy lại ở b5 (self-test xác nhận điểm vá
của chúng vẫn khớp đúng một lần).

**Những lần không `KILLED`, và việc làm sau đó.**

- `reference_model_matches_on_random_sequences` với MS-24, MS-90, MS-92: `INFRA_ERROR`. Mô hình thấy lệch, nhưng test báo bằng
  `panic!` nên kit không tính. Test nay dùng `assert!`; lượt sau cả ba `KILLED`.
- `the_scene_remembers_the_samples_it_was_drawn_with` với MS-92: `SURVIVED`. Test bắt đầu từ `R` chưa có nội dung, mà giá trị đầu
  của `content_samples` trùng giá trị đúng. Test nay vẽ trước một khung 4 mẫu; đột biến nó nhắm tới là MS-105 (ghi số mẫu mà bộ
  chọn nhận), bị bắt. MS-92 thuộc về hai oracle khác.
- `a_refused_attachment_keeps_the_scene_target_and_other_idle_slots` với MS-22: `SURVIVED`, do b5 viết lại test này bằng khung thật:
  `R` bị thả rồi được cấp lại ngay trong khung nên số byte cuối khung không đổi. Test nay đòi `R` chỉ được cấp một lần; bị bắt.
  Oracle của 6.4, `a_refused_attachment_keeps_the_scene_target`, bắt được ngay ở lượt đầu.

**Oracle khác với dự kiến của 6.4.** MS-26: `a_degraded_root_pass_may_take_the_partial_path` chạy bộ chọn một mình nên không thấy
`draw.rs` gửi gì; oracle là `four_to_one_samples_redraws_everything`. MS-91 là dạng mà test CPU kia thấy được. MS-16: chỉ gửi 1 mẫu cho
bộ chọn thì I-10 vẫn chặn (nội dung `R` ở 4 mẫu ⇒ F), nên đột biến đổi cả số mẫu ghi lại; hai luật che nhau, và MS-90 bỏ riêng luật I-9.

**Test viết sau mã, hoặc xanh ngay ở lượt đỏ, nay đã được chứng minh biết đỏ:**

| Test | Đột biến |
|---|---|
| `x4_never_takes_the_partial_path` (đỏ ở lượt đầu vì cách dựng ca, không vì mã cũ) | MS-16, MS-90 |
| `only_the_single_branch_lowers_the_samples` | MS-91 |
| `the_scene_remembers_the_samples_it_was_drawn_with` | MS-105 |
| `x4_rejected_viewport_keeps_the_other_passes` | MS-101 |
| `x4_rejected_root_falls_back_to_one_sample` (thêm ca viewport và `R`) | MS-46 |
| `viewports_of_one_size_resolve_from_one_attachment` | MS-47, MS-48 |

### Kết quả phần mới

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-14 | Hạ mẫu đếm mỗi pass thay vì mỗi khung | `the_budget_counts_each_attachment_size_once` | `KILLED` (`offscreen/msaa_scene_tests.rs:515`) |
| MS-14 | Hạ mẫu đếm mỗi pass thay vì mỗi khung | `random_frames_with_viewports_and_a_scene_match_off` | `KILLED` (`offscreen/msaa_scene_tests.rs:642`) |
| MS-16 | Bộ chọn đường và nội dung `R` đều nhận 1 mẫu (`msaa: false`) | `x4_never_takes_the_partial_path` | `KILLED` (`offscreen/msaa_scene_tests.rs:228`) |
| MS-17 | Cấp attachment SAU khi chọn đường | `an_attachment_sheds_the_scene_only_when_that_is_enough` | `KILLED` (`offscreen/msaa_scene_tests.rs:385`) |
| MS-24 | `select` bỏ qua số mẫu của nội dung `R` | `a_sample_change_never_reuses_the_scene_content` | `KILLED` (`gpu/retained/tests.rs:830`) |
| MS-24 | `select` bỏ qua số mẫu của nội dung `R` | `a_degraded_root_pass_may_take_the_partial_path` | `KILLED` (`gpu/retained/tests.rs:890`) |
| MS-24 | `select` bỏ qua số mẫu của nội dung `R` | `reference_model_matches_on_random_sequences` | `KILLED` (`gpu/retained/tests.rs:1571`) |
| MS-24 | `select` bỏ qua số mẫu của nội dung `R` | `four_to_one_samples_redraws_everything` | `KILLED` (`offscreen/msaa_scene_tests.rs:461`) |
| MS-26 | Bộ chọn đường nhận số mẫu cấu hình, không phải số mẫu hiệu lực | `four_to_one_samples_redraws_everything` | `KILLED` (`offscreen/msaa_scene_tests.rs:474`) |
| MS-90 | `select` cho đường P ở lớp chính nhiều mẫu (bỏ điều kiện của I-9) | `x4_never_takes_the_partial_path` | `KILLED` (`offscreen/msaa_scene_tests.rs:228`) |
| MS-90 | `select` cho đường P ở lớp chính nhiều mẫu (bỏ điều kiện của I-9) | `a_degraded_root_pass_may_take_the_partial_path` | `KILLED` (`gpu/retained/tests.rs:890`) |
| MS-90 | `select` cho đường P ở lớp chính nhiều mẫu (bỏ điều kiện của I-9) | `reference_model_matches_on_random_sequences` | `KILLED` (`gpu/retained/tests.rs:1571`) |
| MS-91 | Số mẫu hiệu lực của nhánh N4 là số mẫu đã xin | `only_the_single_branch_lowers_the_samples` | `KILLED` (`gpu/samples/tests.rs:332`) |
| MS-91 | Số mẫu hiệu lực của nhánh N4 là số mẫu đã xin | `a_degraded_root_pass_may_take_the_partial_path` | `KILLED` (`gpu/retained/tests.rs:889`) |
| MS-92 | Khung ghi `R` không ghi lại số mẫu của nội dung | `a_sample_change_never_reuses_the_scene_content` | `KILLED` (`gpu/retained/tests.rs:824`) |
| MS-92 | Khung ghi `R` không ghi lại số mẫu của nội dung | `reference_model_matches_on_random_sequences` | `KILLED` (`gpu/retained/tests.rs:1571`) |
| MS-93 | Attachment đang dùng không nhường hạn mức khi `R` xin chỗ | `scene_target_wins_the_layer_quota_over_idle_msaa` | `KILLED` (`offscreen/msaa_scene_tests.rs:279`) |
| MS-94 | Cuối khung attachment giữ đặt trước cũ thay vì xin lại sau ô 1 mẫu | `attachments_ask_for_the_quota_last` | `KILLED` (`gpu/targets/tests.rs:686`) |
| MS-94 | Cuối khung attachment giữ đặt trước cũ thay vì xin lại sau ô 1 mẫu | `random_pool_operations_match_the_model` | `KILLED` (`gpu/targets/tests.rs:2378`) |
| MS-95 | Cuối khung attachment xin hạn mức trước ô 1 mẫu | `attachments_ask_for_the_quota_last` | `KILLED` (`gpu/targets/tests.rs:686`) |
| MS-95 | Cuối khung attachment xin hạn mức trước ô 1 mẫu | `random_pool_operations_match_the_model` | `KILLED` (`gpu/targets/tests.rs:2378`) |
| MS-96 | `unreserve_msaa` trả cả đặt trước của texture viewport đang dùng | `an_attachment_in_use_gives_its_reservation_back` | `KILLED` (`gpu/targets/tests.rs:717`) |
| MS-96 | `unreserve_msaa` trả cả đặt trước của texture viewport đang dùng | `random_pool_operations_match_the_model` | `KILLED` (`gpu/targets/tests.rs:2378`) |
| MS-97 | Khử trùng cỡ so từng đôi | `distinct_sizes_do_not_cost_a_comparison_per_pair` | `KILLED` (`gpu/samples/tests.rs:319`) |
| MS-98 | Mỗi viewport một attachment riêng dù cùng cỡ | `same_size_viewports_share_one_attachment` | `KILLED` (`offscreen/msaa_scene_tests.rs:121`) |
| MS-98 | Mỗi viewport một attachment riêng dù cùng cỡ | `the_budget_counts_each_attachment_size_once` | `KILLED` (`offscreen/msaa_scene_tests.rs:508`) |
| MS-99 | Viewport vẽ 1 mẫu trong khung 4 mẫu | `same_size_viewports_share_one_attachment` | `KILLED` (`offscreen/msaa_scene_tests.rs:101`) |
| MS-99 | Viewport vẽ 1 mẫu trong khung 4 mẫu | `x4_retained_equals_x4_direct` | `KILLED` (`offscreen/msaa_scene_tests.rs:181`) |
| MS-99 | Viewport vẽ 1 mẫu trong khung 4 mẫu | `x4_keeps_passes_and_submits` | `KILLED` (`offscreen/msaa_tests.rs:354`) |
| MS-100 | Lớp chính vẽ lên `R` (F) ở 1 mẫu | `same_size_viewports_share_one_attachment` | `KILLED` (`offscreen/msaa_scene_tests.rs:101`) |
| MS-100 | Lớp chính vẽ lên `R` (F) ở 1 mẫu | `x4_retained_equals_x4_direct` | `KILLED` (`offscreen/msaa_scene_tests.rs:182`) |
| MS-101 | Lỗi kế hoạch ở một viewport hạ cả khung xuống 1 mẫu | `x4_rejected_viewport_keeps_the_other_passes` | `KILLED` (`offscreen/msaa_tests.rs:427`) |
| MS-102 | Tạo texture ứng dụng không thả attachment rảnh (không qua phép nhận chỗ) | `an_app_texture_takes_the_room_of_idle_msaa` | `KILLED` (`offscreen/msaa_scene_tests.rs:547`) |
| MS-103 | Khi chọn số mẫu, texture viewport đã dựng trong khung không tính vào phần giữ | `the_budget_counts_each_attachment_size_once` | `KILLED` (`offscreen/msaa_scene_tests.rs:508`) |
| MS-103 | Khi chọn số mẫu, texture viewport đã dựng trong khung không tính vào phần giữ | `hard_budget_is_never_exceeded_mid_frame` | `KILLED` (`offscreen/msaa_budget_tests.rs:508`) |
| MS-104 | Attachment không được giữ sang khung sau dù còn hạn mức | `attachments_stay_between_frames_as_the_layer_quota_allows` | `KILLED` (`offscreen/msaa_scene_tests.rs:327`) |
| MS-104 | Attachment không được giữ sang khung sau dù còn hạn mức | `same_size_viewports_share_one_attachment` | `KILLED` (`offscreen/msaa_scene_tests.rs:126`) |
| MS-105 | Nội dung `R` ghi theo số mẫu mà bộ chọn nhận, không theo số mẫu đã encode | `the_scene_remembers_the_samples_it_was_drawn_with` | `KILLED` (`gpu/retained/tests.rs:863`) |

### Kết quả phần chạy lại

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-46 | Kế hoạch lùi vì lỗi ở lớp chính vẫn giữ attachment (3.4: D và 1 mẫu) | `x4_rejected_root_falls_back_to_one_sample` | `KILLED` (`offscreen/msaa_tests.rs:381`) |
| MS-47 | Pass lớp chính lưu attachment (`Store`) thay vì `Discard` | `root_draws_into_the_attachment_and_resolves` | `KILLED` (`gpu/plan/tests.rs:1016`) |
| MS-47 | Pass lớp chính lưu attachment (`Store`) thay vì `Discard` | `viewports_of_one_size_resolve_from_one_attachment` | `KILLED` (`gpu/plan/tests.rs:1076`) |
| MS-48 | Kế hoạch bỏ đích resolve của pass lớp chính | `root_draws_into_the_attachment_and_resolves` | `KILLED` (`gpu/plan/tests.rs:1011`) |
| MS-48 | Kế hoạch bỏ đích resolve của pass lớp chính | `viewports_of_one_size_resolve_from_one_attachment` | `KILLED` (`gpu/plan/tests.rs:1075`) |
| MS-52 | Attachment cấp dưới loại `Viewport` (sai thống kê) | `x4_draws_into_one_attachment_and_matches_off` | `KILLED` (`offscreen/msaa_tests.rs:273`) |
| MS-53 | Attachment giữ cờ `TRANSIENT` của lượt trước: dùng lại ô cũ có cờ khi lượt này không xin cờ | `x4_attachment_is_transient_only_when_it_saves_memory` | `KILLED` (`offscreen/msaa_tests.rs:709`) |
| MS-55 | Lần vẽ lại vì atlas đầy rơi về 1 mẫu | `x4_redraw_after_a_full_atlas_reuses_the_attachment` | `KILLED` (`offscreen/msaa_tests.rs:462`) |
| MS-56 | Lần vẽ đầu (atlas đầy giữa khung, bị bỏ) vẽ 1 mẫu, lần vẽ lại 4 mẫu | `x4_redraw_after_a_full_atlas_reuses_the_attachment` | `KILLED` (`offscreen/msaa_tests.rs:462`) |
| MS-57 | Lần vẽ lại không dùng lại ô vừa rảnh mà tạo attachment mới | `x4_redraw_after_a_full_atlas_reuses_the_attachment` | `KILLED` (`offscreen/msaa_tests.rs:469`) |
| MS-9 | `choose_samples` chỉ tính attachment đầu tiên (quên cỡ của viewport) | `choose_samples_matches_the_model_around_every_threshold` | `KILLED` (`gpu/samples/tests.rs:206`) |
| MS-9 | `choose_samples` chỉ tính attachment đầu tiên (quên cỡ của viewport) | `choose_samples_overflow_falls_back_to_one_sample` | `KILLED` (`gpu/samples/tests.rs:247`) |
| MS-9 | `choose_samples` chỉ tính attachment đầu tiên (quên cỡ của viewport) | `the_budget_counts_each_attachment_size_once` | `KILLED` (`offscreen/msaa_scene_tests.rs:508`) |
| MS-9 | `choose_samples` chỉ tính attachment đầu tiên (quên cỡ của viewport) | `hard_budget_is_never_exceeded_mid_frame` | `KILLED` (`offscreen/msaa_budget_tests.rs:508`) |
| MS-10 | Phép chọn số mẫu đếm cỡ trùng nhiều lần (mỗi viewport một attachment) | `the_budget_counts_each_attachment_size_once` | `KILLED` (`offscreen/msaa_scene_tests.rs:510`) |
| MS-13 | Hạ mẫu không đếm | `a_short_budget_draws_single_sample_and_counts_once` | `KILLED` (`offscreen/msaa_budget_tests.rs:206`) |
| MS-13 | Hạ mẫu không đếm | `wide_format_attachment_respects_the_hard_budget` | `KILLED` (`gpu/format_tests.rs:148`) |
| MS-15 | Hạ mẫu nhưng vẫn tạo attachment | `a_short_budget_draws_single_sample_and_counts_once` | `KILLED` (`offscreen/msaa_budget_tests.rs:207`) |
| MS-15 | Hạ mẫu nhưng vẫn tạo attachment | `wide_format_attachment_respects_the_hard_budget` | `KILLED` (`gpu/format_tests.rs:145`) |
| MS-22 | Nhánh N4 thả `R` | `a_refused_attachment_keeps_the_scene_target_and_other_idle_slots` | `KILLED` (`offscreen/msaa_budget_tests.rs:919`) |
| MS-22 | Nhánh N4 thả `R` | `a_refused_attachment_keeps_the_scene_target` | `KILLED` (`offscreen/msaa_scene_tests.rs:410`) |
| MS-23 | Nhánh N3 không thả `R` | `an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough` | `KILLED` (`offscreen/msaa_budget_tests.rs:899`) |
| MS-23 | Nhánh N3 không thả `R` | `an_attachment_sheds_the_scene_only_when_that_is_enough` | `KILLED` (`offscreen/msaa_scene_tests.rs:385`) |
| MS-58 | Hạ mẫu đếm mỗi lần vẽ: lần vẽ lại vì atlas đầy đếm hai | `a_short_budget_draws_single_sample_and_counts_once` | `KILLED` (`offscreen/msaa_budget_tests.rs:225`) |
| MS-66 | N4 giữ attachment rảnh | `a_refused_attachment_keeps_the_scene_target_and_other_idle_slots` | `KILLED` (`offscreen/msaa_budget_tests.rs:916`) |
| MS-78 | Attachment được cấp dù phép chọn từ chối (b3: không xin chỗ) | `hard_budget_is_never_exceeded_mid_frame` | `KILLED` (`offscreen/msaa_budget_tests.rs:508`) |
| MS-78 | Attachment được cấp dù phép chọn từ chối (b3: không xin chỗ) | `a_short_budget_draws_single_sample_and_counts_once` | `KILLED` (`offscreen/msaa_budget_tests.rs:205`) |
| MS-78 | Attachment được cấp dù phép chọn từ chối (b3: không xin chỗ) | `wide_format_attachment_respects_the_hard_budget` | `KILLED` (`gpu/format_tests.rs:144`) |
| MS-78 | Attachment được cấp dù phép chọn từ chối (b3: không xin chỗ) | `random_frames_with_viewports_and_a_scene_match_off` | `KILLED` (`offscreen/msaa_scene_tests.rs:612`) |
| MS-87 | `release_idle_msaa` luôn duyệt mọi ô, kể cả ở `Off` | `release_idle_msaa_scans_nothing_without_attachments` | `KILLED` (`gpu/targets/tests.rs:1056`) |
| MS-87 | `release_idle_msaa` luôn duyệt mọi ô, kể cả ở `Off` | `idle_viewports_yield_to_a_rect_only_when_msaa_is_requested` | `KILLED` (`offscreen/msaa_budget_tests.rs:398`) |

### Điểm vá của phần mới

#### MS-14: Hạ mẫu đếm mỗi pass thay vì mỗi khung

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());
+        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());
+        self.work.effects_degraded *= children.len() as u64 + 1;
```

#### MS-16: Bộ chọn đường và nội dung `R` đều nhận 1 mẫu (`msaa: false`)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-            samples,
-            caps,
+            samples: samples.min(1),
+            caps,
```

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        let root_samples = plan.root_samples();
+        let root_samples = plan.root_samples().min(1);
```

#### MS-17: Cấp attachment SAU khi chọn đường

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());
-        let decision = if retained {
-            self.choose_path(frame_damage, built.used(), samples)
-        } else {
-            Decision::direct(DirectReason::Disabled)
-        };
+        let decision = if retained {
+            self.choose_path(frame_damage, built.used(), self.samples)
+        } else {
+            Decision::direct(DirectReason::Disabled)
+        };
+        let (attachments, _) = self.msaa_attachments(&children, physical, built.used());
```

#### MS-24: `select` bỏ qua số mẫu của nội dung `R`

Tệp `crates/macon-engine/src/gpu/retained/policy.rs`, thay đúng một lần khớp:

```diff
-        if self.content_samples != input.samples && !reuse_across_samples {
+        if self.content_samples != input.samples && !reuse_across_samples && cfg!(any()) {
```

#### MS-26: Bộ chọn đường nhận số mẫu cấu hình, không phải số mẫu hiệu lực

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-            self.choose_path(frame_damage, built.used(), samples)
+            self.choose_path(frame_damage, built.used(), self.samples)
```

#### MS-90: `select` cho đường P ở lớp chính nhiều mẫu (bỏ điều kiện của I-9)

Tệp `crates/macon-engine/src/gpu/retained/policy.rs`, thay đúng một lần khớp:

```diff
-        if input.samples > 1 || !input.caps.partial {
+        if !input.caps.partial {
```

#### MS-91: Số mẫu hiệu lực của nhánh N4 là số mẫu đã xin

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp:

```diff
-            Self::Single => 1,
+            Self::Single => requested,
```

#### MS-92: Khung ghi `R` không ghi lại số mẫu của nội dung

Tệp `crates/macon-engine/src/gpu/retained/policy.rs`, thay đúng một lần khớp:

```diff
-            self.content_samples = samples;
+            let _ = samples;
```

#### MS-93: Attachment đang dùng không nhường hạn mức khi `R` xin chỗ

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        self.pool.targets.unreserve_msaa();
```

#### MS-94: Cuối khung attachment giữ đặt trước cũ thay vì xin lại sau ô 1 mẫu

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp:

```diff
-        self.unreserve_msaa();
-        self.retire_where(t, |desc| desc.samples == 1);
+        self.retire_where(t, |desc| desc.samples == 1);
```

#### MS-95: Cuối khung attachment xin hạn mức trước ô 1 mẫu

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp:

```diff
-        self.retire_where(t, |desc| desc.samples == 1);
+        self.retire_where(t, |desc| desc.samples > 1);
+        self.retire_where(t, |desc| desc.samples == 1);
```

#### MS-96: `unreserve_msaa` trả cả đặt trước của texture viewport đang dùng

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp:

```diff
-            if slot.desc.samples > 1 && slot.state == (SlotState::InUse { reserved: true }) {
+            if slot.state == (SlotState::InUse { reserved: true }) {
```

#### MS-97: Khử trùng cỡ so từng đôi

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp:

```diff
-    items.sort_unstable();
-    items.dedup();
+    let mut out: Vec<T> = Vec::new();
+    for item in items.drain(..) {
+        if !out.contains(&item) {
+            out.push(item);
+        }
+    }
+    out.sort_unstable();
+    items = out;
```

#### MS-98: Mỗi viewport một attachment riêng dù cùng cỡ

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        let mut attachments = Vec::with_capacity(descs.len());
+        let all = children.iter().map(|child| child.size).chain([physical]);
+        let mut descs: Vec<TargetDesc> = all.map(|size| self.targets.msaa_desc(size)).collect();
+        descs.sort_unstable_by_key(|desc| desc.size);
+        let mut attachments = Vec::with_capacity(descs.len());
```

#### MS-99: Viewport vẽ 1 mẫu trong khung 4 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-                    if let Some(id) = attach(&mut plan, child.size) {
+                    if let Some(id) = None::<TargetId> {
```

#### MS-100: Lớp chính vẽ lên `R` (F) ở 1 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-            PlanPath::Cached => None,
+            PlanPath::Cached | PlanPath::Full => None,
```

#### MS-101: Lỗi kế hoạch ở một viewport hạ cả khung xuống 1 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        let attachments = if child.is_some() { attachments } else { &[] };
+        let attachments: &[MsaaAttachment] = &[];
```

#### MS-102: Tạo texture ứng dụng không thả attachment rảnh (không qua phép nhận chỗ)

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp:

```diff
-        self.admit(Item::AppTexture, 0, Demand { gpu, instance: 0 });
+        let _ = (gpu, Item::AppTexture);
```

#### MS-103: Khi chọn số mẫu, texture viewport đã dựng trong khung không tính vào phần giữ

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-                self.held_outside_pool(),
+                self.held_outside_pool()
+                    .saturating_sub(self.targets.bytes_transient()),
```

#### MS-104: Attachment không được giữ sang khung sau dù còn hạn mức

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp:

```diff
-            self.retire_where(t, |desc| desc.samples > 1);
+            self.retire_where(t, |desc| desc.samples > 1);
+            self.release_idle_msaa(&FramePins::EMPTY);
```

#### MS-105: Nội dung `R` ghi theo số mẫu mà bộ chọn nhận, không theo số mẫu đã encode

Tệp `crates/macon-engine/src/gpu/retained/policy.rs`, thay đúng một lần khớp:

```diff
-            self.content_samples = samples;
+            let _ = samples;
```

Tệp `crates/macon-engine/src/gpu/retained/policy.rs`, thay đúng một lần khớp:

```diff
-        if self.content_samples != input.samples && !reuse_across_samples {
+        let drawn = std::mem::replace(&mut self.content_samples, input.samples);
+        if drawn != input.samples && !reuse_across_samples {
```

### Điểm vá đã đổi của đột biến cũ

Cùng phép đột biến, đặt lại vào mã của b5. MS-10 chuyển sang `draw.rs`, nơi b5 gộp cỡ trùng; MS-22, MS-23, MS-66 giữ điểm vá cũ.

#### MS-46: Kế hoạch lùi vì lỗi ở lớp chính vẫn giữ attachment (3.4: D và 1 mẫu)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        let attachments = if child.is_some() { attachments } else { &[] };
```

#### MS-47: Pass lớp chính lưu attachment (`Store`) thay vì `Discard`

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp:

```diff
-                store: Store::Discard,
-                ..self
+                store: Store::Store,
+                ..self
```

#### MS-48: Kế hoạch bỏ đích resolve của pass lớp chính

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp:

```diff
-                resolve_to: Some(self.target),
+                resolve_to: None,
```

#### MS-52: Attachment cấp dưới loại `Viewport` (sai thống kê)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-                TargetKind::MsaaAttachment,
-                &mut self.frame_pins,
-            ) else {
+                TargetKind::Viewport,
+                &mut self.frame_pins,
+            ) else {
```

#### MS-53: Attachment giữ cờ `TRANSIENT` của lượt trước: dùng lại ô cũ có cờ khi lượt này không xin cờ

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-            .map(|size| self.targets.msaa_desc(size))
+            .map(|size| {
+                let desc = self.targets.msaa_desc(size);
+                let book = self.targets.book();
+                (0..book.slot_count())
+                    .filter_map(|i| book.slot(PoolSlot(i as u32)))
+                    .map(|slot| slot.desc)
+                    .find(|old| {
+                        (old.size, old.samples) == (desc.size, desc.samples)
+                            && old.usage.contains(TargetUsage::TRANSIENT)
+                    })
+                    .unwrap_or(desc)
+            })
```

#### MS-55: Lần vẽ lại vì atlas đầy rơi về 1 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());
+        let (attachments, samples) = if atlas_reset {
+            (Vec::new(), 1)
+        } else {
+            self.msaa_attachments(&children, physical, built.used())
+        };
```

#### MS-56: Lần vẽ đầu (atlas đầy giữa khung, bị bỏ) vẽ 1 mẫu, lần vẽ lại 4 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        if self.samples != MSAA_SAMPLES {
+        if self.samples != MSAA_SAMPLES || self.text.overflowed() {
```

#### MS-57: Lần vẽ lại không dùng lại ô vừa rảnh mà tạo attachment mới

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());
+        if atlas_reset {
+            self.targets.release_idle(&self.frame_pins);
+        }
+        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());
```

#### MS-9: `choose_samples` chỉ tính attachment đầu tiên (quên cỡ của viewport)

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp:

```diff
-    for desc in attachments {
+    for desc in attachments.iter().take(1) {
```

#### MS-10: Phép chọn số mẫu đếm cỡ trùng nhiều lần (mỗi viewport một attachment)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        let samples = self.grant_attachments(&descs, live);
+        let all = children.iter().map(|child| child.size).chain([physical]);
+        let all: u64 = all.map(|size| self.targets.msaa_desc(size).bytes()).sum();
+        let once: u64 = descs.iter().map(TargetDesc::bytes).sum();
+        let samples = self.grant_attachments(&descs, live + all - once);
```

#### MS-13: Hạ mẫu không đếm

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-                self.release_idle_attachments();
-                self.work.effects_degraded = 1;
+                self.release_idle_attachments();
```

#### MS-15: Hạ mẫu nhưng vẫn tạo attachment

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        if samples == 1 {
-            return (Vec::new(), 1);
+        if samples == 1 {
+            for desc in descs {
+                let _ = self.targets.acquire(
+                    &self.core.device,
+                    desc,
+                    TargetKind::MsaaAttachment,
+                    &mut self.frame_pins,
+                );
+            }
+            return (Vec::new(), 1);
```

#### MS-58: Hạ mẫu đếm mỗi lần vẽ: lần vẽ lại vì atlas đầy đếm hai

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        self.work.effects_degraded = 0;
```

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-                self.release_idle_attachments();
-                self.work.effects_degraded = 1;
+                self.release_idle_attachments();
+                self.work.effects_degraded += 1;
```

#### MS-78: Attachment được cấp dù phép chọn từ chối (b3: không xin chỗ)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        let samples = self.grant_attachments(&descs, live);
+        let samples = self.grant_attachments(&descs, live).max(self.samples);
```

#### MS-87: `release_idle_msaa` luôn duyệt mọi ô, kể cả ở `Off`

Tệp `crates/macon-engine/src/gpu/targets/book.rs`, thay đúng một lần khớp:

```diff
-        if self.msaa_slots == 0 {
-            return 0;
+        if self.msaa_slots == 0 && cfg!(any()) {
+            return 0;
```

## b5 fix1: khai báo bị từ chối, ảnh của đường P

**5 đột biến mới, MS-107 đến MS-111**, liền sau số lớn nhất của 6.4 (MS-106, dành cho b6). 6 đột biến cũ chạy lại: MS-46, MS-99, MS-100,
MS-101 vì điểm vá đổi, MS-24, MS-26 vì oracle `four_to_one_samples_redraws_everything` đổi. Một lượt, `b5f1-kit-1`, trên mã của `2a255ae`:

```sh
python3 changes/WP-MSAA-mutations/run.py --only MS-24,MS-26,MS-46,MS-99,MS-100,MS-101,MS-107,MS-108,MS-109,MS-110,MS-111
```

Nền 11/11 `PASS`; phần mới **7/7 cặp `KILLED`**, phần chạy lại 12/12; `KIT_STATUS=0`. Các đột biến khác không chạy lại.

MS-111 chứng minh phép so ảnh mới: bộ chọn vẫn báo P, khung vẫn vẽ `Ok`, chỉ ảnh sai. Bản cũ của test chỉ đọc `render_path` nên không thấy
được (suy ra từ mã test; không chạy bản cũ với MS-111).

`run.py --report` nay in cả lần chạy của mã đã bỏ (`RETIRED`) và của oracle đã bỏ, nên dòng tổng của log cũ khớp số hàng.

### Kết quả phần mới

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-107 | Lỗi khai báo attachment bị nuốt: pass đó vẽ 1 mẫu trong khung 4 mẫu | `a_refused_target_id_draws_the_whole_frame_at_one_sample` | `KILLED` (`offscreen/msaa_scene_tests.rs:584`) |
| MS-107 | Lỗi khai báo attachment bị nuốt: pass đó vẽ 1 mẫu trong khung 4 mẫu | `a_frame_lowered_by_target_ids_stays_at_one_sample` | `KILLED` (`offscreen/msaa_scene_tests.rs:632`) |
| MS-108 | Hạ mẫu vì không khai được target mà không đếm | `a_refused_target_id_draws_the_whole_frame_at_one_sample` | `KILLED` (`offscreen/msaa_scene_tests.rs:585`) |
| MS-108 | Hạ mẫu vì không khai được target mà không đếm | `a_frame_lowered_by_target_ids_stays_at_one_sample` | `KILLED` (`offscreen/msaa_scene_tests.rs:633`) |
| MS-109 | Kế hoạch 4 mẫu không khai được một viewport thì bỏ viewport đó, không hạ mẫu | `a_refused_target_id_draws_the_whole_frame_at_one_sample` | `KILLED` (`offscreen/msaa_scene_tests.rs:584`) |
| MS-110 | Kế hoạch lùi sau `validate` thử lại 4 mẫu dù khung đã hạ mẫu | `a_frame_lowered_by_target_ids_stays_at_one_sample` | `KILLED` (`offscreen/msaa_scene_tests.rs:632`) |
| MS-111 | Đường P không vẽ gì lên `R` (chỉ chép nội dung cũ) dù bộ chọn báo P | `four_to_one_samples_redraws_everything` | `KILLED` (`offscreen/msaa_scene_tests.rs:493`) |

### Chạy lại

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-24 | `select` bỏ qua số mẫu của nội dung `R` | `a_sample_change_never_reuses_the_scene_content` | `KILLED` (`gpu/retained/tests.rs:830`) |
| MS-24 | `select` bỏ qua số mẫu của nội dung `R` | `a_degraded_root_pass_may_take_the_partial_path` | `KILLED` (`gpu/retained/tests.rs:890`) |
| MS-24 | `select` bỏ qua số mẫu của nội dung `R` | `reference_model_matches_on_random_sequences` | `KILLED` (`gpu/retained/tests.rs:1571`) |
| MS-24 | `select` bỏ qua số mẫu của nội dung `R` | `four_to_one_samples_redraws_everything` | `KILLED` (`offscreen/msaa_scene_tests.rs:478`) |
| MS-26 | Bộ chọn đường nhận số mẫu cấu hình, không phải số mẫu hiệu lực | `four_to_one_samples_redraws_everything` | `KILLED` (`offscreen/msaa_scene_tests.rs:492`) |
| MS-46 | Kế hoạch lùi vì lỗi ở lớp chính vẫn giữ attachment (3.4: D và 1 mẫu) | `x4_rejected_root_falls_back_to_one_sample` | `KILLED` (`offscreen/msaa_tests.rs:381`) |
| MS-99 | Viewport vẽ 1 mẫu trong khung 4 mẫu | `same_size_viewports_share_one_attachment` | `KILLED` (`offscreen/msaa_scene_tests.rs:101`) |
| MS-99 | Viewport vẽ 1 mẫu trong khung 4 mẫu | `x4_retained_equals_x4_direct` | `KILLED` (`offscreen/msaa_scene_tests.rs:181`) |
| MS-99 | Viewport vẽ 1 mẫu trong khung 4 mẫu | `x4_keeps_passes_and_submits` | `KILLED` (`offscreen/msaa_tests.rs:354`) |
| MS-100 | Lớp chính vẽ lên `R` (F) ở 1 mẫu | `same_size_viewports_share_one_attachment` | `KILLED` (`offscreen/msaa_scene_tests.rs:101`) |
| MS-100 | Lớp chính vẽ lên `R` (F) ở 1 mẫu | `x4_retained_equals_x4_direct` | `KILLED` (`offscreen/msaa_scene_tests.rs:182`) |
| MS-101 | Lỗi kế hoạch ở một viewport hạ cả khung xuống 1 mẫu | `x4_rejected_viewport_keeps_the_other_passes` | `KILLED` (`offscreen/msaa_tests.rs:427`) |

#### MS-107: Lỗi khai báo attachment bị nuốt: pass đó vẽ 1 mẫu trong khung 4 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-                declared[i] = Some(plan.declare(desc, TargetKind::MsaaAttachment, slot)?);
+                declared[i] = plan.declare(desc, TargetKind::MsaaAttachment, slot).ok();
```

#### MS-108: Hạ mẫu vì không khai được target mà không đếm

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        *attachments = &[];
-        self.work.effects_degraded = 1;
+        *attachments = &[];
```

#### MS-109: Kế hoạch 4 mẫu không khai được một viewport thì bỏ viewport đó, không hạ mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-                Err(_) if !list.is_empty() => {
+                Err(_) if !list.is_empty() && cfg!(any()) => {
```

#### MS-110: Kế hoạch lùi sau `validate` thử lại 4 mẫu dù khung đã hạ mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        *attachments = &[];
-        self.work.effects_degraded = 1;
-        self.frame_plan(children, skipped, path, color, physical, attachments)
+        let _ = attachments;
+        self.work.effects_degraded = 1;
+        self.frame_plan(children, skipped, path, color, physical, &mut &[][..])
```

#### MS-111: Đường P không vẽ gì lên `R` (chỉ chép nội dung cũ) dù bộ chọn báo P

Tệp `crates/macon-engine/src/gpu/plan.rs`, thay đúng một lần khớp:

```diff
-            PlanPath::Partial(region) => self.push(draw(scene, Load::Load, region, reads)),
+            PlanPath::Partial(_) => {}
```

#### MS-46 (điểm vá mới): Kế hoạch lùi vì lỗi ở lớp chính vẫn giữ attachment (3.4: D và 1 mẫu)

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        if child.is_none() {
-            attachments = &[];
-        }
```

#### MS-99 (điểm vá mới): Viewport vẽ 1 mẫu trong khung 4 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-                if let Some(id) = attach(&mut plan, child.size)? {
+                if let Some(id) = None::<TargetId> {
```

#### MS-100 (điểm vá mới): Lớp chính vẽ lên `R` (F) ở 1 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-            PlanPath::Cached => Ok(None),
+            PlanPath::Cached | PlanPath::Full => Ok(None),
```

#### MS-101 (điểm vá mới): Lỗi kế hoạch ở một viewport hạ cả khung xuống 1 mẫu

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp:

```diff
-        if child.is_none() {
-            attachments = &[];
-        }
+        attachments = &[];
```

## b6: API công khai, ảnh ở `X4`

**20 đột biến**: MS-106 (6.4 dành cho b6), MS-19 (bảng 6.4) và **18 mã mới MS-112 đến MS-129**. Oracle đầu tiên ngoài binary `lib`: `tests/offscreen/msaa.rs`,
`tests/api_hygiene.rs`, và cho MS-129 một test của mỗi bộ ảnh nay chạy cả ở `X4`. Assertion của ba oracle golden nằm ở tệp dùng chung `tests/common/golden.rs`
(`HELPER_FILES`: mã test, không có oracle). Ba lượt, mỗi lượt chỉ phần mới:

```sh
python3 changes/WP-MSAA-mutations/run.py --only MS-106,MS-19,MS-112,MS-113,MS-114,MS-115,MS-116,MS-117,MS-118,MS-119,MS-120,MS-121,MS-122,MS-123,MS-124,MS-125,MS-126,MS-127,MS-128   # msaab6-kit-1, mã 7d954c4
python3 changes/WP-MSAA-mutations/run.py --only MS-116,MS-127                  # msaab6-kit-2, sau khi sửa hai test
python3 changes/WP-MSAA-mutations/run.py --only MS-129                         # msaab6-kit-3
```

| Lượt | Nền | Cặp | Ghi chú |
|---|---|---|---|
| `msaab6-kit-1` | 9/9 `PASS` | `KILLED` 24/26, `KIT_STATUS=1` | MS-116 × `effects_degraded_is_public_and_counts_each_frame_once`: `INFRA_ERROR` (test dừng ở `expect`, không phải assertion). MS-127: `BUILD_ERROR` (bị một `assert!` trong khối `const` bắt lúc biên dịch). Cả hai là chỗ yếu của test, không phải đột biến sống |
| `msaab6-kit-2` | 3/3 `PASS` | `KILLED` **3/3**, `KIT_STATUS=0` | sau khi hai test dừng ở assertion lúc chạy; hai đột biến đó chạy lại đủ ba cặp |
| `msaab6-kit-3` | 6/6 `PASS` | `KILLED` **6/6**, `KIT_STATUS=0` | MS-129: test ảnh ở `X4` được viết sau mã, đây là bằng chứng chúng biết đỏ |

Kết quả cuối của mỗi cặp: **32/32 `KILLED`**. Đột biến của b1–b5 không chạy lại (theo phạm vi của b6). Số dòng của `offscreen/msaa.rs` ở các hàng của
lượt 1 là trước khi sửa test (lệch một dòng).

### Kết quả phần mới

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-106 | `effects_degraded` không được cộng vào `Diagnostics` | `effects_degraded_is_public_and_counts_each_frame_once` | `KILLED` (`tests/offscreen/msaa.rs:111`) |
| MS-106 | `effects_degraded` không được cộng vào `Diagnostics` | `diagnostics_count_a_degraded_frame_at_profile_level_off` | `KILLED` (`tests/offscreen/msaa.rs:137`) |
| MS-19 | Không hỗ trợ mà vẫn trả `true` | `unsupported_format_is_a_named_error` | `KILLED` (`gpu/targets/tests.rs:602`) |
| MS-19 | Không hỗ trợ mà vẫn trả `true` | `x4_without_adapter_support_is_unsupported_and_off_still_draws` | `KILLED` (`offscreen/msaa_tests.rs:273`) |
| MS-112 | `FrameStats::effects_degraded` không được nối (luôn 0) | `effects_degraded_is_public_and_counts_each_frame_once` | `KILLED` (`tests/offscreen/msaa.rs:110`) |
| MS-113 | `FrameStats::effects_degraded` là số cộng dồn của `Diagnostics`, không phải của lần thử | `effects_degraded_is_public_and_counts_each_frame_once` | `KILLED` (`tests/offscreen/msaa.rs:110`) |
| MS-114 | `Diagnostics::effects_degraded` chỉ đếm khi profiler bật | `diagnostics_count_a_degraded_frame_at_profile_level_off` | `KILLED` (`tests/offscreen/msaa.rs:137`) |
| MS-115 | Khung hạ mẫu cũng cộng vào `over_budget` | `effects_degraded_is_public_and_counts_each_frame_once` | `KILLED` (`tests/offscreen/msaa.rs:116`) |
| MS-116 | Bộ vẽ offscreen bỏ qua `msaa` của cấu hình | `x4_allocates_one_attachment_per_pass_size_and_off_allocates_none` | `KILLED` (`tests/offscreen/msaa.rs:72`) |
| MS-116 | Bộ vẽ offscreen bỏ qua `msaa` của cấu hình | `effects_degraded_is_public_and_counts_each_frame_once` | `KILLED` (`tests/offscreen/msaa.rs:55`) |
| MS-117 | Headless không truyền `msaa` cho bộ vẽ | `headless_draws_with_the_configured_msaa` | `KILLED` (`tests/offscreen/msaa.rs:185`) |
| MS-117 | Headless không truyền `msaa` cho bộ vẽ | `x4_without_adapter_support_is_unsupported_and_off_still_draws` | `KILLED` (`offscreen/msaa_tests.rs:273`) |
| MS-118 | Tạo bộ vẽ `X4` không hỏi adapter có hỗ trợ không | `x4_without_adapter_support_is_unsupported_and_off_still_draws` | `KILLED` (`offscreen/msaa_tests.rs:273`) |
| MS-119 | Bộ vẽ `Off` cũng đòi adapter có 4 mẫu | `x4_without_adapter_support_is_unsupported_and_off_still_draws` | `KILLED` (`offscreen/msaa_tests.rs:270`) |
| MS-120 | Chỉ đòi `MULTISAMPLE_X4`, không đòi resolve | `unsupported_format_is_a_named_error` | `KILLED` (`gpu/targets/tests.rs:602`) |
| MS-121 | Chỉ đòi resolve, không đòi `MULTISAMPLE_X4` | `unsupported_format_is_a_named_error` | `KILLED` (`gpu/targets/tests.rs:602`) |
| MS-121 | Chỉ đòi resolve, không đòi `MULTISAMPLE_X4` | `x4_without_adapter_support_is_unsupported_and_off_still_draws` | `KILLED` (`offscreen/msaa_tests.rs:273`) |
| MS-122 | `Error::Unsupported` không nêu tên adapter | `unsupported_format_is_a_named_error` | `KILLED` (`gpu/targets/tests.rs:604`) |
| MS-122 | `Error::Unsupported` không nêu tên adapter | `x4_without_adapter_support_is_unsupported_and_off_still_draws` | `KILLED` (`offscreen/msaa_tests.rs:273`) |
| MS-123 | `Error::Unsupported` không nêu định dạng | `unsupported_format_is_a_named_error` | `KILLED` (`gpu/targets/tests.rs:604`) |
| MS-123 | `Error::Unsupported` không nêu định dạng | `x4_without_adapter_support_is_unsupported_and_off_still_draws` | `KILLED` (`offscreen/msaa_tests.rs:273`) |
| MS-124 | `Msaa::default()` là `X4` | `msaa_defaults_to_off` | `KILLED` (`tests/api_hygiene.rs:53`) |
| MS-125 | `OffscreenConfig::new()` bật `X4` | `msaa_defaults_to_off` | `KILLED` (`tests/api_hygiene.rs:54`) |
| MS-126 | `HeadlessConfig::new()` bật `X4` | `msaa_defaults_to_off` | `KILLED` (`tests/api_hygiene.rs:56`) |
| MS-127 | `OffscreenConfig::with_msaa` không đặt gì | `offscreen_config_with_msaa` | `KILLED` (`tests/api_hygiene.rs:64`) |
| MS-128 | `HeadlessConfig::with_msaa` không đặt gì | `headless_config_each_setter_changes_only_its_field` | `KILLED` (`tests/api_hygiene.rs:165`) |
| MS-129 | Pipeline 4 mẫu chỉ ghi 3 trong 4 mẫu | `x4_matches_off_in_every_ab_case` | `KILLED` (`tests/offscreen/rt1_ab.rs:554`) |
| MS-129 | Pipeline 4 mẫu chỉ ghi 3 trong 4 mẫu | `shapes_match_golden_at_1x` | `KILLED` (`tests/common/golden.rs:77`) |
| MS-129 | Pipeline 4 mẫu chỉ ghi 3 trong 4 mẫu | `gradient_rects_match_the_cpu_golden_at_every_scale` | `KILLED` (`tests/offscreen/paint.rs:357`) |
| MS-129 | Pipeline 4 mẫu chỉ ghi 3 trong 4 mẫu | `colour_emoji_matches_golden_at_1x` | `KILLED` (`tests/common/golden.rs:77`) |
| MS-129 | Pipeline 4 mẫu chỉ ghi 3 trong 4 mẫu | `hebrew_matches_golden_at_100_125_150_200_percent` | `KILLED` (`tests/common/golden.rs:77`) |
| MS-129 | Pipeline 4 mẫu chỉ ghi 3 trong 4 mẫu | `x4_scissor_leak_is_only_the_top_row_and_left_column` | `KILLED` (`tests/clip.rs:508`) |

#### MS-106: `effects_degraded` không được cộng vào `Diagnostics`

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp:

```diff
-            .saturating_add(work.effects_degraded);
+            .saturating_add(0);
```

#### MS-19: Không hỗ trợ mà vẫn trả `true`

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp:

```diff
-    flags.contains(Flags::MULTISAMPLE_X4 | Flags::MULTISAMPLE_RESOLVE)
+    let _ = (flags, Flags::MULTISAMPLE_X4);
+    true
```

#### MS-112: `FrameStats::effects_degraded` không được nối (luôn 0)

Tệp `crates/macon-engine/src/profile.rs`, thay đúng một lần khớp:

```diff
-            effects_degraded: pick(work.effects_degraded),
+            effects_degraded: pick(0),
```

#### MS-113: `FrameStats::effects_degraded` là số cộng dồn của `Diagnostics`, không phải của lần thử

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp:

```diff
-            .saturating_add(work.effects_degraded);
+            .saturating_add(work.effects_degraded);
+        work.effects_degraded = diagnostics.effects_degraded;
```

#### MS-114: `Diagnostics::effects_degraded` chỉ đếm khi profiler bật

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp:

```diff
-            .saturating_add(work.effects_degraded);
+            .saturating_add(if self.attempt_level.counts() { work.effects_degraded } else { 0 });
```

#### MS-115: Khung hạ mẫu cũng cộng vào `over_budget`

Tệp `crates/macon-engine/src/gpu/context.rs`, thay đúng một lần khớp:

```diff
-            .saturating_add(work.effects_degraded);
+            .saturating_add(work.effects_degraded);
+        diagnostics.over_budget += work.effects_degraded;
```

#### MS-116: Bộ vẽ offscreen bỏ qua `msaa` của cấu hình

Tệp `crates/macon-engine/src/offscreen.rs`, thay đúng một lần khớp:

```diff
-        gpu.set_samples(config.msaa.samples());
+        gpu.set_samples(Msaa::Off.samples());
```

#### MS-117: Headless không truyền `msaa` cho bộ vẽ

Tệp `crates/macon-engine/src/headless.rs`, thay đúng một lần khớp:

```diff
-                    .with_msaa(self.config.msaa);
+                    .with_msaa(Msaa::Off);
```

#### MS-118: Tạo bộ vẽ `X4` không hỏi adapter có hỗ trợ không

Tệp `crates/macon-engine/src/offscreen.rs`, thay đúng một lần khớp:

```diff
-        if config.msaa != Msaa::Off {
+        if config.msaa != Msaa::Off && cfg!(any()) {
```

#### MS-119: Bộ vẽ `Off` cũng đòi adapter có 4 mẫu

Tệp `crates/macon-engine/src/offscreen.rs`, thay đúng một lần khớp:

```diff
-        if config.msaa != Msaa::Off {
+        if config.msaa != Msaa::Off || cfg!(all()) {
```

#### MS-120: Chỉ đòi `MULTISAMPLE_X4`, không đòi resolve

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp:

```diff
-    flags.contains(Flags::MULTISAMPLE_X4 | Flags::MULTISAMPLE_RESOLVE)
+    flags.contains(Flags::MULTISAMPLE_X4)
```

#### MS-121: Chỉ đòi resolve, không đòi `MULTISAMPLE_X4`

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp:

```diff
-    flags.contains(Flags::MULTISAMPLE_X4 | Flags::MULTISAMPLE_RESOLVE)
+    flags.contains(Flags::MULTISAMPLE_RESOLVE)
```

#### MS-122: `Error::Unsupported` không nêu tên adapter

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp:

```diff
-for target format {format:?} on adapter {adapter:?}"
+for target format {format:?} on adapter {}", adapter.len()
```

#### MS-123: `Error::Unsupported` không nêu định dạng

Tệp `crates/macon-engine/src/gpu/targets.rs`, thay đúng một lần khớp:

```diff
-for target format {format:?} on adapter {adapter:?}"
+for the target format ({} bytes) on adapter {adapter:?}", size_of_val(&format)
```

#### MS-124: `Msaa::default()` là `X4`

Tệp `crates/macon-engine/src/graphics/msaa.rs`, thay đúng một lần khớp:

```diff
-    #[default]
-    Off,
+    Off,
```

Tệp `crates/macon-engine/src/graphics/msaa.rs`, thay đúng một lần khớp:

```diff
-    X4,
-}
+    #[default]
+    X4,
+}
```

#### MS-125: `OffscreenConfig::new()` bật `X4`

Tệp `crates/macon-engine/src/offscreen.rs`, thay đúng một lần khớp:

```diff
-            msaa: Msaa::Off,
+            msaa: Msaa::X4,
```

#### MS-126: `HeadlessConfig::new()` bật `X4`

Tệp `crates/macon-engine/src/headless.rs`, thay đúng một lần khớp:

```diff
-            msaa: Msaa::Off,
+            msaa: Msaa::X4,
```

#### MS-127: `OffscreenConfig::with_msaa` không đặt gì

Tệp `crates/macon-engine/src/offscreen.rs`, thay đúng một lần khớp:

```diff
-        self.msaa = msaa;
+        let _ = msaa;
+        self.msaa = self.msaa;
```

#### MS-128: `HeadlessConfig::with_msaa` không đặt gì

Tệp `crates/macon-engine/src/headless.rs`, thay đúng một lần khớp:

```diff
-        self.msaa = msaa;
+        let _ = msaa;
+        self.msaa = self.msaa;
```

#### MS-129: Pipeline 4 mẫu chỉ ghi 3 trong 4 mẫu

Tệp `crates/macon-engine/src/gpu/pipeline.rs`, thay đúng một lần khớp:

```diff
-        count: samples,
+        count: samples,
+        mask: if samples == 1 { !0 } else { 0b0111 },
```

## b6 fix1: số đo headless, quy tắc của test clip

**4 đột biến mới, MS-130 đến MS-133**, liền sau số lớn nhất đã dùng (MS-129). MS-130 và MS-131 vá mã sản phẩm. MS-132 và MS-133 vá chính quy tắc của
test clip (`tests/clip.rs`, `tests/common/mod.rs`): ở home1 phần `X4` của các test đó bị bỏ qua (scissor lọt) nên không đột biến sản phẩm nào chạm tới quy tắc.

```sh
python3 changes/WP-MSAA-mutations/run.py --only MS-130,MS-131,MS-132,MS-133    # msaab6f1-kit-1
MACON_UPDATE_GOLDEN=1 python3 changes/WP-MSAA-mutations/run.py --only MS-129    # msaab6f1-exp-2: biến không được tới oracle
```

| Lượt | Nền | Cặp | Ghi chú |
|---|---|---|---|
| `msaab6f1-kit-1` | 3/3 `PASS` | `KILLED` **4/4**, `KIT_STATUS=0` | |
| `msaab6f1-kit-1`, với `rt1_ab.rs` cũ của `ae30e99` | 1/1 `PASS` | `SURVIVED` 2/2 | MS-130, MS-131: test cũ đọc `FrameStats::default()` ở khung headless nên không thấy gì |
| `msaab6f1-exp-2` | 6/6 `PASS` | `KILLED` **6/6**, `KIT_STATUS=0` | MS-129 chạy lại sau khi `clip.rs` và `rt1_ab.rs` đổi; 25 tệp golden giữ nguyên SHA-256 |

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-130 | Khung headless thứ 24 (khung cuối của ca hạn mức thiếu) không đủ ngân sách cho attachment | `x4_matches_off_in_every_ab_case` | `KILLED` (`tests/offscreen/rt1_ab.rs:563`) |
| MS-131 | Khung headless ở `X4` báo thừa một pass | `x4_matches_off_in_every_ab_case` | `KILLED` (`tests/offscreen/rt1_ab.rs:574`) |
| MS-132 | Test clip nhận pixel `X4` lệch `Off` hai mã | `an_x4_pixel_is_judged_by_the_off_pixel_of_the_same_adapter` | `KILLED` (`tests/clip.rs:127`) |
| MS-133 | Kết quả dò scissor của adapter đầu tiên dùng cho mọi adapter | `a_probe_result_is_only_used_for_the_adapter_it_ran_on` | `KILLED` (`tests/clip.rs:156`) |

#### MS-130: Khung headless thứ 24 (khung cuối của ca hạn mức thiếu) không đủ ngân sách cho attachment

Tệp `crates/macon-engine/src/headless.rs`, thay đúng một lần khớp:

```diff
-        let list = commands.list.take().unwrap_or_default();
+        let list = commands.list.take().unwrap_or_default();
+        if attempt == 24 {
+            let held = renderer.resource_stats().gpu_bytes_held;
+            renderer.set_budget(ResourceBudget::new(held + 60_000, u64::MAX));
+        }
```

#### MS-131: Khung headless ở `X4` báo thừa một pass

Tệp `crates/macon-engine/src/headless.rs`, thay đúng một lần khớp:

```diff
-        (result.map(Some), work)
+        let extra = u32::from(self.config.msaa != Msaa::Off);
+        let passes = work.passes + extra;
+        (result.map(Some), FrameWork { passes, ..work })
```

#### MS-132: Test clip nhận pixel `X4` lệch `Off` hai mã

Tệp `crates/macon-engine/tests/clip.rs`, thay đúng một lần khớp:

```diff
-    (0..4).all(|c| a[c].abs_diff(b[c]) <= 1)
+    (0..4).all(|c| a[c].abs_diff(b[c]) <= 2)
```

#### MS-133: Kết quả dò scissor của adapter đầu tiên dùng cho mọi adapter

Tệp `crates/macon-engine/tests/common/mod.rs`, thay đúng một lần khớp:

```diff
-        if let Some((_, known)) = self.0.iter().find(|(known, _)| known == id) {
+        if let Some((_, known)) = self.0.iter().find(|(known, _)| known == id || cfg!(all())) {
```

## b7: đường cửa sổ và `PostMultiplied`

**11 đột biến mới:** MS-20 (mã của bảng 6.4, tới bước của nó ở b7) và MS-134 đến MS-143, liền sau số lớn nhất đã dùng (MS-133). Oracle mới ở
`src/gpu/window_msaa_tests.rs` (tệp test riêng, thêm vào `TEST_FILES` và `ORACLE_SOURCES`) và `tests/api_hygiene.rs`. Cửa sổ thật không chạy được ở
home1 (không màn hình): các oracle gọi đúng hàm mà `Renderer` gọi (`window_gpu`, `surface::settle_frame`, `PostMultipliedOutput::staging`/`draw`)
trên adapter phần mềm, với texture đại diện cho bề mặt. Không đột biến nào chạm `platform::run` truyền `WindowConfig::msaa` cho `Renderer::new`:
dòng đó chỉ chạy khi có cửa sổ thật, nên là khoảng trống (xem `changes/WP-MSAA.md` mục 10, b7).

```sh
python3 -m unittest discover -s changes/WP-MSAA-mutations -p "test_*.py"
python3 changes/WP-MSAA-mutations/run.py --only MS-20,MS-134,MS-135,MS-136,MS-137,MS-138,MS-139,MS-140,MS-141,MS-142,MS-143    # msaab7-kit-1
```

| Lượt | Nền | Cặp | Ghi chú |
|---|---|---|---|
| `msaab7-kit-1` (home1, llvmpipe LLVM 15.0.7, ở `b40c356`) | 7/7 `PASS` | `KILLED` **11/11**, `KIT_STATUS=0`, `REMOTE_EXIT=0` | self-test của kit: 27 test qua |

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-20 | Đích trung gian `PostMultiplied` từ chối trước khi thả attachment rảnh | `staging_releases_idle_msaa_before_refusing` | `KILLED` (`window_msaa_tests.rs:380`) |
| MS-134 | Cửa sổ `X4` không hỏi khả năng 4 mẫu của định dạng | `window_x4_asks_the_real_surface_format` | `KILLED` (`window_msaa_tests.rs:164`) |
| MS-135 | Cửa sổ hỏi khả năng của định dạng offscreen thay vì định dạng bề mặt | `window_x4_asks_the_real_surface_format` | `KILLED` (`window_msaa_tests.rs:159`) |
| MS-136 | Cửa sổ không đặt số mẫu của cấu hình | `window_x4_asks_the_real_surface_format` | `KILLED` (`window_msaa_tests.rs:159`) |
| MS-137 | Đường cửa sổ không gọi `finish_attachments` sau error scope | `a_failed_window_frame_releases_its_new_attachment` | `KILLED` (`window_msaa_tests.rs:199`) |
| MS-138 | Đích trung gian thả mọi ô rảnh (cả texture viewport), không chỉ attachment | `staging_releases_idle_msaa_before_refusing` | `KILLED` (`window_msaa_tests.rs:379`) |
| MS-139 | Đích trung gian thả attachment rảnh rồi vẫn từ chối | `staging_releases_idle_msaa_before_refusing` | `KILLED` (`window_msaa_tests.rs:379`) |
| MS-140 | Byte mỗi pixel của đích trung gian lùi về 4 khi định dạng không có số byte | `staging_format_without_a_byte_size_is_a_named_error` | `KILLED` (`window_msaa_tests.rs:71`) |
| MS-141 | Bề mặt `PostMultiplied` ở `X4` vẽ thẳng lên bề mặt, bỏ qua đích trung gian | `post_multiplied_x4_matches_off` | `KILLED` (`window_msaa_tests.rs:313`) |
| MS-142 | `WindowConfig::with_msaa` không đổi trường | `window_config_with_msaa` | `KILLED` (`tests/api_hygiene.rs:191`) |
| MS-143 | `WindowConfig` mặc định `X4` | `msaa_defaults_to_off` | `KILLED` (`tests/api_hygiene.rs:57`) |

Ghi chú. MS-138 đỏ ở ca "thiếu 1 byte": thả cả texture viewport rảnh (256 B) làm đích trung gian vừa, tức `X4` không bị từ chối ở chỗ `Off` bị
từ chối; luật giữ ô rảnh khác nguyên như `Off` là để không đổi hành vi `Off` (I-1). MS-139 đỏ ở ca "vừa đúng trần". MS-141 là đột biến
duy nhất của oracle ảnh `post_multiplied_x4_matches_off`: mã cũ (trước b7) vẽ `X4` vào đích trung gian đúng như mã mới khi số mẫu được đặt thẳng,
nên test đó xanh ở lượt đỏ-trước; đột biến này chứng minh nó biết đỏ.

#### MS-20: Đích trung gian `PostMultiplied` từ chối trước khi thả attachment rảnh

Tệp `crates/macon-engine/src/gpu/unpremultiply.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if over(gpu) && (gpu.release_idle_attachments() == 0 || over(gpu)) {
+        if over(gpu) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::window_msaa_tests::staging_releases_idle_msaa_before_refusing --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::window_msaa_tests::staging_releases_idle_msaa_before_refusing' (4111661) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:380:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1058 filtered out; finished in 0.36s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::window_msaa_tests::staging_releases_idle_msaa_before_refusing' (4111661) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:380:9:
  test=staging_releases_idle_msaa_before_refusing msaa=X4 ca=thiếu 1 byte: attachment rảnh phải được thả: [TargetDesc { size: (8, 8), format: Output { bytes_per_pixel: 4 }, samples: 4, usage: TargetUsage(1) }, TargetDesc { size: (128, 96), format: Output { bytes_per_pixel: 4 }, samples: 4, usage: TargetUsage(1) }]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::window_msaa_tests::staging_releases_idle_msaa_before_refusing ... FAILED
  ```

#### MS-134: Cửa sổ `X4` không hỏi khả năng 4 mẫu của định dạng

Tệp `crates/macon-engine/src/gpu/surface.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    if msaa != Msaa::Off {
+    if msaa != Msaa::Off && cfg!(any()) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::window_msaa_tests::window_x4_asks_the_real_surface_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::window_msaa_tests::window_x4_asks_the_real_surface_format' (4111919) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:164:28:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1058 filtered out; finished in 0.20s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::window_msaa_tests::window_x4_asks_the_real_surface_format' (4111919) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:164:28:
  test=window_x4_asks_the_real_surface_format ca=chính định dạng của bề mặt không có 4 mẫu msaa=X4: được Ok((Bgra8UnormSrgb, 4, false)), kỳ vọng Error::Unsupported nêu Bgra8UnormSrgb và adapter "llvmpipe (LLVM 15.0.7, 256 bits)"
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::window_msaa_tests::window_x4_asks_the_real_surface_format ... FAILED
  ```

#### MS-135: Cửa sổ hỏi khả năng của định dạng offscreen thay vì định dạng bề mặt

Tệp `crates/macon-engine/src/gpu/surface.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            surface_features(adapter, format),
+            surface_features(adapter, wgpu::TextureFormat::Rgba8UnormSrgb),
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::window_msaa_tests::window_x4_asks_the_real_surface_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::window_msaa_tests::window_x4_asks_the_real_surface_format' (4112143) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:159:25:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1058 filtered out; finished in 0.04s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::window_msaa_tests::window_x4_asks_the_real_surface_format' (4112143) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:159:25:
  assertion `left == right` failed: test=window_x4_asks_the_real_surface_format ca=bề mặt sRGB, định dạng offscreen không có 4 mẫu msaa=X4
    left: Err("not supported by the GPU adapter: 4x MSAA with resolve for target format Bgra8UnormSrgb on adapter \"llvmpipe (LLVM 15.0.7, 256 bits)\"")
   right: Ok((Bgra8UnormSrgb, 4, false))
  ```

#### MS-136: Cửa sổ không đặt số mẫu của cấu hình

Tệp `crates/macon-engine/src/gpu/surface.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    gpu.set_samples(msaa.samples());
+    gpu.set_samples(Msaa::Off.samples());
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::window_msaa_tests::window_x4_asks_the_real_surface_format --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::window_msaa_tests::window_x4_asks_the_real_surface_format' (4112342) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:159:25:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1058 filtered out; finished in 0.09s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::window_msaa_tests::window_x4_asks_the_real_surface_format' (4112342) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:159:25:
  assertion `left == right` failed: test=window_x4_asks_the_real_surface_format ca=bề mặt sRGB, định dạng offscreen không có 4 mẫu msaa=X4
    left: Ok((Bgra8UnormSrgb, 1, false))
   right: Ok((Bgra8UnormSrgb, 4, false))
  ```

#### MS-137: Đường cửa sổ không gọi `finish_attachments` sau error scope

Tệp `crates/macon-engine/src/gpu/surface.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    gpu.finish_attachments(scope_failed);
+
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::window_msaa_tests::a_failed_window_frame_releases_its_new_attachment --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::window_msaa_tests::a_failed_window_frame_releases_its_new_attachment' (4112566) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:199:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1058 filtered out; finished in 0.30s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::window_msaa_tests::a_failed_window_frame_releases_its_new_attachment' (4112566) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:199:5:
  attachment tạo trong khung lỗi phải được thả: [TargetDesc { size: (128, 96), format: Output { bytes_per_pixel: 4 }, samples: 4, usage: TargetUsage(1) }]
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::window_msaa_tests::a_failed_window_frame_releases_its_new_attachment ... FAILED
  ```

#### MS-138: Đích trung gian thả mọi ô rảnh (cả texture viewport), không chỉ attachment

Tệp `crates/macon-engine/src/gpu/unpremultiply.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if over(gpu) && (gpu.release_idle_attachments() == 0 || over(gpu)) {
+        if over(gpu) && ({ gpu.release_idle_viewports(); over(gpu) }) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::window_msaa_tests::staging_releases_idle_msaa_before_refusing --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::window_msaa_tests::staging_releases_idle_msaa_before_refusing' (4112824) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:379:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1058 filtered out; finished in 0.30s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::window_msaa_tests::staging_releases_idle_msaa_before_refusing' (4112824) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:379:9:
  assertion `left == right` failed: test=staging_releases_idle_msaa_before_refusing msaa=X4 ca=thiếu 1 byte: đích trung gian
    left: true
   right: false
  ```

#### MS-139: Đích trung gian thả attachment rảnh rồi vẫn từ chối

Tệp `crates/macon-engine/src/gpu/unpremultiply.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        if over(gpu) && (gpu.release_idle_attachments() == 0 || over(gpu)) {
+        if over(gpu) && (gpu.release_idle_attachments() < u64::MAX || over(gpu)) {
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::window_msaa_tests::staging_releases_idle_msaa_before_refusing --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::window_msaa_tests::staging_releases_idle_msaa_before_refusing' (4113051) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:379:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1058 filtered out; finished in 0.39s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::window_msaa_tests::staging_releases_idle_msaa_before_refusing' (4113051) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:379:9:
  assertion `left == right` failed: test=staging_releases_idle_msaa_before_refusing msaa=X4 ca=vừa đúng trần: đích trung gian
    left: false
   right: true
  ```

#### MS-140: Byte mỗi pixel của đích trung gian lùi về 4 khi định dạng không có số byte

Tệp `crates/macon-engine/src/gpu/unpremultiply.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    Ok(output_format(format)?.bytes_per_pixel())
+    Ok(output_format(format).map_or(4, |f| f.bytes_per_pixel()))
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::window_msaa_tests::staging_format_without_a_byte_size_is_a_named_error --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::window_msaa_tests::staging_format_without_a_byte_size_is_a_named_error' (4113329) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:71:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1058 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::window_msaa_tests::staging_format_without_a_byte_size_is_a_named_error' (4113329) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:71:9:
  test=staging_format_without_a_byte_size_is_a_named_error định dạng Depth24PlusStencil8: được Ok(4), kỳ vọng Error::Surface nêu tên định dạng
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::window_msaa_tests::staging_format_without_a_byte_size_is_a_named_error ... FAILED
  ```

#### MS-141: Bề mặt `PostMultiplied` ở `X4` vẽ thẳng lên bề mặt, bỏ qua đích trung gian

Tệp `crates/macon-engine/src/gpu/unpremultiply.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        let overflowed = gpu.draw(&staging, color, list, text_system, scale, physical);
+        let into = if gpu.samples == 4 { target } else { &staging };
+        let overflowed = gpu.draw(into, color, list, text_system, scale, physical);
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::window_msaa_tests::post_multiplied_x4_matches_off --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::window_msaa_tests::post_multiplied_x4_matches_off' (4113474) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:313:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1058 filtered out; finished in 0.40s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::window_msaa_tests::post_multiplied_x4_matches_off' (4113474) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:313:13:
  test=post_multiplied_x4_matches_off msaa=X4 scale=1 pixel=(0, 0): Off [255, 129, 0, 102], X4 [0, 0, 0, 0]: X4 phải giống Off hoặc lệch tối đa một mã ở texel nhân trước của đích trung gian (6.3, nền trong suốt)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::window_msaa_tests::post_multiplied_x4_matches_off ... FAILED
  ```

#### MS-142: `WindowConfig::with_msaa` không đổi trường

Tệp `crates/macon-engine/src/runtime/event.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        self.msaa = msaa;
+        let _ = msaa;
```

- `cargo test -p macon-engine --locked --test api_hygiene -- --exact window_config_with_msaa --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'window_config_with_msaa' (4113637) panicked at crates/macon-engine/tests/api_hygiene.rs:191:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 15 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --test api_hygiene`
  thread 'window_config_with_msaa' (4113637) panicked at crates/macon-engine/tests/api_hygiene.rs:191:5:
  assertion `left == right` failed
    left: Off
   right: X4
  ```

#### MS-143: `WindowConfig` mặc định `X4`

Tệp `crates/macon-engine/src/runtime/event.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            msaa: Msaa::Off,
+            msaa: Msaa::X4,
```

- `cargo test -p macon-engine --locked --test api_hygiene -- --exact msaa_defaults_to_off --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'msaa_defaults_to_off' (4113739) panicked at crates/macon-engine/tests/api_hygiene.rs:57:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 15 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --test api_hygiene`
  thread 'msaa_defaults_to_off' (4113739) panicked at crates/macon-engine/tests/api_hygiene.rs:57:5:
  assertion `left == right` failed
    left: X4
   right: Off
  ```

Dòng kết luận của lượt: `KIT_STATUS=0`.

## b7 fix1: điểm nối `platform` → `Renderer::new`

Codex b7 vòng 1: test vẫn xanh nếu `platform/mod.rs` truyền `Msaa::Off` thay cho `self.config.msaa` khi tạo `Renderer`, vì dòng đó chỉ chạy khi có
cửa sổ thật. Oracle mới `platform_passes_the_window_msaa_to_the_renderer` (`src/gpu/window_msaa_tests.rs`, CPU) quét phần mã không test của
`platform/mod.rs` (`gpu::non_test_lines`, bỏ comment): đúng một lời gọi `Renderer::new`, ba đối số, đối số cuối là `self.config.msaa`, và `Runner`
giữ `config` mà `run` nhận. **1 đột biến mới:** MS-144, liền sau MS-143. Cũng chạy lại MS-134, MS-135, MS-136 vì oracle của chúng
(`window_x4_asks_the_real_surface_format`) đổi: nhánh lỗi nay khớp thẳng `Error::Unsupported(message)`, nhánh đúng so bằng `matches!`.

```sh
python3 changes/WP-MSAA-mutations/run.py --only MS-134,MS-135,MS-136,MS-144    # msaab7f1-check-1
```

| Lượt | Nền | Cặp | Ghi chú |
|---|---|---|---|
| `msaab7f1-check-1` (home1, llvmpipe LLVM 15.0.7, cây làm việc bằng nội dung `16f65e4`) | 2/2 `PASS` | `KILLED` **4/4**, `KIT_STATUS=0`, `REMOTE_EXIT=0` | cùng lượt: fmt, clippy `-D warnings`, 6 test `window_msaa_tests` qua; self-test của kit (Windows): 27 test, 2 bỏ qua (chỉ chạy trên POSIX) |

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-134 | Cửa sổ `X4` không hỏi khả năng 4 mẫu của định dạng | `window_x4_asks_the_real_surface_format` | `KILLED` (`window_msaa_tests.rs:233`, nhánh `Error::Unsupported`) |
| MS-135 | Cửa sổ hỏi khả năng của định dạng offscreen thay vì định dạng bề mặt | `window_x4_asks_the_real_surface_format` | `KILLED` (`window_msaa_tests.rs:229`) |
| MS-136 | Cửa sổ không đặt số mẫu của cấu hình | `window_x4_asks_the_real_surface_format` | `KILLED` (`window_msaa_tests.rs:229`) |
| MS-144 | `platform` tạo bộ vẽ cửa sổ bằng `Msaa::Off` thay vì `WindowConfig::msaa` | `platform_passes_the_window_msaa_to_the_renderer` | `KILLED` (`window_msaa_tests.rs:136`) |

Ghi chú. Oracle này đọc NGUỒN, không chạy `platform::run`: nó bắt việc đổi đối số ở điểm gọi (MS-144) và việc `Runner` không giữ `config`, không bắt
một `WindowConfig` bị đổi ở nơi khác trước khi tới đó, và không thay cho việc xem tay một cửa sổ thật (nợ #116, `changes/WP-MSAA.md` mục 10).

#### MS-144: `platform` tạo bộ vẽ cửa sổ bằng `Msaa::Off` thay vì `WindowConfig::msaa`

Tệp `crates/macon-engine/src/platform/mod.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            Renderer::new(window.clone(), (size.width, size.height), self.config.msaa)?;
+            Renderer::new(window.clone(), (size.width, size.height), crate::graphics::msaa::Msaa::Off)?;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::window_msaa_tests::platform_passes_the_window_msaa_to_the_renderer --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::window_msaa_tests::platform_passes_the_window_msaa_to_the_renderer' (69642) panicked at crates/macon-engine/src/gpu/window_msaa_tests.rs:136:5:
  assertion `left == right` failed: test=platform_passes_the_window_msaa_to_the_renderer tệp=platform/mod.rs: số mẫu của bộ vẽ cửa sổ phải là `WindowConfig::msaa` của cấu hình, được ["window.clone()", "(size.width,size.height)", "crate::graphics::msaa::Msaa::Off"]
    left: "crate::graphics::msaa::Msaa::Off"
   right: "self.config.msaa"
  ```

Thông điệp đỏ của ba đột biến chạy lại (dòng `test=` của log):

- MS-134: `ca=chính định dạng của bề mặt không có 4 mẫu msaa=X4: được Ok((Bgra8UnormSrgb, 4, false)), kỳ vọng Error::Unsupported nêu Bgra8UnormSrgb và adapter "llvmpipe (LLVM 15.0.7, 256 bits)"`
- MS-135: `ca=bề mặt sRGB, định dạng offscreen không có 4 mẫu msaa=X4: được Err(Unsupported("4x MSAA with resolve for target format Bgra8UnormSrgb on adapter \"llvmpipe (LLVM 15.0.7, 256 bits)\"")), kỳ vọng Ok((Bgra8UnormSrgb, 4, false))`
- MS-136: `ca=bề mặt sRGB, định dạng offscreen không có 4 mẫu msaa=X4: được Ok((Bgra8UnormSrgb, 1, false)), kỳ vọng Ok((Bgra8UnormSrgb, 4, false))`

Dòng kết luận của lượt: `KIT_STATUS=0`.

## b8: bộ ngẫu nhiên GPU và tham chiếu cạnh

b8 thêm sáu oracle: bộ ngẫu nhiên `offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code` (GPU, 2.000 ca `Off` so `X4`,
`src/offscreen/msaa_random_tests.rs`), ba test CPU của tham chiếu cạnh (`graphics::golden_cpu::resolve_levels_are_the_linear_mean_encoded`,
`sample_masks_follow_the_standard_positions`, `half_planes_and_edge_images_are_exact`) và hai test của `gpu::msaa_probe_tests`
(`probe_constants_match_the_cpu_reference`, CPU; `edges_match_the_cpu_reference_at_four_samples`, GPU). Ba tệp đó vào `TEST_FILES`/`ORACLE_SOURCES`
(cả tệp là mã test: `golden_cpu` và `msaa_probe_tests` sau `#[cfg(test)]` ở `mod.rs`); `tests/common/scissor_probe.rs` (nạp bằng `#[path]`) vẫn không phải
mã test của kit. **10 đột biến mới:** MS-145 đến MS-154, liền sau MS-144, mỗi id một phép mới. MS-152, MS-153 vá chính bộ ngẫu nhiên (vùng trừ của
adapter lọt scissor) nên chỉ đỏ được trên adapter lọt (home1); trên WARP, lavapipe sạch, chúng sống.

```sh
python3 changes/WP-MSAA-mutations/run.py --only MS-145,MS-146,MS-147,MS-148,MS-149,MS-150,MS-151,MS-152,MS-153,MS-154    # eng-msaa-b8-kit3
```

| Lượt | Nền | Cặp | Ghi chú |
|---|---|---|---|
| `eng-msaa-b8-kit1` (home1, llvmpipe LLVM 15.0.7, cây làm việc trước khi siết khẳng định `R`) | 6/6 `PASS` | `KILLED` 11/13, **`SURVIVED` 2** (MS-146, MS-147), `KIT_STATUS=1` | bộ ngẫu nhiên khi đó chỉ so số byte của `R` sau khung |
| `eng-msaa-b8-kit2` (home1, cây làm việc sau khi siết) | 1/1 `PASS` | `KILLED` 2/2 (MS-146, MS-147), `KIT_STATUS=0` | khẳng định mới đỏ ở dòng 747 |
| `eng-msaa-b8-kit3` (home1, cây của `55bf1fe`) | 6/6 `PASS` | `KILLED` **13/13**, `KIT_STATUS=0`, `REMOTE_EXIT=0` | lượt ghi trong bảng dưới |

Lượt thêm `eng-msaa-b8-kit4` (home1, cây làm việc có nội dung của `508d4c7`): MS-11, MS-22, MS-23 (6.4) nay dự đoán thêm bộ ngẫu nhiên, để chứng minh ba khẳng
định của nó biết đỏ. `--only MS-11,MS-22,MS-23`: nền 6/6 `PASS`, **8/8 `KILLED`**, `KIT_STATUS=0`, `REMOTE_EXIT=0`. Ở bộ ngẫu nhiên:

- MS-11 (attachment rảnh không được thả khi dựng hình): `msaa_random_tests.rs:691`, khẳng định I-6, ca 117 (`R` tắt, `ShortForAttachments`, 4
  viewport): `X4` bỏ [2, 2, 0, 0, 0, 1], `Off` bỏ [0, 0, 0, 0, 0, 0] (tổng, hình, viewport, glyph, chữ, gradient lùi);
- MS-22 (N4 thả `R`): `msaa_random_tests.rs:794`, ca 1006 (`SceneShort`): `R` cấp lại, `created` 3 thay vì 2;
- MS-23 (N3 không thả `R`): `msaa_random_tests.rs:676`, ca 1002 (`SceneExact`): nhật ký nhận chỗ `over` = 1 (I-5).

Oracle cũ của ba đột biến vẫn `KILLED` như các lượt trước (`msaa_budget_tests.rs:72`, `:921`, `:901`; `msaa_scene_tests.rs:410`, `:385`).

Ghi chú về kit1. MS-146 (N2 thả `R`) và MS-147 (không thả ô rảnh khi `R` sống) sống vì `R` bị thả giữa khung rồi `choose_path` cấp lại cùng cỡ: số byte
của `R` sau khung không đổi. Khẳng định "trần ≥ đủ + `R` ⇒ `R` giữ" nay so cả `counters().created` (số lần cấp) và đòi trạng thái khác `Absent`; kit2
đỏ đúng chỗ đó (MS-146: ca 1168, `created` 36 thay vì 35; MS-147: ca 1351, 77 thay vì 76). Lượt nền vẫn `PASS` với khẳng định đã siết.

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-145 | Nhánh N3 (`ReleaseIdleAndScene`) vẽ 1 mẫu | `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_random_tests.rs:728`, `effects_degraded` (0, 0) thay vì (1, 1), ca 1002 `SceneExact`) |
| MS-146 | Nhánh N2 cũng thả `R` | `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_random_tests.rs:747`, `R` cấp lại) |
| MS-147 | Phép nhận chỗ khi `R` sống không thả ô rảnh nào | `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_random_tests.rs:747`, `R` cấp lại) |
| MS-148 | Hạ mẫu chỉ đếm khi khung có attachment của viewport | `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_random_tests.rs:728`, ca 10) |
| MS-149 | Tham chiếu CPU đặt mẫu 0 ở (2, 6) thay vì (6, 2) | `sample_masks_follow_the_standard_positions`; `edges_match_the_cpu_reference_at_four_samples` | `KILLED` (`golden_cpu.rs:675`); `KILLED` (`msaa_probe_tests.rs:527`, vị trí đo khác bảng của tham chiếu) |
| MS-150 | Tham chiếu CPU resolve sRGB bằng trung bình trên mã | `resolve_levels_are_the_linear_mean_encoded`; `half_planes_and_edge_images_are_exact`; `probe_constants_match_the_cpu_reference` | `KILLED` (`golden_cpu.rs:642`); `KILLED` (`golden_cpu.rs:695`); `KILLED` (`msaa_probe_tests.rs:364`) |
| MS-151 | Tham chiếu CPU đo vị trí mẫu theo 1/8 pixel | `edges_match_the_cpu_reference_at_four_samples` | `KILLED` (`msaa_probe_tests.rs:505`, pixel (17, 0) GPU 0, tham chiếu 137) |
| MS-152 | Bộ ngẫu nhiên không trừ pixel nào trên adapter lọt scissor | `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_random_tests.rs:446`, ca 4, pixel (32, 58)) |
| MS-153 | Vùng trừ dời xuống một hàng | `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_random_tests.rs:446`, ca 33, pixel (97, 26)) |
| MS-154 | Tham chiếu CPU coi mẫu nằm đúng trên cạnh là được phủ | `sample_masks_follow_the_standard_positions` | `KILLED` (`golden_cpu.rs:681`) |

#### MS-145: Nhánh N3 (`ReleaseIdleAndScene`) vẽ 1 mẫu

Tệp `crates/macon-engine/src/gpu/samples.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            Self::Keep | Self::ReleaseIdle | Self::ReleaseIdleAndScene => requested,
+            Self::ReleaseIdleAndScene => 1,
+            Self::Keep | Self::ReleaseIdle => requested,
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (218630) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:728:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 26.31s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (218630) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:728:17:
  assertion `left == right` failed: test=offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code msaa=X4 seed=0x5eed0b084a4a2000 case=1002 R=true scale=1.5 area=96x64 physical=(144, 96) background=Color { r: 0.12, g: 0.14, b: 0.18, a: 1.0 } budget=SceneExact max=4712576 base=4491392 attachments=221184 viewports=3 clips=2: effects_degraded (khung, cộng dồn) với số mẫu [1, 1, 1, 1]
    left: (0, 0)
   right: (1, 1)
  ```

#### MS-146: Nhánh N2 cũng thả `R`

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            SampleChoice::ReleaseIdle => self.release_idle_viewports(),
+            SampleChoice::ReleaseIdle => {
+                self.release_idle_viewports();
+                self.scene_hold().shed_scene();
+            }
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (219378) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:747:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 28.58s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (219378) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:747:17:
  assertion `left == right` failed: test=offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code msaa=X4 seed=0x5eed0b084a4a2000 case=1168 R=true scale=1.25 area=80x80 physical=(100, 100) background=Color { r: 0.12, g: 0.14, b: 0.18, a: 1.0 } budget=Enough max=4496672 base=4289472 attachments=167200 viewports=1 clips=4: trần >= đủ + R: N1/N2 phải giữ R (byte, số lần cấp), ô rảnh trước khung 900
    left: (40000, 36)
   right: (40000, 35)
  ```

#### MS-147: Phép nhận chỗ khi `R` sống không thả ô rảnh nào (bỏ I-6 của `X4`; ở `Off` vốn là 0)

Tệp `crates/macon-engine/src/gpu/retained.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        targets.release_next_idle(self.samples, pins)
+        let _ = (targets, pins);
+        0
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (221458) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:747:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 32.41s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (221458) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:747:17:
  assertion `left == right` failed: test=offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code msaa=X4 seed=0x5eed0b084a4a2000 case=1351 R=true scale=1.5 area=64x48 physical=(96, 72) background=Color { r: 0.88322216, g: 0.48415744, b: 0.6573442, a: 0.8518419 } budget=Enough max=4405072 base=4261648 attachments=115776 viewports=1 clips=3: trần >= đủ + R: N1/N2 phải giữ R (byte, số lần cấp), ô rảnh trước khung 118512
    left: (27648, 77)
   right: (27648, 76)
  ```

#### MS-148: Hạ mẫu chỉ đếm khi khung có attachment của viewport

Tệp `crates/macon-engine/src/gpu/draw.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-                self.release_idle_attachments();
-                self.work.effects_degraded = 1;
+                self.release_idle_attachments();
+                self.work.effects_degraded = u64::from(attachments.len() > 1);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (223051) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:728:17:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 1.56s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (223051) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:728:17:
  assertion `left == right` failed: test=offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code msaa=X4 seed=0x5eed0b084a4a2000 case=10 R=false scale=2 area=64x48 physical=(128, 96) background=Color { r: 0.12, g: 0.14, b: 0.18, a: 1.0 } budget=ShortForFrame max=4294643 base=4295736 attachments=206848 viewports=1 clips=1: effects_degraded (khung, cộng dồn) với số mẫu [1]
    left: (0, 2)
   right: (1, 3)
  ```

#### MS-149: Tham chiếu CPU đặt mẫu 0 ở (2, 6) thay vì (6, 2)

Tệp `crates/macon-engine/src/graphics/golden_cpu.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-[(6, 2), (14, 6), (2, 10), (10, 14)];
+[(2, 6), (14, 6), (2, 10), (10, 14)];
```

- `cargo test -p macon-engine --locked --lib -- --exact graphics::golden_cpu::sample_masks_follow_the_standard_positions --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'graphics::golden_cpu::sample_masks_follow_the_standard_positions' (223430) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:675:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::golden_cpu::sample_masks_follow_the_standard_positions' (223430) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:675:5:
  assertion `left == right` failed
    left: Some(5)
   right: Some(4)
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::msaa_probe_tests::edges_match_the_cpu_reference_at_four_samples --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::msaa_probe_tests::edges_match_the_cpu_reference_at_four_samples' (223443) panicked at crates/macon-engine/src/gpu/msaa_probe_tests.rs:527:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 0.19s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::msaa_probe_tests::edges_match_the_cpu_reference_at_four_samples' (223443) panicked at crates/macon-engine/src/gpu/msaa_probe_tests.rs:527:9:
  assertion `left == right` failed: adapter="llvmpipe (LLVM 15.0.7, 256 bits)" backend=Vulkan type=Cpu driver="llvmpipe Mesa 23.2.1-1ubuntu3.1~22.04.4 (LLVM 15.0.7)": vị trí 4 mẫu khác bảng chuẩn của tham chiếu CPU
    left: [(6, 2), (14, 6), (2, 10), (10, 14)]
   right: [(2, 6), (14, 6), (2, 10), (10, 14)]
  ```

#### MS-150: Tham chiếu CPU resolve sRGB bằng trung bình trên mã

Tệp `crates/macon-engine/src/graphics/golden_cpu.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            encoded * 255.0
+            mean * 255.0
```

- `cargo test -p macon-engine --locked --lib -- --exact graphics::golden_cpu::resolve_levels_are_the_linear_mean_encoded --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'graphics::golden_cpu::resolve_levels_are_the_linear_mean_encoded' (223666) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:642:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::golden_cpu::resolve_levels_are_the_linear_mean_encoded' (223666) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:642:5:
  assertion `left == right` failed
    left: [64, 128, 191, 255]
   right: [137, 188, 225, 255]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact graphics::golden_cpu::half_planes_and_edge_images_are_exact --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'graphics::golden_cpu::half_planes_and_edge_images_are_exact' (223679) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:695:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::golden_cpu::half_planes_and_edge_images_are_exact' (223679) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:695:5:
  assertion `left == right` failed
    left: Some([(128, 2), (0, 0)])
   right: Some([(188, 2), (0, 0)])
  ```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::msaa_probe_tests::probe_constants_match_the_cpu_reference --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::msaa_probe_tests::probe_constants_match_the_cpu_reference' (223692) panicked at crates/macon-engine/src/gpu/msaa_probe_tests.rs:364:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::msaa_probe_tests::probe_constants_match_the_cpu_reference' (223692) panicked at crates/macon-engine/src/gpu/msaa_probe_tests.rs:364:13:
  SRGB_RESOLVE[0] = 137, tham chiếu CPU 64 (1 mẫu, Srgb)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::msaa_probe_tests::probe_constants_match_the_cpu_reference ... FAILED
  ```

#### MS-151: Tham chiếu CPU đo vị trí mẫu theo 1/8 pixel

Tệp `crates/macon-engine/src/graphics/golden_cpu.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-pub(crate) const SAMPLE_UNIT: i64 = 16;
+pub(crate) const SAMPLE_UNIT: i64 = 8;
```

- `cargo test -p macon-engine --locked --lib -- --exact gpu::msaa_probe_tests::edges_match_the_cpu_reference_at_four_samples --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'gpu::msaa_probe_tests::edges_match_the_cpu_reference_at_four_samples' (223914) panicked at crates/macon-engine/src/gpu/msaa_probe_tests.rs:505:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 0.14s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'gpu::msaa_probe_tests::edges_match_the_cpu_reference_at_four_samples' (223914) panicked at crates/macon-engine/src/gpu/msaa_probe_tests.rs:505:9:
  adapter="llvmpipe (LLVM 15.0.7, 256 bits)" backend=Vulkan type=Cpu driver="llvmpipe Mesa 23.2.1-1ubuntu3.1~22.04.4 (LLVM 15.0.7)" Rgba8UnormSrgb seed=0x5eed0b08ed6e0001 nửa mặt phẳng 0 [[0, 0], [133, 0], [256, 228], [256, 256], [0, 256]]: pixel (17, 0) = [0, 0, 0, 255], tham chiếu CPU 137 (1/4 mẫu) ± 1
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test gpu::msaa_probe_tests::edges_match_the_cpu_reference_at_four_samples ... FAILED
  ```

#### MS-152: Bộ ngẫu nhiên không trừ pixel nào trên adapter lọt scissor

Tệp `crates/macon-engine/src/offscreen/msaa_random_tests.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            mark(x, y0 - 1);
+            let _ = (x, y0);
```

Tệp `crates/macon-engine/src/offscreen/msaa_random_tests.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            mark(x0 - 1, y);
+            let _ = (x0, y);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (224115) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:446:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 1.20s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (224115) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:446:13:
  test=offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code msaa=X4 seed=0x5eed0b084a4a2000 case=4 R=false scale=1.25 area=64x48 physical=(80, 60) background=Color { r: 0.12, g: 0.14, b: 0.18, a: 1.0 } budget=Enough max=4330768 base=4246768 attachments=84000 viewports=1 clips=4 pixel=(32, 58) Off=[31, 36, 46, 255] X4=[32, 37, 51, 255]: X4 phải lệch Off tối đa một mã ở texel của đích (nền đục: ảnh lệch <= 1/255 mỗi kênh)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code ... FAILED
  ```

#### MS-153: Vùng trừ của bộ ngẫu nhiên dời xuống một hàng (hàng trên cùng của scissor thay vì hàng kề trên)

Tệp `crates/macon-engine/src/offscreen/msaa_random_tests.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            mark(x, y0 - 1);
+            mark(x, y0);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (224509) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:446:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 2.53s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (224509) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:446:13:
  test=offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code msaa=X4 seed=0x5eed0b084a4a2000 case=33 R=false scale=1.5 area=80x80 physical=(120, 120) background=Color { r: 0.12, g: 0.14, b: 0.18, a: 1.0 } budget=Enough max=5348008 base=4378536 attachments=241344 viewports=4 clips=3 pixel=(97, 26) Off=[177, 30, 109, 255] X4=[173, 43, 107, 255]: X4 phải lệch Off tối đa một mã ở texel của đích (nền đục: ảnh lệch <= 1/255 mỗi kênh)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code ... FAILED
  ```

#### MS-154: Tham chiếu CPU coi mẫu nằm đúng trên cạnh là được phủ (không bỏ ca hoà)

Tệp `crates/macon-engine/src/graphics/golden_cpu.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            (false, true) => None,
+            (false, true) => Some(true),
```

- `cargo test -p macon-engine --locked --lib -- --exact graphics::golden_cpu::sample_masks_follow_the_standard_positions --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'graphics::golden_cpu::sample_masks_follow_the_standard_positions' (224868) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:681:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1065 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::golden_cpu::sample_masks_follow_the_standard_positions' (224868) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:681:5:
  assertion `left == right` failed
    left: Some(5)
   right: None
  ```

Dòng kết luận của lượt `eng-msaa-b8-kit3`: `KIT_STATUS=0`.

## b8 fix1: Codex b8 vòng 1

Ba oracle CPU mới (không cần GPU, mọi adapter): `graphics::golden_cpu::half_planes_along_a_side_cover_the_whole_square` (nửa mặt phẳng có hai đầu
mút trên cùng một cạnh, mặt nạ kỳ vọng tính tay), `offscreen::msaa_random_tests::leak_zone_is_the_row_above_and_the_column_left_of_each_scissor`
(vùng trừ của bộ ngẫu nhiên, toạ độ tính tay) và `offscreen::msaa_random_tests::only_a_partial_cover_inside_the_zone_is_excused` (ngoại lệ lọt
chỉ tha độ phủ một phần). **3 đột biến mới:** MS-155 đến MS-157, liền sau MS-154. MS-152, MS-153 nay dự đoán thêm test vùng trừ (bắt được trên
mọi adapter); lượt chạy bộ ngẫu nhiên của chúng thuộc `LEAK_ONLY` của kit: `KILLED` khi lượt nền của bộ ngẫu nhiên in `probe=["KnownLeak", ...]`,
`NOT_APPLICABLE` (không chạy, không làm `KIT_STATUS` đỏ) khi in `Clean`, `INFRA_ERROR` khi không đọc được. Bộ ngẫu nhiên đổi (phép tha trong
vùng trừ, I-7 xét trước phép so bộ đếm, số dòng dời), nên mọi đột biến cũ dự đoán nó chạy lại: MS-11, MS-22, MS-23, MS-145 đến MS-148. MS-88
(`X4` bỏ một hình để vẽ glyph sau nó) chạy lại làm bằng chứng cho ca phân biệt ngoại lệ I-6 hợp lệ với việc `X4` bỏ một primitive sớm hơn: ca
đó là `x4_drops_the_primitives_that_off_drops` (đọc ảnh, cảnh cố định); bộ ngẫu nhiên chỉ có bộ đếm và không phân biệt được (`WP-MSAA.md` mục 10).

```sh
python3 changes/WP-MSAA-mutations/run.py --only MS-11,MS-22,MS-23,MS-88,MS-145,MS-146,MS-147,MS-148,MS-152,MS-153,MS-155,MS-156,MS-157    # msaab8f1-kit1
```

| Lượt | Nền | Cặp | Ghi chú |
|---|---|---|---|
| `msaab8f1-kit1` (home1, llvmpipe LLVM 15.0.7, cây của `427cdca`) | 11/11 `PASS`; `PROBE ... KnownLeak` | `KILLED` **21/21**, `KIT_STATUS=0`, `REMOTE_EXIT=0` | lượt ghi trong bảng dưới |

Self-test của `LEAK_ONLY` (`test_classify.py`, lớp `LeakOnlyTest`, lượt chạy giả, không cargo): xanh với kit thật; vá trong bộ nhớ
`applicability` luôn trả `run` thì đỏ 3 test (bảng điều kiện, adapter sạch phải `NOT_APPLICABLE`, thiếu kết quả dò phải `INFRA_ERROR`), luôn
trả `not_applicable` cho cặp `LEAK_ONLY` thì đỏ 3 test (bảng điều kiện, adapter lọt phải đòi `KILLED`, thiếu kết quả dò).

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-11 | Attachment rảnh không được thả khi dựng hình | `idle_msaa_never_drops_a_primitive`; `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_budget_tests.rs:72`); `KILLED` (`msaa_random_tests.rs:760`, I-6, ca 117: `X4` bỏ [2, 2, 0, 0, 0, 1], `Off` bỏ [0, 0, 0, 0, 0, 0]) |
| MS-22 | Nhánh N4 thả `R` | `a_refused_attachment_keeps_the_scene_target_and_other_idle_slots`; `a_refused_attachment_keeps_the_scene_target`; `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_budget_tests.rs:921`); `KILLED` (`msaa_scene_tests.rs:410`); `KILLED` (`msaa_random_tests.rs:863`, ca 1006 `SceneShort`: `R` cấp lại, 3 thay vì 2) |
| MS-23 | Nhánh N3 không thả `R` | `an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough`; `an_attachment_sheds_the_scene_only_when_that_is_enough`; `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_budget_tests.rs:901`); `KILLED` (`msaa_scene_tests.rs:385`); `KILLED` (`msaa_random_tests.rs:742`, ca 1002, I-5 `over` = 1) |
| MS-88 | Bộ vẽ 4 mẫu đòi dư một quad cho mỗi hình: bỏ một hình để vẽ một glyph sau nó | `x4_drops_the_primitives_that_off_drops`; `hard_budget_is_never_exceeded_mid_frame` | `KILLED` (`msaa_budget_tests.rs:747`, `X4` bỏ "hình 0.0", đứng trước mọi primitive `Off` bỏ); `KILLED` (`msaa_budget_tests.rs:526`) |
| MS-145 | Nhánh N3 (`ReleaseIdleAndScene`) vẽ 1 mẫu | `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_random_tests.rs:797`, ca 1002, `effects_degraded` (0, 0) thay vì (1, 1)) |
| MS-146 | Nhánh N2 cũng thả `R` | `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_random_tests.rs:816`, `R` cấp lại) |
| MS-147 | Phép nhận chỗ khi `R` sống không thả ô rảnh nào | `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_random_tests.rs:816`, `R` cấp lại) |
| MS-148 | Hạ mẫu chỉ đếm khi khung có attachment của viewport | `random_cases_match_off_within_one_texel_code` | `KILLED` (`msaa_random_tests.rs:797`, ca 10) |
| MS-152 | Bộ ngẫu nhiên không trừ pixel nào trên adapter lọt scissor | `leak_zone_is_the_row_above_and_the_column_left_of_each_scissor`; `random_cases_match_off_within_one_texel_code` (`LEAK_ONLY`, lượt nền `KnownLeak`) | `KILLED` (`msaa_random_tests.rs:987`, vùng rỗng); `KILLED` (`msaa_random_tests.rs:505`, ca 4, pixel (32, 58), `vùng trừ=false`) |
| MS-153 | Vùng trừ dời xuống một hàng | `leak_zone_is_the_row_above_and_the_column_left_of_each_scissor`; `random_cases_match_off_within_one_texel_code` (`LEAK_ONLY`, lượt nền `KnownLeak`) | `KILLED` (`msaa_random_tests.rs:987`); `KILLED` (`msaa_random_tests.rs:505`, ca 33, pixel (97, 26), `vùng trừ=false`) |
| MS-155 | Nửa mặt phẳng của tham chiếu CPU bỏ góc nằm trên đường cắt | `half_planes_along_a_side_cover_the_whole_square` | `KILLED` (`golden_cpu.rs:722`, `[0, 0] → [8, 0]` cho `Convex([[0, 0], [8, 0], [16, 16], [0, 16]])`, mặt nạ 13 thay vì 15) |
| MS-156 | Vùng trừ rộng hơn: thêm cả hàng trên cùng của scissor | `leak_zone_is_the_row_above_and_the_column_left_of_each_scissor` | `KILLED` (`msaa_random_tests.rs:988`, thêm (2, 3) đến (5, 3)) |
| MS-157 | Bộ ngẫu nhiên tha mọi lệch trong vùng trừ | `only_a_partial_cover_inside_the_zone_is_excused` | `KILLED` (`msaa_random_tests.rs:1041`, `Off` đen, `X4` trắng trong vùng: `Leak` thay vì `Wrong`) |

Panic và điểm vá của MS-11, MS-22, MS-23, MS-88, MS-145 đến MS-148 như các mục trước (điểm vá không đổi; chỉ dòng của bộ ngẫu nhiên dời). Điểm vá và
đầu ra của các đột biến có oracle mới (sinh bằng `run.py --report` từ log của lượt):

#### MS-152: Bộ ngẫu nhiên không trừ pixel nào trên adapter lọt scissor

Tệp `crates/macon-engine/src/offscreen/msaa_random_tests.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            mark(x, y0 - 1);
+            let _ = (x, y0);
```

Tệp `crates/macon-engine/src/offscreen/msaa_random_tests.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            mark(x0 - 1, y);
+            let _ = (x0, y);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::leak_zone_is_the_row_above_and_the_column_left_of_each_scissor --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::leak_zone_is_the_row_above_and_the_column_left_of_each_scissor' (342724) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:987:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1068 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::leak_zone_is_the_row_above_and_the_column_left_of_each_scissor' (342724) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:987:5:
  assertion `left == right` failed
    left: []
   right: [(1, 2), (2, 2), (3, 2), (4, 2), (5, 2), (1, 3), (1, 4)]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (342740) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:505:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1068 filtered out; finished in 1.27s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (342740) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:505:13:
  test=offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code msaa=X4 seed=0x5eed0b084a4a2000 case=4 R=false scale=1.25 area=64x48 physical=(80, 60) background=Color { r: 0.12, g: 0.14, b: 0.18, a: 1.0 } budget=Enough max=4330768 base=4246768 attachments=84000 viewports=1 clips=4 pixel=(32, 58) Off=[31, 36, 46, 255] X4=[32, 37, 51, 255] vùng trừ=false: X4 phải lệch Off tối đa một mã ở texel của đích (nền đục: ảnh lệch <= 1/255 mỗi kênh); trong vùng trừ của adapter lọt chỉ tha độ phủ một phần (tối đa 3/4 mẫu)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code ... FAILED
  ```

#### MS-153: Vùng trừ của bộ ngẫu nhiên dời xuống một hàng (hàng trên cùng của scissor thay vì hàng kề trên)

Tệp `crates/macon-engine/src/offscreen/msaa_random_tests.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            mark(x, y0 - 1);
+            mark(x, y0);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::leak_zone_is_the_row_above_and_the_column_left_of_each_scissor --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::leak_zone_is_the_row_above_and_the_column_left_of_each_scissor' (343738) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:987:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1068 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::leak_zone_is_the_row_above_and_the_column_left_of_each_scissor' (343738) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:987:5:
  assertion `left == right` failed
    left: [(1, 2), (1, 3), (2, 3), (3, 3), (4, 3), (5, 3), (1, 4)]
   right: [(1, 2), (2, 2), (3, 2), (4, 2), (5, 2), (1, 3), (1, 4)]
  ```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (343768) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:505:13:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1068 filtered out; finished in 2.42s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code' (343768) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:505:13:
  test=offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code msaa=X4 seed=0x5eed0b084a4a2000 case=33 R=false scale=1.5 area=80x80 physical=(120, 120) background=Color { r: 0.12, g: 0.14, b: 0.18, a: 1.0 } budget=Enough max=5348008 base=4378536 attachments=241344 viewports=4 clips=3 pixel=(97, 26) Off=[177, 30, 109, 255] X4=[173, 43, 107, 255] vùng trừ=false: X4 phải lệch Off tối đa một mã ở texel của đích (nền đục: ảnh lệch <= 1/255 mỗi kênh); trong vùng trừ của adapter lọt chỉ tha độ phủ một phần (tối đa 3/4 mẫu)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
  test offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code ... FAILED
  ```

#### MS-155: Nửa mặt phẳng của tham chiếu CPU bỏ góc nằm trên đường cắt (hai đầu mút cùng một cạnh)

Tệp `crates/macon-engine/src/graphics/golden_cpu.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-        points.extend(corners.into_iter().filter(|&c| edge(p, q, c) >= 0));
+        points.extend(corners.into_iter().filter(|&c| edge(p, q, c) > 0));
```

- `cargo test -p macon-engine --locked --lib -- --exact graphics::golden_cpu::half_planes_along_a_side_cover_the_whole_square --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'graphics::golden_cpu::half_planes_along_a_side_cover_the_whole_square' (344747) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:722:9:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1068 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'graphics::golden_cpu::half_planes_along_a_side_cover_the_whole_square' (344747) panicked at crates/macon-engine/src/graphics/golden_cpu.rs:722:9:
  assertion `left == right` failed: [0, 0] → [8, 0]: Convex([[0, 0], [8, 0], [16, 16], [0, 16]])
    left: Some(13)
   right: Some(15)
  ```

#### MS-156: Vùng trừ của bộ ngẫu nhiên rộng hơn: thêm cả hàng trên cùng của scissor

Tệp `crates/macon-engine/src/offscreen/msaa_random_tests.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-            mark(x, y0 - 1);
+            mark(x, y0 - 1);
+            mark(x, y0);
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::leak_zone_is_the_row_above_and_the_column_left_of_each_scissor --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::leak_zone_is_the_row_above_and_the_column_left_of_each_scissor' (345347) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:988:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1068 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::leak_zone_is_the_row_above_and_the_column_left_of_each_scissor' (345347) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:988:5:
  assertion `left == right` failed
    left: [(1, 2), (2, 2), (3, 2), (4, 2), (5, 2), (1, 3), (2, 3), (3, 3), (4, 3), (5, 3), (1, 4)]
   right: [(1, 2), (2, 2), (3, 2), (4, 2), (5, 2), (1, 3), (1, 4)]
  ```

#### MS-157: Bộ ngẫu nhiên tha mọi lệch trong vùng trừ (không đòi độ phủ một phần)

Tệp `crates/macon-engine/src/offscreen/msaa_random_tests.rs`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):

```diff
-    } else if in_zone && leak_like(off, x4) {
+    } else if in_zone {
```

- `cargo test -p macon-engine --locked --lib -- --exact offscreen::msaa_random_tests::only_a_partial_cover_inside_the_zone_is_excused --nocapture`: **KILLED**, exit 101, chạy 1 test: có.

  ```
  thread 'offscreen::msaa_random_tests::only_a_partial_cover_inside_the_zone_is_excused' (345508) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:1041:5:
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1068 filtered out; finished in 0.00s
  error: test failed, to rerun pass `-p macon-engine --lib`
  thread 'offscreen::msaa_random_tests::only_a_partial_cover_inside_the_zone_is_excused' (345508) panicked at crates/macon-engine/src/offscreen/msaa_random_tests.rs:1041:5:
  assertion `left == right` failed
    left: Leak
   right: Wrong
  ```

Dòng kết luận của lượt `msaab8f1-kit1`: `KIT_STATUS=0`.

## 2026-12-25: thang thả ô rảnh chung cho mọi mức MSAA

`Off` và `Auto` nay cũng thả texture viewport rảnh trước khi bỏ nội dung (`WP-MSAA.md`, I-6), nên `Gpu::samples` không còn và điểm vá của
nhiều đột biến đổi. Bảng các mục trước giữ nguyên: đó là kết quả của kit lúc ấy.

- **MS-73, MS-74 đổi nội dung.** MS-73 cũ chính là hành vi mới; nay nó là "thang dừng sau attachment rảnh" (`0 => 0`). MS-74 nay là "thả mọi ô rảnh
  ngay, không thử attachment trước". Log trước ngày này có hai đột biến cũ dưới hai mã đó.
- **MS-87** bỏ oracle thứ hai: nó đo việc `Off` không duyệt ô nào khi bỏ hình, điều không còn là hợp đồng.
- **MS-20, MS-138, MS-139** vá vòng thả mới của `staging`; **MS-11, MS-147** vá lời gọi mới; **MS-26** theo chữ ký mới của `choose_path`;
  **MS-51, MS-88, MS-89, MS-141** đọc `msaa.samples()`.
- **MS-51 đổi oracle.** Oracle cũ (`x4_resolves_and_stays_valid_on_a_transparent_target`) để nó sống: mọi pass của test đó nay vẽ đúng số mẫu
  đã xin. Oracle mới là hai test có khung hạ mẫu.
- **Oracle mới**, ở `offscreen/idle_budget_tests.rs`: `idle_viewports_yield_before_anything_is_dropped` và
  `idle_viewports_yield_before_the_scene_target_and_a_waiting_cell` (`R` bật, ô 3D đang giữ chỗ cho depth).

| Lượt (home1, llvmpipe LLVM 20.1.2) | Cây | Kết quả |
|---|---|---|
| `eng-idle2-kit` | `db0a833b` | 16 `KILLED`, 3 `SURVIVED` (MS-51 với oracle cũ; MS-73 và MS-147 với ca 3D: các hình chưa hề thiếu chỗ); `KIT_STATUS=1` |
| `eng-idle2-kit2` | `d78288b0` (sửa ca 3D và oracle của MS-51) | nền đỏ: ca 3D sai biên một byte; `KIT_STATUS=1` |
| `eng-idle2-kit3` | `ef758e3a` | MS-51, MS-73, MS-147: 8/8 `KILLED`, `KIT_STATUS=0`; ca 3D đỏ ở khẳng định chống ca rỗng, chưa phải ở hành vi |
| `eng-idle2-kit4` | `0393129c` (đổi thứ tự khẳng định) | MS-73, MS-147: 6/6 `KILLED`; ca 3D vẫn đỏ ở khẳng định đó: `R` bị thả rồi tạo lại trong khung, byte cuối khung không cho thấy |
| `eng-idle2-kit5` | `fc922bb2` (thêm khẳng định "không có bước thả `R`") | MS-73, MS-147: **6/6 `KILLED`**, nền 5/5 `PASS`, `KIT_STATUS=0`; ca 3D đỏ ở "R bị thả" |

| đột biến | mô tả | oracle | kết quả (dòng panic) |
|---|---|---|---|
| MS-51 | Pipeline theo số mẫu bộ vẽ xin, không theo đích của pass trong kế hoạch (I-8) | `a_short_budget_draws_single_sample_and_counts_once` | `KILLED` (`offscreen/msaa_budget_tests.rs:76`) |
| MS-51 | Pipeline theo số mẫu bộ vẽ xin, không theo đích của pass trong kế hoạch (I-8) | `four_to_one_samples_redraws_everything` | `KILLED` (`offscreen/msaa_budget_tests.rs:76`) |
| MS-11 | Attachment rảnh không được thả khi dựng hình | `idle_msaa_never_drops_a_primitive` | `KILLED` (`offscreen/msaa_budget_tests.rs:76`) |
| MS-11 | Attachment rảnh không được thả khi dựng hình | `random_cases_match_off_within_one_texel_code` | `KILLED` (`offscreen/msaa_random_tests.rs:753`) |
| MS-73 | Thang dừng sau attachment rảnh: bỏ nội dung thay vì thả texture viewport rảnh | `idle_viewports_yield_to_a_rect` | `KILLED` (`offscreen/msaa_budget_tests.rs:405`) |
| MS-73 | Thang dừng sau attachment rảnh: bỏ nội dung thay vì thả texture viewport rảnh | `idle_viewports_yield_before_anything_is_dropped` | `KILLED` (`offscreen/idle_budget_tests.rs:127`) |
| MS-73 | Thang dừng sau attachment rảnh: bỏ nội dung thay vì thả texture viewport rảnh | `idle_viewports_yield_before_the_scene_target_and_a_waiting_cell` | `KILLED` (`offscreen/idle_budget_tests.rs:351`) |
| MS-73 | Thang dừng sau attachment rảnh: bỏ nội dung thay vì thả texture viewport rảnh | `staging_releases_idle_msaa_before_refusing` | `KILLED` (`gpu/window_msaa_tests.rs:576`) |
| MS-74 | Thang thả mọi ô rảnh ngay, không thử attachment trước texture viewport | `staging_releases_idle_msaa_before_refusing` | `KILLED` (`gpu/window_msaa_tests.rs:576`) |
| MS-87 | `release_idle_msaa` luôn duyệt mọi ô, kể cả ở `Off` | `release_idle_msaa_scans_nothing_without_attachments` | `KILLED` (`gpu/targets/tests.rs:1166`) |
| MS-88 | Bộ vẽ 4 mẫu đòi dư một quad cho mỗi hình: bỏ một hình để vẽ một glyph sau nó | `x4_drops_the_primitives_that_off_drops` | `KILLED` (`offscreen/msaa_budget_tests.rs:719`) |
| MS-88 | Bộ vẽ 4 mẫu đòi dư một quad cho mỗi hình: bỏ một hình để vẽ một glyph sau nó | `hard_budget_is_never_exceeded_mid_frame` | `KILLED` (`offscreen/msaa_budget_tests.rs:518`) |
| MS-89 | Bộ vẽ 4 mẫu đếm glyph bị bỏ vì ngân sách vào cả bộ đếm hình (tổng không đổi) | `hard_budget_is_never_exceeded_mid_frame` | `KILLED` (`offscreen/msaa_budget_tests.rs:518`) |
| MS-26 | Bộ chọn đường nhận số mẫu cấu hình, không phải số mẫu hiệu lực | `four_to_one_samples_redraws_everything` | `KILLED` (`offscreen/msaa_scene_tests.rs:491`) |
| MS-20 | Đích trung gian `PostMultiplied` từ chối trước khi thả ô rảnh | `staging_releases_idle_msaa_before_refusing` | `KILLED` (`gpu/window_msaa_tests.rs:571`) |
| MS-138 | Đích trung gian thả mọi ô rảnh (cả texture viewport) dù thả attachment là đủ | `staging_releases_idle_msaa_before_refusing` | `KILLED` (`gpu/window_msaa_tests.rs:576`) |
| MS-139 | Đích trung gian thả ô rảnh rồi vẫn từ chối | `staging_releases_idle_msaa_before_refusing` | `KILLED` (`gpu/window_msaa_tests.rs:570`) |
| MS-141 | Bề mặt `PostMultiplied` ở `X4` vẽ thẳng lên bề mặt, bỏ qua đích trung gian | `post_multiplied_x4_matches_off` | `KILLED` (`gpu/window_msaa_tests.rs:500`) |
| MS-147 | Phép nhận chỗ khi `R` sống không thả ô rảnh nào | `random_cases_match_off_within_one_texel_code` | `KILLED` (`offscreen/msaa_random_tests.rs:753`) |
| MS-147 | Phép nhận chỗ khi `R` sống không thả ô rảnh nào | `idle_viewports_yield_before_the_scene_target_and_a_waiting_cell` | `KILLED` (`offscreen/idle_budget_tests.rs:351`) |

**Chưa làm:** 24 đột biến khác của kit không còn khớp điểm vá, có từ trên `origin/main` trước nhánh này (mã đổi mà kit không đổi theo), nên self-test
`test_every_patch_site_matches_exactly_once` vẫn đỏ: MS-18, MS-40, MS-52, MS-55, MS-56, MS-57, MS-9, MS-10, MS-13, MS-15, MS-58, MS-65, MS-66, MS-78, MS-14, MS-17, MS-99, MS-109, MS-116, MS-117, MS-124, MS-136, MS-144, MS-148.
