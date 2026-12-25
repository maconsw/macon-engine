"""Bộ đột biến WP-LAYER b4 (mục 10 của `changes/WP-LAYER.md`), giữ trong repo để người duyệt đối chiếu mã đột biến.

Mỗi đột biến: thay đúng một đoạn mã (phải xuất hiện đúng một lần), chạy test lớp b4 (`offscreen::layer_tests`) với
`MACON_REQUIRE_GPU=1`, ghi test đỏ, trả tệp về nguyên trạng. Đột biến
có cờ `compile` (thêm trường mà không xếp loại ở hạch toán khi phát lại) bị bắt khi bản dựng lỗi E0027 (pattern thiếu
trường) mà vị trí của chẩn đoán (dòng `--> <đường dẫn>:<dòng>:<cột>` của rustc) nằm trong chính tệp bị đột biến; E0027
ở tệp khác (không do đột biến) là COMPILE_ERROR. Dòng cuối:
`MUT_SUMMARY killed=<n>/<tổng> ...`; mã thoát 0 CHỈ khi mọi đột biến được chọn đều bị bắt (đột biến INVALID,
COMPILE_ERROR, SURVIVED hay TIMEOUT đều làm mã thoát là 1), baseline đỏ hay quá giờ cũng là 1.

Giới hạn thời gian: mỗi lần chạy cargo (biên dịch + test) tối đa `MUT_TIMEOUT_S` giây (biến môi trường, mặc định 1800).
Quá giờ: cả nhóm tiến trình (cargo, rustc, test) bị giết; đột biến tính là TIMEOUT, KHÔNG phải bị bắt (không biết treo
do đột biến hay do máy bận: người chạy phải xem lại), baseline quá giờ là `baseline_failed`.

CHỈ POSIX (layerb4-fix9, Codex layerb4-r9 mục 4): bộ kit chỉ chạy trên home1 theo quy tắc dự án. Mỗi lần chạy cargo có
nhóm tiến trình riêng (`start_new_session=True`); quá giờ thì `os.killpg` giết cả nhóm, kể cả cháu còn giữ pipe sau khi
cha đã thoát, rồi kiểm nhóm đã hết. Windows không có nhóm tiến trình như vậy (`taskkill /T` theo cây PID cha, mất dấu
cháu khi cha thoát trước), nên script từ chối chạy ở đó với thông báo rõ thay vì chạy với cách dọn kém hơn.

Script GHI VÀO cây được chỉ định (rồi trả lại): chỉ chạy trên một bản sao dùng một lần (vd. bản sao của remote-check
trên home1), không chạy trên worktree đang làm việc.

Dùng: python mut_b4.py <gốc repo> [M1,M2,...]
  <gốc repo>: thư mục chứa `Cargo.toml` của workspace (bản sao); cargo chạy ở đó.
  danh sách mã (tuỳ chọn): chỉ chạy các đột biến này.
Test cú pháp, điểm vá, mã thoát và timeout (kể cả cháu giữ pipe khi cha đã thoát; chỉ POSIX):
`python -m unittest discover -s changes/WP-LAYER -p "test_*.py"` (từ gốc repo).
"""
import collections
import os
import re
import signal
import subprocess
import sys
import time

SRC = "crates/macon-engine/src/"
LAYER = SRC + "gpu/draw/layer.rs"
BOUNDS = SRC + "gpu/layer_bounds.rs"
DRAW = SRC + "gpu/draw.rs"
TEXT = SRC + "gpu/text_render.rs"
PAINT = SRC + "gpu/paint.rs"
PATH = SRC + "gpu/path.rs"
TEXT_SYSTEM = SRC + "text/mod.rs"
RESOURCE = SRC + "resource/mod.rs"
BATCH = SRC + "gpu/batch.rs"
PROFILE = SRC + "profile.rs"
COMPOSE = SRC + "gpu/compose.rs"
DECIDE = SRC + "gpu/layer_decide.rs"
CLIP_PIPELINES = SRC + "gpu/clip/pipelines.rs"
LAYER_WGSL = SRC + "gpu/layer.wgsl"
FILTER_WGSL = SRC + "gpu/filter.wgsl"

