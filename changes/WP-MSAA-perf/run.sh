#!/usr/bin/env bash
# WP-MSAA b9: ABBA CPU `Off` theo quy tắc 7.3 (đăng ký trước khi đo), và phép kiểm thước đo `tải_ngoài`.
# Lịch, bench, NOISE, LOAD giữ như changes/WP-RT1-perf/run.sh; chỉ đổi đại lượng tải (parse.py, docstring).
# Chạy từ gốc một cây do prepare.sh dựng NGOÀI repo, chép sang home1 bằng remote-check.sh:
#   A  = gốc cây     = git archive của A (nhánh, cấu hình mặc định `Off`)
#   B  = .bench/main = git archive của B (`main` ngay trước b1)
#   A2 = .bench/a2   = git archive của cùng A (A', sàn nhiễu A/A)
# Mỗi cây dựng release `frame_report` vào MỘT CARGO_TARGET_DIR riêng (target/A, target/B, target/A2) và phải chứng minh
# nhị phân đúng cây: dòng `Compiling macon-engine (...)` nêu đúng thư mục của cây, SHA-256 của A khác của B.
# Chế độ:
#   MODE=abba (mặc định): ROUNDS vòng (mặc định 24), 6 lần mỗi vòng: vòng chẵn A B B A, vòng lẻ B A A B, hai lần A2
#     chèn đối xứng, vị trí xoay theo k = (vòng / 2) mod 3 (như RT1). Mỗi lần: `frame_report overhead --software
#     --rounds 2` rồi `frame_report viewports --software --rounds 2`, taskset 4 lõi cuối, LP_NUM_THREADS=4.
#   MODE=gauge: kiểm thước đo trước khi dùng (7.3). ROUNDS vòng (mặc định 6) cùng lịch và cùng bench; vòng i có
#     k = (0 1 2 2 1 0)[i mod 6] tiến trình bận một lõi (vòng lặp rỗng), ghim lõi 0..k-1, ngoài lõi của bench, chạy
#     suốt vòng (bật trước dòng start, tắt và chờ xong sau dòng done). parse.py --gauge kiểm dải đăng ký.
# Mỗi vòng ghi hai ảnh chụp (`== round i start|done, loadavg .., uptime .., cpu <8 cột>, tree <4 cột>`) chỉ bằng
# builtin của bash (không fork), nên CPU của chính phép đọc không rơi vào khoảng giữa hai ảnh chụp.
# Trước khi đo: chờ loadavg 1 phút < 0,30 tối đa 30 phút (như RT1); không đạt thì VẪN đo và ghi LOAD_WAIT=timeout
# (loại vòng là việc của tải_ngoài từng vòng; bỏ cả lượt thì mất một lượt đã định trước).
# Mỗi vòng `touch` gốc cây: remote-check.sh xoá thư mục ~/macon-build/* cũ hơn 3 giờ, lượt có thể dài hơn thế.
# Mã thoát: 3 dựng lỗi hay nhị phân không chứng minh được cây; 7 một lần chạy bench lỗi hay quá hạn; 8 parser báo dữ
# liệu thiếu/thừa (2) hay bộ đếm cùng mã khác nhau (1); 9 thước đo không đạt (MODE=gauge); còn lại mã của lệnh lỗi qua
# `set -e`. 0 khi đo xong VÀ parser trả 0.
set -euo pipefail
tmp=$(mktemp -d)
spin_pids=()
cleanup() {
  if [ "${#spin_pids[@]}" -gt 0 ]; then kill "${spin_pids[@]}" 2>/dev/null || true; fi
  rm -rf -- "$tmp"
}
trap cleanup EXIT
MODE=${MODE:-abba}
case $MODE in
  abba) ROUNDS=${ROUNDS:-24} ;;
  gauge) ROUNDS=${ROUNDS:-6} ;;
  *) echo "MODE phải là abba hoặc gauge: $MODE"; exit 2 ;;
esac
RUN_TIMEOUT=${RUN_TIMEOUT:-600}
top=$PWD
N=$(nproc)
if [ "$N" -ge 8 ]; then CORES="$((N - 4))-$((N - 1))"; else echo "cần >= 8 lõi để tách lõi bench và lõi bận"; exit 2; fi
CLK=$(getconf CLK_TCK)
echo "== MODE $MODE, nproc $N, ghim lõi $CORES, $ROUNDS vòng, CLK_TCK $CLK"
[ -f .bench/commits ] && cat .bench/commits
uptime
echo "== other measure/bisect scripts at start:"
ps -eo etime,cmd | grep -E "measure\.sh|bisect\.sh" | grep -v grep || echo "(none)"

