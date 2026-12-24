#!/usr/bin/env python3
"""Đột biến Rust của WP-IMG i4 (mục 7, issue #377).

Chạy từ gốc repo trên máy có adapter (`python3 changes/WP-IMG-mutations/run.py [tên ...]`). Mỗi đột biến thay
đúng một lần khớp cho mỗi cặp (cũ, mới), chạy các test liên quan ảnh, rồi khôi phục tệp. Một đột biến là `KILLED`
khi có test FAILED; `SURVIVED` khi mọi test xanh; `BUILD_ERROR` khi không biên dịch; `INFRA` khi không có adapter
hay không đọc được kết quả. Phải đọc dòng panic để biết test đỏ đúng lý do.
"""

import os
import re
import subprocess
import sys
from pathlib import Path

SRC = "crates/macon-engine/src/"
IMAGE = SRC + "gpu/image.rs"
WGSL = SRC + "gpu/image.wgsl"
DRAW = SRC + "gpu/draw.rs"
BATCH = SRC + "gpu/batch.rs"
CONTEXT = SRC + "gpu/context.rs"
TEXTURES = SRC + "gpu/textures.rs"
TEXTURE = SRC + "graphics/texture.rs"
DAMAGE = SRC + "damage.rs"
RECORD = SRC + "damage/images.rs"

FILTERS = ["image", "damage", "texture", "batch", "layer_bounds", "nearest", "atlas"]
COMMAND = (["cargo", "test", "-p", "macon-engine", "--locked", "--no-fail-fast", "--lib", "--test", "image", "--"]
           + FILTERS + ["--skip", "gpu_out_of_memory_is_an_error_not_a_panic"])

DROP_MARK = ".saturating_add(self.path.room_drops)\n"
BUDGET = ("            self.acct.diagnostics.images_skipped += 1;\n"
          "            self.acct.diagnostics.over_budget += 1;\n            return None;\n        }\n        let instance")
DRAWABLE_ARMS = ("            TextureStatus::Pending | TextureStatus::Ready => Some((info.width, info.height)),\n"
                 "            TextureStatus::Failed(_) => None,\n")
SKIP_BLOCK = """        let source = self
            .textures
            .drawable(image.texture)
            .and_then(|size| clamp_source(image.source, size));
        let Some(source) = source else {
            self.acct.diagnostics.images_skipped += 1;
            return None;
        };
"""


def split_skip(dead_extra="", empty_count=True):
    empty = "            self.acct.diagnostics.images_skipped += 1;\n" if empty_count else ""
    return ("""        let Some(size) = self.textures.drawable(image.texture) else {
            self.acct.diagnostics.images_skipped += 1;
""" + dead_extra + """            return None;
        };
        let Some(source) = clamp_source(image.source, size) else {
""" + empty + """            return None;
        };
""")


INSTANCE_AXIS = "[corner, texels / pixels, first + 0.5, first + texels - 0.5]"
CORNER = "let corner = first + (cut - dest.0) as f64 * texels / pixels;"
VIEWPORT_AREA = "                    let quad = [dst.0 as f32, dst.1 as f32, size.0 as f32, size.1 as f32];\n"