# (mã, mô tả, tệp, đoạn cũ, đoạn mới[, kỳ vọng]). Kỳ vọng "compile" = phải bị bắt lúc biên dịch (E0027); "test:<tên>" =
# chỉ tính là bị bắt khi chính test đó đỏ. Đột biến nhiều chỗ: tệp, đoạn cũ, đoạn mới là ba tuple cùng độ dài.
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
     """build.note_ink(ink);
                        self.record_leaf""",
     """let _ = ink;
                        self.record_leaf"""),
    ("M12", "PL-25: lùi sau dựng đếm lại lá (không trả hạch toán về bản chụp trước lần dựng đầu)", LAYER,
     """        let before = replay.map(|mark| self.begin_replay(mark, build.text_system.as_deref_mut()));
        #[cfg(test)]
        let squeeze = hooks::squeeze(replay.is_some());""",
     """        let before = None;
        let _ = replay;
        #[cfg(test)]
        let squeeze = hooks::squeeze(replay.is_some());"""),
    ("M13", "Viewport trong lớp bị bỏ mà không đếm", DRAW,
     """                self.layer_counts.nested_skipped += 1;
                self.record_leaf(build, || None);
                continue;""",
     """                self.record_leaf(build, || None);
                continue;"""),
    ("M14", "PL-37: bỏ lần kiểm trước (i)", LAYER,
     "if let Some(v) = v\n            && let Err(cause) = self.layer_room(build, layer, v, Check::Pre)",
     "if let Some(v) = v.filter(|_| false)\n            && let Err(cause) = self.layer_room(build, layer, v, Check::Pre)"),
    ("M15", "Không trừ gốc ở instance bóng", DRAW,
     """(18, 19)] {
                instance[x] -= gx;""",
     """(18, 19)] {
                instance[x] -= 0.0 * gx;"""),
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
        #[cfg(test)]
        let reserved = reserved + hooks::squeeze(replay.is_some());""",
     """        let before = None;
        let _ = replay;
        #[cfg(test)]
        let reserved = reserved + hooks::squeeze(replay.is_some());"""),
    ("M19", "r1-2: chẩn đoán của lần phát lại bị ghi đè bằng giá trị trước nó", LAYER,
     "        let ink = inner.and_then(|inner| self.leaves_into_parent(build, layer, inner, factor));\n",
     """        let kept = replay.map(|_| self.acct.diagnostics);
        let ink = inner.and_then(|inner| self.leaves_into_parent(build, layer, inner, factor));
        if let Some(d) = kept {
            self.acct.diagnostics = d;
        }
"""),
    ("M20", "r1-3: cull sau dựng (L6) không hoàn trả stop của khung", LAYER,
     """                self.refund_frame_stops(&mark);
                self.layer_counts.culled += 1;""",
     """                self.layer_counts.culled += 1;"""),
    ("M21", "r1-1: lần lùi gradient của lần dựng bị bỏ rò vào bộ đếm cộng dồn (nhóm PaintState.fallbacks)", PAINT,
     """        self.frame_stops = frame_stops;
        self.fallbacks = fallbacks;""",
     """        self.frame_stops = frame_stops;
        let _ = fallbacks;"""),
    # Codex layerb4-r2 (fix2): cơ chế chụp/khôi phục tổng quát (`gpu/context/replay.rs`).
    ("M22", "r2-1: nhóm PathCache không khôi phục (dấu tập khoá, đỉnh, chỉ số, hoãn cộng lại)", PATH,
     """        self.counters = counters;
        self.keys = keys;
        before""",
     """        let _ = (counters, keys);
        before"""),
    ("M23", "r2-1: lượt tra cache path của lần phát lại cộng lại (không thaw hits/misses/screens)", PATH,
     "        self.counters.end_replay(before);",
     "        let _ = before;"),
    ("M24", "r2-2: layout_cache_hits của lần phát lại cộng lại", TEXT_SYSTEM,
     "        self.layout_cache_hits = layout_cache_hits;",
     "        let _ = layout_cache_hits;"),
    ("M25", "r2-2: nhóm TextStats (glyph thiếu, dự phòng) không khôi phục", TEXT_SYSTEM,
     """        self.stats.glyphs_missing = glyphs_missing;
        self.stats.glyphs_fallback = glyphs_fallback;""",
     """        let _ = (glyphs_missing, glyphs_fallback);"""),
    ("M26", "nhóm Accounting (chẩn đoán) không khôi phục", RESOURCE,
     "        self.diagnostics = diagnostics;",
     "        let _ = diagnostics;"),
    ("M27", "nhóm FrameWork: primitives không khôi phục", PROFILE,
     "        *primitives = mark.primitives;",
     "        let _ = primitives;"),
    ("M28", "thêm trường vào LayerCounters mà không xếp loại ở hạch toán khi phát lại", LAYER,
     """    pub(crate) reused: u32,
""",
     """    pub(crate) reused: u32,
    /// Trường thử của đột biến.
    pub(crate) mutant_extra: u32,