declare -A TREE=([A]=. [B]=.bench/main [A2]=.bench/a2)
declare -A BIN
for w in A B A2; do
  dir=$(cd "${TREE[$w]}" && pwd)
  echo "== build $w in $dir, CARGO_TARGET_DIR=$top/target/$w"
  (cd "$dir" && CARGO_TARGET_DIR="$top/target/$w" cargo build --release --locked -p macon-engine --example frame_report) \
    > "$tmp/build-$w.log" 2>&1 || { tail -40 "$tmp/build-$w.log"; exit 3; }
  line=$(grep -E "Compiling macon-engine " "$tmp/build-$w.log") || { echo "TREE_CHECK_FAILED $w: no Compiling line"; exit 3; }
  echo "$line"
  [[ $line == *"($dir/crates/macon-engine)"* ]] || { echo "TREE_CHECK_FAILED $w: Compiling line is not of $dir"; exit 3; }
  BIN[$w]=$top/target/$w/release/examples/frame_report
  sha256sum "${BIN[$w]}"
done
cmp crates/macon-engine/examples/frame_report.rs .bench/main/crates/macon-engine/examples/frame_report.rs
cmp crates/macon-engine/examples/frame_report.rs .bench/a2/crates/macon-engine/examples/frame_report.rs
sha_a=$(sha256sum "${BIN[A]}" | cut -d" " -f1)
sha_b=$(sha256sum "${BIN[B]}" | cut -d" " -f1)
[ "$sha_a" != "$sha_b" ] || { echo "TREE_CHECK_FAILED: A and B binaries are identical"; exit 3; }
echo "TREE_CHECK_OK"

echo "== wait for loadavg < 0.30"
ok=0
for i in $(seq 1 90); do
  l=$(cut -d" " -f1 /proc/loadavg)
  if awk -v l="$l" "BEGIN { exit !(l < 0.30) }"; then ok=1; break; fi
  touch "$top"
  sleep 20
done
echo "loadavg at start: $(cat /proc/loadavg)"
if [ "$ok" = 1 ]; then echo "LOAD_WAIT=ok"; else echo "LOAD_WAIT=timeout"; fi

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

# Ảnh chụp của vòng: chỉ builtin (read, echo), không fork. Cột của /proc/self/stat sau "comm) ": $1 = state (cột 3),
# nên utime, stime, cutime, cstime (cột 14-17) là ${12}..${15}.
snap() {
  local kind=$1 round=$2 la up u n s i w q sq st rest f
  read -r la < /proc/loadavg
  read -r up rest < /proc/uptime
  read -r _ u n s i w q sq st rest < /proc/stat
  read -r f < "/proc/$$/stat"
  f=${f##*) }
  set -- $f
  echo "== round $round $kind, loadavg $la, uptime $up, cpu $u $n $s $i $w $q $sq $st, tree ${12} ${13} ${14} ${15}"
}

GAUGE_K=(0 1 2 2 1 0)
rc=0
export LP_NUM_THREADS=4
echo "CLK_TCK $CLK" >> "$tmp/bench.log"
for i in $(seq 0 $((ROUNDS - 1))); do
  touch "$top"
  seq=$(order "$i")
  if [ "$MODE" = gauge ]; then
    k=${GAUGE_K[$((i % 6))]}
    echo "== round $i spinners $k" >> "$tmp/bench.log"
    spin_pids=()
    for c in $(seq 0 $((k - 1))); do
      taskset -c "$c" bash -c "while :; do :; done" &
      spin_pids+=($!)
    done
    sleep 2
  fi
  snap start "$i" >> "$tmp/bench.log"
  declare -A count=([A]=0 [B]=0 [A2]=0)
  for w in $seq; do
    count[$w]=$((count[$w] + 1))
    echo "=== round $i run $w ${count[$w]} order ${seq// /,}" >> "$tmp/bench.log"
    for mode in overhead viewports; do
      code=0
      timeout -k 10 "$RUN_TIMEOUT" taskset -c "$CORES" "${BIN[$w]}" "$mode" --software --rounds 2 \
        >> "$tmp/bench.log" 2>&1 || code=$?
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
  snap done "$i" >> "$tmp/bench.log"
  if [ "${#spin_pids[@]}" -gt 0 ]; then
    kill "${spin_pids[@]}"
    wait "${spin_pids[@]}" 2>/dev/null || true
    spin_pids=()
  fi
done
cat "$tmp/bench.log"
echo "BENCH_RC=$rc"
[ "$rc" = 0 ] || exit 7
echo "loadavg at end: $(cat /proc/loadavg)"
echo "== other measure/bisect scripts at end:"
ps -eo etime,cmd | grep -E "measure\.sh|bisect\.sh" | grep -v grep || echo "(none)"
echo "== parse"
prc=0
if [ "$MODE" = gauge ]; then
  python3 changes/WP-MSAA-perf/parse.py --gauge "$tmp/bench.log" --rounds "$ROUNDS" || prc=$?
  echo "PARSE_RC=$prc"
  [ "$prc" = 0 ] || { [ "$prc" = 1 ] && exit 9; exit 8; }
else
  python3 changes/WP-MSAA-perf/parse.py "$tmp/bench.log" --rounds "$ROUNDS" --rows || prc=$?
  echo "PARSE_RC=$prc"
  [ "$prc" = 0 ] || exit 8
fi
echo "RUN_DONE status=0"
