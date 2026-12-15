#!/usr/bin/env bash
# GRAD-b số đo trên home1 (chạy từ gốc bản sao do remote-check tạo; `.bench/` là bản chép tạm, không commit).
#   A = nhánh feat/wp-grad-b (cây hiện tại)
#   B = .bench/main = git archive ee57869 (main TRƯỚC GRAD-a: đường không paint chưa có WP-GRAD)
#   C = .bench/old  = git archive 94f8de6 (main hiện tại, đã có GRAD-a; mã engine trùng A)
# 1. Dựng release cả ba (frame_report; screenshot cho A, B). 2. Ảnh: screenshot A và B, cmp.
# 3. Chờ loadavg 1 phút < 0,30 (tối đa 30 phút); không đạt thì KHÔNG đo ABBA (báo ABBA_STATUS=SKIPPED).
# 4. ABBA 24 vòng bằng changes/E-D3a-fix2-perf/bench.sh (taskset 4 lõi cuối, LP_NUM_THREADS=4), tách số.
# 5. frame_report gradient (A) trên cùng lõi.
# Tệp tạm (ảnh, log bench) nằm trong một thư mục riêng của lượt (`mktemp -d`), xoá đúng thư mục đó khi thoát.
# Mã thoát: bước bắt buộc lỗi thì dừng ngay với mã của bước đó (3 dựng, 4 chụp ảnh, 7 bench, còn lại mã của
# lệnh lỗi qua `set -e`); chạy hết mà ảnh A/B khác (SCREENSHOTS_SAME=0) thì 5; ABBA bị bỏ qua thì 6. 0 chỉ khi
# ảnh giống hệt VÀ ABBA đã đo.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
echo "== prebuild"; uptime
cargo build --release --locked -p macon-engine --example frame_report --example screenshot || exit 3
(cd .bench/main && cargo build --release --locked -p macon-engine --example frame_report --example screenshot) || exit 3
(cd .bench/old && cargo build --release --locked -p macon-engine --example frame_report) || exit 3

echo "== screenshot cmp (A vs B)"
same=1
for s in 1 1.5 2; do
  ./target/release/examples/screenshot "$tmp/shot-A-$s.png" --software --scale "$s" || exit 4
  ./.bench/main/target/release/examples/screenshot "$tmp/shot-B-$s.png" --software --scale "$s" || exit 4
  sha256sum "$tmp/shot-A-$s.png" "$tmp/shot-B-$s.png"
  if cmp "$tmp/shot-A-$s.png" "$tmp/shot-B-$s.png"; then echo "SCREENSHOT_SAME scale $s"; else echo "SCREENSHOT_DIFF scale $s"; same=0; fi
done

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
  rc=0
  ROUNDS=24 bash changes/E-D3a-fix2-perf/bench.sh > "$tmp/bench.log" 2>&1 || rc=$?
  cat "$tmp/bench.log"
  echo "BENCH_RC=$rc"
  [ "$rc" = 0 ] || exit 7
  echo "== parse"
  python3 changes/E-D3a-fix2-perf/parse.py "$tmp/bench.log" --rows
  abba=DONE
else
  echo "LOAD_TOO_HIGH: ABBA skipped"
  abba=SKIPPED
fi
echo "loadavg after bench: $(cat /proc/loadavg)"

echo "== frame_report gradient (A)"
N=$(nproc)
LP_NUM_THREADS=4 taskset -c "$((N - 4))-$((N - 1))" ./target/release/examples/frame_report gradient --software
echo "loadavg at end: $(cat /proc/loadavg)"
echo "SCREENSHOTS_SAME=$same"
echo "ABBA_STATUS=$abba"
status=0
[ "$abba" = DONE ] || status=6
[ "$same" = 1 ] || status=5
echo "RUN_DONE status=$status"
exit "$status"
