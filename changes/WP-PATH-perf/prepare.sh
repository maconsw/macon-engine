#!/usr/bin/env bash
# Dựng cây đo của changes/WP-PATH-perf/run.sh NGOÀI repo (máy dev, chạy từ gốc repo). Theo changes/WP-MSAA-perf/prepare.sh,
# thêm cấu hình `Auto` và cây của chế độ `path`. Quy tắc: changes/WP-PATH.md mục 7.1, "Đăng ký b9".
#   bash changes/WP-PATH-perf/prepare.sh abba <thư mục ra: tuyệt đối, ngoài repo, chưa tồn tại> <A> <B>
#   bash changes/WP-PATH-perf/prepare.sh auto <thư mục ra: tuyệt đối, ngoài repo, chưa tồn tại> <A> <B>
#   bash changes/WP-PATH-perf/prepare.sh path <thư mục ra: tuyệt đối, ngoài repo, chưa tồn tại> <A>
# abba: gốc = git archive A; .bench/main = git archive B; .bench/a2 = git archive A (A'). Cấu hình `Off` (frame_report không
#   đặt Msaa). Dùng cho MODE=abba và MODE=gauge của run.sh.
# auto: như abba, rồi trong frame_report.rs của gốc và .bench/a2 (KHÔNG của B) thêm đúng một dòng
#   `.with_msaa(macon_engine::graphics::msaa::Msaa::Auto)` vào hàm `renderer` (sau `.with_profile_level(level)`), để mọi
#   bộ vẽ của `overhead` và `viewports` ở A, A' là `Auto`. B (`main` trước b3) không có path nên giữ `Off`. run.sh kiểm
#   rằng hai tệp khác nhau đúng ở dòng đó.
# path: gốc = git archive HEAD (công cụ: chế độ `path` của frame_report và các tệp kit); phải có cùng `crates/macon-engine/src`
#   (và Cargo.*, build.rs, rust-toolchain*, .cargo; b9 fix8) với A (kiểm bằng git diff). Chép hai probe `cfg(test)` của
#   kit vào gốc: probe_tess.rs thành
#   src/graphics/path/perf_probe.rs, probe_frame.rs thành src/offscreen/perf_probe.rs, và thêm `#[cfg(test)] mod perf_probe;`
#   vào cuối src/graphics/path.rs, src/offscreen.rs. Chỉ cây đo bị sửa; bản build không phải test không có hai module đó.
# Công cụ đo (chỉ thư mục changes/WP-PATH-perf) lấy từ HEAD (git archive, không từ cây làm việc). `.bench/commits` ghi SHA đầy đủ, `.bench/config`
# ghi chế độ dựng (Off, Auto, path) để run.sh in ra và kiểm. `.bench/manifest` (b9 fix8): SHA-256 của mọi tệp trong cây;
# `.bench/a-diff` (path): tên tệp HEAD khác A. abba, auto: A và B phải cùng rust-toolchain*, .cargo.
# Xuống dòng (b9 fix6, mục 1 của QC pathb9-fix5): `git archive <commit>:<thư mục con>` không mang `.gitattributes` của
# gốc (`* text=auto eol=lf`), nên trên máy `core.autocrlf=true` kit ra CRLF và run.sh lỗi cú pháp trên home1. Mọi
# `git archive` chạy qua hàm `archive` với `core.autocrlf=false`, `core.eol=lf` (không đổi LF thành CRLF); sau khi giải
# nén, kit có byte CR (`\r`) ⇒ mã 2. run.sh cũng tự dừng (mã 3) khi kit có CR.
# Sau đó: bash <remote-check.sh> <thư mục ra> <tên> "MODE=... bash changes/WP-PATH-perf/run.sh".
# Thư mục ra (b9 fix3, mục 1 của Codex pathb9-r3): đường dẫn tuyệt đối dạng POSIX, khác rỗng, chưa tồn tại, thư mục cha
# đã có; chuẩn hoá bằng `cd -P` + `pwd -P` của thư mục cha; phải nằm NGOÀI repo. Thư mục ra được tạo bằng `mkdir` KHÔNG
# `-p` (độc quyền: đã có thì lỗi) TRƯỚC mọi bước giải nén. Kiểm trước mọi lệnh git; sai ⇒ mã 2, không tạo gì.
# Không xoá gì (b9 fix4, mục chặn của Codex pathb9-r4: cây giải nén có thể chứa symlink, `rm -rf` đi xuyên symlink xoá
# ngoài thư mục ra). Mỗi `git archive` giải nén vào một thư mục vừa tạo, rỗng; kit của A bị loại ngay khi dựng archive
# (`:(exclude)changes/WP-PATH-perf`), kit của HEAD giải nén vào thư mục riêng vừa tạo. Trước mọi lệnh ghi, chép hay đọc
# tệp trong cây, `guard` kiểm đường dẫn: dưới thư mục ra, không thành phần nào là symlink, `realpath` nằm trong thư mục ra.
set -euo pipefail
usage() { echo "dùng: prepare.sh abba|auto <thư mục ra> <A> <B> | prepare.sh path <thư mục ra> <A>"; exit 2; }
die() { echo "prepare.sh: $*" >&2; exit 2; }
[ "$#" -ge 3 ] || usage
kind=$1
out=$2
case $kind in
  abba|auto) [ "$#" = 4 ] || usage ;;
  path) [ "$#" = 3 ] || usage ;;
  *) usage ;;
