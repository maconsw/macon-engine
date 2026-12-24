#!/usr/bin/env bash
# WP-PATH b9: ABBA CPU (`Off`, và một lượt `Auto`) theo WP-MSAA 7.3, phép kiểm thước đo `tải_ngoài`, và chế độ `path`.
# Quy tắc đăng ký trước khi đo: changes/WP-PATH.md mục 7.1, "Đăng ký b9". Lịch, bench, NOISE, LOAD, ảnh chụp tải giữ
# nguyên như changes/WP-MSAA-perf/run.sh (chép có chỉnh).
# Chạy từ gốc một cây do prepare.sh dựng NGOÀI repo, chép sang home1 bằng remote-check.sh.
# Cây abba/auto (prepare.sh abba|auto):
#   A  = gốc cây     = git archive của A (`origin/main` sau b8, cấu hình theo .bench/config: Off hay Auto)
#   B  = .bench/main = git archive của B (`main` ngay trước b3)
#   A2 = .bench/a2   = git archive của cùng A (A', sàn nhiễu A/A; cùng cấu hình với A)
# Mỗi cây dựng release `frame_report` vào MỘT CARGO_TARGET_DIR riêng (target/A, target/B, target/A2) và phải chứng minh
# nhị phân đúng cây: dòng `Compiling macon-engine (...)` nêu đúng thư mục của cây, SHA-256 của A khác của B.
# frame_report.rs: Off ⇒ A, A2, B giống từng byte (cmp); Auto ⇒ A = A2 (cmp), A khác B đúng một dòng `.with_msaa(...Auto)`.
# Cây path (prepare.sh path): gốc = HEAD + hai probe cfg(test). Dựng release `frame_report` và bản test release của lib.
# Chế độ:
#   MODE=abba (mặc định): ROUNDS vòng (mặc định 24), 6 lần mỗi vòng: vòng chẵn A B B A, vòng lẻ B A A B, hai lần A2
#     chèn đối xứng, vị trí xoay theo k = (vòng / 2) mod 3 (như RT1). Mỗi lần: `frame_report overhead --software
#     --rounds 2` rồi `frame_report viewports --software --rounds 2`, taskset 4 lõi cuối trong các CPU được phép (affinity), LP_NUM_THREADS=4.
#   MODE=gauge: kiểm thước đo (WP-MSAA 7.3). ROUNDS vòng (mặc định 6) cùng lịch và cùng bench; vòng i có
#     k = (0 1 2 2 1 0)[i mod 6] tiến trình bận một lõi, ghim k lõi đầu trong các CPU được phép, ngoài lõi của bench, chạy suốt vòng.
#   MODE=path: ROUNDS vòng (mặc định 5), mỗi vòng i `frame_report path --software --rounds 1 --first-round i --frames 60`
#     rồi bản test `perf_probe --nocapture --test-threads=1 --skip kit_` (MACON_REQUIRE_GPU=1), cùng taskset và
#     LP_NUM_THREADS.
#     `--first-round i` (sửa b9 fix1): mỗi vòng ngoài là một tiến trình mới, nên thiếu nó thì vòng trong luôn là 0 và
#     thứ tự khối `miss`/`hit` (và thứ tự cảnh của `hit`) không đổi theo vòng như đăng ký; parse.py kiểm thứ tự này.
# Mỗi vòng ghi hai ảnh chụp (`== round i start|done, loadavg .., uptime .., cpu <8 cột>, tree <4 cột>`) chỉ bằng
# builtin của bash (không fork), nên CPU của chính phép đọc không rơi vào khoảng giữa hai ảnh chụp.
# Trước khi đo: chờ loadavg 1 phút < 0,30 tối đa 30 phút; không đạt thì VẪN đo và ghi LOAD_WAIT=timeout.
# Mỗi vòng `touch` gốc cây: remote-check.sh xoá thư mục ~/macon-build/* cũ hơn 3 giờ, lượt có thể dài hơn thế.
# 7.1 "Máy" (b9 fix2): số tiến trình cargo/rustc/bench khác lúc đầu (`OTHERS_START`, trước khi dựng) và lúc cuối
# (`OTHERS_END`, sau vòng cuối) ghi vào log bench, mỗi dòng đúng một lần; khác 0 ⇒ lượt chạy XONG nhưng KHÔNG dùng được:
# dòng `RUN_ELIGIBLE=0 ...`, mã 10, không gọi parser. Chạy xong và dùng được là hai điều tách rời: `BENCH_RC=0` là chạy
# xong, `RUN_ELIGIBLE=1` là dùng được; parser cũng tự kiểm hai dòng này (`machine_check`).
# Metadata (b9 fix5, mục chặn 2 của Codex): dòng ĐẦU TIÊN của log bench là `KIT_META meta=2 mode=.. config=.. a=..
# b=.. tools=.. kit=.. fr=.. inputs=.. rounds=..` (hàm `kit_meta`): MODE, cấu hình của cây (.bench/config), SHA đầy đủ của A, B
# (`-` ở cây path) và công cụ (.bench/commits), băm kit (`KIT_FILES` của changes/WP-PATH-perf trong cây), SHA-256 của
# frame_report.rs của gốc cây (b9 fix6), số vòng. parser đòi dòng này ở mọi chế độ, kiểm cấu hình theo kết luận, kiểm
# `kit` bằng băm kit của chính nó (b9 fix6) và so hai lượt; log thiếu nó chỉ đọc được như lịch sử (`--legacy-log`), không
# dùng nghiệm thu.
# Đầu vào (b9 fix8, `inputs.py`): trước khi dựng, cây phải đúng từng byte với `.bench/manifest`; sau khi dựng, bảng
# `KIT_INPUT` liệt kê mọi tệp mà dep-info của đúng nhị phân được đo nêu, cộng cấu hình dựng và rustc; băm của bảng là
# `inputs=` của KIT_META. `INPUTS_ONLY=1`: dựng, in bảng và dòng KIT_META rồi thoát 0, KHÔNG đo (kiểm kit).
# Mã thoát: 3 dựng lỗi, đầu vào sai (`INPUTS_FAILED`), nhị phân không chứng minh được cây hay không dựng được KIT_META;
# 7 một lần chạy bench lỗi hay quá
# hạn; 10 lượt không dùng được (7.1 Máy); 8 parser báo dữ liệu thiếu/thừa (2) hay bộ đếm cùng mã khác nhau (1); 9 thước
# đo không đạt (MODE=gauge); còn lại mã của lệnh lỗi qua `set -e`. 0 khi đo xong, dùng được VÀ parser trả 0 (`RUN_DONE`).
#
# Phần hàm dưới không có tác dụng phụ; `RUN_SH_FUNCTIONS_ONLY=1 source run.sh` chỉ nạp hàm rồi trả về (test_parse.py
# kiểm hành vi của chúng).

