#!/usr/bin/env bash
# GRAD-b số đo trên home1 (chạy từ gốc bản sao do remote-check tạo; `.bench/` là bản chép tạm, không commit).
#   A = nhánh feat/wp-grad-b (cây hiện tại)
#   B = .bench/main = git archive ee57869 (main TRƯỚC GRAD-a: đường không paint chưa có WP-GRAD)
#   C = .bench/old  = git archive 94f8de6 (main hiện tại, đã có GRAD-a; mã engine trùng A)
# 1. Dựng release cả ba (frame_report; screenshot cho A, B). 2. Ảnh: screenshot A và B, cmp.
# 3. Chờ loadavg 1 phút < 0,30 (tối đa 30 phút); không đạt thì KHÔNG đo ABBA (báo LOAD_TOO_HIGH).
# 4. ABBA 24 vòng bằng changes/E-D3a-fix2-perf/bench.sh (taskset 4 lõi cuối, LP_NUM_THREADS=4), tách số.
# 5. frame_report gradient (A) trên cùng lõi.
set -u
echo "== prebuild"; uptime
cargo build --release --locked -p macon-engine --example frame_report --example screenshot || exit 3
(cd .bench/main && cargo build --release --locked -p macon-engine --example frame_report --example screenshot) || exit 3
(cd .bench/old && cargo build --release --locked -p macon-engine --example frame_report) || exit 3

echo "== screenshot cmp (A vs B)"
same=1
for s in 1 1.5 2; do
  ./target/release/examples/screenshot "/tmp/gradb-shot-A-$s.png" --software --scale "$s" || exit 4
  ./.bench/main/target/release/examples/screenshot "/tmp/gradb-shot-B-$s.png" --software --scale "$s" || exit 4
  sha256sum "/tmp/gradb-shot-A-$s.png" "/tmp/gradb-shot-B-$s.png"
  if cmp "/tmp/gradb-shot-A-$s.png" "/tmp/gradb-shot-B-$s.png"; then echo "SCREENSHOT_SAME scale $s"; else echo "SCREENSHOT_DIFF scale $s"; same=0; fi
done
rm -f /tmp/gradb-shot-*.png

echo "== wait for loadavg < 0.30"
ok=0
for i in $(seq 1 90); do
  l=$(cut -d' ' -f1 /proc/loadavg)
  if awk -v l="$l" 'BEGIN { exit !(l < 0.30) }'; then ok=1; break; fi
  sleep 20
done
echo "loadavg at start: $(cat /proc/loadavg)"
if [ "$ok" = 1 ]; then
  echo "LOAD_OK"
  ROUNDS=24 bash changes/E-D3a-fix2-perf/bench.sh > /tmp/gradb-bench.log 2>&1
  rc=$?
  cat /tmp/gradb-bench.log
  echo "BENCH_RC=$rc"
  echo "== parse"
  python3 changes/E-D3a-fix2-perf/parse.py /tmp/gradb-bench.log --rows
  rm -f /tmp/gradb-bench.log
else
  echo "LOAD_TOO_HIGH: ABBA skipped"
fi
echo "loadavg after bench: $(cat /proc/loadavg)"

echo "== frame_report gradient (A)"
N=$(nproc)
LP_NUM_THREADS=4 taskset -c "$((N - 4))-$((N - 1))" ./target/release/examples/frame_report gradient --software
echo "loadavg at end: $(cat /proc/loadavg)"
echo "SCREENSHOTS_SAME=$same"
echo "RUN_DONE"
