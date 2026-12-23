#!/usr/bin/env bash
# Dựng cây đo P2/P7 của WP-CLIP NGOÀI repo (máy dev, từ gốc repo, công cụ đã commit):
#   bash changes/WP-CLIP-perf/prepare.sh <thư mục ra, chưa tồn tại> <A> <B>
# Ba cây A, B, A' do changes/WP-MSAA-perf/prepare.sh dựng; thêm công cụ của thư mục này (từ HEAD) và chèn phép dò P7
# vào cả ba. Sau đó: bash <remote-check.sh> <thư mục ra> <tên có "measure"> "bash changes/WP-CLIP-perf/run.sh".
set -euo pipefail
[ "$#" = 3 ] || { echo "dùng: prepare.sh <thư mục ra> <A> <B>"; exit 2; }
out=$1
bash changes/WP-MSAA-perf/prepare.sh "$out" "$2" "$3"
git archive HEAD changes/WP-CLIP-perf | tar -x -C "$out"
python changes/WP-CLIP-perf/probe.py "$out" "$out/.bench/main" "$out/.bench/a2"
