#!/usr/bin/env bash
# RT1-b số đo ABBA trên home1 (quy tắc đăng ký: changes/WP-RT1.md mục 3.6 và mục 11; vòng nhiễm: hai lần cùng loại
# chênh > 3 % hoặc tải >= 1,0, xem parse.py). Chạy từ gốc một bản sao do remote-check tạo; `.bench/` là bản chép
# tạm, không commit:
#   A  = cây hiện tại (nhánh feat/wp-rt1-b)
#   B  = .bench/main = git archive của `main` (trước RT1-b) CỘNG đúng tệp examples/frame_report.rs của A (chế độ
#        `viewports` chỉ dùng API có từ trước WP-RT1; engine của B là của `main`)
#   A2 = .bench/a2   = git archive của cùng cây A (A', sàn nhiễu A/A)
# Chuẩn bị (máy dev, thư mục NGOÀI repo, xoá sau khi đo):
#   git archive HEAD | tar -x -C <dir>; mkdir -p <dir>/.bench/main <dir>/.bench/a2
#   git archive <main> | tar -x -C <dir>/.bench/main; git archive HEAD | tar -x -C <dir>/.bench/a2
#   cp <dir>/crates/macon-engine/examples/frame_report.rs <dir>/.bench/main/crates/macon-engine/examples/
# 1. Dựng release `frame_report` cả ba.
# 2. Chờ loadavg 1 phút < 0,30 (tối đa 30 phút); không đạt thì KHÔNG đo ABBA (ABBA_STATUS=SKIPPED).
# 3. ABBA ROUNDS vòng (mặc định 24), 6 lần mỗi vòng: vòng chẵn A B B A, vòng lẻ B A A B, hai lần A2 chèn đối
#    xứng, vị trí xoay theo k = (vòng / 2) mod 3. Mỗi lần: `frame_report overhead --software --rounds 2` (khung
#    không hiệu ứng) rồi `frame_report viewports --software --rounds 2` (M = 0, 4, 15), taskset 4 lõi cuối,
#    LP_NUM_THREADS=4. Ghi tải đầu và cuối mỗi vòng. Tách số bằng changes/WP-RT1-perf/parse.py --rounds ROUNDS
#    --rows (số thô). Mỗi tiến trình bench có thời hạn RUN_TIMEOUT giây (mặc định 600; `timeout`, rồi KILL sau 10 s
#    nữa): quá hạn thì ghi `RUN_TIMEOUT round <vòng> run <nhãn> <lần> mode <chế độ> ...` vào log và dừng như lần
#    chạy lỗi (`RUN_FAILED`); parse.py coi cả hai là lỗi dữ liệu.
# Số trên llvmpipe/lavapipe KHÔNG phải ms GPU thật; ngân sách trên RTX là nợ #116.
# Tệp tạm (log bench) nằm trong một thư mục riêng của lượt (`mktemp -d`), xoá đúng thư mục đó khi thoát.
# Mã thoát: 3 dựng lỗi; 7 một lần chạy bench lỗi hay quá hạn; 8 parser báo dữ liệu thiếu/thừa (2) hay bộ đếm cùng mã khác nhau
# (1); 6 ABBA bị bỏ qua vì tải; còn lại mã của lệnh lỗi qua `set -e`. 0 chỉ khi ABBA đã đo VÀ parser trả 0.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
ROUNDS=${ROUNDS:-24}
RUN_TIMEOUT=${RUN_TIMEOUT:-600}
N=$(nproc)
if [ "$N" -ge 8 ]; then CORES="$((N - 4))-$((N - 1))"; else CORES="0-$((N - 1))"; fi
echo "== prebuild (nproc $N, ghim lõi $CORES, $ROUNDS vòng)"; uptime
cargo build --release --locked -p macon-engine --example frame_report || exit 3
(cd .bench/main && cargo build --release --locked -p macon-engine --example frame_report) || exit 3
(cd .bench/a2 && cargo build --release --locked -p macon-engine --example frame_report) || exit 3
cmp crates/macon-engine/examples/frame_report.rs .bench/main/crates/macon-engine/examples/frame_report.rs
cmp crates/macon-engine/examples/frame_report.rs .bench/a2/crates/macon-engine/examples/frame_report.rs

