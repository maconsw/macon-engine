#!/bin/bash
# Đo giá của cỡ khối bộ nhớ (issue #311) và của vòng bộ đệm nạp (issue #452). Dịch một lần. Cách đọc: README.md cùng thư mục.
# Dùng, từ gốc repo:  bash changes/ISSUE-311-blocks/run.sh <backend> [<backend> ...]     (dx12, vulkan)
# MACON_BLOCKS_TESTS: các phép đo theo khung cần chạy (mặc định: ba cảnh nạp ảnh; thêm resize_every_frame để đo đổi cỡ).
# MACON_BLOCKS_SIZES: cỡ cửa sổ (mặc định "1080p 4k"; có thêm 1440p).
# Biến khác: xem đầu crates/macon-engine/src/gpu/block_measure_tests.rs.
set -u -o pipefail
failed=0
module=gpu::block_measure_tests
cargo test --release -p macon-engine --lib --locked --no-run || exit 1

# run_case <hạn giây> <test> [BIẾN=giá trị ...]
run_case() {
  local limit=$1 test=$2; shift 2
  env "$@" timeout "$limit" cargo test --release -p macon-engine --lib --locked -- \
    --exact "$module::$test" --ignored --nocapture 2>&1 \
    | grep -aE '^(IDLE|TIME|BLOCKS|BUFFERS|BURST|STOPPED|VERDICT|IMAGE|error)|panicked|^test result: .* [1-9][0-9]* failed|^ +(left|right):'
  local rc=${PIPESTATUS[0]}
  [ "$rc" = 0 ] || { failed=$((failed + 1)); echo "CASE_FAILED $WGPU_BACKEND $test $* rc=$rc"; }
}

for backend in "$@"; do
  export WGPU_BACKEND=$backend
  echo "BACKEND $backend $(date +%H:%M:%S)"
  for size in ${MACON_BLOCKS_SIZES:-1080p 4k}; do
    for msaa in 1 4; do
      for arm in performance usage-ring performance-ring; do
        run_case 120 idle_renderer MACON_BLOCKS_ARM=$arm MACON_BLOCKS_SIZE=$size MACON_BLOCKS_MSAA=$msaa
      done
    done
  done
  for test in ${MACON_BLOCKS_TESTS:-upload_every_frame update_every_frame open_a_gallery}; do
    echo "BEGIN $test $(date +%H:%M:%S)"
    run_case 900 $test
  done
done
echo "END $(date +%H:%M:%S) CASES_FAILED=$failed"
[ "$failed" = 0 ]