""", "compile"),
    ("M29", "thêm trường vào PathCounters mà không xếp loại (khôi phục hay không cộng)", PATH,
     """    pub(crate) indices: u64,
    /// Số lần sàng lọc""",
     """    pub(crate) indices: u64,
    pub(crate) mutant_extra: u64,
    /// Số lần sàng lọc""", "compile"),
    ("M30", "lượt biên dàn cả chuỗi chữ, không cắt theo ngân sách (Codex r3)", BOUNDS,
     "let Some(extent) = system.layout_extent(source, &text.style, &text.spans, scale) else {",
     "let _ = source;\n    let Some(extent) = system.layout_extent(&text.text, &text.style, &text.spans, scale) else {"),
    ("M31", "bộ vẽ lớp truyền chỗ không giới hạn cho chữ của lượt biên (Codex r3)", LAYER,
     """            let room = (
                self.acct.budget.max_gpu_bytes,
                self.acct.budget.max_cpu_bytes,
            );""",
     "            let room = (u64::MAX, u64::MAX);"),
    # Codex layerb4-r4 (fix4): một quy tắc lồng cho lượt biên và đường vẽ; cờ chữ của chuỗi bị cắt.
    ("M32", "r4-1: lượt biên cộng lại biên của nội dung lồng mà đường vẽ bỏ", BOUNDS,
     """        if !nesting.draws(primitive) {
            continue;
        }""",
     """        let _ = nesting;"""),
    # fix7: `Nesting::Full` chỉ có ở `cfg(test)`, mà lệnh test nay dựng cả lib không test (phụ thuộc của
    # `--test budget`), nên M33 vá quy tắc một tầng thành "vẽ lồng" (cùng nghĩa với `DRAW_NESTING = Full`).
    ("M33", "r4-1: quy tắc lồng của bộ vẽ thành đầy đủ (b4 vẽ lồng)", BOUNDS,
     "                Self::OneLevel => false,",
     "                Self::OneLevel => true,"),
    ("M34", "r4-3: cờ chữ chỉ theo glyph của phần đầu được dàn (chuỗi bị cắt, phần đầu không glyph)", BOUNDS,
     "    Some((estimate, has_text))",
     "    let _ = has_text;\n    let glyphs = !system.layout_spans(source, &text.style, "
     "&crate::text::spans_for_draw(source, &text.spans), scale).is_empty();\n    Some((estimate, glyphs))"),
    # Codex layerb4-r5 (fix5): chuỗi không rỗng là chữ cho cull L3.
    ("M37", "r5-1: cờ chữ theo glyph hoặc cắt (như fix4): chuỗi không glyph vừa hạn, vượt chỗ còn lại", BOUNDS,
     "    Some((estimate, has_text))",
     "    let _ = has_text;\n    let glyphs = !system.layout_spans(source, &text.style, "
     "&crate::text::spans_for_draw(source, &text.spans), scale).is_empty();\n"
     "    Some((estimate, glyphs || source.len() < text.text.len()))"),
    # Codex layerb4-r6 (fix6): cache glyph chạm trần khi phát lại; L3 đếm nội dung lồng. fix8 (r8 mục 1) thiết kế lại
    # cache glyph khi phát lại: lần phát lại lùi cache glyph (mục chèn sau lúc chụp sang `stale`) và bộ xếp atlas về bản
    # chụp, nên mọi quyết định của nó là của đường `main` từ trạng thái lúc chụp; `replay_entries` (fix7) bỏ. M38, M39,
    # M41, M43 viết lại theo mã mới (cùng lớp lỗi), M44–M47 thêm.
    ("M38", "r6-1/r8-1: lần phát lại không lùi cache glyph (cổng và trần tính từ trạng thái lần dựng bị bỏ để lại)", TEXT,
     "            let kept = cached.order < *entries;",
     "            let kept = cached.order < *entries || cached.order >= *entries;"),
    ("M39", "r8-1: mốc lùi lệch một mục (như `max(order + 1)`: giữ mục đầu tiên lần dựng bị bỏ chèn)", TEXT,
     "            let kept = cached.order < *entries;",
     "            let kept = cached.order <= *entries;"),
    ("M40", "r6-2: lớp cull ở L3 không đếm nội dung lồng", LAYER,
     "self.layer_counts.nested_skipped +=\n                            nested_skipped(",
     "let _ =\n                            nested_skipped("),
    # Codex layerb4-r7 (fix7).
    ("M41", "r7-1: cổng cache đầy đòi thêm cờ atlas_full (đổi đường không lớp, như fix6)", TEXT,
     "        if self.slots.len() >= MAX_CACHE_ENTRIES {\n            self.atlas_full = true;\n            self.texts_skipped",
     "        if self.atlas_full && self.slots.len() >= MAX_CACHE_ENTRIES {\n            self.atlas_full = true;\n"
     "            self.texts_skipped"),
    ("M42", "r7-2: tính biên nội dung trước khi cull L2 (dàn chữ của lớp ngoài vùng vẽ)", LAYER,
     "        if opacity != OpacityClass::Zero && facts.geometry().skd.is_some() {",
     "        if opacity != OpacityClass::Zero {"),
    ("M43", "r7-5: lần phát lại bỏ qua cache glyph (tải lại glyph)", TEXT,
     "        if let Some(&cached) = self.slots.get(&key) {",
     "        if let Some(&cached) = self.slots.get(&key).filter(|_| self.stale.is_empty()) {"),
    # Codex layerb4-r8 (fix8).
    ("M44", "r8-1: bộ xếp atlas không lùi về bản chụp (glyph được cấp chỗ mới)", TEXT,
     "        self.packer = packer.clone();",
     "        let _ = packer;"),
    ("M45", "r8-1: glyph cũ còn sau lần phát lại (`stale` không xoá ở end_replay)", TEXT,
     "        self.stale.clear();",
     "        let _ = &self.stale;"),
    ("M46", "r8-1: ghi sai khối: glyph cũ lấy theo khoá khác (ảnh và chỗ của glyph khác)", TEXT,
     "            self.stale.remove(&key)",
     "            self.stale.keys().next().copied().and_then(|other| self.stale.remove(&other))"),
    ("M47", "r8-1: lần phát lại bỏ cả khối chữ khi chạm trần tính cả glyph cũ của lần bị bỏ", TEXT,
     "        if self.slots.len() >= MAX_CACHE_ENTRIES {\n            self.atlas_full = true;\n            self.texts_skipped",
     "        if self.slots.len() + self.stale.len() >= MAX_CACHE_ENTRIES {\n            self.atlas_full = true;\n"
     "            self.texts_skipped"),
    # Codex layerb4-r9 (fix9): phát lại glyph màu (`layer_replay_color_glyphs_match_single_build`).
    ("M48", "r9-3: bộ xếp atlas màu không lùi về bản chụp (glyph màu được cấp chỗ mới, tải lại)", TEXT,
     "            atlas.packer = color_packer\n                .clone()\n"
     "                .unwrap_or_else(|| ShelfPacker::new(COLOR_ATLAS_SIZE));",
     "            let _ = (&atlas.packer, color_packer);"),
    ("M49", "r9-3: atlas màu tạo sau lúc chụp: bộ xếp màu không về rỗng (giữ chỗ của lần dựng bị bỏ)", TEXT,
     "                .unwrap_or_else(|| ShelfPacker::new(COLOR_ATLAS_SIZE));",
     "                .unwrap_or_else(|| atlas.packer.clone());"),
    # n1fix (N-1): hình đặc trong nội dung lớp có đường riêng (`add_layer_leaf`).
    ("M50", "n1fix: hình đặc trong nội dung lớp đi đường ngoài lớp (không gốc, hệ số, scissor)", DRAW,
     "} else if in_layer {\n                        self.add_layer_leaf",
     "} else if in_layer && build.physical.0 == 0 {\n                        self.add_layer_leaf"),
    ("M51", "n1fix: mực của hình đặc trong nội dung lớp không ghi", DRAW,
     """        let quad = self.add_layer_rect(build, rect, clip);
        build.note_ink(quad.and_then(|q| layer::leaf_ink(q, clip)));""",
     """        let quad = self.add_layer_rect(build, rect, clip);"""),
    ("M63", "n1-s0: gradient lùi về `fill` và hình đặc trong target lớp không dời theo gốc", DRAW,
     "        build.place_written_rect(at);",
     "        let _ = at;"),
    ("M64", "n1-s0: scissor của hình trong target lớp ở toạ độ khung", DRAW,
     "self.add_rect_shape(build, rect, build.local(clip))",
     "self.add_rect_shape(build, rect, clip)"),
    # layer-n1 (gộp WP-IMG): ảnh trong nội dung lớp.
    ("M52", "layer-n1: quad ảnh không dời theo gốc target", DRAW,
     "for (x, y) in [(0, 1), (2, 3)] {",
     "for (x, y) in [(0, 1), (2, 3)].into_iter().skip(2) {"),
    ("M53", "layer-n1: ảnh bỏ hệ số lùi", DRAW,
     "instance[12] *= build.alpha;",
     "instance[12] *= 1.0;"),
    ("M54", "layer-n1: mực của ảnh trong nội dung lớp không ghi", DRAW,
     """        let ink = Some(quad.visible());
        build.note_ink(ink);""",
     """        let ink = Some(quad.visible());"""),
    ("M55", "layer-n1: scissor của lượt ảnh ở toạ độ khung", DRAW,
     """        let local = build.local(clip);
        build.plan.push_image(source, local);""",
     """        build.plan.push_image(source, clip);"""),
    ("M56", "layer-n1: ảnh trong nội dung lớp không báo texture cho damage", DRAW,
     "if ink.is_none() || !self.attempt_level.counts() {",
     "if ink.is_none() || build.in_layer || !self.attempt_level.counts() {"),
    # layer-b4r (gộp WP-CLIP): clip bo góc trong và ngoài lớp.
    ("M57", "layer-b4r: bản ghi clip bo góc trong target của lớp không dời theo gốc", LAYER,
     "content.clips = ClipRecords::at(content.origin);",
     "content.clips = ClipRecords::at((0, 0));"),
    ("M58", "layer-b4r: lá trong target của lớp bỏ clip bo góc của nội dung", DRAW,
     "        ClipState { scissor, ..clip }",
     "        ClipState::scissor_only(scissor)"),
    ("M60", "layer-b4r: lượt ghép của lớp bỏ clip bo góc tổ tiên", LAYER,
     "        build.plan.push(kind, 1, scissor);",
     "        build.plan.push(kind, 1, ClipState::scissor_only(scissor.scissor));"),
    ("M59", "layer-b4r: nội dung làm phẳng hay lùi bỏ clip bo góc tổ tiên", LAYER,
     "self.add_list(build, layer.content(), inner);",
     "self.add_list(build, layer.content(), ClipState::scissor_only(inner.scissor));"),
    ("M61", "layer-n2: mọi lớp vẽ từ đầu buffer chung thay vì từ phần của nó", BATCH,
     "Some(span) => buffer.slice(span.clone()),",
     "Some(span) => buffer.slice(0..span.end),"),
    ("M62", "layer-n2: lớp không dùng buffer chung, mỗi lớp tạo buffer riêng", DRAW,
     "let drawn = |i: usize| children[i].kind == NodeKind::Layer && !skipped[i];",
     "let drawn = |i: usize| children[i].kind == NodeKind::Viewport && !skipped[i];"),
    # b5: lớp có hình (`offscreen::layer_tests::shape_tests`).
    ("M65", "b5: shader ghép bỏ mặt nạ", LAYER_WGSL,
     "let mask = shape_mask(in.position.xy, in.shape, in.params.x);",
     "let mask = 1.0;"),
    ("M66", "b5: mặt nạ nới nửa pixel", FILTER_WGSL,
     "return clamp(0.5 - shape_distance(",
     "return clamp(1.0 - shape_distance("),
    ("M67", "b5: mặt nạ bỏ bán kính góc", COMPOSE,
     "            radius: px.r,",
     "            radius: 0.0 * px.r,"),
    ("M68", "b5: mặt nạ theo target `T_L` thay hình", LAYER,
     "(BatchKind::MaskedLayer, rect, [radius, tint, 0.0, 0.0])",
     "{ let _ = rect; (BatchKind::MaskedLayer, quad, [radius, tint, 0.0, 0.0]) }"),
    ("M69", "b5: mặt nạ chỉ nhân alpha, màu giữ nguyên", LAYER_WGSL,
     "return in.params.y * mask * texel;",
     "return in.params.y * vec4(texel.rgb, mask * texel.a);"),
    ("M70", "b5: mặt nạ nhân hai lần", LAYER_WGSL,
     "return in.params.y * mask * texel;",
     "return in.params.y * mask * mask * texel;"),
    ("M71", "b5: opacity không vào lượt ghép có mặt nạ", LAYER,
     "[radius, tint, 0.0, 0.0]",
     "[radius, 1.0, 0.0, 0.0]"),
    ("M72", "b5: hai lượt ghép có mặt nạ liền nhau gộp làm một", BATCH,
     "            BatchKind::Viewport | BatchKind::MaskedLayer => {\n",
     "            BatchKind::MaskedLayer => &mut self.viewports,\n            BatchKind::Viewport => {\n"),
    ("M73", "b5: lùi và làm phẳng không cắt theo hộp bao của hình", LAYER,
     "            .and_then(|s| k.intersect(s))",
     "            .map(|_| k)"),
    ("M74", "PL-24: mực có hiệu lực bỏ hộp hình", DECIDE,
     "ink.and_then(|i| self.geometry().skd.and_then(|skd| i.intersect(skd)))",
     "ink"),
    ("M75", "b5: dưới clip bo góc, lớp có hình ghép bằng blit trần", CLIP_PIPELINES,
     'Some(quad(shared.viewport, "layer mask", LAYER_WGSL))',
     'Some(quad(shared.viewport, "layer mask", include_str!("../blit.wgsl")))'),
    ("M76", "b5: texel nội dung lệch một pixel", LAYER_WGSL,
     "vec2<i32>(in.position.xy - in.origin)",
     "vec2<i32>(in.position.xy - in.origin) + vec2(1, 0)"),
    ("M77", "b5: gốc của đích không trừ ở hình", COMPOSE,
     "rect: [px.x - origin.0 as f32, px.y - origin.1 as f32, px.w, px.h],",
     "rect: { let _ = origin; [px.x, px.y, px.w, px.h] },"),
    ("M78", "b5: rect trùng lưới cũng dùng pipeline mặt nạ", LAYER,
     "            (LayerShapeBox::Other(_), Some(shape)) => {",
     "            (LayerShapeBox::Other(_) | LayerShapeBox::GridRect(_), Some(shape)) => {"),
    # b5b: hai đột biến phải do chính `layer_content_larger_than_shape` bắt.
    ("M79", "PL-40: hình học của lớp bỏ `∩ S` (`V`, `V'` và mực)", DECIDE,
     "reached.and_then(|r| self.shape.pixel_box().and_then(|s| r.intersect(s)))",
     "reached.and_then(|r| self.shape.pixel_box().map(|_| r))",
     "test:layer_content_larger_than_shape"),
]