echo "== wait for loadavg < 0.30"
ok=0
for i in $(seq 1 90); do
  l=$(cut -d' ' -f1 /proc/loadavg)
  if awk -v l="$l" 'BEGIN { exit !(l < 0.30) }'; then ok=1; break; fi
  sleep 20
done
echo "loadavg at start: $(cat /proc/loadavg)"
declare -A BIN
BIN[A]=./target/release/examples/frame_report
BIN[B]=./.bench/main/target/release/examples/frame_report
BIN[A2]=./.bench/a2/target/release/examples/frame_report
# Thứ tự 6 lần: vòng chẵn (ABBA), vòng lẻ (BAAB, đổi vai A và B), A2 xoay ba vị trí đối xứng.
order() {
  local i=$1 k=$(( ($1 / 2) % 3 )) seq
  case $k in
    0) seq="A2 X Y Y X A2" ;;
    1) seq="X A2 Y Y A2 X" ;;
    *) seq="X Y A2 A2 Y X" ;;
  esac
  if [ $((i % 2)) = 0 ]; then seq=${seq//X/A}; seq=${seq//Y/B}; else seq=${seq//X/B}; seq=${seq//Y/A}; fi
  echo "$seq"
}
if [ "$ok" = 1 ]; then
  echo "LOAD_OK"
  # Không bọc vòng lặp bằng `|| rc=$?` (sẽ tắt `set -e` bên trong): mỗi lần chạy tự ghi lỗi và dừng vòng lặp.
  rc=0
  export LP_NUM_THREADS=4
  for i in $(seq 0 $((ROUNDS - 1))); do
    seq=$(order "$i")
    echo "== round $i start, loadavg $(cat /proc/loadavg)" >> "$tmp/bench.log"
    declare -A count=([A]=0 [B]=0 [A2]=0)
    for w in $seq; do
      count[$w]=$((count[$w] + 1))
      echo "=== round $i run $w ${count[$w]} order ${seq// /,}" >> "$tmp/bench.log"
      for mode in overhead viewports; do
        code=0
        timeout -k 10 "$RUN_TIMEOUT" taskset -c "$CORES" "${BIN[$w]}" "$mode" --software --rounds 2 \
          >> "$tmp/bench.log" 2>&1 || code=$?
        # `timeout`: 124 khi hết hạn (TERM), 137 khi phải KILL.
        if [ "$code" = 124 ] || [ "$code" = 137 ]; then
          echo "RUN_TIMEOUT round $i run $w ${count[$w]} mode $mode after ${RUN_TIMEOUT}s (exit $code)" >> "$tmp/bench.log"
          rc=1
          break 3
        elif [ "$code" != 0 ]; then
          echo "RUN_FAILED round $i run $w ${count[$w]} mode $mode (exit $code)" >> "$tmp/bench.log"
          rc=1
          break 3
        fi
      done
    done
    echo "== round $i done, loadavg $(cat /proc/loadavg)" >> "$tmp/bench.log"
  done
  cat "$tmp/bench.log"
  echo "BENCH_RC=$rc"
  [ "$rc" = 0 ] || exit 7
  echo "== parse"
  prc=0
  python3 changes/WP-RT1-perf/parse.py "$tmp/bench.log" --rounds "$ROUNDS" --rows || prc=$?
  echo "PARSE_RC=$prc"
  [ "$prc" = 0 ] || exit 8
  abba=DONE
else
  echo "LOAD_TOO_HIGH: ABBA skipped"
  abba=SKIPPED
fi
echo "loadavg at end: $(cat /proc/loadavg)"
rm -rf .bench/main/target .bench/a2/target
echo "ABBA_STATUS=$abba"
status=0
[ "$abba" = DONE ] || status=6
echo "RUN_DONE status=$status"
exit "$status"
