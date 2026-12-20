"""Bộ đột biến WP-LAYER b4 (mục 10 của `changes/WP-LAYER.md`), giữ trong repo để người duyệt đối chiếu mã đột biến.

Mỗi đột biến: thay đúng một đoạn mã (phải xuất hiện đúng một lần), chạy test lớp b4 (`offscreen::layer_tests`) với
`MACON_REQUIRE_GPU=1`, ghi test đỏ, trả tệp về nguyên trạng. Dòng cuối: `MUT_SUMMARY killed=<n>/<tổng>`.

Script GHI VÀO cây được chỉ định (rồi trả lại): chỉ chạy trên một bản sao dùng một lần (vd. bản sao của remote-check
trên home1), không chạy trên worktree đang làm việc.

Dùng: python mut_b4.py <gốc repo> [M1,M2,...]
  <gốc repo>: thư mục chứa `Cargo.toml` của workspace (bản sao); cargo chạy ở đó.
  danh sách mã (tuỳ chọn): chỉ chạy các đột biến này.
Test cú pháp và điểm vá: `python -m unittest discover -s changes/WP-LAYER -p "test_*.py"` (từ gốc repo).
"""
import os
import re
import subprocess
import sys

SRC = "crates/macon-engine/src/"
LAYER = SRC + "gpu/draw/layer.rs"
DRAW = SRC + "gpu/draw.rs"
TEXT = SRC + "gpu/text_render.rs"
PAINT = SRC + "gpu/paint.rs"

MUTATIONS = [
    ("M1", "PL-2: tint ghép o² (alpha áp hai lần)", LAYER,
     "let tint = layer.opacity() * build.alpha;",
     "let tint = layer.opacity() * layer.opacity() * build.alpha;"),
    ("M2", "PL-48: bỏ cull L6 (acquire target cỡ W dù I = ∅)", LAYER,
     """            Step::Cull => {
                // L6: mực thật rỗng, bỏ byte đã dựng. Stop của nội dung bị bỏ không được tải: hoàn trả trần stop của
                // khung (`gpu/paint.rs`), như lớp cull ở giai đoạn A. Chẩn đoán của lần dựng (lá bỏ vì ngân sách) giữ
                // nguyên: lần dựng này là kết quả cuối của lớp.
                self.refund_frame_stops(&mark);
                self.layer_counts.culled += 1;
                log.row = Row::L6;
                None
            }""",
     """            Step::Cull => {
                log.row = Row::L6;
                self.layer_finish(build, layer, facts, first, w, inner, clip, Check::Final, &mark, log)
            }"""),
    ("M3", "PL-6: gốc instance rect lệch 1 texel (g + (1, 0))", DRAW,
     "instance[0] -= self.origin.0 as f32;",
     "instance[0] -= self.origin.0 as f32 + 1.0;"),
    ("M4", "Làm phẳng bỏ clip (nội dung cắt theo đích thay K ∩ S)", LAYER,
     "self.layer_into_parent(build, layer, inner, 1.0, None)",
     "self.layer_into_parent(build, layer, PixelBox::full(build.physical), 1.0, None)"),
    ("M5", "PL-18: lùi không nhân alpha_scale", LAYER,
     "let out = self.layer_into_parent(build, layer, inner, layer.opacity(), replay);",
     "let out = self.layer_into_parent(build, layer, inner, 1.0, replay);"),
    ("M6", "Bộ đếm sai: lớp làm phẳng đếm vào layers", LAYER,
     "self.layer_counts.flattened += 1;",
     "self.layer_counts.layers += 1;"),
    ("M7", "Đếm dùng lại theo khoá sai (created đảo)", LAYER,
     "if self.targets.created() == created {",
     "if self.targets.created() != created {"),
    ("M8", "PL-28: không trừ gốc ở instance glyph", TEXT,
     "quad[0] -= self.origin.0 as f32;",
     "quad[0] -= 0.0 * self.origin.0 as f32;"),
    ("M9", "PL-5: không trừ gốc ở bản ghi gradient", DRAW,
     "origin: [self.origin.0 as f64, self.origin.1 as f64],",
     "origin: [0.0, 0.0],"),
    ("M10", "PL-58: quad ghép theo V thay T_L", LAYER,
     """        let quad = [
            (rect.x0 - build.origin.0) as f32,
            (rect.y0 - build.origin.1) as f32,
            size.0 as f32,
            size.1 as f32,
        ];""",
     """        let qv = facts.geometry().v.unwrap_or(rect);
        let quad = [
            (qv.x0 - build.origin.0) as f32,
            (qv.y0 - build.origin.1) as f32,
            (qv.x1 - qv.x0) as f32,
            (qv.y1 - qv.y0) as f32,
        ];"""),
    ("M11", "Mực của chữ không ghi (I bỏ chữ)", DRAW,
     "build.note_ink(ink);",
     "let _ = ink;"),
    ("M12", "PL-25: lùi sau dựng đếm lại lá (không trả hạch toán về bản chụp trước lần dựng đầu)", LAYER,
     """        let before = replay.map(|mark| self.begin_replay(mark, build.text_system.as_deref_mut()));
        let ink = inner""",
     """        let before = None;
        let _ = replay;
        let ink = inner"""),
    ("M13", "Viewport trong lớp bị bỏ mà không đếm", DRAW,
     """                        self.layer_counts.nested_skipped += 1;
                        continue;""",
     """                        continue;"""),
    ("M14", "PL-37: bỏ lần kiểm trước (i)", LAYER,
     "if let Some(v) = v\n            && let Err(cause) = self.layer_room(build, layer, v, Check::Pre)",
     "if let Some(v) = v.filter(|_| false)\n            && let Err(cause) = self.layer_room(build, layer, v, Check::Pre)"),
    ("M15", "Không trừ gốc ở instance bóng", DRAW,
     "instance[x] -= gx;",
     "instance[x] -= 0.0 * gx;"),
    ("M16", "Không trừ gốc ở đỉnh path", DRAW,
     "offset[0] - build.origin.0 as f64,",
     "offset[0] - 0.0 * build.origin.0 as f64,"),
    ("M17", "PL-52: mực của lá cắt theo hộp dựng W", DRAW,
     "self.ink = union_opt(self.ink, ink);",
     "let w = PixelBox::new(self.origin.0, self.origin.1, self.origin.0 + i64::from(self.physical.0), "
     "self.origin.1 + i64::from(self.physical.1));\n"
     "            let ink = if self.layer_target { ink.and_then(|i| w.and_then(|w| i.intersect(w))) } else { ink };\n"
     "            self.ink = union_opt(self.ink, ink);"),
    # Codex layerb4-r1 (fix1): hạch toán khi phát lại.
    ("M18", "r1-1: dựng lại không về bản chụp trước lần dựng đầu (stop và chẩn đoán tính trùng)", LAYER,
     """        let before = replay.map(|mark| self.begin_replay(mark, build.text_system.as_deref_mut()));
        self.acct.pending_instance += reserved;""",
     """        let before = None;
        let _ = replay;
        self.acct.pending_instance += reserved;"""),
    ("M19", "r1-2: chẩn đoán của lần phát lại bị ghi đè bằng giá trị trước nó", LAYER,
     """        let ink = inner.and_then(|inner| self.leaves_into_parent(build, layer, inner, factor));
        if let Some(before) = before {""",
     """        let kept = replay.map(|_| self.acct.diagnostics);
        let ink = inner.and_then(|inner| self.leaves_into_parent(build, layer, inner, factor));
        if let Some(d) = kept {
            self.acct.diagnostics = d;
        }
        if let Some(before) = before {"""),
    ("M20", "r1-3: cull sau dựng (L6) không hoàn trả stop của khung", LAYER,
     """                self.refund_frame_stops(&mark);
                self.layer_counts.culled += 1;""",
     """                self.layer_counts.culled += 1;"""),
    ("M21", "r1-1: lần lùi gradient của lần dựng bị bỏ rò vào bộ đếm cộng dồn (nhóm PaintState.fallbacks)", PAINT,
     """        self.frame_stops = frame_stops;
        self.fallbacks = fallbacks;""",
     """        self.frame_stops = frame_stops;
        let _ = fallbacks;"""),
]