def merged(*ids):
    """`(tệp, đoạn cũ, đoạn mới)` dạng tuple của nhiều đột biến, để áp cùng lúc."""
    return tuple(zip(*(next(m[2:5] for m in MUTATIONS if m[0] == mid) for mid in ids)))


# M74 riêng không thấy được ở ảnh vì scissor của nội dung đã giao `S`; M73 bỏ đúng scissor đó.
MUTATIONS.append(("M80", "M73 + M74: cả scissor nội dung lẫn mực có hiệu lực bỏ hộp hình", *merged("M73", "M74"),
                  "test:layer_content_larger_than_shape"))


def patches(path, old, new):
    """Các chỗ vá `(tệp, cũ, mới)` của một đột biến: một chỗ (chuỗi) hay nhiều chỗ (tuple cùng độ dài)."""
    return [(path, old, new)] if isinstance(path, str) else list(zip(path, old, new))


# Test lớp b4 và b5 (M35, M36 của fix4 bỏ cùng bộ chạy tiến trình con ở fix5; mã không dùng lại), test đơn vị của b5
# (tham số mặt nạ, tạo pipeline lười, gộp lượt, bảng quyết định: M74 không thấy được ở ảnh), và test tích hợp `glyph_cache_cap_without_layers_matches_main` (I-L1 ở trần cache
# glyph, fix7; tên lọc không khớp test nào của `--lib`).
# `--no-fail-fast`: binary lib đỏ không chặn binary `budget` (mọi test đỏ đều được ghi).
TEST = ["cargo", "test", "-p", "macon-engine", "--lib", "--test", "budget", "--locked", "--no-fail-fast", "--",
        "offscreen::layer_tests", "glyph_cache_cap_without_layers", "shape_mask_of_a_layer_shape",
        "only_shaped_layers_create_the_mask_pipeline", "viewports_are_never_merged_into_one_batch",
        "layer_decision_table_exhaustive"]

