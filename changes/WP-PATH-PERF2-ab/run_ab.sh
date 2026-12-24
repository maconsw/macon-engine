#!/usr/bin/env bash
# Chạy kit A/B ảnh từ gốc một cây do prepare_ab.sh dựng, trên home1. Hai cây chạy nối tiếp, một tiến trình GPU mỗi lúc.
#   MODE=ab (mặc định): vẽ mọi cảnh ở A rồi B, so bằng `compare.py ab`.
#   MODE=build: chỉ biên dịch bản test của hai cây.          MODE=list: chỉ số 50 ca gradient của S-Q10 (CPU).
#   MODE=register: SHA của cây B và `H`, `D` của các cảnh S-Q10 ở cây đó (dán mọi dòng `SQ10_` vào sq10_levels.txt, commit
#                 trước lượt quét đầu tiên; MODE=sweep từ chối mức của cây B khác).
#   MODE=sweep: quét S-Q10 ở A rồi B với sq10_levels.txt, so bằng `compare.py sweep`.
set -euo pipefail
kit=changes/WP-PATH-PERF2-ab
top=$PWD
MODE=${MODE:-ab}
cat .bench/ab
declare -A TREE=([A]=$top [B]=$top/.bench/main)
# Test $2 của cây $1, đầu ra vào $top/target/ab/$1; test không chạy (tên sai) là lỗi.
run() {
  local dir=$top/target/ab/$1
  mkdir -p -- "$dir"
  (cd "${TREE[$1]}" && CARGO_TARGET_DIR="$top/target/$1" MACON_REQUIRE_GPU=1 MACON_PATH_AB_OUT="$dir" \
    MACON_PATH_AB_LEVELS="$top/$kit/sq10_levels.txt" \
    cargo test -p macon-engine --locked --lib "offscreen::path_ab::$2" -- --exact --ignored --nocapture --test-threads=1) \
    > "$dir/$2.log" 2>&1 || { tail -40 "$dir/$2.log"; exit 7; }
  grep -q "^test result: ok. 1 passed" "$dir/$2.log" || { echo "$1: $2 không chạy"; exit 7; }
}
case $MODE in
  build)
    for t in A B; do
      (cd "${TREE[$t]}" && CARGO_TARGET_DIR="$top/target/$t" cargo test -p macon-engine --locked --lib --no-run)
    done
    ;;
  list) run B path_ab_list; grep "^SQ10_CASE" "$top/target/ab/B/path_ab_list.log" ;;
  register) run B path_ab_register; echo "SQ10_B $(sed -n "s/^b=//p" .bench/ab)"; grep "^SQ10_LEVEL" "$top/target/ab/B/path_ab_register.log" ;;
  ab)
    [ ! -e target/ab ] || { echo "target/ab đã có: dựng cây mới cho mỗi lượt"; exit 3; }
    run A path_ab_run
    run B path_ab_run
    python3 -B "$kit/compare.py" ab "$(sed -n "s/^row=//p" .bench/ab)" target/ab/A target/ab/B
    ;;
  sweep)
    python3 -B "$kit/compare.py" levels "$kit/sq10_levels.txt" .bench/ab
    run A path_ab_sweep
    run B path_ab_sweep
    python3 -B "$kit/compare.py" sweep target/ab/A target/ab/B
    ;;
  *) echo "MODE phải là build, list, register, ab hay sweep: $MODE"; exit 2 ;;
esac
