#!/bin/bash
# Dựng cây tạm <đích> từ commit <rev>, cộng test tái hiện. Dùng: stage.sh <rev> <đích chưa tồn tại> lost|fault
# Rồi chạy trên home1, MỖI module một lệnh (W-1 cố ý không thu hồi bộ vẽ khi panic, nên cần tiến trình riêng):
#   remote-check.sh <đích> <tên> "MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked window_lost_tests -- --test-threads=1 --nocapture"
#   remote-check.sh <đích> <tên> "MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked window_fault_tests -- --test-threads=1 --nocapture"
# Lệnh thứ hai chỉ cho cây `fault`.
set -euo pipefail
usage="dùng: stage.sh <rev> <đích chưa tồn tại> lost|fault"
[ $# -eq 3 ] || { echo "$usage" >&2; exit 2; }
rev=$1; out=$2; set_=$3
case $set_ in lost|fault) ;; *) echo "$usage" >&2; exit 2 ;; esac
here=$(cd "$(dirname "$0")" && pwd)
[ ! -e "$out" ] || { echo "đích đã tồn tại: $out"; exit 2; }
mkdir -p "$out"
git -C "$here" rev-parse --verify "$rev^{commit}"
# Từ gốc repo: `git archive` trong thư mục con chỉ lấy thư mục đó.
git -C "$(git -C "$here" rev-parse --show-toplevel)" archive "$rev" | tar -C "$out" -xf -
gpu=$out/crates/macon-engine/src/gpu
printf '\n' >> "$gpu/mod.rs"
# `fault` trước `lost`: đúng thứ tự rustfmt.
if [ "$set_" = fault ]; then
  cp "$here/window_fault_tests.rs" "$gpu/"
  printf '#[cfg(test)]\nmod window_fault_tests;\n' >> "$gpu/mod.rs"
fi
cp "$here/window_lost_tests.rs" "$gpu/"
printf '#[cfg(test)]\nmod window_lost_tests;\n' >> "$gpu/mod.rs"