# Giây tối đa cho MỘT lần chạy cargo (biên dịch + test).
TIMEOUT_S = float(os.environ.get("MUT_TIMEOUT_S", "1800"))

# Giây tối đa đọc nốt stdout/stderr sau khi giết cây tiến trình: tiến trình cháu thoát khỏi cây (hay không giết được)
# mà còn giữ pipe thì bỏ phần còn lại thay vì chờ mãi.
DRAIN_S = 30.0

Run = collections.namedtuple("Run", "code failed compile_error out timed_out")

# Hệ điều hành có nhóm tiến trình POSIX (`start_new_session`, `os.killpg`); khác thì script từ chối chạy.
POSIX = os.name == "posix"

NOT_POSIX = ("mut_b4.py chỉ chạy trên POSIX (home1, quy tắc dự án): cần nhóm tiến trình riêng và os.killpg để thu hồi "
             "cả cháu còn giữ pipe khi quá giờ; Windows không được hỗ trợ.")


def require_posix():
    """Từ chối chạy ngoài POSIX (`SystemExit` với thông báo rõ)."""
    if not POSIX:
        raise SystemExit(NOT_POSIX)


def kill_group(p):
    """SIGKILL cho cả nhóm tiến trình của `p` (cargo, rustc, binary test). `p` chạy với `start_new_session=True` nên
    PGID = PID của nó; nhóm còn tồn tại cả khi `p` đã thoát mà cháu còn sống (cháu giữ pipe). Không ném lỗi khi nhóm
    đã hết."""
    try:
        os.killpg(p.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass


def group_gone(pgid, wait_s):
    """Chờ tối đa `wait_s` giây tới khi nhóm `pgid` không còn tiến trình nào (`killpg(pgid, 0)` báo ESRCH); trả nhóm đã
    hết chưa. Cha của nhóm phải được `wait` trước (zombie của nó vẫn thuộc nhóm); cháu bị giết do init hay subreaper
    thu hồi."""
    deadline = time.monotonic() + wait_s
    while True:
        try:
            os.killpg(pgid, 0)
        except ProcessLookupError:
            return True
        except PermissionError:
            pass
        if time.monotonic() >= deadline:
            return False
        time.sleep(0.05)


def run(cmd=None, timeout=None):
    """Chạy `cmd` (mặc định `TEST`) với `MACON_REQUIRE_GPU=1`, tối đa `timeout` giây (mặc định `TIMEOUT_S`), trong
    nhóm tiến trình riêng. Chỉ POSIX (`require_posix`).

    Quá giờ: giết cả nhóm (`kill_group`), đọc nốt đầu ra tối đa `DRAIN_S` giây (pipe còn bị giữ thì bỏ phần còn lại),
    thu hồi `p`, kiểm nhóm đã hết (`group_gone`, tối đa `DRAIN_S` giây; còn thì ghi chú vào đầu ra) và trả
    `timed_out=True`; không bao giờ chờ quá `timeout + 3 · DRAIN_S`.
    """
    require_posix()
    cmd = TEST if cmd is None else cmd
    timeout = TIMEOUT_S if timeout is None else timeout
    # Biên dịch tăng dần giữa các đột biến (remote-check đặt CARGO_INCREMENTAL=0 cho cổng).
    env = dict(os.environ, MACON_REQUIRE_GPU="1", CARGO_INCREMENTAL="1")
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8",
                         errors="replace", env=env, start_new_session=True)
    try:
        stdout, stderr = p.communicate(timeout=timeout)
        timed_out = False
    except subprocess.TimeoutExpired:
        kill_group(p)
        try:
            stdout, stderr = p.communicate(timeout=DRAIN_S)
        except subprocess.TimeoutExpired:
            stdout, stderr = "", f"(pipe còn bị giữ {DRAIN_S:g} s sau khi giết nhóm tiến trình; bỏ phần còn lại)"
            p.stdout.close()
            p.stderr.close()
        try:
            p.wait(timeout=DRAIN_S)
        except subprocess.TimeoutExpired:
            pass
        if not group_gone(p.pid, DRAIN_S):
            stderr = (stderr or "") + f"\n(nhóm tiến trình {p.pid} còn tiến trình sau {DRAIN_S:g} s)"
        timed_out = True
    out = (stdout or "") + (stderr or "")
    failed = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", out, re.M)))
    compile_error = "error[" in out or "could not compile" in out
    return Run(p.returncode, failed, compile_error, out, timed_out)


