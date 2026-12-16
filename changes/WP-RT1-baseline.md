# WP-RT1: số đo hiện trạng (đầu ra thô)

Đầu ra của các test đo `#[ignore]` trong `crates/macon-engine/tests/offscreen/rt1_baseline.rs`, dùng cho
`changes/WP-RT1.md` mục 2.3. Chép nguyên văn các dòng `MEASURED` (bỏ tiền tố tên test mà cargo in cùng dòng).

- Lượt: `remote-check.sh` tên `rt1fix1-gate-1216b`, 2026-12-16, máy home1, cây = commit `13af269` của nhánh
  `feat/wp-rt1-plan` (= `b77f1d0` + test đo). Bản debug.
- Adapter: `with_prefer_software(true)`; tên in ra: `llvmpipe (LLVM 15.0.7, 256 bits)`.
- Kết quả: `REMOTE_EXIT=0`. Gate đầy đủ (lệnh dưới) xanh trước, rồi 4 test đo chạy (`4 passed`), không có dòng
  `SKIPPED`.

Lệnh (chạy ở gốc repo trên máy Linux có Vulkan; `remote-check.sh` là công cụ của PM, ngoài repo, chỉ chép cây lên
home1 và chạy đúng lệnh này):

```sh
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
 && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
 && MACON_REQUIRE_GPU=1 cargo test --workspace --locked && python3 tools/check_boundaries.py \
 && python3 -m unittest discover -s tools -p test_*.py && python3 tools/generate_codemap.py --check \
 && python3 tools/check_user_docs.py \
 && RUSTFLAGS="-D warnings" cargo check -p macon-engine --target wasm32-unknown-unknown --locked \
 && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --test offscreen --locked rt1_baseline -- --ignored --nocapture --test-threads=1
```

Tái tạo riêng phần đo: dòng cuối của lệnh trên.

```text
MEASURED rt1 adapter test=encode_time_for_1000_rects prefer_software=true name=llvmpipe (LLVM 15.0.7, 256 bits)
MEASURED rt1 encode_1000 frames=200 primitives=1000 encode_ns_p50=3217866 encode_ns_p95=3537953 encode_ns_max=3712890 frame_ns_p50=6896095 frame_ns_p95=7433275
MEASURED rt1 adapter test=passes_by_viewport_count prefer_software=true name=llvmpipe (LLVM 15.0.7, 256 bits)
MEASURED rt1 counters m=0 passes=1 batches=1 viewport_textures=0 viewport_textures_created=0
MEASURED rt1 gpu_timings m=0 timestamp_query=true passes=1 gpu_passes_untimed=0 gpu_sample=true
MEASURED rt1 counters m=1 passes=2 batches=3 viewport_textures=1 viewport_textures_created=1
MEASURED rt1 gpu_timings m=1 timestamp_query=true passes=2 gpu_passes_untimed=0 gpu_sample=true
MEASURED rt1 counters m=2 passes=3 batches=5 viewport_textures=2 viewport_textures_created=2
MEASURED rt1 gpu_timings m=2 timestamp_query=true passes=3 gpu_passes_untimed=0 gpu_sample=true
MEASURED rt1 counters m=4 passes=5 batches=9 viewport_textures=4 viewport_textures_created=4
MEASURED rt1 gpu_timings m=4 timestamp_query=true passes=5 gpu_passes_untimed=0 gpu_sample=true
MEASURED rt1 counters m=8 passes=9 batches=17 viewport_textures=8 viewport_textures_created=8
MEASURED rt1 gpu_timings m=8 timestamp_query=true passes=9 gpu_passes_untimed=0 gpu_sample=true
MEASURED rt1 counters m=15 passes=16 batches=31 viewport_textures=15 viewport_textures_created=15
MEASURED rt1 gpu_timings m=15 timestamp_query=true passes=16 gpu_passes_untimed=0 gpu_sample=true
MEASURED rt1 counters m=16 passes=17 batches=33 viewport_textures=16 viewport_textures_created=16
MEASURED rt1 gpu_timings m=16 timestamp_query=true passes=17 gpu_passes_untimed=1 gpu_sample=true
MEASURED rt1 counters m=20 passes=21 batches=41 viewport_textures=20 viewport_textures_created=20
MEASURED rt1 gpu_timings m=20 timestamp_query=true passes=21 gpu_passes_untimed=5 gpu_sample=true
MEASURED rt1 adapter test=passes_with_retained_target prefer_software=true name=llvmpipe (LLVM 15.0.7, 256 bits)
MEASURED rt1 retained frame=m0_first path=Some(RetainedFull) reason=None passes=1 scene_target_bytes=102400
MEASURED rt1 retained frame=m0_again path=Some(RetainedFull) reason=None passes=1 scene_target_bytes=102400
MEASURED rt1 retained frame=m2_first path=Some(RetainedFull) reason=None passes=3 scene_target_bytes=102400
MEASURED rt1 retained frame=m2_again path=Some(RetainedFull) reason=None passes=3 scene_target_bytes=102400
MEASURED rt1 adapter test=viewport_textures_by_size_cycle prefer_software=true name=llvmpipe (LLVM 15.0.7, 256 bits)
MEASURED rt1 size_cycle p=1 frames=60 viewport_textures_created=1 viewport_textures_end=1
MEASURED rt1 size_cycle p=2 frames=60 viewport_textures_created=60 viewport_textures_end=1
MEASURED rt1 size_cycle p=3 frames=60 viewport_textures_created=60 viewport_textures_end=1
MEASURED rt1 size_cycle p=5 frames=60 viewport_textures_created=60 viewport_textures_end=1
MEASURED rt1 size_cycle p=60 frames=60 viewport_textures_created=60 viewport_textures_end=1
MEASURED rt1 presence_gap gap=1 frames=60 viewport_textures_created=30 viewport_textures_end=0
MEASURED rt1 presence_gap gap=2 frames=60 viewport_textures_created=20 viewport_textures_end=0
MEASURED rt1 presence_gap gap=3 frames=60 viewport_textures_created=15 viewport_textures_end=0
```

Lượt trước (`rt1plan-base1-1216a`, cây `e8a249d`, test chưa in tên adapter) cho cùng mọi bộ đếm ở (a), (b), (c);
chỉ số thời gian (d) khác (`encode_ns` p50 = 3.314.200). Log của lượt đó không ở trong repo; số trong `WP-RT1.md`
nay lấy từ lượt này.
