#!/usr/bin/env bash
# Dựng cây đo thời gian của WP-PATH-PERF2 NGOÀI repo (máy dev, chạy từ gốc repo). Cây là cây của kit b9
# (`changes/WP-PATH-perf/prepare.sh`: cùng luật thư mục ra, LF, manifest) cộng tệp của kit này lấy từ HEAD.
#   bash changes/WP-PATH-PERF2-perf/prepare.sh abba  <thư mục ra tuyệt đối, chưa có> <A> <B>   nghiệm thu, B = B1
#   bash changes/WP-PATH-PERF2-perf/prepare.sh trial <thư mục ra tuyệt đối, chưa có> <A> <B>   thử kit, B = B0 hay B1
#   bash changes/WP-PATH-PERF2-perf/prepare.sh probe <thư mục ra tuyệt đối, chưa có> <A>
# trial: A là HEAD của nhánh f0/f1 (mã sản phẩm như `main`), vì kit b9 đòi SHA của A khác B; cả hai cây phải ở giai đoạn
#   `base` và số không dùng nghiệm thu.
# abba, trial: thêm `examples/path2_bench.rs` vào ba cây. Cùng cây này chạy được T6 bằng `changes/WP-PATH-perf/run.sh`.
# probe: thêm `src/graphics/path/perf2_probe.rs` (`cfg(test)`) vào cây `path` của b9; A phải cùng mã với HEAD.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
. "$here/tree.sh"
usage() { echo "dùng: prepare.sh abba|trial <ra> <A> <B> | prepare.sh probe <ra> <A>"; exit 2; }
kind=${1-}
case $kind in
  abba|trial) [ "$#" = 4 ] || usage ;;
  probe) [ "$#" = 3 ] || usage ;;
  *) usage ;;
esac
out=${2%/}
kit=changes/WP-PATH-PERF2-perf
engine=crates/macon-engine
a=$(git rev-parse --verify "$3^{commit}")
tools=$(git rev-parse --verify HEAD)
if [ "$kind" = probe ]; then
  bash "$here/../WP-PATH-perf/prepare.sh" path "$out" "$a"
else
  b=$(git rev-parse --verify "$4^{commit}")
  if [ "$kind" = abba ]; then
    check_pins "$here/pins.txt" "$a" "$b" 0
  else
    check_pins "$here/pins.txt" "$b" "$b" 1
  fi
  bash "$here/../WP-PATH-perf/prepare.sh" abba "$out" "$a" "$b"
fi
[ -z "$(find "$out" -type l -print -quit)" ] || die "cây đo có symlink"
mkdir -p -- "$out/$kit"
git -c core.autocrlf=false -c core.eol=lf archive "$tools:$kit" | tar -x -C "$out/$kit"
! LC_ALL=C grep -qUr -e $'\r' -- "$out/$kit" || die "kit có ký tự CR"

# Chép $1 thành tệp mới $2.
place() {
  [ ! -e "$2" ] || die "$2 đã có"
  cp -- "$1" "$2"
}
stage_a=$(stage_of "$out") || exit 2
stage_b=-
if [ "$kind" = probe ]; then
  src=$out/$engine/src/graphics
  place "$out/$kit/probe_chart.rs" "$src/path/perf2_probe.rs"
  printf "\n#[cfg(test)]\nmod perf2_probe;\n" >> "$src/path.rs"
else
  for t in "$out" "$out/.bench/main" "$out/.bench/a2"; do
    place "$out/$kit/bench.rs" "$t/$engine/examples/path2_bench.rs"
  done
  stage_b=$(stage_of "$out/.bench/main") || exit 2
  [ "$stage_b" = base ] || die "cây B phải là main chưa có f3 (giai đoạn $stage_b)"
  [ "$kind" = abba ] || [ "$stage_a" = base ] || die "lượt thử cần A chưa có f3 (giai đoạn $stage_a)"
fi
printf "%s\n%s\n%s\n" "$kind" "$stage_a" "$stage_b" > "$out/.bench/stage"
(cd -- "$out" && find . -type f ! -path ./.bench/manifest -print0 | LC_ALL=C sort -z | xargs -0 sha256sum) \
  > "$out/.bench/manifest"
echo "== $kind, giai đoạn A $stage_a, B $stage_b"
