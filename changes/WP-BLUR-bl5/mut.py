"""Kit đột biến của WP-BLUR bl5 trên GPU: mỗi đột biến sửa đúng một đoạn, chạy test ảnh của lớp mờ, rồi khôi phục tệp.

Chỉ chạy trong bản chép của cây nguồn (cổng chép cây sang máy kiểm), vì kit sửa tệp tại chỗ. Các lượt nối tiếp nhau: hai tiến
trình test GPU không được chạy cùng lúc (`docs/research/gpu-concurrency.md`). Bản gốc phải xanh; mỗi đột biến phải làm ít
nhất một test ẢNH đỏ. Đột biến không biên dịch được là lỗi của kit, không phải KILLED.

PB-9 không đổi ảnh qua đường lớp: `T` rộng hơn vùng thấy được đúng bằng tầm của chuỗi, nên không pixel nào trong clip đọc
tới giá trị ngoài `T` khác 0 (WP-BLUR 3.4). Nó chạy với test mức pass, nơi nội dung chạm mép target.

Cây chưa có bộ vẽ lớp (PR #379) thì không có test ảnh của lớp (`LAYER_TESTS`): kit chạy mọi đột biến với test mức pass
(`PASS_TESTS`, cùng shader, uniform và danh sách pass, target float), và bỏ các đột biến trong `NEEDS_LAYERS`, có in tên.

Các đột biến MH-* sửa mô hình của cổng (trần sai số theo adapter, phép dò ghi có trộn) và chạy với test của mô hình.

Chạy: MACON_REQUIRE_GPU=1 python3 changes/WP-BLUR-bl5/mut.py [tiền tố tên đột biến ...]
"""

import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
GPU = ROOT / "crates/macon-engine/src/gpu"
FILTER = "offscreen::layer_tests::effect_tests"
PASSES = "gpu::draw::effect_tests::effect_passes_match_reference"
PASS_TESTS = "gpu::draw::effect_tests"
LAYER_TESTS = ROOT / "crates/macon-engine/src/offscreen/layer_tests/effect_tests.rs"
# Đột biến chỉ test ảnh của lớp thấy được.
NEEDS_LAYERS = ("PB-10 ", "PB-14 ", "X13 σ trên")
MODEL = ("gpu::srgb_probe_tests", "adapter_composite", "adapter_srgb_error_within_model")
WGSL, KERNEL, PLAN, DRAW = "effect.wgsl", "blur_plan.rs", "effect_plan.rs", "effect_draw.rs"
REF, PROBE = "../graphics/blur_ref.rs", "srgb_probe_tests.rs"

MUTANTS = [
    ("PB-1 cắt nhân 3σ'", KERNEL, "KERNEL_CUT_SIGMAS: f64 = 4.0", "KERNEL_CUT_SIGMAS: f64 = 3.0"),
    ("PB-2 Up lấy gần nhất", WGSL,
     "let top = mix(texel(p), texel(p + vec2(1, 0)), f.x);",
     "return texel(vec2<i32>(floor(position.xy / f32(params.d))));\n    let top = mix(texel(p), texel(p + vec2(1, 0)), f.x);"),
    ("PB-3 Down lấy mẫu điểm", WGSL, "return sum / f32(d * d);", "return texel(base + vec2(d / 2)) + 0.0 * sum;"),
    ("PB-4 σ' không chia d", KERNEL, "let sigma = f64::from(sigma_px) / f64::from(d);",
     "let sigma = f64::from(sigma_px);"),
    ("PB-5 Up lệch nửa texel", WGSL, "let u = (floor(position.xy) + 0.5) / f32(params.d) - 0.5;",
     "let u = (floor(position.xy) + 0.5) / f32(params.d);"),
    ("PB-9 đọc ngoài T kẹp toạ độ", WGSL,
     "let size = vec2<i32>(textureDimensions(source));\n    if any(p < vec2(0)) || any(p >= size) {\n        return vec4(0.0);\n    }\n    return textureLoad(source, p, 0);",
     "let size = vec2<i32>(textureDimensions(source));\n    return textureLoad(source, clamp(p, vec2(0), size - 1), 0);"),
    ("PB-10 lưới neo theo khung", PLAN,
     "let (ax, ay) = (anchor.0.rem_euclid(GRID_PX), anchor.1.rem_euclid(GRID_PX));",
     "let (ax, ay) = (0 * anchor.0, 0 * anchor.1);"),
    ("PB-14 lùi cả lớp đếm 1", "draw/layer.rs", "effects_skipped += 1 + steps as u64;",
     "effects_skipped += 1 + 0 * steps as u64;"),
    ("nhân một phía", WGSL, "(texel(p + at) + texel(p - at))", "(2.0 * texel(p + at))"),
    ("mọi pass đọc ô uniform 0", DRAW, "u64::from(slot % self.per_chunk) * self.stride,",
     "u64::from(slot % self.per_chunk) * 0 * self.stride,"),
    ("khối uniform luôn là khối 0", DRAW, "(slot / self.per_chunk) as usize,", "0 * (slot / self.per_chunk) as usize,"),
    ("X13 σ trên 64 px dừng ở d = 4", PLAN, "blur_plan::level_divisor(blur_plan::base_divisor(sigma), level)",
     "blur_plan::level_divisor(blur_plan::base_divisor(sigma), level).min(if sigma > 64.0 { 4 } else { 8 })"),
    ("X13 σ px kẹp ở 100", KERNEL, "MAX_BLUR_SIGMA_PX: f32 = 256.0", "MAX_BLUR_SIGMA_PX: f32 = 100.0"),
    ("MH-1 trần ghi có trộn của llvmpipe dưới số đo", REF, "load: 0.35,\n        blend: 0.2,", "load: 0.35,\n        blend: 0.15,"),
    ("MH-2 gán nhầm bộ của hai adapter", PROBE,
     "starts_with(\"llvmpipe\") => {\n            Some(AdapterLimits::LLVMPIPE)\n        }",
     "starts_with(\"llvmpipe\") => {\n            Some(AdapterLimits::WARP)\n        }"),
    ("MH-3 adapter lạ mượn trần của llvmpipe", PROBE, "        _ => None,\n", "        _ => Some(AdapterLimits::LLVMPIPE),\n"),
    ("MH-4 composite nhận mọi nền", REF, "any(|c| !matches!(c, 0 | 255))", "any(|c| matches!(c, 0 | 255) && false)"),
    ("MH-5 composite nhận nền 254", REF, "any(|c| !matches!(c, 0 | 255))", "any(|c| !matches!(c, 0 | 254 | 255))"),
    ("MH-6 composite nhận nền 1", REF, "any(|c| !matches!(c, 0 | 255))", "any(|c| !matches!(c, 0 | 1 | 255))"),
    ("MH-7 ghép dùng ε_q không trộn", REF, "Store::Adapter { blend: eps, .. } =>", "Store::Adapter { eps, .. } =>"),
    ("MH-8 phép dò đọc nhầm mã GPU 1 bậc", PROBE, "let eps = store_eps(want, got[c]);",
     "let eps = store_eps(want, got[c].saturating_add(1));"),
]