# Kit giữ LF (b9 fix6, mục 1 của QC pathb9-fix5): kit CRLF (prepare.sh fix4 trên máy `core.autocrlf=true`) làm bash lỗi
# cú pháp giữa chừng. Kiểm TRƯỚC mọi định nghĩa hàm, cả khi chỉ nạp hàm; mỗi dòng lệnh kết thúc bằng ` #` để byte CR cuối
# dòng rơi vào chú thích, nên phép kiểm vẫn chạy khi chính run.sh là CRLF. Có CR ⇒ `KIT_CRLF`, mã 3, chưa làm gì khác.
# Byte CR nằm trong biến (không viết trong `$(...)`) và grep chạy với `-U` (grep của Git Bash đọc tệp ở chế độ văn bản).
kit_dir=$(dirname -- "${BASH_SOURCE[0]}") #
kit_cr=$'\r' #
kit_crlf=$(LC_ALL=C grep -lsU -e "$kit_cr" -- "$kit_dir"/*.py "$kit_dir"/*.sh "$kit_dir"/*.rs) #
if [ -n "$kit_crlf" ]; then echo "KIT_CRLF: tệp kit có ký tự CR: $kit_crlf (dựng lại cây bằng prepare.sh)"; exit 3; fi #

# Thứ tự sáu lần chạy của vòng $1 (lịch ABBA, như `schedule` của parse.py).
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

# Ảnh chụp của vòng: chỉ builtin (read, echo), không fork. Cột của /proc/self/stat sau "comm) ": $1 = state (cột 3),
# nên utime, stime, cutime, cstime (cột 14-17) là ${12}..${15}.
snap() {
  local kind=$1 round=$2 la up u n s i w q sq st rest f
  read -r la < /proc/loadavg
  read -r up rest < /proc/uptime
  read -r _ u n s i w q sq st rest < /proc/stat
  read -r f < "/proc/$$/stat"
  f=${f##*) }
  set -- $f
  echo "== round $round $kind, loadavg $la, uptime $up, cpu $u $n $s $i $w $q $sq $st, tree ${12} ${13} ${14} ${15}"
}

# Một lần chạy có hạn giờ ($RUN_TIMEOUT giây), ghim lõi $CORES, đầu ra nối vào $tmp/bench.log; lỗi hay quá hạn ⇒ ghi
# dòng RUN_* và trả 1.
bench() {
  local what=$1 code=0
  shift
  timeout -k 10 "$RUN_TIMEOUT" taskset -c "$CORES" "$@" >> "$tmp/bench.log" 2>&1 || code=$?
  if [ "$code" = 124 ] || [ "$code" = 137 ]; then
    echo "RUN_TIMEOUT $what after ${RUN_TIMEOUT}s (exit $code)" >> "$tmp/bench.log"
    return 1
  elif [ "$code" != 0 ]; then
    echo "RUN_FAILED $what (exit $code)" >> "$tmp/bench.log"
    return 1
  fi
}

# Bảng tiến trình từ /proc (b9 fix3, mục 6, 7 của Codex pathb9-r3), mỗi tiến trình một dòng, cột cách nhau bằng tab:
# pid, ppid, tuổi (s), tên chương trình (`/proc/<pid>/comm`, ký tự ngoài [A-Za-z0-9._+-] thành `_`), đối số thật
# (`/proc/<pid>/cmdline`; b9 fix9, #176: các đối số cách nhau bằng byte US 0x1f, nên đối số có dấu cách vẫn là một đối
# số; tab, xuống dòng, US nằm trong đối số thành dấu cách). $1: thư mục thay cho /proc (test). Chỉ builtin của bash (không fork mỗi tiến trình); tiến trình biến mất
# giữa chừng bị bỏ qua.
proc_records() {
  local root=${1:-/proc} d pid comm stat start up rest clk args argv
  clk=$(getconf CLK_TCK)
  read -r up rest < "$root/uptime"
  up=${up%.*}
  for d in "$root"/[0-9]*; do
    pid=${d##*/}
    { read -r comm < "$d/comm" && read -r stat < "$d/stat"; } 2>/dev/null || continue
    comm=${comm//[^A-Za-z0-9._+-]/_}
    stat=${stat##*) }
    set -- $stat
    start=${20}
    argv=()
    mapfile -d '' -t argv < "$d/cmdline" 2>/dev/null || true
    argv=("${argv[@]//[$'\t\n\037']/ }")
    args=$(IFS=$'\037'; printf "%s" "${argv[*]}")
    printf '%s\t%s\t%s\t%s\t%s\n' "$pid" "$2" "$((up - start / clk))" "$comm" "$args"
  done
}

# 7.1 "Máy": tiến trình khác trong bảng `proc_records` ở stdin, phân loại theo TÊN chương trình và đối số thật (không
# khớp chuỗi trên cả dòng lệnh): `cargo` với lệnh con build|test|run|check|clippy|doc|bench hay bí danh b|t|r|c|d (bỏ qua
# `+toolchain`, cờ, và giá trị rời của `--color`, `--config`, `-C`, `-Z`; b9 fix9),
# `rustc`, `frame_report`, bản test của engine (`macon_engine-*`) chạy với đối số `perf_probe`, `measure.sh`, `bisect.sh`
# (chạy thẳng hay qua bash/sh/dash, không tính `-c` kể cả cụm như `-lc`; bỏ qua giá trị của `-o`, `-O`, `--rcfile`). Loại ĐÚNG PID $1 (run.sh) và mọi hậu duệ của nó (ps, awk, subshell
# của chính phép kiểm). In mỗi tiến trình một dòng `pid=.. comm=.. age=..s`: KHÔNG in dòng lệnh (có thể chứa bí mật).
others_in() {
  awk -F '\t' -v root="$1" '
    { pid[NR] = $1; ppid[$1] = $2; age[NR] = $3; comm[NR] = $4; args[NR] = $5 }
    function own(p,   n) {
      for (n = 0; p != "" && n < 100000; n++) { if (p == root) return 1; p = ppid[p] }
      return 0
    }
    function counted(i,   a, n, k, prog, sc, word) {
      n = split(args[i], a, "\037")
      prog = comm[i]
      if (prog == "cargo") {
        for (k = 2; k <= n; k++) {
          if (a[k] ~ /^(--color|--config|-C|-Z)$/) { k++; continue }
          if (a[k] !~ /^[-+]/) { sc = a[k]; break }
        }
        return sc ~ /^(build|test|run|check|clippy|doc|bench|b|t|r|c|d)$/
      }
      if (prog == "rustc" || prog == "frame_report" || prog == "measure.sh" || prog == "bisect.sh") return 1
      if (prog ~ /^macon_engine-/) {
        for (k = 2; k <= n; k++) if (a[k] == "perf_probe") return 1
        return 0
      }
      if (prog ~ /^(bash|sh|dash)$/) {
        for (k = 2; k <= n; k++) {
          if (a[k] ~ /^-[A-Za-z]*c[A-Za-z]*$/) return 0
          if (a[k] ~ /^([-+][oO]|--rcfile|--init-file)$/) { k++; continue }
          if (a[k] !~ /^[-+]/) { word = a[k]; sub(/.*\//, "", word); return word ~ /^(measure|bisect)\.sh$/ }
        }
      }
      return 0
    }
    END {
      for (i = 1; i <= NR; i++)
        if (pid[i] != root && !own(ppid[pid[i]]) && counted(i))
          printf "pid=%s comm=%s age=%ss\n", pid[i], comm[i], age[i]
    }'
}

# Danh sách CPU mà tiến trình này được phép dùng (dạng của nhân, vd. `0-3,8-15`).
allowed_cpus() {
  local k v
  while read -r k v; do
    if [ "$k" = Cpus_allowed_list: ]; then echo "$v"; return 0; fi
  done < /proc/self/status
  return 1
}

# Khai triển danh sách CPU $1 thành các số cách nhau bằng dấu cách, giữ thứ tự; sai dạng ⇒ trả 1, không in gì.
expand_cpus() {
  local item items lo hi out=()
  IFS=, read -r -a items <<< "$1"
  for item in "${items[@]}"; do
    [[ $item =~ ^(0|[1-9][0-9]*)(-(0|[1-9][0-9]*))?$ ]] || return 1
    lo=${BASH_REMATCH[1]} hi=${BASH_REMATCH[3]:-${BASH_REMATCH[1]}}
    [ "$lo" -le "$hi" ] || return 1
    for ((; lo <= hi; lo++)); do out+=("$lo"); done
  done
  echo "${out[*]}"
}

# Chọn lõi từ danh sách CPU được phép $1 (b9 fix9, #176: `nproc` chỉ cho SỐ lõi, không cho biết lõi nào): `CORES` = bốn
# lõi cuối (bench, dạng `taskset -c`), `SPIN_CORES` = hai lõi đầu (tiến trình bận của MODE=gauge). Dưới 8 lõi hay danh
# sách sai dạng ⇒ trả 1, hai biến rỗng.
pick_cores() {
  local list cpus n
  CORES="" SPIN_CORES=()
  list=$(expand_cpus "$1") || return 1
  read -r -a cpus <<< "$list"
  n=${#cpus[@]}
  [ "$n" -ge 8 ] || return 1
  CORES="${cpus[n - 4]},${cpus[n - 3]},${cpus[n - 2]},${cpus[n - 1]}"
  SPIN_CORES=("${cpus[0]}" "${cpus[1]}")
}

# Mọi PID trong đối số còn sống (không đối số ⇒ 0).
all_alive() {
  local p
  for p in "$@"; do kill -0 "$p" 2>/dev/null || return 1; done
}

# Số dòng khác rỗng của $1 (0 khi rỗng).
count_lines() {
  printf "%s" "$1" | grep -c . || true
}

# 7.1 "Máy": in dòng RUN_ELIGIBLE; trả 0 chỉ khi OTHERS_START ($1) và OTHERS_END ($2) cùng bằng 0.
eligible() {
  if [ "$1" = 0 ] && [ "$2" = 0 ]; then
    echo "RUN_ELIGIBLE=1"
    return 0
  fi
  echo "RUN_ELIGIBLE=0 OTHERS_START=$1 OTHERS_END=$2: lượt chạy xong nhưng không dùng được (7.1 Máy), chạy lại"
  return 1
}

# Tệp của kit tính vào băm kit (thứ tự cố định; test_parse.py kiểm danh sách này khớp các tệp của kit).
KIT_FILES="inputs.py parse.py prepare.sh probe_frame.rs probe_tess.rs run.sh test_inputs.py test_parse.py test_property.py"

# $1 có đúng $2 ký tự, mọi ký tự là chữ số hex thường (liệt kê tường minh, không phụ thuộc locale).
is_hex() {
  [ "${#1}" = "$2" ] && [[ $1 != *[!0123456789abcdef]* ]]
}

# $1 là số nguyên dương viết chuẩn (chữ số ASCII, không có số 0 đứng đầu), cùng miền `rounds` của parse.py.
is_count() {
  [[ $1 == [123456789]* && $1 != *[!0123456789]* ]]
}

# SHA-256 (64 chữ số hex) của stdin; lỗi đọc hay kết quả sai miền ⇒ trả 1 (b9 fix6, mục 7 của QC pathb9-fix5: lỗi của
# `sha256sum` trong `$(...)` từng không lan ra, tệp không đọc được thành băm của nội dung rỗng).
sha_of() {
  local h
  h=$(sha256sum) || return 1
  h=${h%% *}
  is_hex "$h" 64 || return 1
  printf "%s\n" "$h"
}

# Dòng KIT_META (b9 fix5): $1 MODE, $2 cấu hình, $3 tệp .bench/commits (dòng `A <sha>`, `B <sha>`, `tools <sha>`; cây
# path không có B ⇒ `b=-`), $4 thư mục kit, $5 số vòng. Băm kit = SHA-256 của các dòng `<tên> <sha256 của tệp>` theo
# `KIT_FILES` (không phụ thuộc dạng in của sha256sum). Thiếu tệp, tệp không đọc được, băm sai miền, SHA không phải 40
# chữ số hex thường (b = `-` đúng khi và chỉ khi MODE=path), số vòng không viết chuẩn (b9 fix6, mục 7, 8 của QC
# pathb9-fix5: kiểm TRƯỚC khi dựng, cùng miền với parser) ⇒ trả 1, không in gì ra stdout. $6 (b9 fix6, mục 5): tệp
# frame_report.rs của gốc cây; `fr=` là SHA-256 của nó (mã đo của chế độ path; parser so `fr` giữa hai lượt). $7 (b9
# fix8): băm mọi đầu vào thật của nhị phân (`INPUTS_SHA256` của `inputs.py collect`); parser so `inputs` giữa hai lượt.
kit_meta() {
  local mode=$1 config=$2 commits=$3 kit=$4 rounds=$5 frfile=$6 inputs=$7 k v a="" b="-" tools="" f h lines="" hash fr
  is_count "$rounds" || { echo "kit_meta: số vòng phải là số nguyên dương viết chuẩn: $rounds" >&2; return 1; }
  is_hex "$inputs" 64 || { echo "kit_meta: băm đầu vào sai dạng: $inputs" >&2; return 1; }
  while read -r k v; do
    case $k in A) a=$v ;; B) b=$v ;; tools) tools=$v ;; esac
  done < "$commits" || return 1
  [ -n "$a" ] && [ -n "$tools" ] || { echo "kit_meta: thiếu SHA của A hay tools trong $commits" >&2; return 1; }
  is_hex "$a" 40 && is_hex "$tools" 40 \
    || { echo "kit_meta: SHA của A hay tools không phải 40 chữ số hex thường trong $commits" >&2; return 1; }
  if [ "$mode" = path ]; then
    [ "$b" = - ] || { echo "kit_meta: cây path không có B, $commits có B $b" >&2; return 1; }
  else
    is_hex "$b" 40 || { echo "kit_meta: SHA của B không phải 40 chữ số hex thường trong $commits: $b" >&2; return 1; }
  fi
  for f in $KIT_FILES; do
    [ -f "$kit/$f" ] || { echo "kit_meta: thiếu $kit/$f" >&2; return 1; }
    h=$(sha_of < "$kit/$f") || { echo "kit_meta: không băm được $kit/$f" >&2; return 1; }
    lines+="$f $h"$'\n'
  done
  hash=$(printf "%s" "$lines" | sha_of) || { echo "kit_meta: không băm được danh sách kit" >&2; return 1; }
  [ -f "$frfile" ] || { echo "kit_meta: thiếu $frfile" >&2; return 1; }
  fr=$(sha_of < "$frfile") || { echo "kit_meta: không băm được $frfile" >&2; return 1; }
  echo "KIT_META meta=2 mode=$mode config=$config a=$a b=$b tools=$tools kit=$hash fr=$fr inputs=$inputs rounds=$rounds"
}

if [ "${RUN_SH_FUNCTIONS_ONLY:-0}" = 1 ]; then
  return 0 2>/dev/null || exit 0
fi

set -euo pipefail
tmp=$(mktemp -d)
spin_pids=()
cleanup() {
  if [ "${#spin_pids[@]}" -gt 0 ]; then kill "${spin_pids[@]}" 2>/dev/null || true; fi
  rm -rf -- "$tmp"
}
trap cleanup EXIT
MODE=${MODE:-abba}
case $MODE in
  abba) ROUNDS=${ROUNDS:-24} ;;
  gauge) ROUNDS=${ROUNDS:-6} ;;
  path) ROUNDS=${ROUNDS:-5} ;;
  *) echo "MODE phải là abba, gauge hoặc path: $MODE"; exit 2 ;;
