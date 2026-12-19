#!/usr/bin/env bash
# Dựng cây đo của changes/WP-PATH-perf/run.sh NGOÀI repo (máy dev, chạy từ gốc repo). Theo changes/WP-MSAA-perf/prepare.sh,
# thêm cấu hình `Auto` và cây của chế độ `path`. Quy tắc: changes/WP-PATH.md mục 7.1, "Đăng ký b9".
#   bash changes/WP-PATH-perf/prepare.sh abba <thư mục ra, chưa tồn tại> <A> <B>
#   bash changes/WP-PATH-perf/prepare.sh auto <thư mục ra, chưa tồn tại> <A> <B>
#   bash changes/WP-PATH-perf/prepare.sh path <thư mục ra, chưa tồn tại> <A>
# abba: gốc = git archive A; .bench/main = git archive B; .bench/a2 = git archive A (A'). Cấu hình `Off` (frame_report không
#   đặt Msaa). Dùng cho MODE=abba và MODE=gauge của run.sh.
# auto: như abba, rồi trong frame_report.rs của gốc và .bench/a2 (KHÔNG của B) thêm đúng một dòng
#   `.with_msaa(macon_engine::graphics::msaa::Msaa::Auto)` vào hàm `renderer` (sau `.with_profile_level(level)`), để mọi
#   bộ vẽ của `overhead` và `viewports` ở A, A' là `Auto`. B (`main` trước b3) không có path nên giữ `Off`. run.sh kiểm
#   rằng hai tệp khác nhau đúng ở dòng đó.
# path: gốc = git archive HEAD (công cụ: chế độ `path` của frame_report và các tệp kit); phải có cùng `crates/macon-engine/src`
#   với A (kiểm bằng git diff). Chép hai probe `cfg(test)` của kit vào gốc: probe_tess.rs thành
#   src/graphics/path/perf_probe.rs, probe_frame.rs thành src/offscreen/perf_probe.rs, và thêm `#[cfg(test)] mod perf_probe;`
#   vào cuối src/graphics/path.rs, src/offscreen.rs. Chỉ cây đo bị sửa; bản build không phải test không có hai module đó.
# Công cụ đo (chỉ thư mục changes/WP-PATH-perf) lấy từ HEAD (git archive, không từ cây làm việc), đè lên gốc. `.bench/commits` ghi SHA đầy đủ, `.bench/config`
# ghi chế độ dựng (Off, Auto, path) để run.sh in ra và kiểm.
# Sau đó: bash <remote-check.sh> <thư mục ra> <tên> "MODE=... bash changes/WP-PATH-perf/run.sh".
set -euo pipefail
usage() { echo "dùng: prepare.sh abba|auto <thư mục ra> <A> <B> | prepare.sh path <thư mục ra> <A>"; exit 2; }
[ "$#" -ge 3 ] || usage
kind=$1
out=$2
case $kind in
  abba|auto) [ "$#" = 4 ] || usage ;;
  path) [ "$#" = 3 ] || usage ;;
  *) usage ;;
esac
a=$(git rev-parse --verify "$3^{commit}")
tools=$(git rev-parse --verify HEAD)
[ ! -e "$out" ] || { echo "$out đã tồn tại"; exit 2; }
src=crates/macon-engine/src
fr=crates/macon-engine/examples/frame_report.rs
if [ "$kind" = path ]; then
  # Cây path là HEAD: mã sản phẩm phải đúng là của A.
  git diff --quiet "$a" "$tools" -- "$src" crates/macon-engine/Cargo.toml Cargo.toml Cargo.lock \
    || { echo "HEAD khác A trong $src, Cargo.toml hay Cargo.lock: cây path không đo đúng mã của A"; exit 2; }
  mkdir -p "$out/.bench"
  git archive "$tools" | tar -x -C "$out"
  for f in graphics/path/perf_probe.rs offscreen/perf_probe.rs; do
    [ ! -e "$out/$src/$f" ] || { echo "$src/$f đã có trong cây"; exit 2; }
  done
  ! grep -q "mod perf_probe" "$out/$src/graphics/path.rs" "$out/$src/offscreen.rs" || { echo "đã có mod perf_probe"; exit 2; }
  mkdir -p "$out/$src/graphics/path"
  # Probe lấy từ cây vừa giải nén (git archive của $tools), không từ cây làm việc: SHA ghi ở .bench/commits xác định
  # đúng mã đo kể cả khi cây làm việc có sửa chưa commit.
  cp "$out/changes/WP-PATH-perf/probe_tess.rs" "$out/$src/graphics/path/perf_probe.rs"
  cp "$out/changes/WP-PATH-perf/probe_frame.rs" "$out/$src/offscreen/perf_probe.rs"
  printf "\n#[cfg(test)]\nmod perf_probe;\n" >> "$out/$src/graphics/path.rs"
  printf "\n#[cfg(test)]\nmod perf_probe;\n" >> "$out/$src/offscreen.rs"
  printf "A  %s\nHEAD %s\ntools %s\n" "$a" "$tools" "$tools" > "$out/.bench/commits"
  echo path > "$out/.bench/config"
else
  b=$(git rev-parse --verify "$4^{commit}")
  mkdir -p "$out/.bench/main" "$out/.bench/a2"
  git archive "$a" | tar -x -C "$out"
  git archive "$b" | tar -x -C "$out/.bench/main"
  git archive "$a" | tar -x -C "$out/.bench/a2"
  rm -rf "$out/changes/WP-PATH-perf"
  git archive "$tools" changes/WP-PATH-perf | tar -x -C "$out"
  if [ "$kind" = auto ]; then
    for t in "$out" "$out/.bench/a2"; do
      [ "$(grep -c "^        \.with_profile_level(level);$" "$t/$fr")" = 1 ] || { echo "$t/$fr: chỗ vá không duy nhất"; exit 2; }
      sed -i "s/^        \.with_profile_level(level);$/        .with_profile_level(level)\n        .with_msaa(macon_engine::graphics::msaa::Msaa::Auto);/" "$t/$fr"
      [ "$(grep -c "with_msaa(macon_engine::graphics::msaa::Msaa::Auto);" "$t/$fr")" = 1 ] || { echo "$t/$fr: vá lỗi"; exit 2; }
    done
    echo Auto > "$out/.bench/config"
  else
    echo Off > "$out/.bench/config"
  fi
  printf "A  %s\nB  %s\nA2 %s\ntools %s\n" "$a" "$b" "$a" "$tools" > "$out/.bench/commits"
fi
cat "$out/.bench/commits" "$out/.bench/config"
