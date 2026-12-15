#!/usr/bin/env bash
# SHADOW-b số đo trên home1 (quy tắc ABBA đăng ký ở changes/WP-SHADOW.md mục 5). Chạy từ gốc một bản sao do
# remote-check tạo; `.bench/` là bản chép tạm, không commit:
#   A  = cây hiện tại (nhánh feat/wp-shadow-b)
#   B  = .bench/main = git archive 64be8e5 (main TRƯỚC SHADOW-a: chưa có bóng)
#   A2 = .bench/a2   = git archive của cùng cây A (A', sàn nhiễu A/A)
# Chuẩn bị (máy dev, thư mục NGOÀI repo, xoá sau khi đo):
#   git archive HEAD | tar -x -C <dir>; mkdir -p <dir>/.bench/main <dir>/.bench/a2
#   git archive 64be8e5 | tar -x -C <dir>/.bench/main; git archive HEAD | tar -x -C <dir>/.bench/a2
# 1. Dựng release (frame_report cả ba; screenshot cho A, B). 2. Ảnh: screenshot A và B ở scale 1; 1,5; 2, cmp.
# 3. Chờ loadavg 1 phút < 0,30 (tối đa 30 phút); không đạt thì KHÔNG đo ABBA (ABBA_STATUS=SKIPPED).
# 4. ABBA ROUNDS vòng (mặc định 24), 6 lần mỗi vòng: vòng chẵn A B B A, vòng lẻ B A A B, hai lần A2 chèn đối
#    xứng, vị trí xoay theo k = (vòng / 2) mod 3. Mỗi lần `frame_report overhead --software --rounds 2`, taskset
#    4 lõi cuối, LP_NUM_THREADS=4. Tách số bằng changes/WP-SHADOW-perf/parse.py --rounds ROUNDS (--rows: số thô).
# 5. frame_report shadow (A) trên cùng lõi (số lavapipe, không phải ms GPU thật).
# Tệp tạm (ảnh, log bench) nằm trong một thư mục riêng của lượt (`mktemp -d`), xoá đúng thư mục đó khi thoát.
# Mã thoát: bước bắt buộc lỗi thì dừng ngay với mã của bước đó (3 dựng, 4 chụp ảnh, 7 bench, 8 parser báo dữ liệu
# thiếu/thừa hay bộ đếm khung cuối khác nhau, còn lại mã của lệnh lỗi qua `set -e`); chạy hết mà ảnh A/B khác
# (SCREENSHOTS_SAME=0) thì 5; ABBA bị bỏ qua thì 6. 0 chỉ khi ảnh giống hệt VÀ ABBA đã đo VÀ parser trả 0.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
ROUNDS=${ROUNDS:-24}
N=$(nproc)
if [ "$N" -ge 8 ]; then CORES="$((N - 4))-$((N - 1))"; else CORES="0-$((N - 1))"; fi
echo "== prebuild (nproc $N, ghim lõi $CORES, $ROUNDS vòng)"; uptime
cargo build --release --locked -p macon-engine --example frame_report --example screenshot || exit 3
(cd .bench/main && cargo build --release --locked -p macon-engine --example frame_report --example screenshot) || exit 3
(cd .bench/a2 && cargo build --release --locked -p macon-engine --example frame_report) || exit 3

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
    declare -A count=([A]=0 [B]=0 [A2]=0)
    for w in $seq; do
      count[$w]=$((count[$w] + 1))
      echo "=== round $i run $w ${count[$w]} order ${seq// /,}" >> "$tmp/bench.log"
      if ! taskset -c "$CORES" "${BIN[$w]}" overhead --software --rounds 2 >> "$tmp/bench.log" 2>&1; then
        echo "RUN_FAILED round $i run $w" >> "$tmp/bench.log"
        rc=1
        break 2
      fi
    done
    echo "== round $i done, loadavg $(cat /proc/loadavg)" >> "$tmp/bench.log"
  done
  cat "$tmp/bench.log"
  echo "BENCH_RC=$rc"
  [ "$rc" = 0 ] || exit 7
  echo "== parse"
  # `abba=DONE` chỉ sau khi parser trả 0: đủ ROUNDS vòng, đủ sáu lần chạy, đủ số đo và dòng "khung cuối" ở mọi lần,
  # và bộ đếm khung cuối giống nhau (parse.py: 2 = thiếu/thừa dữ liệu, 1 = bộ đếm khác nhau).
  prc=0
  python3 changes/WP-SHADOW-perf/parse.py "$tmp/bench.log" --rounds "$ROUNDS" --rows || prc=$?
  echo "PARSE_RC=$prc"
  [ "$prc" = 0 ] || exit 8
  abba=DONE
else
  echo "LOAD_TOO_HIGH: ABBA skipped"
  abba=SKIPPED
fi
echo "loadavg after bench: $(cat /proc/loadavg)"

echo "== frame_report shadow (A; lavapipe, không phải ms GPU thật)"
LP_NUM_THREADS=4 taskset -c "$CORES" ./target/release/examples/frame_report shadow --software
echo "loadavg at end: $(cat /proc/loadavg)"
rm -rf .bench/main/target .bench/a2/target
echo "SCREENSHOTS_SAME=$same"
echo "ABBA_STATUS=$abba"
status=0
[ "$abba" = DONE ] || status=6
[ "$same" = 1 ] || status=5
echo "RUN_DONE status=$status"
exit "$status"
