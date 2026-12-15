#!/usr/bin/env bash
# E-D3a fix2: chi phí cờ tắt. A = nhánh đã sửa (thư mục hiện tại), B = .bench/main (git archive origin/main),
# C = .bench/old (git archive 797a8d3, HEAD trước fix2). Mỗi vòng chạy ba bản theo một hoán vị (xoay 6 hoán
# vị, nên với mọi cặp, bản nào cũng đứng trước bản kia ở nửa số vòng: ABBA cân bằng). Mỗi lần chạy:
# `frame_report overhead --software --rounds 2`, ghim lõi bằng taskset, llvmpipe LP_NUM_THREADS=4.
#
# Chuẩn bị (chạy từ gốc repo, cây làm việc là bản A; `.bench/` không commit, xoá sau khi đo):
#   mkdir -p .bench/main .bench/old
#   git archive 9625017 | tar -x -C .bench/main   # B
#   git archive 797a8d3 | tar -x -C .bench/old    # C
# Chạy (từ gốc repo; ROUNDS mặc định 24):
#   bash changes/E-D3a-fix2-perf/bench.sh > bench.log 2>&1
# Tách số (bảng của changes/E-D3a-fix2-perf.md):
#   python3 changes/E-D3a-fix2-perf/parse.py bench.log --rows
set -eu
ROUNDS=${ROUNDS:-24}
N=$(nproc)
if [ "$N" -ge 8 ]; then CORES="$((N - 4))-$((N - 1))"; else CORES="0-$((N - 1))"; fi
echo "nproc $N, ghim lõi $CORES, LP_NUM_THREADS 4, $ROUNDS vòng"
uptime
cargo build --release --locked -p macon-engine --example frame_report
(cd .bench/main && cargo build --release --locked -p macon-engine --example frame_report)
(cd .bench/old && cargo build --release --locked -p macon-engine --example frame_report)
declare -A BIN
BIN[A]=./target/release/examples/frame_report
BIN[B]=./.bench/main/target/release/examples/frame_report
BIN[C]=./.bench/old/target/release/examples/frame_report
PERMS=("A B C" "B C A" "C A B" "A C B" "B A C" "C B A")
export LP_NUM_THREADS=4
for i in $(seq 0 $((ROUNDS - 1))); do
  for w in ${PERMS[$((i % 6))]}; do
    echo "=== round $i run $w"
    taskset -c "$CORES" "${BIN[$w]}" overhead --software --rounds 2
  done
done
uptime
rm -rf .bench/main/target .bench/old/target
echo BENCH_DONE