LOCATION = re.compile(r"^\s*--> (.+?):(\d+):(\d+)\s*$")


def e0027_sites(out):
    """Vị trí `(đường dẫn, dòng)` của mọi lỗi E0027 trong đầu ra của rustc (dòng `-->` đầu tiên sau tiêu đề lỗi, trước
    chẩn đoán kế tiếp). Đường dẫn chuẩn hoá: `/` thay `\\`, bỏ `./` đầu."""
    sites = []
    lines = out.splitlines()
    for i, line in enumerate(lines):
        if not line.startswith("error[E0027]"):
            continue
        for follow in lines[i + 1:]:
            if follow.startswith(("error", "warning")):
                break
            m = LOCATION.match(follow)
            if m:
                path = m.group(1).replace("\\", "/")
                sites.append((path[2:] if path.startswith("./") else path, int(m.group(2))))
                break
    return sites


def classify(run_result, expect=None, path=None):
    """Trạng thái của một đột biến từ kết quả chạy: KILLED, SURVIVED, COMPILE_ERROR hay TIMEOUT.

    `expect="compile"`: chỉ KILLED khi bản dựng có lỗi E0027 (pattern thiếu trường) ĐẶT Ở tệp bị đột biến `path`
    (`e0027_sites`); E0027 chỉ ở tệp khác, hay lỗi biên dịch khác, là COMPILE_ERROR. `expect="test:<tên>"`: chỉ KILLED khi
    test đó đỏ; test khác đỏ mà nó xanh là SURVIVED.
    """
    if run_result.timed_out:
        return "TIMEOUT"
    if expect == "compile":
        if run_result.compile_error and any(site == path for site, _ in e0027_sites(run_result.out)):
            return "KILLED"
        return "COMPILE_ERROR" if run_result.compile_error else "SURVIVED"
    if run_result.compile_error:
        return "COMPILE_ERROR"
    if run_result.code != 0 and run_result.failed:
        if expect and expect.startswith("test:"):
            name = expect.removeprefix("test:")
            return "KILLED" if any(f.split("::")[-1] == name for f in run_result.failed) else "SURVIVED"
        return "KILLED"
    return "SURVIVED"


