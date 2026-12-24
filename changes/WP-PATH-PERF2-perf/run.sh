#!/usr/bin/env bash
# Đo thời gian của WP-PATH-PERF2 (mục 7.2). Chạy từ gốc một cây do prepare.sh của kit này dựng, trên home1, MỘT MÌNH.
#   MODE=abba (mặc định): 24 vòng, lịch ABBA và A' của kit b9; mỗi lần chạy là một `path2_bench --round i --frames 60`.
#   MODE=probe: 5 vòng, bản test release `perf2_probe_chart` (T4), chỉ cây A.
#   ROUNDS=<n>: chỉ cho lượt thử kit; parser không kết luận khi số vòng khác số đăng ký.
#   BUILD_ONLY=1: dựng, kiểm cây và đầu vào rồi thoát 0, không chạy bench.
# Lịch, ảnh chụp tải, chọn lõi, kiểm tiến trình khác và KIT_META là hàm của changes/WP-PATH-perf/run.sh (nạp, không chép).
# Mã thoát như kit b9: 3 dựng hay đầu vào sai, 7 một lần chạy lỗi, 10 máy không yên, 8 parser báo dữ liệu sai.
b9=changes/WP-PATH-perf
kit=changes/WP-PATH-PERF2-perf
RUN_SH_FUNCTIONS_ONLY=1
. "$b9/run.sh"
set -euo pipefail  # sau khi nạp: phép tìm CR ở đầu tệp b9 trả mã 1 khi kit sạch
# Cùng danh sách với `KIT_FILES` của parse.py.
KIT_FILES="bench.rs parse.py pins.txt prepare.sh probe_chart.rs rules.py run.sh tree.sh ../WP-PATH-perf/inputs.py \
../WP-PATH-perf/parse.py ../WP-PATH-perf/prepare.sh ../WP-PATH-perf/run.sh"
MODE=${MODE:-abba}
case $MODE in
  abba) ROUNDS=${ROUNDS:-24} meta_mode=abba config=Off ;;
  probe) ROUNDS=${ROUNDS:-5} meta_mode=path config=path ;;
  *) echo "MODE phải là abba hay probe: $MODE"; exit 2 ;;
esac
is_count "$ROUNDS" || { echo "ROUNDS phải là số nguyên dương: $ROUNDS"; exit 2; }
[ "$(cat .bench/config)" = "$config" ] || { echo "MODE $MODE không dùng cây $(cat .bench/config)"; exit 2; }
{ read -r kind && read -r stage_a && read -r stage_b; } < .bench/stage
RUN_TIMEOUT=${RUN_TIMEOUT:-900}
ALLOWED=$(allowed_cpus)
pick_cores "$ALLOWED" || { echo "cần >= 8 lõi được phép (có: $ALLOWED)"; exit 2; }
CLK=$(getconf CLK_TCK)
top=$PWD
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
echo "== MODE $MODE, cây $kind, giai đoạn A $stage_a, B $stage_b, lõi $CORES, $ROUNDS vòng"
cat .bench/commits
fr=$kit/bench.rs
python3 -B "$b9/inputs.py" verify . || { echo INPUTS_FAILED; exit 3; }
# `path2_bench` của phiên khác cũng là tiến trình đo.
others_now() { proc_records | sed $'s/\tpath2_bench\t/\tframe_report\t/' | others_in "$$"; }
others=$(others_now)
echo "== tiến trình khác lúc đầu: ${others:-(không)}"
others_start=$(count_lines "$others")