esac
# b9 fix6, mục 8 của QC pathb9-fix5: miền của số vòng kiểm trước mọi việc (`ROUNDS=08` từng dựng xong rồi mới chết ở
# `$((08 - 1))`); SHA của cây kiểm trong `kit_meta`, vẫn trước khi dựng.
is_count "$ROUNDS" || { echo "ROUNDS phải là số nguyên dương viết chuẩn (không có số 0 đứng đầu): $ROUNDS"; exit 2; }
RUN_TIMEOUT=${RUN_TIMEOUT:-900}
top=$PWD
ALLOWED=$(allowed_cpus) || { echo "không đọc được danh sách CPU được phép (/proc/self/status)"; exit 2; }
pick_cores "$ALLOWED" || { echo "cần >= 8 lõi được phép để tách lõi bench và lõi bận (có: $ALLOWED)"; exit 2; }
CLK=$(getconf CLK_TCK)
CONFIG=$(cat .bench/config)
echo "== MODE $MODE, config $CONFIG, CPU được phép $ALLOWED, ghim lõi $CORES, $ROUNDS vòng, CLK_TCK $CLK"
cat .bench/commits
case "$MODE/$CONFIG" in
  path/path|abba/Off|abba/Auto|gauge/Off) ;;
  *) echo "MODE $MODE không dùng cây $CONFIG"; exit 2 ;;
