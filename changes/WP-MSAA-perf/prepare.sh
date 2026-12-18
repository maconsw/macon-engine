#!/usr/bin/env bash
# Dựng cây đo của changes/WP-MSAA-perf/run.sh NGOÀI repo (máy dev, từ gốc repo):
#   bash changes/WP-MSAA-perf/prepare.sh <thư mục ra, chưa tồn tại> <A> <B>
# Gốc = git archive A; .bench/main = git archive B; .bench/a2 = git archive A (A'). Công cụ đo (chỉ thư mục
# changes/WP-MSAA-perf) lấy từ HEAD, đè lên gốc: không đụng mã được đo. `.bench/commits` ghi SHA đầy đủ để run.sh in ra.
# Sau đó: bash <remote-check.sh> <thư mục ra> <tên> "MODE=... bash changes/WP-MSAA-perf/run.sh".
set -euo pipefail
[ "$#" = 3 ] || { echo "dùng: prepare.sh <thư mục ra> <A> <B>"; exit 2; }
out=$1
a=$(git rev-parse --verify "$2^{commit}")
b=$(git rev-parse --verify "$3^{commit}")
tools=$(git rev-parse --verify HEAD)
[ ! -e "$out" ] || { echo "$out đã tồn tại"; exit 2; }
mkdir -p "$out/.bench/main" "$out/.bench/a2"
git archive "$a" | tar -x -C "$out"
git archive "$b" | tar -x -C "$out/.bench/main"
git archive "$a" | tar -x -C "$out/.bench/a2"
rm -rf "$out/changes/WP-MSAA-perf"
git archive "$tools" changes/WP-MSAA-perf | tar -x -C "$out"
printf "A  %s\nB  %s\nA2 %s\ntools %s\n" "$a" "$b" "$a" "$tools" > "$out/.bench/commits"
cat "$out/.bench/commits"
