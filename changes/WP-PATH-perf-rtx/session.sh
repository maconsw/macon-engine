#!/usr/bin/env bash
# Trọn buổi đo GPU thật của WP-PATH b9 bằng MỘT lệnh (issue #177; tài liệu `changes/WP-PATH-perf-rtx.md` mục 3.5).
#
# Người dùng tự chạy trong Git Bash khi ĐÃ ĐÓNG mọi phiên claude và ứng dụng nặng (mục 3.0), máy cắm sạc:
#
#   bash <worktree>/changes/WP-PATH-perf-rtx/session.sh <worktree> <results> <pm-tools>/gpu-run.sh <gpu-logs>
#
# Bốn đường dẫn tuyệt đối dạng `/x/...`, không khoảng trắng: worktree sạch ở commit cần đo; thư mục kết quả NGOÀI worktree;
# gpu-run.sh thật; thư mục gpu-run.sh ghi `gpu-<tên>.log`.
#
# Thứ tự: lượt giả dưới gpu-run.sh -> bước 6 (thu hồi cả cây) -> thước đo -> P1 -> nghỉ 5 phút -> P2 -> số liệu hai lượt.
# Bước nào lỗi thì DỪNG NGAY ở đó, mã 1 (đối số hay điều kiện sai: mã 2, chưa chạy gì). Script không dừng tiến trình nào, không
# xoá tệp hay khoá nào, không chạy ca hết bộ nhớ, và không chạy tiếp từ giữa chừng: chạy lại là một buổi mới, thư mục mới.
set -u -o pipefail

KIT=changes/WP-PATH-perf-rtx

die() {
  echo "DỪNG: $1" >&2
  exit "${2:-1}"
}

step() {
  echo
  echo "== $(date '+%F %T') $1"
}

# run <mô tả> <lệnh...>: mã khác 0 thì dừng.
run() {
  local what=$1 rc
  shift
  "$@"
  rc=$?
  [ "$rc" -eq 0 ] || die "$what: mã $rc (nghĩa của mã: tài liệu mục 3.3 cho run.py, 3.4 cho parse.py)"
}

# gpu <tên> <hạn giây> <lệnh>: chạy dưới gpu-run.sh. Script đó luôn thoát 0 khi lệnh của nó lỗi: mã thật là `GPU_EXIT=` trong log.
gpu() {
  local name="pathb9-rtx-$stamp-$1" log rc code
  log="$gpu_logs/gpu-$name.log"
  [ ! -e "$log" ] || die "đã có $log"
  echo "log: $log (nếu một lượt khác đang giữ gpu.lock thì gpu-run.sh chờ tới khi nó trả khoá)"
  bash "$gpu_run" "$wt" "$name" "$3" "$2"
  rc=$?
  [ -f "$log" ] || die "gpu-run.sh $1: mã $rc, không có log $log"
  code=$(sed -n 's/^GPU_EXIT=\([0-9][0-9]*\).*$/\1/p' "$log" | tail -n 1)
  if [ "$rc" -ne 0 ] || [ "$code" != 0 ]; then
    tail -n 30 "$log"
    die "gpu-run.sh $1: mã $rc, GPU_EXIT=${code:-không có}. Có [lock:no_table]: còn phiên claude đang mở (tài liệu mục 7)"
  fi
}

session() {
  local rc tree="$out/tree-check.txt" real="$out/real"
  echo "Buổi đo $stamp, HEAD $(git rev-parse HEAD), kết quả ở $out"

  step "1/7 lượt giả dưới gpu-run.sh (không GPU)"
  gpu fake 900 "python $KIT/run.py measure --fake --repo . --run P1 --out $out/fake"
  python "$KIT/parse.py" --allow-fake --run "$out/fake/rtx-P1.log"
  rc=$?
  # Dữ liệu giả không bao giờ cho mã 0: đúng là 7 (hay 8, tài liệu mục 3.1).
  [ "$rc" -eq 7 ] || [ "$rc" -eq 8 ] || die "đọc lượt giả: mã $rc, cần 7 hay 8"

  step "2/7 bước 6: thu hồi cả cây tiến trình"
  python -c "import sys; sys.path.insert(0, '$KIT'); import test_proctree as t; sys.exit(t.manual_tree_check())" > "$tree"
  rc=$?
  cat "$tree"
  [ "$rc" -eq 0 ] || die "bước 6 không đạt: mã $rc, xem $tree"
  python "$KIT/sysquery.py" tree >> "$tree"
  rc=$?
  tail -n 1 "$tree"
  [ "$rc" -eq 0 ] || die "bước 6, tìm tiến trình còn sót: mã $rc, xem $tree"

  step "3/7 thước đo tải nền"
  run "thước đo" python "$KIT/run.py" gauge --out "$real"
  run "đọc thước đo" python "$KIT/parse.py" --gauge "$real/rtx-gauge.log" --tree-check "$tree"

  step "4/7 lượt P1"
  gpu p1 5400 "python $KIT/run.py measure --run P1 --out $real"
  run "đọc P1" python "$KIT/parse.py" --run "$real/rtx-P1.log" --tree-check "$tree"

  step "5/7 nghỉ 5 phút cho GPU nguội"
  run "nghỉ" sleep 300

  step "6/7 lượt P2"
  gpu p2 5400 "python $KIT/run.py measure --run P2 --out $real"
  run "đọc P2" python "$KIT/parse.py" --run "$real/rtx-P2.log" --tree-check "$tree"

  step "7/7 số liệu hai lượt"
  run "verdict" python "$KIT/parse.py" --verdict "$real/rtx-P1.log" "$real/rtx-P2.log" --gauge "$real/rtx-gauge.log" \
    --tree-check "$tree"

  step "XONG. Gửi lại thư mục $out và $gpu_logs/gpu-pathb9-rtx-$stamp-*.log"
}

[ $# -eq 4 ] || die "dùng: session.sh <worktree> <results> <gpu-run.sh> <gpu-logs>" 2
for path in "$@"; do
  # Đường dẫn đi qua `bash -c` của gpu-run.sh và phép tách dòng lệnh của gpulock.py: chỉ nhận ký tự không cần nháy.
  [[ $path =~ ^/[A-Za-z0-9._/+-]+$ ]] || die "đường dẫn phải tuyệt đối (/x/...), chỉ gồm chữ, số và . _ / + -: '$path'" 2
done
wt=${1%/} results=${2%/} gpu_run=$3 gpu_logs=${4%/}
case "$results/" in "$wt"/*) die "thư mục kết quả phải nằm ngoài worktree: $results" 2 ;; esac
[ "${gpu_run##*/}" = gpu-run.sh ] && [ -f "$gpu_run" ] || die "không phải gpu-run.sh: $gpu_run" 2
[ -d "$gpu_logs" ] || die "không có thư mục $gpu_logs" 2
cd "$wt" && [ -f "$KIT/run.py" ] || die "không phải worktree có bộ công cụ: $wt" 2
dirty=$(git status --porcelain --untracked-files=all) || die "git status lỗi ở $wt" 2
[ -z "$dirty" ] || die "cây làm việc không sạch (tài liệu mục 3.0):
$dirty" 2

stamp=$(date +%Y%m%d-%H%M%S)
out="$results/pathb9-rtx-$stamp"
mkdir -p "$results" && mkdir "$out" || die "không tạo được $out" 2
trap 'exit 130' INT TERM
session 2>&1 | tee -i "$out/session.log"
exit "${PIPESTATUS[0]}"