esac
fr=crates/macon-engine/examples/frame_report.rs
inputs=changes/WP-PATH-perf/inputs.py
# Mọi giá trị trừ băm đầu vào kiểm được TRƯỚC khi dựng (băm giả toàn số 0, không ghi vào đâu); dòng thật ghi sau khi dựng.
kit_meta "$MODE" "$CONFIG" .bench/commits changes/WP-PATH-perf "$ROUNDS" "$fr" "$(printf "%064d" 0)" > /dev/null \
  || { echo "KIT_META_FAILED"; exit 3; }
# b9 fix8: cây đo đúng từng byte với manifest của prepare.sh.
python3 -B "$inputs" verify . || { echo "INPUTS_FAILED"; exit 3; }
uptime
echo "== other cargo/rustc/bench processes at start (pid, tên, tuổi; không in dòng lệnh):"
others=$(proc_records | others_in "$$")
echo "${others:-(none)}"
others_start=$(count_lines "$others")

declare -A BIN
DEPS=()
if [ "$MODE" = path ]; then
  dir=$(pwd)
  echo "== build path tree in $dir, CARGO_TARGET_DIR=$top/target/P"
  CARGO_TARGET_DIR="$top/target/P" cargo build --release --locked -p macon-engine --example frame_report \
    > "$tmp/build-P.log" 2>&1 || { tail -40 "$tmp/build-P.log"; exit 3; }
  CARGO_TARGET_DIR="$top/target/P" cargo test --release --locked -p macon-engine --lib --no-run \
    > "$tmp/build-T.log" 2>&1 || { tail -40 "$tmp/build-T.log"; exit 3; }
  BIN[P]=$top/target/P/release/examples/frame_report
  BIN[T]=$(sed -n "s/.*Executable unittests src\/lib.rs (\(.*\))$/\1/p" "$tmp/build-T.log")
  [ -n "${BIN[T]}" ] || { tail -20 "$tmp/build-T.log"; echo "TREE_CHECK_FAILED: no test executable"; exit 3; }
  case ${BIN[T]} in /*) ;; *) BIN[T]=$top/${BIN[T]} ;; esac
  sha256sum "${BIN[P]}" "${BIN[T]}"
  rustc -vV > "$tmp/rustc-A"
  DEPS=(--tree A . "$tmp/rustc-A" "${BIN[P]}.d" "${BIN[T]}.d")
  grep -q "^mod perf_probe;" crates/macon-engine/src/graphics/path.rs || { echo "TREE_CHECK_FAILED: no probe"; exit 3; }
  grep -q "^mod perf_probe;" crates/macon-engine/src/offscreen.rs || { echo "TREE_CHECK_FAILED: no probe"; exit 3; }
  echo "TREE_CHECK_OK"
else
  declare -A TREE=([A]=. [B]=.bench/main [A2]=.bench/a2)
  for w in A B A2; do
    dir=$(cd "${TREE[$w]}" && pwd)
    echo "== build $w in $dir, CARGO_TARGET_DIR=$top/target/$w"
    (cd "$dir" && CARGO_TARGET_DIR="$top/target/$w" cargo build --release --locked -p macon-engine --example frame_report) \
      > "$tmp/build-$w.log" 2>&1 || { tail -40 "$tmp/build-$w.log"; exit 3; }
    line=$(grep -E "Compiling macon-engine " "$tmp/build-$w.log") || { echo "TREE_CHECK_FAILED $w: no Compiling line"; exit 3; }
    echo "$line"
    [[ $line == *"($dir/crates/macon-engine)"* ]] || { echo "TREE_CHECK_FAILED $w: Compiling line is not of $dir"; exit 3; }
    BIN[$w]=$top/target/$w/release/examples/frame_report
    sha256sum "${BIN[$w]}"
    (cd "$dir" && rustc -vV) > "$tmp/rustc-$w"
    DEPS+=(--tree "$w" "${TREE[$w]}" "$tmp/rustc-$w" "${BIN[$w]}.d")
  done
  cmp "$fr" ".bench/a2/$fr"
  if [ "$CONFIG" = Off ]; then
    cmp "$fr" ".bench/main/$fr"
  else
    # Auto: bỏ đúng dòng vá và trả dấu `;` về chỗ cũ thì phải ra đúng tệp của B.
    sed "/^        \.with_msaa(macon_engine::graphics::msaa::Msaa::Auto);$/d; s/^        \.with_profile_level(level)$/        .with_profile_level(level);/" \
      "$fr" > "$tmp/unpatched.rs"
    cmp "$tmp/unpatched.rs" ".bench/main/$fr"
    ! cmp -s "$fr" ".bench/main/$fr" || { echo "TREE_CHECK_FAILED: Auto tree is not patched"; exit 3; }
  fi
  sha_a=$(sha256sum "${BIN[A]}" | cut -d" " -f1)
  sha_b=$(sha256sum "${BIN[B]}" | cut -d" " -f1)
  [ "$sha_a" != "$sha_b" ] || { echo "TREE_CHECK_FAILED: A and B binaries are identical"; exit 3; }
  echo "TREE_CHECK_OK"
fi
# b9 fix8: bảng mọi đầu vào thật (dep-info của đúng các nhị phân trên, cấu hình dựng, rustc), kiểm chéo giữa các cây.
python3 -B "$inputs" collect . "$CONFIG" "${DEPS[@]}" > "$tmp/inputs.txt" || { echo "INPUTS_FAILED"; exit 3; }
cat "$tmp/inputs.txt"
meta=$(kit_meta "$MODE" "$CONFIG" .bench/commits changes/WP-PATH-perf "$ROUNDS" "$fr" \
  "$(sed -n "s/^INPUTS_SHA256=//p" "$tmp/inputs.txt")") || { echo "KIT_META_FAILED"; exit 3; }
if [ "${INPUTS_ONLY:-0}" = 1 ]; then
  echo "$meta"
  echo "INPUTS_ONLY: dừng trước khi đo"
  exit 0
fi
# Dòng đầu của log bench (`>`: tạo mới); mọi dòng sau nối thêm.
echo "$meta" > "$tmp/bench.log"
# Dòng OTHERS_START vào log bench (không in riêng ra stdout): đầu ra đầy đủ có đúng một dòng.
echo "OTHERS_START=$others_start" >> "$tmp/bench.log"

echo "== wait for loadavg < 0.30"
ok=0
for i in $(seq 1 90); do
  l=$(cut -d" " -f1 /proc/loadavg)
  if awk -v l="$l" "BEGIN { exit !(l < 0.30) }"; then ok=1; break; fi
  touch "$top"
  sleep 20
done
echo "loadavg at start: $(cat /proc/loadavg)"
if [ "$ok" = 1 ]; then echo "LOAD_WAIT=ok"; else echo "LOAD_WAIT=timeout"; fi

GAUGE_K=(0 1 2 2 1 0)
rc=0
export LP_NUM_THREADS=4
echo "CLK_TCK $CLK" >> "$tmp/bench.log"
for i in $(seq 0 $((ROUNDS - 1))); do
  touch "$top"
  if [ "$MODE" = gauge ]; then
    k=${GAUGE_K[$((i % 6))]}
    echo "== round $i spinners $k" >> "$tmp/bench.log"
    spin_pids=()
    for c in $(seq 0 $((k - 1))); do
      taskset -c "${SPIN_CORES[$c]}" bash -c "while :; do :; done" &
      spin_pids+=($!)
    done
    sleep 2
    # Tiến trình bận chết sớm (vd. taskset lỗi) ⇒ vòng không có tải đã khai: lượt lỗi, không đo.
    all_alive "${spin_pids[@]}" \
      || { echo "RUN_FAILED round $i spinners: tiến trình bận đã chết" >> "$tmp/bench.log"; rc=1; break; }
  fi
  snap start "$i" >> "$tmp/bench.log"
  if [ "$MODE" = path ]; then
    echo "=== round $i path frame_report" >> "$tmp/bench.log"
    bench "round $i path frame_report" "${BIN[P]}" path --software --rounds 1 --first-round "$i" --frames 60 \
      || { rc=1; break; }
    echo "=== round $i path probe" >> "$tmp/bench.log"
    # `--skip kit_`: test thuần của probe (b9 fix2) không chạy trong lượt đo; tiến trình đo chỉ gồm perf_probe_tess và
    # perf_probe_frame như b9 fix1.
    bench "round $i path probe" env MACON_REQUIRE_GPU=1 "${BIN[T]}" perf_probe --nocapture --test-threads=1 \
      --skip kit_ || { rc=1; break; }
  else
    seq=$(order "$i")
    declare -A count=([A]=0 [B]=0 [A2]=0)
    for w in $seq; do
      count[$w]=$((count[$w] + 1))
      echo "=== round $i run $w ${count[$w]} order ${seq// /,}" >> "$tmp/bench.log"
      for mode in overhead viewports; do
        bench "round $i run $w ${count[$w]} mode $mode" "${BIN[$w]}" "$mode" --software --rounds 2 || { rc=1; break 3; }
      done
    done
  fi
  snap done "$i" >> "$tmp/bench.log"
  if [ "${#spin_pids[@]}" -gt 0 ]; then
    kill "${spin_pids[@]}"
    wait "${spin_pids[@]}" 2>/dev/null || true
    spin_pids=()
  fi
done
others=$(proc_records | others_in "$$")
others_end=$(count_lines "$others")
echo "OTHERS_END=$others_end" >> "$tmp/bench.log"
cat "$tmp/bench.log"
echo "BENCH_RC=$rc"
[ "$rc" = 0 ] || exit 7
echo "loadavg at end: $(cat /proc/loadavg)"
echo "== other cargo/rustc/bench processes at end (pid, tên, tuổi; không in dòng lệnh):"
echo "${others:-(none)}"
eligible "$others_start" "$others_end" || exit 10
echo "== parse"
prc=0
case $MODE in
  gauge)
    python3 changes/WP-PATH-perf/parse.py --gauge "$tmp/bench.log" --rounds "$ROUNDS" || prc=$?
    echo "PARSE_RC=$prc"
    [ "$prc" = 0 ] || { [ "$prc" = 1 ] && exit 9; exit 8; }
    ;;
  path)
    python3 changes/WP-PATH-perf/parse.py --path "$tmp/bench.log" --rounds "$ROUNDS" || prc=$?
    echo "PARSE_RC=$prc"
    [ "$prc" = 0 ] || exit 8
    ;;
  *)
    python3 changes/WP-PATH-perf/parse.py "$tmp/bench.log" --rounds "$ROUNDS" --rows || prc=$?
    echo "PARSE_RC=$prc"
    [ "$prc" = 0 ] || exit 8
    if [ "$CONFIG" = Auto ]; then
      python3 changes/WP-PATH-perf/parse.py --verdict-one "$tmp/bench.log" --rounds "$ROUNDS" || prc=$?
      echo "VERDICT_ONE_RC=$prc"
      [ "$prc" = 0 ] || exit 8
    fi
    ;;
esac
echo "RUN_DONE status=0"
