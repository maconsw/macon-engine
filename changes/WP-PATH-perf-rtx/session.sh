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
# Thứ tự: bước 0-6 của kịch bản kiểm (tài liệu mục 7; mỗi bước in ĐẠT hay KHÔNG ĐẠT) -> thước đo -> P1 -> nghỉ 5 phút -> P2 ->
# số liệu hai lượt. Bước nào lỗi thì DỪNG NGAY ở đó, mã 1 (đối số hay điều kiện sai: mã 2, chưa chạy gì). Không chạy ca hết bộ
# nhớ, không chạy tiếp từ giữa chừng: chạy lại là một buổi mới, thư mục mới.
#
# Script chỉ đụng thứ do CHÍNH nó tạo, và hoàn tác trên mọi đường ra, kể cả Ctrl+C (`cleanup`): tệp thử và cờ skip-worktree của
# bước 4; lượt giả chạy nền và khoá của lượt đó ở bước 5. Khoá đang do lượt khác giữ thì dừng, không chờ, không xoá.
set -u -o pipefail

KIT=changes/WP-PATH-perf-rtx
# Bước 5, "kết thúc trong vài giây sau khi xoá khoá": giám sát đọc khoá mỗi giây, cộng dừng cây tiến trình.
WATCH_LIMIT=10

check=     # bước kiểm đang chạy (rỗng: ngoài kịch bản kiểm)
probe=     # tệp thử của bước 4, khi còn trên đĩa
flagged=   # khác rỗng: bước 4 đang đặt cờ skip-worktree cho Cargo.lock
watch_name=
watch_pid= # gpu-run.sh chạy nền của bước 5, khi chưa thu hồi

