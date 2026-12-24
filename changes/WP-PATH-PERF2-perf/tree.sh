# Hàm chung của prepare.sh (kit này) và changes/WP-PATH-PERF2-ab/prepare_ab.sh; chỉ định nghĩa hàm, dùng bằng `source`.

die() { echo "${0##*/}: $*" >&2; exit 2; }

# Tên bộ đếm lời gọi `draw_indexed` của path trong `src/gpu/draw.rs` (chỉ test). PR f3 đặt tên và ghi vào đây.
LONE_COUNTER=${LONE_COUNTER-}

# Giai đoạn của cây $1: `store` (có kho, f4), `lone` (có bố cục path đứng riêng, f3), `base` (còn lại).
stage_of() {
  local gpu=$1/crates/macon-engine/src/gpu
  [ -f "$gpu/draw.rs" ] && [ -f "$gpu/path.rs" ] || die "không phải cây engine: $1"
  if [ -f "$gpu/path_store.rs" ]; then echo store; return 0; fi
  if grep -q "fn write_ndc\b" "$gpu/path.rs"; then
    [ -n "$LONE_COUNTER" ] || die "$1 có write_ndc (f3) nhưng LONE_COUNTER trong tree.sh chưa ghi tên bộ đếm"
    grep -q "\b$LONE_COUNTER\b" "$gpu/draw.rs" || die "$1 có write_ndc nhưng gpu/draw.rs không có $LONE_COUNTER"
    echo lone
    return 0
  fi
  echo base
}

# Giá trị ghim tên $2 trong tệp $1 (SHA 40 chữ số hex, hay rỗng khi chưa ghim).
pin() {
  local k v found=""
  while read -r k v; do
    if [ "$k" = "$2" ]; then found=$v; fi
  done < "$1"
  if [ "$found" = - ]; then return 0; fi
  [[ $found =~ ^[0-9a-f]{40}$ ]] || die "$1: $2 phải là SHA đầy đủ hay -: $found"
  echo "$found"
}

# Luật ghim: $1 tệp ghim, $2 SHA của A, $3 SHA của B, $4 = 1 khi là lượt thử kit (đòi A = B). Lượt thử: B là B0 hay B1.
# Lượt nghiệm thu: B đúng là B1, và B1 chứa merge của WP-LAYER b4.
check_pins() {
  local b0 b1 layer
  b0=$(pin "$1" B0) || exit 2
  b1=$(pin "$1" B1) || exit 2
  layer=$(pin "$1" LAYER_B4) || exit 2
  if [ "$4" = 1 ]; then
    [ "$2" = "$3" ] || die "lượt thử kit cần A = B"
    [ "$3" = "$b0" ] || [ "$3" = "$b1" ] || die "lượt thử kit cần A = B = B0 hay B1 của pins.txt"
    [ "$3" = "$b0" ] && return 0
  fi
  [ -n "$b1" ] && [ -n "$layer" ] || die "B1 hay LAYER_B4 chưa ghim (pins.txt): chưa được so với cây sản phẩm"
  [ "$3" = "$b1" ] || die "cây B ($3) không phải B1 ($b1)"
  git merge-base --is-ancestor "$layer" "$b1" || die "B1 không chứa merge của WP-LAYER b4 ($layer)"
}