# (tên, nhóm, [(tệp, cũ, mới)])
MUTANTS = [
    # --- khung và damage (tên như `Machine.MUTANTS` của model.py)
    ("no_settle", "frame", [(DRAW, "        self.take_texture_damage();\n        self.begin_plan();",
                            "        self.begin_plan();")]),
    ("no_settle_anywhere", "frame", [(CONTEXT, "        self.settle_textures();\n        let damage",
                                      "        let damage")]),
    ("dirty_lost", "frame", [
        (CONTEXT, "        self.textures.drain_progress();\n        self.take_texture_damage()",
         "        self.textures.drain_progress();\n        self.damage.unmark_textures();\n"
         "        self.take_texture_damage()"),
        (DAMAGE, "    /// Bỏ bản ghi (lần thử ở mức đo `Off`",
         "    pub(crate) fn unmark_textures(&mut self) {\n        self.shown.unmark();\n    }\n\n"
         "    /// Bỏ bản ghi (lần thử ở mức đo `Off`"),
        (RECORD, "    /// Bỏ mọi mục và mọi dấu, giữ dung lượng.",
         "    pub(super) fn unmark(&mut self) {\n        for &chain in &self.changed {\n"
         "            self.chains[chain].changed = false;\n        }\n        self.changed.clear();\n    }\n\n"
         "    /// Bỏ mọi mục và mọi dấu, giữ dung lượng."),
    ]),
    ("viewport_own_box", "frame", [(DRAW, "ImageArea::Viewport { quad, clip } => quad_box(quad, clip),",
                                    "ImageArea::Viewport { .. } => ink,")]),
    ("reuse_forgets", "frame", [(DRAW, "if ink.is_none() || !self.attempt_level.counts() {",
                                 "if ink.is_none()\n            || !self.attempt_level.counts()\n"
                                 "            || (!build.records_damage && matches!(build.image_area, ImageArea::Own))\n"
                                 "        {")]),
    ("failed_silent", "frame", [(TEXTURE, "TextureStatus::Failed(_) => self.bump(texture),",
                                 "TextureStatus::Failed(_) => self.table.revision(texture.0),")]),
    ("destroy_silent", "frame", [(TEXTURE, "        } else {\n            self.record(texture, revision);\n        }",
                                  "        } else {\n            let _ = revision;\n        }")]),
    ("ready_damages", "frame", [(TEXTURE, "            _ => self.table.revision(texture.0),\n        }\n        .ok()?;",
                                 "            _ => {\n                let found = self.table.revision(texture.0);\n"
                                 "                if let Ok(revision) = found {\n"
                                 "                    self.record(texture, revision);\n                }\n"
                                 "                found\n            }\n        }\n        .ok()?;")]),
    ("dead_over_budget", "frame", [(DRAW, SKIP_BLOCK,
                                    split_skip("            self.acct.diagnostics.over_budget += 1;\n"))]),
    ("dead_is_drop", "frame", [(CONTEXT, DROP_MARK, DROP_MARK.rstrip() + "\n            .saturating_add(d.images_skipped)\n")]),
    ("empty_source_silent", "frame", [(DRAW, SKIP_BLOCK, split_skip(empty_count=False))]),
    ("draw_failed", "frame", [(TEXTURES, DRAWABLE_ARMS,
                               "            TextureStatus::Pending | TextureStatus::Ready | TextureStatus::Failed(_) => {\n"
                               "                Some((info.width, info.height))\n            }\n")]),
    ("hidden_counted", "frame", [(DRAW, "let quad = ImageQuad::place(&image.rect, build.scale, clip.scissor)?;",
                                  "let Some(quad) = ImageQuad::place(&image.rect, build.scale, clip.scissor) else {\n"
                                  "            self.acct.diagnostics.images_skipped += 1;\n"
                                  "            return None;\n        };")]),
    ("redraw_counts_twice", "frame", [(CONTEXT, "            texts_skipped: 0,\n            ..snapshot",
                                       "            texts_skipped: 0,\n"
                                       "            images_skipped: self.acct.diagnostics.images_skipped,\n"
                                       "            ..snapshot")]),
    ("budget_no_drop", "frame", [
        (DRAW, BUDGET, BUDGET.replace("over_budget += 1;\n", "over_budget += 1;\n"
                                      "            super::context::IMAGE_OVER.with(|n| n.set(n.get() + 1));\n", 1)),
        (CONTEXT, DROP_MARK, DROP_MARK.rstrip() + "\n            .wrapping_sub(IMAGE_OVER.with(std::cell::Cell::get))\n"),
        (CONTEXT, "impl Gpu {", "thread_local! {\n    pub(super) static IMAGE_OVER: std::cell::Cell<u64> = "
                                "const { std::cell::Cell::new(0) };\n}\n\nimpl Gpu {"),
    ]),
    ("pending_skipped", "frame", [(TEXTURES, DRAWABLE_ARMS,
                                   "            TextureStatus::Ready => Some((info.width, info.height)),\n"
                                   "            TextureStatus::Pending | TextureStatus::Failed(_) => None,\n")]),
    ("create_failure_lost", "frame", [(TEXTURE, "        if let Err(failure) = result {\n            entry.failure",
                                       "        if let Err(failure) = result\n            && op.op != entry.created\n"
                                       "        {\n            entry.failure")]),
    # Kết quả tới muộn chỉ có qua seam test `withheld` trên native.
    ("late_create_known", "frame", [(TEXTURES, "        #[cfg(test)]\n        if self.withheld {\n            return;\n        }\n", "")]),
    ("extra_viewport_box", "frame", [
        (DRAW, VIEWPORT_AREA, VIEWPORT_AREA +
         "                    if self.attempt_level.counts() {\n"
         "                        crate::damage::EXTRA_BOX.with(|b| b.set(quad_box(quad, clip.scissor.pixel_box())));\n"
         "                    }\n"),
        (DAMAGE, "                let changed = self.shown.changed_areas();\n                diff.rects.extend_from_slice(&changed);",
         "                let changed = self.shown.changed_areas();\n                diff.rects.extend_from_slice(&changed);\n"
         "                if !changed.is_empty() {\n                    diff.rects.extend(extra);\n                }"),
        (DAMAGE, "        self.clips.finish();\n        let root", "        self.clips.finish();\n        let extra = EXTRA_BOX.with(std::cell::Cell::take);\n        let root"),
    ]),
    # --- gộp lượt
    ("ignore_texture", "batch", [(BATCH, "if self.image_sources.last() != Some(&source) {",
                                  "if self.image_sources.last().is_none_or(|last| last.sampling != source.sampling) {")]),
    ("ignore_sampling", "batch", [(BATCH, "if self.image_sources.last() != Some(&source) {",
                                   "if self.image_sources.last().is_none_or(|last| last.texture != source.texture) {")]),
    ("ignore_scissor", "batch", [(BATCH, "&& last.scissor == clip.scissor\n",
                                  "&& (last.scissor == clip.scissor || matches!(kind, BatchKind::Image { .. }))\n")]),
    ("merge_across", "batch", [(BATCH, "        if self.image_sources.last() != Some(&source) {",
                                "        let sources = &self.image_sources;\n"
                                "        let earlier = self.batches.iter_mut().find(|b| {\n"
                                "            matches!(b.kind, BatchKind::Image { source: s } if sources[s as usize] == source)\n"
                                "                && b.scissor == clip.scissor\n                && b.clip == clip.set\n        });\n"
                                "        if let Some(batch) = earlier {\n            batch.count += 1;\n"
                                "            self.images += 1;\n            return;\n        }\n"
                                "        if self.image_sources.last() != Some(&source) {")]),
    ("merge_viewports", "batch", [(BATCH, "\n                    && kind != BatchKind::Viewport =>", " =>")]),
    ("no_merge", "batch", [(BATCH, "&& kind != BatchKind::Viewport =>", "&& kind != kind =>")]),
    # --- lấy mẫu
    ("no_bias", "sampling", [(WGSL, "t = floor(t + NEAREST_BIAS) + 0.5;", "t = floor(t) + 0.5;")]),
    ("cut_keeps_start", "sampling", [(IMAGE, CORNER, "let corner = first;")]),
    ("cut_rounds_start", "sampling", [(IMAGE, CORNER, CORNER +
                                       "\n            let corner = (corner * 800.0).ceil() / 800.0;")]),
    ("cut_shifts_step", "sampling", [(IMAGE, INSTANCE_AXIS,
                                      "[corner, texels / (pixels + f64::from(u8::from(cut != dest.0.max(0)))), "
                                      "first + 0.5, first + texels - 0.5]")]),
    # --- thêm (mục 7)
    ("no_half_texel_clamp", "extra", [(WGSL, "    t = clamp(t, in.bounds.xy, in.bounds.zw);\n", "")]),
    ("uv_interpolated", "extra", [
        (WGSL, "    @location(3) @interpolate(flat) params: vec2<f32>,  // opacity, 1 nếu `Nearest`\n",
         "    @location(3) @interpolate(flat) params: vec2<f32>,  // opacity, 1 nếu `Nearest`\n"
         "    @location(4) at: vec2<f32>,\n"),
        (WGSL, "    out.params = inst.params.xw;\n",
         "    out.params = inst.params.xw;\n    out.at = inst.texel.xy + (pos - inst.quad.xy) * inst.texel.zw;\n"),
        (WGSL, "var t = in.texel.xy + (in.position.xy - in.origin) * in.texel.zw;", "var t = in.at;"),
    ]),
    ("alpha_twice", "extra", [(WGSL, "    return textureSampleLevel(content, content_sampler, uv, 0.0) * in.params.x;",
                               "    let s = textureSampleLevel(content, content_sampler, uv, 0.0);\n"
                               "    return vec4(s.rgb * s.a, s.a) * in.params.x;")]),
    ("swap_samplers", "extra", [(IMAGE, "ImageSampling::Linear => &samplers.linear,\n            ImageSampling::Nearest => &samplers.nearest,",
                                 "ImageSampling::Linear => &samplers.nearest,\n            ImageSampling::Nearest => &samplers.linear,")]),
]

