#!/bin/bash
# Chạy các binary test GPU của macon-engine nhiều lần để đo treo/crash theo cấu hình backend/khoá.
# Dùng: run.sh NAME "WGPU_BACKEND hoặc rỗng" NOLOCK(0|1) WORKERS ITERS_PER_WORKER
NAME=$1; BACKENDS=$2; NOLOCK=$3; WORKERS=$4; ITERS=$5
DEPS=${CARGO_TARGET_DIR:-target}/debug/deps
OUT=${OUT:-/c/macon-e4-results}; mkdir -p "$OUT"
BINS="budget budget_final budget_peak budget_slots budget_total hardening_repro hardening_repro2 lifecycle limits offscreen qa_p5_budget resource_snapshot viewport_text headless"
export MACON_REQUIRE_GPU=1
[ -n "$BACKENDS" ] && export WGPU_BACKEND=$BACKENDS
[ "$NOLOCK" = 1 ] && export MACON_SPIKE_NOLOCK=1
worker() {
  w=$1
  for i in $(seq 1 "$ITERS"); do
    for b in $BINS; do
      exe=$(ls -t "$DEPS"/$b-*.exe 2>/dev/null | head -1)
      timeout -k 5 300 "$exe" >/dev/null 2>"$OUT/$NAME.w$w.i$i.$b.err"
      echo "$NAME,$w,$i,$b,$?" >> "$OUT/$NAME.csv"
    done
  done
}
for w in $(seq 1 "$WORKERS"); do worker "$w" & done
wait
echo done >> "$OUT/$NAME.done"