def test(*filters):
    """Trả (mã thoát, test đỏ, đuôi đầu ra)."""
    run = subprocess.run(
        ["cargo", "test", "-p", "macon-engine", "--lib", "--locked", "--", *filters],
        cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    ran = re.search(r"^test result: .* (\d+) passed; (\d+) failed", run.stdout, re.M)
    failed = re.findall(r"^test \S*::(\w+) \.\.\. FAILED", run.stdout, re.M)
    # Nguyên văn dòng đỏ và thông báo panic, để chép vào tài liệu.
    for line in re.findall(r"^test .* FAILED$|^thread .* panicked at .*\n.*", run.stdout, re.M):
        print(f"    | {line[:400]}".replace("\n", "\n    | "), flush=True)
    return run.returncode, bool(ran) and int(ran[1]) + int(ran[2]) > 0, failed, run.stdout[-1500:]


def main():
    layers = LAYER_TESTS.exists()
    images = FILTER if layers else PASS_TESTS
    code, ran, failed, tail = test(images, PASSES, *MODEL)
    if code or not ran or "SKIPPED" in tail:
        sys.exit(f"bản gốc không xanh: {failed}\n{tail}")
    print("OK  bản gốc xanh", flush=True)
    bad = 0
    chosen = [m for m in MUTANTS if not sys.argv[1:] or m[0].startswith(tuple(sys.argv[1:]))]
    waiting = [] if layers else [m for m in chosen if m[0].startswith(NEEDS_LAYERS)]
    for m in waiting:
        print(f"--  chờ bộ vẽ lớp: {m[0]}", flush=True)
    chosen = [m for m in chosen if m not in waiting]
    for name, file, old, new in chosen:
        path = GPU / file
        original = path.read_bytes()
        source = original.decode("utf-8").replace("\r\n", "\n")
        if source.count(old) != 1:
            sys.exit(f"neo của «{name}» xuất hiện {source.count(old)} lần")
        try:
            path.write_bytes(source.replace(old, new).encode("utf-8"))
            code, ran, failed, tail = test(*(MODEL if name.startswith("MH-") else (PASSES,) if name.startswith("PB-9 ") else (images,)))
        finally:
            path.write_bytes(original)
        state = "BUILD" if not ran else "KILLED" if failed else "SURVIVED"
        bad += state != "KILLED"
        print(f"{'OK ' if state == 'KILLED' else 'SAI'} {state}: {name} [{', '.join(failed) or tail}]", flush=True)
    print(f"MUT {pathlib.Path(sys.argv[0]).parent.name} {len(chosen)} đột biến, {bad} sai, {len(waiting)} chờ bộ vẽ lớp")
    return 1 if bad or not chosen else 0


if __name__ == "__main__":
    sys.exit(main())
