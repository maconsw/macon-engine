"""Kit đột biến của lượt ghép lớp có hình khi chưa có bộ vẽ lớp: dùng bộ chạy của `changes/WP-BLUR-bl5/mut.py`.

Bộ lọc chỉ gồm test của `gpu/compose/layer_tests.rs` (nội dung là texture dựng sẵn). Mã đột biến trùng với kit của b5
(`changes/WP-LAYER/mut_b4.py`, trên nhánh xếp sau PR #379); các mã khác của kit đó (M60, M68, M71–M75, M78–M80) sửa bộ vẽ lớp.

Chạy: MACON_REQUIRE_GPU=1 python3 changes/WP-LAYER-b5/mut.py [tiền tố tên đột biến ...]
"""

import importlib.util
import pathlib
import sys

BL5 = pathlib.Path(__file__).resolve().parents[1] / "WP-BLUR-bl5/mut.py"
spec = importlib.util.spec_from_file_location("bl5_mut", BL5)
kit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(kit)

LAYER, FILTER, COMPOSE = "layer.wgsl", "filter.wgsl", "compose.rs"
MASK = "let mask = shape_mask(in.position.xy, in.shape, in.params.x);"
OUT = "return in.params.y * mask * texel;"
TEXEL = "vec2<i32>(in.position.xy - in.origin)"

kit.FILTER = kit.PASS_TESTS = "gpu::compose::layer_tests"
kit.NEEDS_LAYERS = ()
kit.MUTANTS = [
    ("M65 shader ghép bỏ mặt nạ", LAYER, MASK, "let mask = 1.0;"),
    ("M66 mặt nạ nới nửa pixel", FILTER, "return clamp(0.5 - distance, 0.0, 1.0);",
     "return clamp(1.0 - distance, 0.0, 1.0);"),
    ("M67 mặt nạ bỏ bán kính góc", COMPOSE, "radius: px.r,", "radius: 0.0 * px.r,"),
    ("M69 mặt nạ chỉ nhân alpha", LAYER, OUT, "return in.params.y * vec4(texel.rgb, mask * texel.a);"),
    ("M70 mặt nạ nhân hai lần", LAYER, OUT, "return in.params.y * mask * mask * texel;"),
    ("opacity không vào lượt ghép", LAYER, OUT, "return mask * texel;"),
    ("M76 texel nội dung lệch một pixel", LAYER, TEXEL, TEXEL + " + vec2(1, 0)"),
    ("M77 gốc của đích không trừ ở hình", COMPOSE, "px.x - origin.0 as f32,", "px.x - 0.0 * origin.0 as f32,"),
]

if __name__ == "__main__":
    sys.exit(kit.main())
