#!/usr/bin/env bash
# Dùng: ./run.sh <số lần> <timeout s> <tên> <env WGPU_BACKEND hoặc -> <tham số gpu-stress...>
# In: tên | số lần OK | treo | crash/lỗi khác. Treo = in "HANG"; crash = thoát bất thường không có HANG.
runs=$1; timeout=$2; name=$3; backend=$4; shift 4
bin="${BIN:-$(dirname "$0")/target/release/gpu-stress-spike}"
ok=0; hang=0; other=0; codes=""
for i in $(seq "$runs"); do
  if [ "$backend" = "-" ]; then unset WGPU_BACKEND; else export WGPU_BACKEND=$backend; fi
  out=$("$bin" --timeout "$timeout" "$@" 2>&1); code=$?
  if [ $code -eq 0 ] && echo "$out" | grep -q '^OK'; then ok=$((ok+1))
  elif echo "$out" | grep -q HANG; then hang=$((hang+1)); codes="$codes hang"
  else other=$((other+1)); codes="$codes exit=$code"; fi
done
echo "$name | $runs lần | OK $ok | treo $hang | crash/lỗi $other$codes"
