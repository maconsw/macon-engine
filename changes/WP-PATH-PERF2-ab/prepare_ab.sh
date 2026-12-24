#!/usr/bin/env bash
# Dựng hai cây A/B ảnh của WP-PATH-PERF2 (6.2) NGOÀI repo (máy dev, chạy từ gốc repo):
#   bash changes/WP-PATH-PERF2-ab/prepare_ab.sh trial <thư mục ra tuyệt đối, chưa có> <A> <B>   lượt thử: A = B = B0 hay B1
#   bash changes/WP-PATH-PERF2-ab/prepare_ab.sh check <thư mục ra tuyệt đối, chưa có> <A> <B>   nghiệm thu: B = B1
# Cây là cây `abba` của kit b9 (gốc = A, `.bench/main` = B; cùng luật thư mục ra và LF), cộng ở MỖI cây:
#   src/offscreen/path_ab.rs              path_ab.rs, giống từng byte ở hai cây
#   src/offscreen/path_ab/hooks.rs        ab_hooks_{base,lone,store}.rs theo giai đoạn của cây (`stage_of`, tree.sh)
#   src/offscreen/path_tests/random/ab_scenes.rs   cửa sổ vào bộ sinh b7
# và ba dòng khai báo module cuối offscreen.rs, path_tests.rs, path_tests/random.rs. `.bench/ab` ghi loại, giai đoạn, SHA.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
. "$here/../WP-PATH-PERF2-perf/tree.sh"
[ "$#" = 4 ] || { echo "dùng: prepare_ab.sh trial|check <thư mục ra> <A> <B>"; exit 2; }
case $1 in trial) trial=1 ;; check) trial=0 ;; *) die "loại phải là trial hay check: $1" ;; esac
out=${2%/}
kit=changes/WP-PATH-PERF2-ab
a=$(git rev-parse --verify "$3^{commit}")
b=$(git rev-parse --verify "$4^{commit}")
tools=$(git rev-parse --verify HEAD)
check_pins "$here/../WP-PATH-PERF2-perf/pins.txt" "$a" "$b" "$trial"
bash "$here/../WP-PATH-perf/prepare.sh" abba "$out" "$a" "$b"
[ -z "$(find "$out" -type l -print -quit)" ] || die "cây đo có symlink"
mkdir -p -- "$out/$kit"
git -c core.autocrlf=false -c core.eol=lf archive "$tools:$kit" | tar -x -C "$out/$kit"
! LC_ALL=C grep -qUr -e $'\r' -- "$out/$kit" || die "kit có ký tự CR"

place() {
  [ ! -e "$2" ] || die "$2 đã có"
  mkdir -p -- "$(dirname -- "$2")"
  cp -- "$1" "$2"
}
stages=()
for tree in "$out" "$out/.bench/main"; do
  stage=$(stage_of "$tree") || exit 2
  stages+=("$stage")
  hooks=$out/$kit/ab_hooks_$stage.rs
  [ -f "$hooks" ] || die "thiếu $kit/ab_hooks_$stage.rs (thêm ở PR của bước tạo ra giai đoạn $stage)"
  dir=$tree/crates/macon-engine/src/offscreen
  place "$out/$kit/path_ab.rs" "$dir/path_ab.rs"
  place "$hooks" "$dir/path_ab/hooks.rs"
  place "$out/$kit/ab_scenes.rs" "$dir/path_tests/random/ab_scenes.rs"
  printf "\n#[cfg(test)]\nmod path_ab;\n" >> "$dir.rs"
  printf "\npub(super) use random::ab_scenes;\n" >> "$dir/path_tests.rs"
  printf "\npub(in crate::offscreen) mod ab_scenes;\n" >> "$dir/path_tests/random.rs"
done
cmp "$out/crates/macon-engine/src/offscreen/path_ab.rs" "$out/.bench/main/crates/macon-engine/src/offscreen/path_ab.rs"
[ "${stages[1]}" = base ] || die "cây B phải là main chưa có f3 (giai đoạn ${stages[1]})"
row=${stages[0]}
if [ "$row" = base ]; then if [ "$trial" = 1 ]; then row=f0; else row=f2; fi; fi
printf "row=%s\na=%s\nb=%s\ntools=%s\n" "$row" "$a" "$b" "$tools" > "$out/.bench/ab"
cat "$out/.bench/ab"