die() {
  [ -z "$check" ] || echo "KHÔNG ĐẠT $check" >&2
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

# begin <bước> <mô tả>, pass: mở và đóng một bước kiểm.
begin() {
  check="bước $1"
  step "$check: $2"
}

pass() {
  echo "ĐẠT $check"
  check=
}

# capture <tệp> <mã đúng> <lệnh...>: giữ và in đầu ra; mã khác thì dừng.
capture() {
  local file=$1 want=$2 rc
  shift 2
  "$@" > "$file" 2>&1
  rc=$?
  cat "$file"
  [ "$rc" -eq "$want" ] || die "mã $rc, cần $want: $*"
}

# need <tệp> <regex> <điều phải có>
need() {
  grep -Eaq -- "$2" "$1" || die "thiếu $3 (xem $1)"
}

lock_free() {
  [ ! -e "$lock" ] || die "khoá $lock đang do lượt khác giữ ($(cat "$lock" 2>/dev/null)): không chờ, không xoá"
}

gpu_code() {
  sed -n 's/^GPU_EXIT=\([0-9][0-9]*\).*$/\1/p' "$1" | tail -n 1
}

# gpu <tên> <hạn giây> <lệnh>: chạy dưới gpu-run.sh, log ở `$log`. Script đó luôn thoát 0 khi lệnh của nó lỗi: mã thật là
# `GPU_EXIT=` trong log.
gpu() {
  local name="pathb9-rtx-$stamp-$1" rc code
  log="$gpu_logs/gpu-$name.log"
  [ ! -e "$log" ] || die "đã có $log"
  lock_free
  echo "log: $log"
  bash "$gpu_run" "$wt" "$name" "$3" "$2"
  rc=$?
  [ -f "$log" ] || die "gpu-run.sh $1: mã $rc, không có log $log"
  code=$(gpu_code "$log")
  if [ "$rc" -ne 0 ] || [ "$code" != 0 ]; then
    tail -n 30 "$log"
    die "gpu-run.sh $1: mã $rc, GPU_EXIT=${code:-không có}. Có [lock:no_table]: còn phiên claude đang mở (tài liệu mục 7)"
  fi
}

# Lượt chạy nền của bước 5 còn chạy.
watching() {
  [ -n "$(jobs -rp)" ]
}

# Khoá là của lượt chạy nền của bước 5: đúng tên lượt (có giờ của buổi) VÀ đúng pid của gpu-run.sh mà script này đã tạo.
own_lock() {
  [ -n "$watch_pid" ] || return 1
  [[ $(cat "$lock" 2>/dev/null) =~ ^gpu-$watch_name\ [0-9]{2}:[0-9]{2}:[0-9]{2}\ pid=$watch_pid$ ]]
}

# Xoá khoá, CHỈ khi nó là của lượt chạy nền của bước 5 (thử lại: Windows có thể từ chối khi driver đang đọc tệp).
drop_lock() {
  local try
  for try in 1 2 3; do
    own_lock || return 1
    rm -f -- "$lock" && return 0
    sleep 1
  done
  return 1
}

undo_probe() {
  [ -z "$probe" ] || { rm -f -- "$probe" && probe=; }
}

undo_flag() {
  [ -z "$flagged" ] || { git update-index --no-skip-worktree Cargo.lock && flagged=; }
}

# Mọi đường ra của buổi đo: trả lại cây làm việc và dừng lượt chạy nền của bước 5. Mất khoá thì driver tự dừng cây tiến trình
# của nó (tài liệu mục 3.3); tín hiệu tới gpu-run.sh là cho lúc nó còn chờ khoá của lượt khác (chưa có khoá để xoá).
cleanup() {
  trap '' INT TERM HUP PIPE
  undo_probe || echo "CẢNH BÁO: chưa xoá được $probe, xoá bằng tay" >&2
  undo_flag || echo "CẢNH BÁO: chạy tay: git update-index --no-skip-worktree Cargo.lock" >&2
  if [ -n "$watch_pid" ]; then
    ! watching || kill "$watch_pid"
    drop_lock
    # Lặp: `wait` trả về ngay một lần khi tín hiệu vừa bẫy còn được ghi nhận, dù lượt nền chưa thoát.
    while watching; do wait "$watch_pid"; done
  fi
}

step_1() {
  begin 1 "ngoài gpu-run.sh phải bị từ chối"
  capture "$out/step1.txt" 2 env MACON_GPU_LOCK="$lock" MACON_GPU_LOCK_TAG="gpu-x 00:00:00 pid=1" python "$KIT/run.py" lock-status
  need "$out/step1.txt" '^LOCK_STATUS os_pid=[0-9]+ ps_pid=[0-9]+ ' "ps_pid là số"
  need "$out/step1.txt" '^LOCK_STATUS chain ' "dòng LOCK_STATUS chain"
  need "$out/step1.txt" '^LOCK_STATUS code=(absent|other) ' "LOCK_STATUS code=absent hay other"
  pass
}

step_2() {
  local n
  begin 2 "khoá thật trong gpu-run.sh"
  gpu lockcheck 300 "python $KIT/run.py lock-status"
  cat "$log"
  need "$log" '^LOCK_STATUS code=ok' "LOCK_STATUS code=ok"
  need "$log" '^LOCK_STATUS os_pid=[0-9]+ ps_pid=[0-9]+ ' "ps_pid là số"
  n=$(grep -Eac "^LOCK_STATUS chain .*gpu-run\.sh \* pathb9-rtx-$stamp-lockcheck( |'|\$)" "$log")
  [ "$n" = 1 ] || die "cần đúng một dòng LOCK_STATUS chain của gpu-run.sh với tên lượt, có $n"
  pass
}

step_3() {
  local raw="$out/fake/rtx-P1.log" meta="$out/step3-meta.txt" head tree rc phases tag="gpu-pathb9-rtx-$stamp-fake" key
  begin 3 "lượt giả trọn đường khoá trong gpu-run.sh"
  # Ngủ 1 s mỗi lần chạy: vòng quá ngắn (~1 s) thì sai số của bộ đếm CPU có thể vượt ±2 % [snap.cpus] khi máy bận.
  gpu fake 900 "python $KIT/run.py measure --fake --fake-sleep 1 --repo . --run P1 --out $out/fake"
  head=$(git rev-parse HEAD) && tree=$(git rev-parse 'HEAD^{tree}') || die "git rev-parse lỗi"
  head -n 1 "$raw" > "$meta" || die "không đọc được $raw"
  cat "$meta"
  need "$meta" ' tree_clean=1 ' "tree_clean=1"
  need "$meta" " head=$head " "head= là HEAD"
  need "$meta" " tree=$tree " "tree= là HEAD^{tree}"
  for key in workload rustc cargo; do
    need "$meta" " $key=[^ -]" "$key= khác -"
  done
  # Trong log, `kitlib.enc` viết `-` là %2D, khoảng trắng là %20, `=` là %3D.
  need "$meta" " lock_tag=${tag//-/%2D}%20[0-9]{2}:[0-9]{2}:[0-9]{2}%20pid%3D[0-9]+ " "lock_tag= là thẻ của lượt"
  phases=$(sed -n 's/^LOCK_CHECK phase=\([^ ]*\) .*$/\1/p' "$raw" | tr '\n' ' ')
  [ "$phases" = "start round0 round1 round2 round3 round4 end " ] || die "các dòng LOCK_CHECK sai: $phases"
  tail -n 1 "$raw" | grep -Eaq '^RTX_END status=ok ' || die "dòng cuối của $raw không phải RTX_END status=ok"
  python "$KIT/parse.py" --allow-fake --run "$raw" > "$out/step3-parse.txt" 2>&1
  rc=$?
  cat "$out/step3-parse.txt"
  # Dữ liệu giả không bao giờ cho mã 0: đúng là 7 (hay 8, tài liệu mục 3.1).
  [ "$rc" -eq 7 ] || [ "$rc" -eq 8 ] || die "đọc lượt giả: mã $rc, cần 7 hay 8"
  need "$out/step3-parse.txt" '^FAKE ' "dòng FAKE của parser"
  pass
}

# Lượt giả với cây đang bẩn: mã 8, thông báo có <mục bẩn>, không ghi tệp nào vào thư mục ra.
refused() {
  local name=$1 entry=$2
  shift 2
  capture "$out/step4-$name.txt" 8 python "$KIT/run.py" "$@" --out "$out/$name"
  grep -Faq -- "$entry" "$out/step4-$name.txt" || die "thông báo thiếu \"$entry\""
  [ -z "$(ls -A "$out/$name" 2>/dev/null)" ] || die "$out/$name có tệp: cây bẩn mà vẫn ghi log"
}

step_4() {
  local file=crates/macon-engine/src/zz_rtx_probe.rs state
  begin 4 "cây bẩn bị từ chối"
  [ ! -e "$file" ] || die "đã có $file, không phải do script này tạo"
  probe="$wt/$file"
  ( set -o noclobber; : > "$probe" ) || { probe=; die "không tạo được $file"; }
  refused dirty "?? $file" measure --fake --repo . --run P1
  refused dirty-gauge "?? $file" gauge
  undo_probe || die "không xoá được $probe"
  state=$(git ls-files -v Cargo.lock)
  [ "$state" = "H Cargo.lock" ] || die "Cargo.lock đã có cờ từ trước ($state), không phải do script này đặt"
  flagged=1
  git update-index --skip-worktree Cargo.lock || die "không đặt được cờ skip-worktree"
  refused flag "SW Cargo.lock" measure --fake --repo . --run P1
  undo_flag || die "không bỏ được cờ skip-worktree"
  state=$(git ls-files -v Cargo.lock)
  [ "$state" = "H Cargo.lock" ] || die "Cargo.lock còn cờ: $state"
  state=$(git status --porcelain --untracked-files=all) || die "git status lỗi"
  [ -z "$state" ] || die "cây chưa sạch lại: $state"
  pass
}

no_fake_left() {
  capture "$1" 0 python "$KIT/sysquery.py" fake
  need "$1" '^LEFTOVER_ALL none mark=fake_frame_report\.py left=0 unclear=0 total=[1-9]' "LEFTOVER_ALL none"
}

step_5() {
  local t took rc
  begin 5 "giám sát khoá: xoá khoá của chính lượt giả đang chạy"
  no_fake_left "$out/step5-before.txt" # tiến trình giả có từ trước: không phân biệt được với của bước này
  watch_name="pathb9-rtx-$stamp-watch"
  log="$gpu_logs/gpu-$watch_name.log"
  [ ! -e "$log" ] || die "đã có $log"
  lock_free
  echo "log: $log"
  bash "$gpu_run" "$wt" "$watch_name" "python $KIT/run.py measure --fake --fake-sleep 30 --run P1 --out $out/watch" 900 &
  watch_pid=$!
  t=$SECONDS
  # Chờ tới khi khoá là của lượt này và một tiến trình giả (ngủ 30 s) đang chạy: khoá mất lúc đó phải do giám sát bắt.
  until own_lock && { python "$KIT/sysquery.py" fake > "$out/step5-running.txt" 2>&1; [ $? -eq 1 ]; }; do
    watching || die "lượt giả đã thoát trước khi xoá khoá, xem $log"
    [ $((SECONDS - t)) -lt 120 ] || die "sau 120 s chưa thấy lượt giả giữ khoá và chạy tiến trình giả"
    sleep 1
  done
  cat "$out/step5-running.txt"
  t=$SECONDS
  drop_lock || die "khoá không còn là của lượt giả này hay không xoá được: $(cat "$lock" 2>/dev/null)"
  echo "$(date +%T) đã xoá khoá của lượt giả gpu-$watch_name"
  wait "$watch_pid"
  rc=$?
  watch_pid=
  took=$((SECONDS - t))
  [ -f "$log" ] || die "gpu-run.sh watch: mã $rc, không có log $log"
  cat "$log"
  echo "lượt giả kết thúc sau $took s"
  [ "$took" -le "$WATCH_LIMIT" ] || die "lượt giả kết thúc sau $took s, cần <= $WATCH_LIMIT s"
  [ "$(gpu_code "$log")" = 10 ] || die "GPU_EXIT=$(gpu_code "$log"), cần 10"
  need "$log" '^RTX_STOP code=10 ' "RTX_STOP code=10"
  need "$log" '^lỗi: .*điểm kiểm during_(adapter|r0_0) \[lock:(absent|other)\]' "điểm kiểm during_adapter hay during_r0_0"
  no_fake_left "$out/step5-after.txt"
  pass
}

step_6() {
  local rc
  begin 6 "thu hồi cả cây tiến trình"
  python -c "import sys; sys.path.insert(0, '$KIT'); import test_proctree as t; sys.exit(t.manual_tree_check())" > "$tree_check"
  rc=$?
  cat "$tree_check"
  [ "$rc" -eq 0 ] || die "mã $rc, xem $tree_check"
  python "$KIT/sysquery.py" tree >> "$tree_check"
  rc=$?
  tail -n 1 "$tree_check"
  [ "$rc" -eq 0 ] || die "tìm tiến trình còn sót: mã $rc, xem $tree_check"
  pass
}

session() {
  local real="$out/real"
  tree_check="$out/tree-check.txt"
  trap cleanup EXIT
  # PIPE: đóng cửa sổ hay SIGTERM có thể dừng `tee` trước; ghi tiếp vào ống đã đóng không được bỏ qua `cleanup`.
  trap 'exit 130' INT TERM HUP PIPE
  echo "Buổi đo $stamp, HEAD $(git rev-parse HEAD), kết quả ở $out"

  begin 0 "cây làm việc sạch (đã kiểm trước khi tạo thư mục kết quả)"
  pass
  step_1
  step_2
  step_3
  step_4
  step_5
  step_6

  step "đo 1/5: thước đo tải nền"
  run "thước đo" python "$KIT/run.py" gauge --out "$real"
  run "đọc thước đo" python "$KIT/parse.py" --gauge "$real/rtx-gauge.log" --tree-check "$tree_check"

  step "đo 2/5: lượt P1"
  gpu p1 5400 "python $KIT/run.py measure --run P1 --out $real"
  run "đọc P1" python "$KIT/parse.py" --run "$real/rtx-P1.log" --tree-check "$tree_check"

  step "đo 3/5: nghỉ 5 phút cho GPU nguội"
  run "nghỉ" sleep 300

  step "đo 4/5: lượt P2"
  gpu p2 5400 "python $KIT/run.py measure --run P2 --out $real"
  run "đọc P2" python "$KIT/parse.py" --run "$real/rtx-P2.log" --tree-check "$tree_check"

  step "đo 5/5: số liệu hai lượt"
  run "verdict" python "$KIT/parse.py" --verdict "$real/rtx-P1.log" "$real/rtx-P2.log" --gauge "$real/rtx-gauge.log" \
    --tree-check "$tree_check"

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
# Khoá mà gpu-run.sh dùng, đọc từ chính nó (bước 1 và 5 cần đường dẫn này; không có bản chép thứ hai).
lock=$(sed -n 's/^export MACON_GPU_LOCK=//p' "$gpu_run" | tr -d '\r')
[[ $lock =~ ^/[A-Za-z0-9._/+-]+$ ]] || die "không đọc được đúng một dòng 'export MACON_GPU_LOCK=/...' trong $gpu_run" 2
[ -d "$gpu_logs" ] || die "không có thư mục $gpu_logs" 2
cd "$wt" && [ -f "$KIT/run.py" ] || die "không phải worktree có bộ công cụ: $wt" 2
dirty=$(git status --porcelain --untracked-files=all) || die "git status lỗi ở $wt" 2
[ -z "$dirty" ] || die "cây làm việc không sạch (tài liệu mục 3.0):
$dirty" 2

unset MACON_GPU_LOCK MACON_GPU_LOCK_TAG # chỉ gpu-run.sh (và bước 1) đặt hai biến này
stamp=$(date +%Y%m%d-%H%M%S)
out="$results/pathb9-rtx-$stamp"
mkdir -p "$results" && mkdir "$out" || die "không tạo được $out" 2
trap 'exit 130' INT TERM HUP
session 2>&1 | tee -i "$out/session.log"
exit "${PIPESTATUS[0]}"