def selected(only):
    """Đột biến được chọn: mọi đột biến, hoặc các mã trong `only` (mã lạ ⇒ lỗi)."""
    if not only:
        return MUTATIONS
    known = {m[0] for m in MUTATIONS}
    unknown = sorted(set(only) - known)
    if unknown:
        raise SystemExit(f"mã đột biến lạ: {unknown}")
    return [m for m in MUTATIONS if m[0] in only]


def main(argv, runner=None):
    """Chạy bộ đột biến; trả mã thoát (0 chỉ khi mọi đột biến được chọn bị bắt). `runner`: thay `run` (self-test)."""
    runner = run if runner is None else runner
    if not POSIX:
        print(NOT_POSIX, file=sys.stderr)
        return 2
    if len(argv) not in (1, 2):
        print(__doc__)
        return 2
    os.chdir(argv[0])
    mutations = selected(argv[1].split(",") if len(argv) == 2 else [])
    base = runner()
    print(f"BASELINE exit={base.code} failed={base.failed} compile_error={base.compile_error} "
          f"timed_out={base.timed_out}", flush=True)
    for line in base.out.splitlines():
        if line.startswith("test result") or "SKIPPED" in line or line.startswith("MEASURED"):
            print("  " + line, flush=True)
    if base.code != 0 or base.timed_out:
        print(base.out[-6000:])
        print("MUT_SUMMARY baseline_failed")
        return 1
    counts = collections.Counter()
    for mid, desc, path, old, new, *rest in mutations:
        expect = rest[0] if rest else None
        original, mutated, counted = {}, {}, []
        for file, before, after in patches(path, old, new):
            if file not in original:
                with open(file, encoding="utf-8", newline="") as f:
                    original[file] = mutated[file] = f.read()
            counted.append(mutated[file].count(before))
            mutated[file] = mutated[file].replace(before, after)
        if any(n != 1 for n in counted):
            counts["INVALID"] += 1
            print(f"{mid} INVALID: đoạn mã xuất hiện {counted} lần ({desc})", flush=True)
            continue
        try:
            for file, text in mutated.items():
                with open(file, "w", encoding="utf-8", newline="") as f:
                    f.write(text)
            result = runner()
        finally:
            for file, text in original.items():
                with open(file, "w", encoding="utf-8", newline="") as f:
                    f.write(text)
        status = classify(result, expect, path)
        counts[status] += 1
        if status == "KILLED" and expect == "compile":
            sites = [f"{p}:{n}" for p, n in e0027_sites(result.out) if p == path][:3]
            print(f"{mid} KILLED ({desc}) by compile E0027 at {sites}", flush=True)
        elif status == "KILLED":
            short = [f.split("::")[-1] for f in result.failed]
            print(f"{mid} KILLED ({desc}) by {short}", flush=True)
        elif status == "COMPILE_ERROR":
            errs = [line for line in result.out.splitlines() if line.startswith("error")][:5]
            print(f"{mid} COMPILE_ERROR ({desc}) {errs}", flush=True)
        elif status == "TIMEOUT":
            print(f"{mid} TIMEOUT ({desc}) sau {TIMEOUT_S:g} s", flush=True)
        else:
            print(f"{mid} SURVIVED ({desc}) exit={result.code} expect={expect} failed={result.failed}", flush=True)
    killed = counts["KILLED"]
    others = " ".join(f"{k.lower()}={counts[k]}" for k in ("SURVIVED", "COMPILE_ERROR", "INVALID", "TIMEOUT"))
    print(f"MUT_SUMMARY killed={killed}/{len(mutations)} {others}")
    return 0 if killed == len(mutations) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
