#!/bin/bash
# Dựng cây tạm <đích> từ commit <rev>, cộng test tái hiện. Dùng: stage.sh <rev> <đích chưa tồn tại> lost|fault
# Rồi chạy trên home1: remote-check.sh <đích> <tên> "MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked window_ -- --test-threads=1 --nocapture"
set -eu
rev=$1; out=$2; set_=$3
here=$(cd "$(dirname "$0")" && pwd)
[ ! -e "$out" ] || { echo "đích đã tồn tại: $out"; exit 2; }
mkdir -p "$out"
git -C "$here" rev-parse --verify "$rev^{commit}"
# Từ gốc repo: `git archive` trong thư mục con chỉ lấy thư mục đó.
git -C "$(git -C "$here" rev-parse --show-toplevel)" archive "$rev" | tar -C "$out" -xf -
gpu=$out/crates/macon-engine/src/gpu
cp "$here/window_lost_tests.rs" "$gpu/"
printf '\n#[cfg(test)]\nmod window_lost_tests;\n' >> "$gpu/mod.rs"
if [ "$set_" = fault ]; then
  cp "$here/window_fault_tests.rs" "$gpu/"
  printf '#[cfg(test)]\nmod window_fault_tests;\n' >> "$gpu/mod.rs"
fi