esac
[ -n "$out" ] || die "thư mục ra rỗng"
case $out in /*) ;; *) die "thư mục ra phải là đường dẫn tuyệt đối (POSIX): $out" ;; esac
out=${out%/}
[ -n "$out" ] || die "thư mục ra không được là /"
base=${out##*/}
case $base in ""|.|..) die "tên thư mục ra không hợp lệ: $out" ;; esac
parent=${out%/*}
[ -n "$parent" ] || parent=/
[ -d "$parent" ] || die "thư mục cha chưa có: $parent"
parent=$(cd -P -- "$parent" && pwd -P) || die "không chuẩn hoá được $parent"
out=${parent%/}/$base
[ ! -e "$out" ] && [ ! -L "$out" ] || die "$out đã tồn tại"
repo=$(git rev-parse --show-toplevel) || die "không ở trong một repo git"
repo=$(cd -P -- "$repo" && pwd -P) || die "không chuẩn hoá được gốc repo"
case $out/ in "$repo"/*) die "thư mục ra nằm trong repo ($repo): $out" ;; esac
# Đường dẫn đích trong cây đo: dưới $out, không thành phần nào là symlink (từ chối, không đi xuyên), thành phần trung gian
# đã có phải là thư mục, và `realpath -m` cũng nằm dưới $out.
guard() {
  local p=$1 cur=$out c real i
  local -a parts
  case $p in "$out"/?*) ;; *) die "từ chối đường dẫn ngoài thư mục ra: $p" ;; esac
  IFS=/ read -r -a parts <<< "${p#"$out"/}"
  for i in "${!parts[@]}"; do
    c=${parts[$i]}
    case $c in ""|.|..) die "thành phần không hợp lệ trong $p" ;; esac
    cur=$cur/$c
    [ ! -L "$cur" ] || die "từ chối: $cur là symlink (cây đo không được chứa symlink trên đường ghi)"
    if [ "$i" -lt "$((${#parts[@]} - 1))" ] && [ -e "$cur" ] && [ ! -d "$cur" ]; then die "$cur không phải thư mục"; fi
  done
  real=$(realpath -m -- "$p") || die "không chuẩn hoá được $p"
  case $real in "$out"/?*) ;; *) die "từ chối: $p trỏ ra ngoài thư mục ra ($real)" ;; esac
}
# Tạo một thư mục mới (độc quyền) trong cây đo.
newdir() { guard "$1"; mkdir -- "$1" || die "không tạo được $1 (đã có?)"; }
# `git archive` không đổi xuống dòng theo cấu hình của máy dev (b9 fix6).
archive() { git -c core.autocrlf=false -c core.eol=lf archive "$@"; }
# Kit trong cây đo ($1) không có byte CR nào (b9 fix6); có ⇒ mã 2. `-U`: grep của Git Bash đọc tệp ở chế độ văn bản.
kit_lf() {
  local f cr=$'\r'
  for f in "$1"/*; do
    guard "$f"
    [ -f "$f" ] || continue
    ! LC_ALL=C grep -qU -e "$cr" -- "$f" || die "$f có ký tự CR (\\r): kit phải giữ LF như trong git"
  done
}
# Hai commit $1, $2 giống nhau ở các đường dẫn $4..; khác ⇒ mã 2 với thông báo $3 và tên tệp (b9 fix8).
same() {
  local a=$1 b=$2 why=$3 names
  shift 3
  names=$(git -c core.quotePath=false diff --name-only --no-renames "$a" "$b" -- "$@") || die "git diff lỗi"
  [ -z "$names" ] || die "$why: ${names//$'\n'/, }"
}
# Băm mọi tệp của cây đo vào `.bench/manifest` (b9 fix8), bước CUỐI: `inputs.py verify` của run.sh đòi cây đúng từng byte.
manifest() {
  guard "$out/.bench/manifest"
  (cd -P -- "$out" && find . -type f ! -path ./.bench/manifest -print0 | LC_ALL=C sort -z | xargs -0 sha256sum) \
    > "$out/.bench/manifest" || die "không ghi được manifest"
}
a=$(git rev-parse --verify "$3^{commit}")
tools=$(git rev-parse --verify HEAD)
if [ "$kind" != path ]; then b=$(git rev-parse --verify "$4^{commit}"); fi
mkdir -- "$out" || die "không tạo được $out (đã có?)"
[ "$(realpath -- "$out")" = "$out" ] || die "thư mục ra không chuẩn: $out"
src=crates/macon-engine/src
fr=crates/macon-engine/examples/frame_report.rs
kit=changes/WP-PATH-perf
# Cấu hình chọn trình biên dịch và cờ dựng (b9 fix8): không có trong dep-info; khác nhau ⇒ số đo so hai trình biên dịch.
toolchain=(rust-toolchain.toml rust-toolchain .cargo)
if [ "$kind" = path ]; then
  # Cây path là HEAD: mã sản phẩm phải đúng là của A.
  same "$a" "$tools" "HEAD khác A, cây path không đo đúng mã của A" "$src" crates/macon-engine/Cargo.toml \
    crates/macon-engine/build.rs Cargo.toml Cargo.lock "${toolchain[@]}"
  archive "$tools" | tar -x -C "$out"
  kit_lf "$out/$kit"
  newdir "$out/.bench"
  for f in graphics/path/perf_probe.rs offscreen/perf_probe.rs; do
    guard "$out/$src/$f"
    [ ! -e "$out/$src/$f" ] || { echo "$src/$f đã có trong cây"; exit 2; }
  done
  guard "$out/$src/graphics/path.rs"
  guard "$out/$src/offscreen.rs"
  ! grep -q "mod perf_probe" "$out/$src/graphics/path.rs" "$out/$src/offscreen.rs" || { echo "đã có mod perf_probe"; exit 2; }
  [ -d "$out/$src/graphics/path" ] || newdir "$out/$src/graphics/path"
  # Probe lấy từ cây vừa giải nén (git archive của $tools), không từ cây làm việc: SHA ghi ở .bench/commits xác định
  # đúng mã đo kể cả khi cây làm việc có sửa chưa commit.
  guard "$out/$kit/probe_tess.rs"
  guard "$out/$kit/probe_frame.rs"
  cp "$out/changes/WP-PATH-perf/probe_tess.rs" "$out/$src/graphics/path/perf_probe.rs"
  cp "$out/changes/WP-PATH-perf/probe_frame.rs" "$out/$src/offscreen/perf_probe.rs"
  printf "\n#[cfg(test)]\nmod perf_probe;\n" >> "$out/$src/graphics/path.rs"
  printf "\n#[cfg(test)]\nmod perf_probe;\n" >> "$out/$src/offscreen.rs"
  guard "$out/.bench/commits"
  printf "A  %s\nHEAD %s\ntools %s\n" "$a" "$tools" "$tools" > "$out/.bench/commits"
  guard "$out/.bench/config"
  echo path > "$out/.bench/config"
  # Tên mọi tệp HEAD khác A (b9 fix8): `inputs.py collect` đối chiếu với tập tệp thật được biên dịch.
  guard "$out/.bench/a-diff"
  git -c core.quotePath=false diff --name-only --no-renames "$a" "$tools" > "$out/.bench/a-diff"
else
  same "$a" "$b" "A và B khác cấu hình trình biên dịch" "${toolchain[@]}"
  # Gốc = A trừ kit (loại ngay trong archive, không xoá sau giải nén); kit của HEAD vào thư mục riêng vừa tạo.
  archive "$a" -- . ":(exclude)$kit" | tar -x -C "$out"
  newdir "$out/.bench"
  newdir "$out/.bench/main"
  newdir "$out/.bench/a2"
  archive "$b" | tar -x -C "$out/.bench/main"
  archive "$a" | tar -x -C "$out/.bench/a2"
  guard "$out/$kit"
  [ ! -e "$out/$kit" ] || die "$kit vẫn có trong cây A sau khi loại"
  [ -d "$out/changes" ] || newdir "$out/changes"
  newdir "$out/$kit"
  archive "$tools:$kit" | tar -x -C "$out/$kit"
  kit_lf "$out/$kit"
  if [ "$kind" = auto ]; then
    for t in "$out" "$out/.bench/a2"; do
      guard "$t/$fr"
      [ "$(grep -c "^        \.with_profile_level(level);$" "$t/$fr")" = 1 ] || { echo "$t/$fr: chỗ vá không duy nhất"; exit 2; }
      sed -i "s/^        \.with_profile_level(level);$/        .with_profile_level(level)\n        .with_msaa(macon_engine::graphics::msaa::Msaa::Auto);/" "$t/$fr"
      [ "$(grep -c "with_msaa(macon_engine::graphics::msaa::Msaa::Auto);" "$t/$fr")" = 1 ] || { echo "$t/$fr: vá lỗi"; exit 2; }
    done
    guard "$out/.bench/config"
    echo Auto > "$out/.bench/config"
  else
    guard "$out/.bench/config"
    echo Off > "$out/.bench/config"
  fi
  guard "$out/.bench/commits"
  printf "A  %s\nB  %s\nA2 %s\ntools %s\n" "$a" "$b" "$a" "$tools" > "$out/.bench/commits"
fi
manifest
cat "$out/.bench/commits" "$out/.bench/config"