TEST = ["cargo", "test", "-p", "macon-engine", "--lib", "--locked", "--", "offscreen::layer_tests"]


def run():
    # Biên dịch tăng dần giữa các đột biến (remote-check đặt CARGO_INCREMENTAL=0 cho cổng).
    env = dict(os.environ, MACON_REQUIRE_GPU="1", CARGO_INCREMENTAL="1")
    p = subprocess.run(TEST, capture_output=True, text=True, env=env)
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", out, re.M)))
    compile_error = "error[" in out or "could not compile" in out
    return p.returncode, failed, compile_error, out


def selected(only):
    """Đột biến được chọn: mọi đột biến, hoặc các mã trong `only` (mã lạ ⇒ lỗi)."""
    if not only:
        return MUTATIONS
    known = {m[0] for m in MUTATIONS}
    unknown = sorted(set(only) - known)
    if unknown:
        raise SystemExit(f"mã đột biến lạ: {unknown}")
    return [m for m in MUTATIONS if m[0] in only]


def main(argv):
    if len(argv) not in (1, 2):
        print(__doc__)
        return 2
    os.chdir(argv[0])
    mutations = selected(argv[1].split(",") if len(argv) == 2 else [])
    code, failed, cerr, out = run()
    print(f"BASELINE exit={code} failed={failed} compile_error={cerr}", flush=True)
    for line in out.splitlines():
        if line.startswith("test result") or "SKIPPED" in line or line.startswith("MEASURED"):
            print("  " + line, flush=True)
    if code != 0:
        print(out[-6000:])
        print("MUT_SUMMARY baseline_failed")
        return 1
    killed = 0
    for mid, desc, path, old, new in mutations:
        text = open(path, encoding="utf-8").read()
        n = text.count(old)
        if n != 1:
            print(f"{mid} INVALID: đoạn mã xuất hiện {n} lần ({desc})", flush=True)
            continue
        open(path, "w", encoding="utf-8").write(text.replace(old, new))
        try:
            code, failed, cerr, out = run()
        finally:
            open(path, "w", encoding="utf-8").write(text)
        if cerr:
            errs = [l for l in out.splitlines() if l.startswith("error")][:5]
            print(f"{mid} COMPILE_ERROR ({desc}) {errs}", flush=True)
        elif code != 0 and failed:
            killed += 1
            short = [f.split("::")[-1] for f in failed]
            print(f"{mid} KILLED ({desc}) by {short}", flush=True)
        else:
            print(f"{mid} SURVIVED ({desc}) exit={code}", flush=True)
    print(f"MUT_SUMMARY killed={killed}/{len(mutations)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