# `extra_viewport_box` cần một biến thread_local trong damage.rs; thêm cuối tệp để không đụng chỗ khác.
APPEND = {"extra_viewport_box": [(DAMAGE, "\nthread_local! {\n    pub(crate) static EXTRA_BOX: std::cell::Cell<Option<PixelBox>> = "
                                          "const { std::cell::Cell::new(None) };\n}\n")]}


def restore(saved):
    for path, content in saved.items():
        Path(path).write_bytes(content)


def apply(name, edits):
    saved = {}
    for path, old, new in edits:
        file = Path(path)
        saved.setdefault(path, file.read_bytes())
        text = file.read_bytes().decode("utf-8").replace("\r\n", "\n")
        if text.count(old) != 1:
            restore(saved)
            raise SystemExit("%s: %d lần khớp trong %s: %r" % (name, text.count(old), path, old))
        file.write_bytes(text.replace(old, new).encode("utf-8"))
    for path, tail in APPEND.get(name, ()):
        file = Path(path)
        saved.setdefault(path, file.read_bytes())
        file.write_bytes(file.read_bytes() + tail.encode("utf-8"))
    return saved


def run():
    env = dict(os.environ, MACON_REQUIRE_GPU="1")
    try:
        done = subprocess.run(COMMAND, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=1800)
    except subprocess.TimeoutExpired:
        return "TIMEOUT", [], []
    out = done.stdout.decode("utf-8", "replace")
    failed = re.findall(r"^test (\S+) .*\.\.\. FAILED", out, re.M)
    panics = [line for line in out.splitlines() if "panicked at" in line]
    if "could not compile" in out:
        return "BUILD_ERROR", [l for l in out.splitlines() if l.startswith("error")][:6], []
    if "NoAdapter" in out:
        return "INFRA", failed, panics
    if failed:
        return "KILLED", failed, panics
    if done.returncode == 0:
        return "SURVIVED", re.findall(r"^test result: .*$", out, re.M), []
    return "INFRA", out.splitlines()[-20:], panics


def main():
    wanted = sys.argv[1:]
    mutants = [m for m in MUTANTS if not wanted or m[0] in wanted]
    status, detail, _ = run()
    print("BASE", "PASS" if status == "SURVIVED" else status, detail, flush=True)
    if status != "SURVIVED":
        raise SystemExit(1)
    tally = {}
    for name, group, edits in mutants:
        saved = apply(name, edits)
        try:
            status, detail, panics = run()
        finally:
            restore(saved)
        tally.setdefault(status, []).append(name)
        print("MUTANT %s [%s] %s n=%d" % (name, group, status, len(detail)), flush=True)
        for line in detail[:12]:
            print("    %s" % line)
        for line in panics[:4]:
            print("    %s" % line[:300])
    for status, names in sorted(tally.items()):
        print("TOTAL %s %d: %s" % (status, len(names), " ".join(names)))


if __name__ == "__main__":
    main()