declare -A BIN
DEPS=()
if [ "$MODE" = probe ]; then
  CARGO_TARGET_DIR="$top/target/P" cargo test --release --locked -p macon-engine --lib --no-run > "$tmp/build.log" 2>&1 \
    || { tail -40 "$tmp/build.log"; exit 3; }
  bin=$(sed -n "s/.*Executable unittests src\/lib.rs (\(.*\))$/\1/p" "$tmp/build.log")
  [ -n "$bin" ] || { echo "TREE_CHECK_FAILED: không có bản test"; exit 3; }
  case $bin in /*) ;; *) bin=$top/$bin ;; esac
  BIN[A]=$bin
  rustc -vV > "$tmp/rustc-A"
  DEPS=(--tree A . "$tmp/rustc-A" "$bin.d")
else
  declare -A TREE=([A]=. [B]=.bench/main [A2]=.bench/a2)
  for w in A B A2; do
    dir=$(cd "${TREE[$w]}" && pwd)
    (cd "$dir" && CARGO_TARGET_DIR="$top/target/$w" cargo build --release --locked -p macon-engine --example path2_bench) \
      > "$tmp/build.log" 2>&1 || { tail -40 "$tmp/build.log"; exit 3; }
    grep -qF "($dir/crates/macon-engine)" "$tmp/build.log" || { echo "TREE_CHECK_FAILED $w: không dựng từ $dir"; exit 3; }
    BIN[$w]=$top/target/$w/release/examples/path2_bench
    (cd "$dir" && rustc -vV) > "$tmp/rustc-$w"
    DEPS+=(--tree "$w" "${TREE[$w]}" "$tmp/rustc-$w" "${BIN[$w]}.d")
  done
fi
sha256sum "${BIN[@]}"
python3 -B "$b9/inputs.py" collect . "$config" "${DEPS[@]}" > "$tmp/inputs.txt" || { echo INPUTS_FAILED; exit 3; }
grep "^INPUTS_SHA256=" "$tmp/inputs.txt"
meta=$(kit_meta "$meta_mode" "$config" .bench/commits "$kit" "$ROUNDS" "$fr" \
  "$(sed -n "s/^INPUTS_SHA256=//p" "$tmp/inputs.txt")") || { echo KIT_META_FAILED; exit 3; }
if [ "${BUILD_ONLY:-0}" = 1 ]; then echo "$meta"; echo "BUILD_ONLY: dừng trước khi đo"; exit 0; fi
{
  echo "$meta"
  echo "P2_STAGE kind=$kind a=$stage_a b=$stage_b"
  echo "OTHERS_START=$others_start"
  echo "CLK_TCK $CLK"
} > "$tmp/bench.log"

echo "== chờ loadavg < 0.30 (tối đa 30 phút)"
wait_state=timeout
for _ in $(seq 1 90); do
  read -r l _ < /proc/loadavg
  if awk -v l="$l" "BEGIN { exit !(l < 0.30) }"; then wait_state=ok; break; fi
  touch "$top"
  sleep 20
done
echo "LOAD_WAIT=$wait_state"
rc=0
export LP_NUM_THREADS=4
for i in $(seq 0 $((ROUNDS - 1))); do
  touch "$top"
  snap start "$i" >> "$tmp/bench.log"
  if [ "$MODE" = probe ]; then
    echo "=== round $i path probe" >> "$tmp/bench.log"
    bench "round $i probe" "${BIN[A]}" perf2_probe_chart --nocapture --test-threads=1 || { rc=1; break; }
  else
    seq=$(order "$i")
    declare -A count=([A]=0 [B]=0 [A2]=0)
    for w in $seq; do
      count[$w]=$((count[$w] + 1))
      echo "=== round $i run $w ${count[$w]} order ${seq// /,}" >> "$tmp/bench.log"
      bench "round $i run $w ${count[$w]}" "${BIN[$w]}" --round "$i" --frames 60 || { rc=1; break 2; }
    done
  fi
  snap done "$i" >> "$tmp/bench.log"
done
others=$(others_now)
others_end=$(count_lines "$others")
echo "OTHERS_END=$others_end" >> "$tmp/bench.log"
cat "$tmp/bench.log"
echo "BENCH_RC=$rc"
[ "$rc" = 0 ] || exit 7
echo "== tiến trình khác lúc cuối: ${others:-(không)}"
eligible "$others_start" "$others_end" || exit 10
python3 -B "$kit/parse.py" --report "$tmp/bench.log" || exit 8
