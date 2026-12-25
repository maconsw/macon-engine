"""Kit đột biến của WP-BLUR bl6 (`DropShadow` trên lớp không hình): dùng bộ chạy của `changes/WP-BLUR-bl5/mut.py`.

Bộ lọc chỉ gồm test ảnh của bóng (`shadow_tests`), nên KILLED ở đây là do cổng của bóng, không nhờ test của lớp mờ. PB-12 và
PB-31 (mặt nạ hình) cần `L-b5`, chưa có trong kit.

Cây chưa có bộ vẽ lớp thì chạy với test mức pass như kit của bl5; `NEEDS_LAYERS` là các đột biến phải chờ.

Chạy: MACON_REQUIRE_GPU=1 python3 changes/WP-BLUR-bl6/mut.py [tiền tố tên đột biến ...]
"""

import importlib.util
import pathlib
import sys

BL5 = pathlib.Path(__file__).resolve().parents[1] / "WP-BLUR-bl5/mut.py"
spec = importlib.util.spec_from_file_location("bl5_mut", BL5)
kit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(kit)

WGSL, KERNEL, PLAN, PASSES = kit.WGSL, kit.KERNEL, kit.PLAN, "effect_passes.rs"
MERGE_U = "let u = (floor(position.xy) + 0.5 - params.offset) / f32(params.d) - 0.5;"
MERGE_MIX = "let top = mix(shadow_alpha(p), shadow_alpha(p + vec2(1, 0)), f.x);"
MERGE_OUT = "return current + (1.0 - current.a) * mix(top, bottom, f.y) * params.color;"

# Đột biến dùng chung với bl5, chạy lại trên cổng của bóng.
SHARED = ("PB-1 ", "PB-3 ", "PB-4 ", "nhân một phía", "mọi pass đọc ô uniform 0")

kit.NEEDS_LAYERS = ("PB-8 ", "PB-25 ", "PB-30 ", "ghép ảnh nội dung", "bóng dưới ngưỡng")
kit.FILTER = "offscreen::layer_tests::effect_tests::shadow_tests"
kit.MUTANTS = [m for m in kit.MUTANTS if m[0].startswith(SHARED)] + [
    ("PB-8 đổi dấu dx trong lề", "effect_bounds.rs", "left: pos(-dx),", "left: pos(dx),"),
    ("PB-19 màu bóng không nhân alpha", WGSL, MERGE_OUT,
     "let straight = vec4(params.color.rgb / params.color.a, params.color.a);\n"
     "    return current + (1.0 - current.a) * mix(top, bottom, f.y) * straight;"),
    ("PB-20 Merge bỏ (1 - a_Cm)", WGSL, MERGE_OUT, "return current + mix(top, bottom, f.y) * params.color;"),
    ("PB-21 làm tròn offset", WGSL, MERGE_U, MERGE_U.replace("params.offset", "round(params.offset)")),
    ("PB-25 bóng alpha 0 vẫn là một bước", PLAN, "(shadow.color.a > 0.0).then(", "(shadow.color.a != -9.0).then("),
    ("PB-30 chỉ bỏ alpha == 0", PLAN, "(shadow.color.a > 0.0).then(", "(shadow.color.a != 0.0).then("),
    ("đổi dấu offset", WGSL, MERGE_U, MERGE_U.replace("- params.offset", "+ params.offset")),
    ("Merge lệch nửa texel", WGSL, MERGE_U, MERGE_U.replace(" - 0.5;", ";")),
    ("Merge lấy mẫu gần nhất", WGSL, MERGE_MIX,
     "let near = shadow_alpha(vec2<i32>(floor(u + 0.5)));\n"
     "    if near >= 0.0 { return current + (1.0 - current.a) * near * params.color; }\n    " + MERGE_MIX),
    ("bóng lấy kênh đỏ thay alpha", WGSL, "return textureLoad(shadow, p, 0).a;", "return textureLoad(shadow, p, 0).r;"),
    ("ghép ảnh nội dung thay ảnh cuối", PASSES, "shadows % 2 == 1 => slot", "shadows > 9 => slot"),
    ("bóng không đổi vai hai ảnh", PASSES, "current = into;", "let _ = into;"),
    ("chuỗi chạy ngược", PASSES, "in steps.iter().zip(divisors)", "in steps.iter().rev().zip(divisors.iter().rev())"),
    ("bóng dưới ngưỡng σ bị bỏ", PLAN, "(shadow.color.a > 0.0).then(",
     "(shadow.color.a > 0.0 && shadow.sigma * scale >= 0.25).then("),
]

if __name__ == "__main__":
    sys.exit(kit.main())
