#!/usr/bin/env python3
"""Sinh `docs/CODEMAP.md` và `docs/CODEMAP.json` (bản đồ module của macon-engine) từ mã nguồn; `--check` xác nhận cả hai
tệp TRÊN ĐĨA khớp mã (dùng checkout sạch khi cần xác nhận hai tệp trong commit).

Hai tệp sinh cùng lúc từ CÙNG một mô hình dữ liệu (`build_model`): JSON là mô hình đó (khoá sắp xếp, LF), Markdown là
bản đọc cho người. Nguồn: CHỈ cây module của `crates/macon-engine/src` (theo `mod x;` từ `lib.rs`, kể cả tệp nạp bằng
`#[path]`), các tệp `.wgsl` dưới `src/` và `crates/macon-engine/tests/*.rs`. Không đọc `target/`, artefact build hay mã
của dependency ngoài. Không bịa mô tả: "trách nhiệm" là đoạn đầu của `//!` ở tệp gốc của module, cộng danh sách liền
sau nếu đoạn đầu kết thúc bằng `:` (`doc_summary`); thiếu thì ghi "(chưa có tài liệu module)".

Phần viết tay duy nhất là hai bảng nhóm chức năng: `MODULE_GROUPS` (mục lục theo nhóm; module ngoài bảng vào nhóm
"Chưa xếp nhóm", test `RealTree` đỏ) và `FILE_GROUPS` (tệp của module lớn, hiện là `gpu`; tệp chưa xếp nhóm, khoá
thừa hay khoá nêu ở hai nhóm thì bộ sinh dừng với `GroupError`, thoát 1 cả khi `--check`). Markdown có liên kết tương
đối tới dòng mã (`[L12](../crates/macon-engine/src/x.rs#L12)`, tính từ thư mục của tệp ra; không có đường tương đối,
vd. khác ổ đĩa trên Windows, thì dừng với `RelativeLinkError`, thoát 2) cho mục API, và mục "Shader (WGSL)": mỗi tệp
`.wgsl`, điểm vào `@vertex`/`@fragment`/`@compute` (bỏ qua comment, kể cả comment khối lồng nhau; comment khối không
đóng thì dừng với `ShaderError`, thoát 1), và mọi `include_str!` trỏ tới nó kèm `fn`/`const` bao quanh.

Bộ quét văn bản Rust nằm ở `tools/rust_scan.py`, dùng chung với `tools/check_boundaries.py`. Với mỗi module cấp cao:
  - tệp: `foo.rs` + mọi tệp dưới thư mục `foo/` (có hay không có `foo/mod.rs`), hoặc `foo/mod.rs` + thư mục, hoặc
    `mod foo { }` nội tuyến ở `lib.rs` (tệp gốc là `lib.rs`, API/phương thức/test chỉ lấy từ thân khối); mỗi
    tệp có nhãn `production` | `test-only` (khai báo trong phạm vi `cfg(test)`, kể cả tệp con, hoặc `#![cfg(test)]`
    ở đầu tệp; phạm vi theo bảng ở đầu `tools/rust_scan.py`) | `experimental` (`#[doc(hidden)]` trên khai báo, hoặc
    `//! Trạng thái: experimental` ở đầu tệp); tệp nạp ở nhiều module có mặt ở từng module, nhãn theo ngữ cảnh nạp;
  - API: mục `pub` cấp tệp gốc (module nội bộ: mọi `pub(..)`) kèm tệp:dòng và nhãn; lá `pub use` tính là mục;
  - phương thức: khối `impl Type` (chỉ phương thức hiển thị như trên) và `impl Trait for Type` (mọi `fn`) cấp tệp,
    tách riêng, kèm tệp:dòng, trong các tệp không test-only của module;
  - phụ thuộc / được dùng bởi: `rust_scan.module_edges` chế độ thường (không tính mã test). `check_boundaries.py`
    dùng cùng bộ quét nhưng ở chế độ bảo thủ (`conservative=True`): thêm module theo vị trí tệp và tên viết sau
    `crate::`, nên đồ thị của cổng kiến trúc có thể có thêm cạnh không có ở đây;
  - test: số `#[test]` trong mọi tệp của module (`tests.unit`; khoá gốc `src_tests` đếm mỗi tệp dưới `src/` đúng một
    lần, gồm `lib.rs`), và test tích hợp `tests/*.rs` ghép theo TÊN (`x.rs`, `x_*.rs`, lấy
    module có tên dài nhất khớp) hoặc theo IMPORT (`macon_engine::x`, hoặc tên re-export ở lib.rs).

Nhãn `planned` KHÔNG được dùng: mã chưa có quy ước TODO/ADR liên kết rõ để suy ra.

Giới hạn (quét văn bản, không phải parser Rust; xem thêm `tools/rust_scan.py`): mục/đường dẫn do macro sinh không
thấy (trừ `$crate::x` viết sẵn); `use crate::x::*` tính là cạnh tới `x`; `impl` lồng trong hàm hay `mod { }` không
được liệt kê, trừ `impl` trực tiếp trong thân module nội tuyến cấp cao `mod m { }` ở `lib.rs` (thân khối là tệp gốc
của module đó); không xét hiển thị của KIỂU khi liệt kê phương thức; test ghép theo import chỉ cho biết có dùng.

Đầu ra tất định: sắp xếp ổn định, LF, không dấu thời gian, không đường dẫn máy (đường dẫn tương đối thư mục crate).

Dùng:  python tools/generate_codemap.py [--root .] [--out docs/CODEMAP.md]       # ghi .md và .json cùng tên
       python tools/generate_codemap.py --check                                  # so cả hai tệp trên đĩa với bản sinh lại
Thoát 0 nếu ghi xong / khớp, 1 nếu --check lệch hoặc bảng `FILE_GROUPS` lệch cây mã (cả khi ghi), 2 nếu không chạy được (thiếu src, thiếu tệp khi --check, `--out`
trùng đường dẫn JSON, vd. `--out map.json`: kiểm trước khi đọc hay ghi; đích là thư mục hay không ghi được, xem
`write_pair`). Ghi cặp là nguyên tử theo TỪNG tệp (tệp tạm + `os.replace`), KHÔNG nguyên tử giữa hai tệp: lỗi ghi
được khôi phục cố gắng hết sức; tiến trình bị dừng giữa hai lần thay có thể để cặp lệch, khi đó chạy lại
`python tools/generate_codemap.py`, và `--check` phát hiện cặp lệch. Không có khoá bao cả cặp: hai lượt ghi đồng thời
vào cùng đích có thể để cặp lệch (Markdown của lượt này, JSON của lượt kia); chạy một lượt tại một thời điểm.
"""
import argparse
import difflib
import json
import os
import posixpath
import re
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_boundaries as cb  # noqa: E402
import rust_scan as rs  # noqa: E402

CRATE_DIR = Path("crates") / cb.ENGINE
DEFAULT_OUT = Path("docs") / "CODEMAP.md"
SCHEMA_VERSION = 1
NO_DOC = "(chưa có tài liệu module)"
KIND_ORDER = ("struct", "enum", "union", "trait", "type", "fn", "const", "static", "mod", "use")
CLASSES = (rs.CLASS_PRODUCTION, rs.CLASS_TEST, rs.CLASS_EXPERIMENTAL)
VISIBILITY = ("pub", "private", "undeclared")
VIS_LABEL = {"pub": "`pub mod`", "private": "`mod` (nội bộ)", "undeclared": "không khai báo ở lib.rs"}
MAX_DIFF_LINES = 60
MAX_NAMED_LINES = 30

_TEST_ATTR = re.compile(r"^[ \t]*#\[test\]", re.M)

doc_block = rs.doc_block


def _read(path):
    return rs.read_source(path)


def first_paragraph(lines):
    para = []
    for line in lines:
        if not line:
            if para:
                break
            continue
        para.append(line)
    return " ".join(para)


_LIST_ITEM = re.compile(r"^(?:[-*]|\d+[.)])\s+")


def _paragraphs(lines):
    paras, cur = [], []
    for line in lines:
        if line:
            cur.append(line)
        elif cur:
            paras.append(cur)
            cur = []
    if cur:
        paras.append(cur)
    return paras


def doc_summary(lines):
    """`(đoạn đầu, mục danh sách)` của khối `//!`. Quy ước: đoạn đầu kết thúc bằng `:` và đoạn KẾ TIẾP mở đầu bằng
    mục danh sách (`- `, `* `, `1. `) thì danh sách đó thuộc mô tả (vd. "chia theo trách nhiệm:" rồi danh sách); mỗi
    mục là một dòng bắt đầu bằng dấu mục cộng các dòng tiếp nối (bỏ dấu mục, nối bằng dấu cách). Ngược lại danh sách
    rỗng: đoạn hai trở đi không vào CODEMAP."""
    paras = _paragraphs(lines)
    if not paras:
        return "", []
    first = " ".join(paras[0])
    if not first.endswith(":") or len(paras) < 2 or not _LIST_ITEM.match(paras[1][0]):
        return first, []
    items = []
    for line in paras[1]:
        m = _LIST_ITEM.match(line)
        if m:
            items.append(line[m.end():])
        else:
            items[-1] += " " + line
    return first, items


# ------------------------------------------------------------------------------------------------- nhóm chức năng

# Mục lục theo nhóm chức năng (thứ tự đọc: từ ứng dụng xuống GPU). Module không có trong bảng vào nhóm UNGROUPED;
# test `RealTree` giữ bảng khớp cây thật (không module chưa xếp, không tên thừa).
MODULE_GROUPS = (
    ("Ứng dụng, vòng lặp và nền tảng", ("runtime", "platform", "headless", "time")),
    ("Mô tả cảnh (dữ liệu thuần, theo dp)", ("display_list", "geometry", "graphics", "text", "text_index")),
    ("Vẽ (GPU, offscreen, damage phía CPU)", ("gpu", "offscreen", "damage")),
    ("Tài nguyên, bộ nhớ và chẩn đoán", ("resource", "memory", "profile", "error")),
)
UNGROUPED = "Chưa xếp nhóm"

# Nhóm chức năng của tệp trong một module: khoá là tên module con trực tiếp (`src/gpu/plan.rs`, `src/gpu/plan/*`
# -> `plan`) hoặc đường dẫn đầy đủ tương đối thư mục crate (tệp nạp bằng `#[path]` ngoài thư mục module). Tệp gốc
# module không xếp nhóm. Module có trong bảng mà có tệp chưa xếp nhóm, hay bảng nêu khoá không khớp tệp nào, thì
# bộ sinh dừng (`GroupError`, thoát 1, cả khi `--check`): sửa bảng cùng lúc với thêm/bỏ tệp.
FILE_GROUPS = {
    "gpu": (
        ("Ngữ cảnh thiết bị, khoá vòng đời, error scope", ("context", "backend", "lock", "scope")),
        ("Bề mặt cửa sổ và kết quả khung", ("surface", "service", "recovery", "release", "frame", "unpremultiply")),
        ("Dựng một khung: instance, lượt vẽ, clip, kích thước đích", ("draw", "batch", "instance", "image", "clip", "target")),
        ("Kế hoạch khung (`FramePlan`)", ("plan",)),
        ("Pipeline", ("pipeline", "pipeline_tests")),
        ("Gradient và bóng", ("paint", "shadow")),
        ("Path", ("path",)),
        ("Nhóm tứ giác và camera 2D", ("quads",)),
        ("Cảnh 3D (chỉ biên dịch trong test tới khi mở API)", ("meshes", "scene3d")),
        ("Chữ (atlas glyph)", ("text_render", "glyph_images")),
        ("Pool target và MSAA", (
            "targets", "samples", "format_tests", "window_msaa_tests", "msaa_probe_tests",
            "tests/common/scissor_probe.rs",
        )),
        ("Render target bền vững `R`, vẽ một phần và phép nhận chỗ", ("retained", "partial", "scene_output", "window_scene_tests", "admit")),
        ("Lớp (WP-LAYER, thuần CPU, chưa nối vào bộ vẽ)", (
            "effect_budget", "layer_bounds", "layer_decide", "layer_plan_tests", "retry",
        )),
        ("Hiệu ứng (WP-BLUR: biên bóng của hình đã nối vào bộ vẽ; blur trên lớp thuần CPU, chờ tích hợp)", (
            "backdrop_pass", "backdrop_plan", "blur_plan", "compose", "effect_bounds", "effect_draw", "effect_passes", "effect_plan",
            "srgb_probe_tests",
        )),
        ("Texture của ứng dụng, lấy lại byte giữa các kho", ("textures", "reclaim")),
        ("Đo thời gian GPU", ("timer", "frame_timer")),
        ("Mô hình và phép đo chỉ cho test", ("damage_tests", "frame_fault", "growth_tests", "limits_probe", "pool_harness", "submit_index_tests", "window_fault_tests", "window_recovery_tests", "window_texture_tests", "service_tests")),
    ),
}


class GroupError(ValueError):
    """Bảng `FILE_GROUPS` lệch cây mã (tệp chưa xếp nhóm, khoá thừa hoặc khoá trùng giữa hai nhóm)."""


def _group_key(path, module_dir):
    """Khoá nhóm của tệp `path` (tương đối thư mục crate): tên module con trực tiếp dưới `module_dir`, hoặc None."""
    prefix = module_dir + "/"
    if not path.startswith(prefix):
        return None
    head = path[len(prefix):].split("/", 1)[0]
    return head[:-3] if head.endswith(".rs") else head


def file_groups(module, files, root):
    """`[{title, files}]` của module theo `FILE_GROUPS` (rỗng nếu module không có bảng). Ném `GroupError` nếu có tệp
    (khác tệp gốc `root`) không thuộc nhóm nào, khoá của bảng không khớp tệp nào, hoặc một khoá nêu ở hai nhóm."""
    table = FILE_GROUPS.get(module)
    if not table:
        return []
    module_dir = root.rsplit("/", 1)[0] if root.endswith("/mod.rs") else root[:-3]
    owner = {}
    for title, keys in table:
        for k in keys:
            if k in owner:
                raise GroupError(
                    f"bảng FILE_GROUPS[{module!r}] của tools/generate_codemap.py nêu khoá {k!r} ở hai nhóm "
                    f"({owner[k]!r} và {title!r}). Mỗi khoá thuộc đúng một nhóm: sửa bảng rồi chạy lại "
                    "`python tools/generate_codemap.py`."
                )
            owner[k] = title
    out = {title: [] for title, _ in table}
    used, stray = set(), []
    for path in files:
        if path == root:
            continue
        key = path if path in owner else _group_key(path, module_dir)
        if key in owner:
            out[owner[key]].append(path)
            used.add(key)
        else:
            stray.append(path)
    stale = sorted(set(owner) - used)
    if stray or stale:
        parts = []
        if stray:
            parts.append("tệp chưa xếp nhóm: " + ", ".join(stray))
        if stale:
            parts.append("khoá không khớp tệp nào: " + ", ".join(stale))
        raise GroupError(
            f"bảng FILE_GROUPS[{module!r}] của tools/generate_codemap.py lệch mã ({'; '.join(parts)}). "
            "Sửa bảng rồi chạy lại `python tools/generate_codemap.py`."
        )
    return [{"title": title, "files": sorted(out[title])} for title, _ in table]


def module_groups(names):
    """`[{title, modules}]` theo `MODULE_GROUPS` (chỉ module có trong cây; nhóm rỗng bị bỏ), module chưa xếp vào nhóm
    cuối `UNGROUPED`."""
    present, seen, out = set(names), set(), []
    for title, members in MODULE_GROUPS:
        mods = [m for m in members if m in present]
        seen |= set(mods)
        if mods:
            out.append({"title": title, "modules": mods})
    rest = sorted(present - seen)
    if rest:
        out.append({"title": UNGROUPED, "modules": rest})
    return out


# ------------------------------------------------------------------------------------------------------------ shader

_INCLUDE_STR = re.compile(r"\binclude_str\s*!\s*\(\s*")
_STR_LIT = re.compile(r'"((?:[^"\\]|\\.)*)"')
_WGSL_ENTRY = re.compile(r"@(vertex|fragment|compute)\b[^;{]*?\bfn\s+([A-Za-z_]\w*)", re.S)
_FN_NAME = re.compile(r"\bfn\s+([A-Za-z_]\w*)")
_CONST_NAME = re.compile(r"(?<![\w$#])(?:const|static)\s+([A-Za-z_]\w*)\s*:")
_IMPL_HEAD = re.compile(r"(?<![\w$#])impl\b(?:\s*<[^{]*?>)?\s+(?:[^{]*?\bfor\s+)?([A-Za-z_]\w*)")


class ShaderError(ValueError):
    """Tệp WGSL không quét được (comment khối `/*` không đóng)."""


def _blank_wgsl_comments(text):
    """`text` với mọi comment WGSL thay bằng khoảng trắng, giữ `\\n` (vị trí và số dòng không đổi): `//` tới hết dòng;
    `/* */` LỒNG NHAU như đặc tả WGSL (đếm độ sâu; trong comment khối `//` không có nghĩa, trong comment dòng `/*`
    không có nghĩa). WGSL không có chuỗi ký tự nên không cần bỏ chuỗi. Comment khối không đóng: `ShaderError` (nêu
    dòng mở), vòng quét luôn dừng vì mỗi bước tiến ít nhất một ký tự."""
    out, i, n = [], 0, len(text)
    depth, opened = 0, 0
    while i < n:
        pair = text[i:i + 2]
        if depth == 0 and pair == "//":
            end = text.find("\n", i)
            end = n if end < 0 else end
            out.append(" " * (end - i))
            i = end
        elif pair == "/*":
            if depth == 0:
                opened = i
            depth += 1
            out.append("  ")
            i += 2
        elif depth and pair == "*/":
            depth -= 1
            out.append("  ")
            i += 2
        else:
            c = text[i]
            out.append(c if depth == 0 or c == "\n" else " ")
            i += 1
    if depth:
        line = text.count("\n", 0, opened) + 1
        raise ShaderError(f"comment khối `/*` mở ở dòng {line} không đóng (còn {depth} tầng mở ở cuối tệp)")
    return "".join(out)


def wgsl_entry_points(text):
    """Điểm vào của một tệp WGSL: `[{stage, name, line}]` (hàm ngay sau `@vertex`/`@fragment`/`@compute`, bỏ qua
    comment, kể cả comment khối lồng nhau; dòng là dòng của `fn`). Comment khối không đóng: `ShaderError`."""
    code = _blank_wgsl_comments(text)
    out = []
    for m in _WGSL_ENTRY.finditer(code):
        fn_pos = m.start(2)
        out.append({"stage": m.group(1), "name": m.group(2), "line": code.count("\n", 0, fn_pos) + 1})
    return out


def wgsl_doc(text):
    """Đoạn đầu của khối chú thích `//` đầu tệp WGSL (rỗng nếu tệp không mở đầu bằng chú thích)."""
    lines = []
    for line in text.split("\n"):
        s = line.strip()
        if not s.startswith("//"):
            break
        lines.append(s[2:].strip())
    return first_paragraph(lines)


def _head_before(masked, k):
    """Đoạn văn bản ngay trước vị trí `k`, từ sau dấu `;`, `{` hoặc `}` gần nhất (đầu của mục/câu chứa `k`)."""
    b = max(masked.rfind(c, 0, k) for c in ";{}")
    return masked[b + 1:k]


def _enclosing_item(masked, pos):
    """Tên mục bao quanh vị trí `pos` của văn bản đã `mask`: hằng `const`/`static` chứa trực tiếp `pos`, hoặc `fn`
    trong cùng nhất theo khối `{ }` bao quanh, thêm `Type::` nếu `fn` nằm trong `impl Type`. Rỗng nếu không thấy
    (vd. khối cấp tệp không phải `fn`)."""
    opens, depth = [], 0
    for i in range(pos - 1, -1, -1):
        c = masked[i]
        if c == "}":
            depth += 1
        elif c == "{":
            if depth:
                depth -= 1
            else:
                opens.append(i)
    m = _CONST_NAME.search(_head_before(masked, pos))
    if m:
        return m.group(1)
    name = ""
    for o in opens:
        head = _head_before(masked, o)
        if not name:
            m = _FN_NAME.search(head)
            if m:
                name = m.group(1)
            continue
        im = _IMPL_HEAD.search(head)
        if im:
            return f"{im.group(1)}::{name}"
    return name


def shader_model(crate, crate_dir):
    """`[{path, doc, entry_points, used_by}]` cho mọi tệp `.wgsl` dưới `src/` (sắp theo đường dẫn). `used_by`: mọi
    `include_str!("...")` (ngoài comment) trong tệp `.rs` của cây module trỏ tới tệp, đường dẫn tính từ thư mục tệp
    `.rs`; kèm module cấp cao, mục bao quanh và nhãn (`test-only` nếu tệp test-only hoặc nằm trong phạm vi
    `cfg(test)`)."""
    src = crate_dir / "src"
    shaders = {}
    for p in sorted(src.rglob("*.wgsl")):
        rel = _crate_rel(p, crate_dir)
        text = _read(p)
        try:
            entry_points = wgsl_entry_points(text)
        except ShaderError as e:
            raise ShaderError(f"{rel}: {e}") from None
        shaders[rel] = {"path": rel, "doc": wgsl_doc(text), "entry_points": entry_points, "used_by": []}
    for rel_src, f in sorted(crate.files.items()):
        masked = f.masked
        for m in _INCLUDE_STR.finditer(masked):
            lit = _STR_LIT.match(f.text, m.end())
            if not lit:
                continue
            target = _crate_rel(Path(f.path).parent / lit.group(1), crate_dir)
            if target not in shaders:
                continue
            test = f.test_only or f.in_test(m.start())
            shaders[target]["used_by"].append({
                "path": _crate_rel(f.path, crate_dir), "line": masked.count("\n", 0, m.start()) + 1,
                "module": f.module or "", "item": _enclosing_item(masked, m.start()),
                "class": rs.CLASS_TEST if test else rs.CLASS_PRODUCTION,
            })
    for s in shaders.values():
        s["used_by"].sort(key=lambda u: (u["class"] != rs.CLASS_PRODUCTION, u["path"], u["line"]))
    return list(shaders.values())


def _crate_rel(path, crate_dir):
    return os.path.relpath(os.path.normpath(str(path)), os.path.normpath(str(crate_dir))).replace(os.sep, "/")


def _shown(vis, module_vis):
    """Mục/phương thức hiển thị ở API của module: module `pub mod` chỉ `pub`; module nội bộ mọi `pub(..)`."""
    return vis == "pub" if module_vis == "pub" else vis.startswith("pub")


def _integration_heads(masked, modules, reexports):
    """Module được một tệp `tests/*.rs` nhắc tới qua `macon_engine::x` (kể cả nhóm, bí danh `use macon_engine as m`)."""
    paths = rs.paths_in(masked)
    roots = {"macon_engine"}
    roots |= {p.alias for p in paths if p.in_use and p.segments == ["macon_engine"] and p.alias}
    out = set()
    for p in paths:
        if p.segments[0] in roots and len(p.segments) > 1:
            head = p.segments[1]
            if head in modules:
                out.add(head)
            elif head in reexports:
                out.add(reexports[head])
    return out


def _impls(text, masked, test_only, experimental, rel, module_vis):
    """Khối `impl` cấp tệp của một tệp (hoặc thân `mod m { }` nội tuyến) theo schema `methods[]`."""
    out = []
    for im in rs.scan_file_items(text, test_only, experimental, masked=masked)[1]:
        methods = im.methods if im.trait else [m for m in im.methods if _shown(m.vis, module_vis)]
        if not methods and not im.trait:
            continue
        out.append({
            "impl": "trait" if im.trait else "inherent", "type": im.self_type, "trait": im.trait,
            "path": rel, "line": im.line, "class": im.cls,
            "methods": [{"name": m.name, "line": m.line, "class": m.cls, "vis": m.vis} for m in methods],
        })
    return out


def build_model(root):
    """Mô hình dữ liệu (dict, đúng schema `docs/CODEMAP.json`) từ cây tại `root` (thư mục chứa `crates/`)."""
    crate_dir = Path(root) / CRATE_DIR
    src = crate_dir / "src"
    if not (src / "lib.rs").is_file():
        raise FileNotFoundError(f"không thấy {CRATE_DIR.as_posix()}/src/lib.rs dưới {root}")
    crate = rs.Crate(src)
    deps = {name: set() for name in crate.modules}
    used = {name: set() for name in crate.modules}
    for a, b in rs.module_edges(crate):
        deps[a].add(b)
        used[b].add(a)
    reexported = {name: set() for name in crate.modules}
    for leaf, name in crate.lib_pub_reexports.items():
        reexported[name].add(leaf)

    # test tích hợp: chỉ tests/*.rs ở cấp ngoài cùng (không vào tests/common, tests/fonts, tests/golden)
    integration = {name: [] for name in crate.modules}
    unmatched = []
    tests_dir = crate_dir / "tests"
    for t in sorted(tests_dir.glob("*.rs"), key=lambda p: p.name) if tests_dir.is_dir() else ():
        masked = rs.mask(_read(t))
        n = len(_TEST_ATTR.findall(masked))
        by_name = next((m for m in sorted(crate.modules, key=lambda x: (-len(x), x)) if t.stem == m or t.stem.startswith(m + "_")), None)
        imported = _integration_heads(masked, crate.modules, crate.lib_pub_reexports)
        rel = f"tests/{t.name}"
        if by_name:
            integration[by_name].append({"file": rel, "tests": n, "match": "name"})
        for name in sorted(imported - {by_name}):
            integration[name].append({"file": rel, "tests": n, "match": "import"})
        if not by_name and not imported:
            unmatched.append({"file": rel, "tests": n})

    modules, missing = [], []
    for name in sorted(crate.modules):
        mod = crate.modules[name]
        files, unit, impls = [], 0, []
        if mod.inline is not None:  # `mod m { .. }` trong lib.rs: tệp gốc là lib.rs, chỉ tính thân khối
            cls = rs.CLASS_TEST if mod.test_only else rs.CLASS_EXPERIMENTAL if mod.experimental else rs.CLASS_PRODUCTION
            doc, items = doc_summary(doc_block(mod.text))
            files.append({"path": _crate_rel(mod.root, crate_dir), "class": cls, "doc": doc, "doc_items": items, "declared": True})
            unit += len(_TEST_ATTR.findall(mod.masked))
            if not mod.test_only:
                impls += _impls(mod.text, mod.masked, mod.test_only, mod.experimental, _crate_rel(mod.root, crate_dir), mod.visibility)
        for f in mod.files:  # tệp nạp ở nhiều module có mặt ở từng module, nhãn theo ngữ cảnh nạp của module đó
            rel = _crate_rel(f.path, crate_dir)
            lines = doc_block(f.text)
            cls = f.class_in(name)
            doc, items = doc_summary(lines)
            files.append({"path": rel, "class": cls, "doc": doc, "doc_items": items, "declared": f.declared})
            unit += len(_TEST_ATTR.findall(f.masked))
            if rel.startswith("src/") and f.name != "tests.rs" and not lines:
                missing.append(rel)
            if cls == rs.CLASS_TEST:
                continue
            impls += _impls(f.text, f.masked, False, cls == rs.CLASS_EXPERIMENTAL, rel, mod.visibility)
        root_rel = _crate_rel(mod.root, crate_dir)
        items, _ = rs.scan_file_items(mod.text, mod.test_only, mod.experimental, masked=mod.masked)
        api = [
            {"kind": it.kind, "name": it.name, "path": root_rel, "line": it.line, "class": it.cls, "vis": it.vis}
            for it in items if _shown(it.vis, mod.visibility)
        ]
        api.sort(key=lambda a: (KIND_ORDER.index(a["kind"]), a["name"], a["line"]))
        impls.sort(key=lambda m: (m["impl"] != "inherent", m["path"], m["line"]))
        doc, doc_items = doc_summary(doc_block(mod.text))
        modules.append({
            "name": name,
            "visibility": mod.visibility,
            "doc": doc,
            "doc_items": doc_items,
            "root": root_rel,
            "files": files,
            "file_groups": file_groups(name, [f["path"] for f in files], root_rel),
            "api": api,
            "methods": impls,
            "reexported_at_crate_root": sorted(reexported[name]),
            "depends_on": sorted(deps[name]),
            "used_by": sorted(used[name]),
            "tests": {"unit": unit, "integration": sorted(integration[name], key=lambda t: (t["match"] != "name", t["file"]))},
        })
    return {
        "schema_version": SCHEMA_VERSION,
        "crate": cb.ENGINE,
        "doc": first_paragraph(doc_block(crate.lib.text)) if crate.lib else "",
        "modules": modules,
        "missing_docs": sorted(set(missing)),
        "module_groups": module_groups(m["name"] for m in modules),
        "shaders": shader_model(crate, crate_dir),
        "unmatched_integration_tests": unmatched,
        # tổng theo TỆP: mỗi tệp dưới `src/` một lần (gồm `lib.rs` với test ở gốc và trong `mod m { }` nội tuyến, tệp
        # mồ côi); không cộng `tests.unit` vì module nội tuyến chung tệp `lib.rs` và tệp nạp ở nhiều module
        "src_tests": sum(len(_TEST_ATTR.findall(f.masked)) for rel, f in crate.files.items() if not rel.startswith("../")),
    }


# ------------------------------------------------------------------------------------------------------------- schema

_STR, _INT, _LIST, _DICT, _BOOL = str, int, list, dict, bool
_SCHEMA = {
    "root": {
        "schema_version": _INT, "crate": _STR, "doc": _STR, "modules": _LIST, "missing_docs": _LIST,
        "module_groups": _LIST, "shaders": _LIST, "unmatched_integration_tests": _LIST, "src_tests": _INT,
    },
    "module": {
        "name": _STR, "visibility": _STR, "doc": _STR, "doc_items": _LIST, "root": _STR, "files": _LIST,
        "file_groups": _LIST, "api": _LIST, "methods": _LIST, "reexported_at_crate_root": _LIST, "depends_on": _LIST,
        "used_by": _LIST, "tests": _DICT,
    },
    "file": {"path": _STR, "class": _STR, "doc": _STR, "doc_items": _LIST, "declared": _BOOL},
    "file_group": {"title": _STR, "files": _LIST},
    "module_group": {"title": _STR, "modules": _LIST},
    "shader": {"path": _STR, "doc": _STR, "entry_points": _LIST, "used_by": _LIST},
    "entry_point": {"stage": _STR, "name": _STR, "line": _INT},
    "shader_use": {"path": _STR, "line": _INT, "module": _STR, "item": _STR, "class": _STR},
    "api": {"kind": _STR, "name": _STR, "path": _STR, "line": _INT, "class": _STR, "vis": _STR},
    "impl": {"impl": _STR, "type": _STR, "trait": (_STR, type(None)), "path": _STR, "line": _INT, "class": _STR, "methods": _LIST},
    "method": {"name": _STR, "line": _INT, "class": _STR, "vis": _STR},
    "tests": {"unit": _INT, "integration": _LIST},
    "integration": {"file": _STR, "tests": _INT, "match": _STR},
    "unmatched": {"file": _STR, "tests": _INT},
}
_ENUMS = {
    ("module", "visibility"): VISIBILITY, ("impl", "impl"): ("inherent", "trait"), ("integration", "match"): ("name", "import"),
    ("entry_point", "stage"): ("vertex", "fragment", "compute"),
}


def _str_list(obj, key, where, errors):
    if not all(isinstance(s, str) for s in _items(obj, key)):
        errors.append(f"{where}.{key}: phải là danh sách chuỗi")


def _check_obj(obj, kind, where, errors):
    if not isinstance(obj, dict):
        errors.append(f"{where}: phải là object")
        return False
    spec = _SCHEMA[kind]
    for key in sorted(set(spec) - set(obj)):
        errors.append(f"{where}: thiếu khoá `{key}`")
    for key in sorted(set(obj) - set(spec)):
        errors.append(f"{where}: khoá lạ `{key}`")
    for key, typ in spec.items():
        if key not in obj:
            continue
        v = obj[key]
        types = typ if isinstance(typ, tuple) else (typ,)
        if not isinstance(v, types) or (isinstance(v, bool) and bool not in types):
            errors.append(f"{where}.{key}: sai kiểu ({type(v).__name__})")
        elif key == "class" and v not in CLASSES:
            errors.append(f"{where}.class: giá trị lạ `{v}`")
        elif (kind, key) in _ENUMS and v not in _ENUMS[(kind, key)]:
            errors.append(f"{where}.{key}: giá trị lạ `{v}`")
    return True


def _items(obj, key):
    """`obj[key]` nếu là danh sách, ngược lại rỗng: chỉ duyệt trường đã đúng kiểu (sai kiểu đã ghi lỗi ở `_check_obj`)."""
    v = obj.get(key)
    return v if isinstance(v, list) else []


def schema_errors(data):
    """Danh sách lỗi schema của `docs/CODEMAP.json` (rỗng nếu đúng): khoá bắt buộc, không khoá lạ, kiểu, giá trị liệt kê.
    Không ném ngoại lệ với dữ liệu sai kiểu: trường lồng sai kiểu được ghi lỗi và không duyệt tiếp."""
    errors = []
    if not _check_obj(data, "root", "$", errors):
        return errors
    if data.get("schema_version") != SCHEMA_VERSION:
        errors.append(f"$.schema_version: cần {SCHEMA_VERSION}")
    for i, s in enumerate(_items(data, "missing_docs")):
        if not isinstance(s, str):
            errors.append(f"$.missing_docs[{i}]: phải là chuỗi")
    for i, u in enumerate(_items(data, "unmatched_integration_tests")):
        _check_obj(u, "unmatched", f"$.unmatched_integration_tests[{i}]", errors)
    for i, g in enumerate(_items(data, "module_groups")):
        if _check_obj(g, "module_group", f"$.module_groups[{i}]", errors):
            _str_list(g, "modules", f"$.module_groups[{i}]", errors)
    for i, s in enumerate(_items(data, "shaders")):
        where = f"$.shaders[{i}]"
        if not _check_obj(s, "shader", where, errors):
            continue
        for j, e in enumerate(_items(s, "entry_points")):
            _check_obj(e, "entry_point", f"{where}.entry_points[{j}]", errors)
        for j, u in enumerate(_items(s, "used_by")):
            _check_obj(u, "shader_use", f"{where}.used_by[{j}]", errors)
    for i, mod in enumerate(_items(data, "modules")):
        where = f"$.modules[{i}]"
        if not _check_obj(mod, "module", where, errors):
            continue
        for key in ("reexported_at_crate_root", "depends_on", "used_by", "doc_items"):
            _str_list(mod, key, where, errors)
        for j, g in enumerate(_items(mod, "file_groups")):
            if _check_obj(g, "file_group", f"{where}.file_groups[{j}]", errors):
                _str_list(g, "files", f"{where}.file_groups[{j}]", errors)
        for j, f in enumerate(_items(mod, "files")):
            if _check_obj(f, "file", f"{where}.files[{j}]", errors):
                _str_list(f, "doc_items", f"{where}.files[{j}]", errors)
        for j, a in enumerate(_items(mod, "api")):
            _check_obj(a, "api", f"{where}.api[{j}]", errors)
        for j, im in enumerate(_items(mod, "methods")):
            if _check_obj(im, "impl", f"{where}.methods[{j}]", errors):
                for k, m in enumerate(_items(im, "methods")):
                    _check_obj(m, "method", f"{where}.methods[{j}].methods[{k}]", errors)
        tests = mod.get("tests")
        if isinstance(tests, dict) and _check_obj(tests, "tests", f"{where}.tests", errors):
            for j, t in enumerate(_items(tests, "integration")):
                _check_obj(t, "integration", f"{where}.tests.integration[{j}]", errors)
    return errors


# ------------------------------------------------------------------------------------------------------------- render

HEADER = """Nguồn: cây module của `crates/macon-engine/src` (theo `mod x;` từ `lib.rs`: `foo.rs` cùng thư mục `foo/`, `foo/mod.rs`, tệp nạp bằng `#[path]`) và `crates/macon-engine/tests/*.rs`; không gồm `target/` hay dependency ngoài. Đường dẫn tương đối thư mục crate.

Cách đọc:

- Nhãn: tệp, mục hay phương thức không ghi nhãn là `production`; `test-only` là phạm vi của `cfg(test)`: mục sau `#[cfg(test)]`, thân khối có `#![cfg(test)]` ở đầu khối, cả tệp khi `#![cfg(test)]` ở đầu tệp, và mọi tệp con của module khai báo trong các phạm vi đó; tệp nạp ở nhiều module có mặt ở từng module, nhãn theo ngữ cảnh nạp của module đó; `experimental` là `#[doc(hidden)]` hoặc dòng `//! Trạng thái: experimental` đầu tệp. Không có nhãn `planned` (mã chưa có quy ước TODO/ADR liên kết để suy ra).
- Trách nhiệm: đoạn đầu của `//!` ở tệp gốc; nếu đoạn đầu kết thúc bằng `:` và đoạn kế là danh sách thì danh sách đó đi kèm (cùng quy ước cho mô tả tệp).
- Tệp: theo đường dẫn; module có bảng nhóm (`FILE_GROUPS` trong `tools/generate_codemap.py`, hiện là `gpu`) liệt kê tệp theo nhóm chức năng, bảng lệch cây mã thì bộ sinh dừng.
- API: mục `pub` cấp tệp gốc của module (module nội bộ: mọi `pub(..)`) và lá `pub use`, kèm dòng là liên kết tương đối tới dòng mã (dạng `[L12](<tệp>#L12)`, mở được trên GitHub).
- Phương thức: `impl Type` liệt kê phương thức hiển thị như API; `impl Trait for Type` liệt kê mọi `fn`. Chỉ khối `impl` cấp tệp trong tệp không phải test-only (với module nội tuyến `mod m { }` ở `lib.rs`: khối `impl` trực tiếp trong thân khối).
- Phụ thuộc: cạnh `a -> b` khi mã không phải test của `a` nhắc tới `b` qua `crate::b` (cả trong biểu thức), nhóm `use crate::{..}`, `super::`/`self::`, bí danh `use .. as x`, tên re-export ở `lib.rs`, `$crate::b`, `pub use`. `tools/check_boundaries.py` dùng chung bộ quét này nhưng ở chế độ bảo thủ (thêm module theo vị trí tệp và tên viết sau `crate::`), nên đồ thị của cổng kiến trúc có thể có thêm cạnh không có ở đây.
- Test đơn vị: số `#[test]` trong mọi tệp của module (kể cả test-only); test tích hợp ghép theo tên tệp hoặc theo import `macon_engine::x`.

Giới hạn (quét văn bản, không phải parser Rust): mục và đường dẫn do macro sinh không thấy (trừ `$crate::x` viết sẵn); `use crate::x::*` tính là cạnh tới `x`; bí danh có hiệu lực cả tệp; `cfg` khác `#[cfg(test)]` không được đánh giá; `impl` lồng trong hàm hay `mod { }` không được liệt kê, trừ `impl` trực tiếp trong thân module nội tuyến cấp cao `mod m { }` ở `lib.rs`; không xét hiển thị của kiểu khi liệt kê phương thức; test ghép theo import chỉ cho biết có dùng, không phải bao phủ; ghi: nguyên tử theo từng tệp, không nguyên tử giữa hai tệp và không có khoá, hai lượt ghi đồng thời vào cùng đích có thể để cặp lệch: chạy một lượt tại một thời điểm; `--check` phát hiện lệch (so hai tệp trên đĩa, không so commit)."""

SCHEMA_DOC = """Sinh cùng lúc và từ cùng mô hình dữ liệu với tệp này; khoá sắp xếp, LF, không dấu thời gian. `schema_version` 1:

- gốc: `schema_version` (int), `crate`, `doc` (str), `modules` (list), `missing_docs` (list str), `module_groups` (list `{title, modules (list str)}`: mục lục theo nhóm chức năng, nhóm cuối `Chưa xếp nhóm` nếu có module ngoài bảng), `shaders` (list, xem dưới), `unmatched_integration_tests` (list `{file, tests}`), `src_tests` (int: số `#[test]` trong mọi tệp `.rs` dưới `src/`, mỗi tệp một lần, gồm `lib.rs`; khác tổng `tests.unit` của các module, vốn đếm theo thân khối và theo từng module nạp tệp).
- `modules[]`: `name`, `visibility` (`pub` | `private` | `undeclared`), `doc` (đoạn đầu `//!` của tệp gốc, rỗng nếu thiếu), `doc_items` (list str: danh sách liền sau đoạn đầu khi đoạn đầu kết thúc bằng `:`, ngược lại rỗng), `root` (tệp gốc), `files[]` `{path, class, doc, doc_items, declared}`, `file_groups[]` `{title, files (list str)}` (rỗng nếu module không có bảng nhóm; không gồm tệp gốc), `api[]` `{kind, name, path, line, class, vis}`, `methods[]` `{impl (inherent | trait), type, trait (str | null), path, line, class, methods[] {name, line, class, vis}}`, `reexported_at_crate_root` (list str), `depends_on`, `used_by` (list str), `tests` `{unit (int), integration[] {file, tests, match (name | import)}}`.
- `shaders[]`: `path` (tệp `.wgsl` dưới `src/`), `doc` (đoạn đầu chú thích `//` đầu tệp), `entry_points[]` `{stage (vertex | fragment | compute), name, line}`, `used_by[]` `{path, line, module, item, class}` (mỗi `include_str!` trỏ tới tệp; `item`: `fn`/`const` bao quanh, kèm `Type::` trong `impl`, rỗng nếu không thấy).
- `class`: `production` | `test-only` | `experimental`. Bỏ hay đổi kiểu một khoá thì tăng `schema_version`; thêm khoá thì không (người đọc bỏ qua khoá không biết)."""


MISSING_DOCS_SCOPE = (
    "Tệp được kiểm: mọi tệp của các module dưới `src/`. Ngoại lệ (không kiểm): tệp tên `tests.rs` (test đơn vị; "
    "`//!` là quy ước, không bị lint ép, xem CLAUDE.md) và tệp ngoài `src/` nạp bằng `#[path]`."
)


def _label(cls):
    return "" if cls == rs.CLASS_PRODUCTION else f" ({cls})"


DEFAULT_REPO_PREFIX = ".."  # từ `docs/` (nơi có CODEMAP.md) về gốc repo
SHADER_ANCHOR = "shader-wgsl"


class Links:
    """Liên kết tương đối từ thư mục của tệp Markdown: `repo_prefix` là đường dẫn từ đó về gốc repo."""

    def __init__(self, repo_prefix=DEFAULT_REPO_PREFIX):
        self.prefix = repo_prefix

    def repo(self, rel):
        return posixpath.join(self.prefix, rel) if self.prefix not in ("", ".") else rel

    def code(self, crate_rel, line=None):
        target = self.repo(posixpath.join(CRATE_DIR.as_posix(), crate_rel))
        return f"{target}#L{line}" if line else target


def _items_md(w, items, indent):
    for item in items:
        w(f"{indent}- {item}")


def render_md(model, links=None):
    links = links or Links()
    out = []
    w = out.append
    w(f"# CODEMAP: {model['crate']}")
    w("")
    w(
        "<!-- Sinh tự động bởi `tools/generate_codemap.py` cùng `docs/CODEMAP.json`: KHÔNG sửa tay. Sinh lại: "
        "`python tools/generate_codemap.py`; CI chạy `--check` và đỏ nếu một trong hai tệp lệch mã. -->"
    )
    w("")
    if model["doc"]:
        w(model["doc"])
        w("")
    w(
        f"Tổng quan kiến trúc (viết tay: các tầng, hành trình một khung, vòng đời tài nguyên, ranh giới, trạng thái "
        f"tính năng): [`docs/ARCHITECTURE.md`]({links.repo('docs/ARCHITECTURE.md')}). Tệp này là bảng tra cứu sinh từ mã."
    )
    w("")
    w("## Mục lục theo nhóm chức năng")
    w("")
    for g in model["module_groups"]:
        w(f"- {g['title']}: " + ", ".join(f"[`{m}`](#{m})" for m in g["modules"]))
    w(f"- Shader: [Shader (WGSL)](#{SHADER_ANCHOR}) ({len(model['shaders'])} tệp `.wgsl`)")
    w("")
    w(HEADER)
    w("")
    w("## Dữ liệu máy đọc (`docs/CODEMAP.json`)")
    w("")
    w(SCHEMA_DOC)
    w("")
    w("## Mục lục")
    w("")
    w("Tra cứu theo tên (thứ tự chữ cái):")
    w("")
    for mod in model["modules"]:
        w(f"- [`{mod['name']}`](#{mod['name']}): {VIS_LABEL[mod['visibility']]}")
    w("")
    w("## Thiếu tài liệu module")
    w("")
    w(MISSING_DOCS_SCOPE)
    w("")
    if model["missing_docs"]:
        w("Các tệp sau chưa có `//!` ở đầu tệp (dev bổ sung):")
        w("")
        for p in model["missing_docs"]:
            w(f"- `{p}`")
    else:
        w("Không thiếu `//!` trong các tệp được kiểm.")
    w("")
    for mod in model["modules"]:
        _render_module(w, mod, links)
    _render_shaders(w, model["shaders"], links)
    w("## Test tích hợp không ghép được với module nào")
    w("")
    if model["unmatched_integration_tests"]:
        for t in model["unmatched_integration_tests"]:
            w(f"- `{t['file'].split('/', 1)[1]}` ({t['tests']} test)")
    else:
        w("Không có.")
    w("")
    return "\n".join(out)


def _file_line(w, f, root, indent):
    if f is root:
        desc = "(gốc module, mô tả ở trên)"
    elif f["path"].endswith("/tests.rs"):
        desc = "(test đơn vị)"
    else:
        desc = f["doc"] or NO_DOC
    undeclared = "" if f["declared"] else " (không có khai báo `mod` dẫn tới)"
    w(f"{indent}- `{f['path']}`{_label(f['class'])}{undeclared}: {desc}")
    if f is not root:
        _items_md(w, f["doc_items"], indent + "  ")


def _render_module(w, mod, links=None):
    links = links or Links()
    w(f"## {mod['name']}")
    w("")
    w(f"- Hiển thị: {VIS_LABEL[mod['visibility']]}")
    w(f"- Trách nhiệm: {mod['doc'] or NO_DOC}")
    _items_md(w, mod["doc_items"], "  ")
    root = next(f for f in mod["files"] if f["path"] == mod["root"])
    if len(mod["files"]) == 1:
        w(f"- Tệp: `{root['path']}`{_label(root['class'])}")
    elif mod["file_groups"]:
        by_path = {f["path"]: f for f in mod["files"]}
        w("- Tệp theo nhóm chức năng (bảng `FILE_GROUPS` của `tools/generate_codemap.py`):")
        _file_line(w, root, root, "  ")
        for g in mod["file_groups"]:
            w(f"  - {g['title']}:")
            for p in g["files"]:
                _file_line(w, by_path[p], root, "    ")
    else:
        w("- Tệp:")
        for f in mod["files"]:
            _file_line(w, f, root, "  ")
    if mod["api"]:
        w(f"- API (mục `pub` cấp tệp gốc `{root['path']}`):")
        for kind in KIND_ORDER:
            entries = [a for a in mod["api"] if a["kind"] == kind]
            if entries:
                label = "`pub use`" if kind == "use" else kind
                w(f"  - {label}: " + ", ".join(
                    f"`{a['name']}` [L{a['line']}]({links.code(a['path'], a['line'])}){_label(a['class'])}" for a in entries
                ))
    else:
        w(f"- API (mục `pub` cấp tệp gốc `{root['path']}`): (không có)")
    if mod["reexported_at_crate_root"]:
        w("- Re-export ở lib.rs: " + ", ".join(f"`{n}`" for n in mod["reexported_at_crate_root"]))
    inherent = [m for m in mod["methods"] if m["impl"] == "inherent"]
    traits = [m for m in mod["methods"] if m["impl"] == "trait"]
    def own(m, im):  # nhãn của phương thức, chỉ ghi khi khác nhãn của khối impl
        return _label(m["class"]) if m["class"] != im["class"] else ""

    if inherent:
        w("- Phương thức (`impl Type`):")
        for im in inherent:
            names = ", ".join(f"`{m['name']}` L{m['line']}{own(m, im)}" for m in im["methods"])
            w(f"  - `{im['type']}` (`{im['path']}:{im['line']}`){_label(im['class'])}: {names}")
    if traits:
        w("- `impl Trait for Type`:")
        for im in traits:
            names = ", ".join(f"`{m['name']}`{own(m, im)}" for m in im["methods"]) or "(không có `fn`)"
            w(f"  - `{im['trait']} for {im['type']}` (`{im['path']}:{im['line']}`){_label(im['class'])}: {names}")
    w("- Phụ thuộc: " + (", ".join(f"`{d}`" for d in mod["depends_on"]) or "(không module nào trong crate)"))
    w("- Được dùng bởi: " + (", ".join(f"`{d}`" for d in mod["used_by"]) or "(không module nào trong crate)"))
    w(f"- Test đơn vị trong module (`#[test]`): {mod['tests']['unit']}")
    if mod["tests"]["integration"]:
        w("- Test tích hợp (`tests/`):")
        for t in mod["tests"]["integration"]:
            how = "theo tên" if t["match"] == "name" else "theo import"
            w(f"  - `{t['file'].split('/', 1)[1]}` ({how}; {t['tests']} test)")
    else:
        w("- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)")
    w("")


def _render_shaders(w, shaders, links):
    w("## Shader (WGSL)")
    w("")
    w(
        "Mọi tệp `.wgsl` dưới `src/`. Mô tả: đoạn đầu chú thích `//` đầu tệp. Điểm vào: hàm ngay sau `@vertex`, "
        "`@fragment` hoặc `@compute`. Dùng bởi: mỗi `include_str!` trỏ tới tệp (đường dẫn tính từ tệp `.rs` chứa nó), "
        "kèm `fn`/`const` bao quanh; một module shader có thể ghép nhiều tệp (`concat!`)."
    )
    w("")
    if not shaders:
        w("Không có tệp `.wgsl`.")
        w("")
        return
    for s in shaders:
        w(f"- [`{s['path']}`]({links.code(s['path'])}): {s['doc'] or '(không có chú thích đầu tệp)'}")
        if s["entry_points"]:
            w("  - Điểm vào: " + ", ".join(f"`{e['name']}` ({e['stage']}, L{e['line']})" for e in s["entry_points"]))
        else:
            w("  - Điểm vào: (không có; chỉ được ghép vào module khác)")
        if s["used_by"]:
            w("  - Dùng bởi (`include_str!`): " + "; ".join(
                f"`{u['path']}:{u['line']}`" + (f" `{u['item']}`" if u["item"] else "") + _label(u["class"])
                for u in s["used_by"]
            ))
        else:
            w("  - Dùng bởi (`include_str!`): (không thấy)")
    w("")


def render_json(model):
    return json.dumps(model, ensure_ascii=False, indent=2, sort_keys=True) + "\n"


def render_all(root, links=None):
    """(Markdown, JSON) sinh từ cùng một mô hình. Mô hình sai schema là lỗi của script (ValueError); bảng nhóm lệch
    cây mã: `GroupError`; tệp WGSL có comment khối không đóng: `ShaderError`. `links`: gốc của liên kết tương đối
    trong Markdown (mặc định cho `docs/CODEMAP.md`)."""
    model = build_model(root)
    errors = schema_errors(model)
    if errors:
        raise ValueError("mô hình CODEMAP sai schema: " + "; ".join(errors[:5]))
    return render_md(model, links), render_json(model)


def render(root):
    return render_all(root)[0]


# -------------------------------------------------------------------------------------------------------------- check


def _sections(text):
    """{tiêu đề `## ...`: nội dung} (phần trước tiêu đề đầu là '(đầu tệp)')."""
    sec, cur, buf = {}, "(đầu tệp)", []
    for line in text.split("\n"):
        if line.startswith("## "):
            sec[cur] = "\n".join(buf)
            cur, buf = line[3:].strip(), []
        else:
            buf.append(line)
    sec[cur] = "\n".join(buf)
    return sec


def _diff_tail(committed, fresh, label):
    diff = list(difflib.unified_diff(committed.split("\n"), fresh.split("\n"), f"{label} (đã commit)", f"{label} (sinh lại từ mã)", lineterm="", n=0))
    shown = diff[:MAX_DIFF_LINES]
    more = len(diff) - len(shown)
    return shown + ([f"... còn {more} dòng diff nữa"] if more > 0 else [])


def _named_drift(a, b, label):
    lines = []
    for name in sorted(set(a) | set(b)):
        if name not in a:
            lines.append(f"  - mục mới trong mã (thiếu ở {label}): {name}")
        elif name not in b:
            lines.append(f"  - mục không còn trong mã (thừa ở {label}): {name}")
        elif a[name] != b[name]:
            lines.append(f"  - mục lệch: {name}")
    more = len(lines) - MAX_NAMED_LINES
    return lines[:MAX_NAMED_LINES] + ([f"  - ... còn {more} mục lệch nữa"] if more > 0 else [])


def drift_report(committed, fresh, label="docs/CODEMAP.md"):
    """Chuỗi mô tả chỗ lệch của Markdown (rỗng nếu khớp): các mục thêm/bỏ/đổi và đoạn diff đầu."""
    if committed == fresh:
        return ""
    return "\n".join(_named_drift(_sections(committed), _sections(fresh), label) + [""] + _diff_tail(committed, fresh, label))


def _json_parts(data):
    """{tên phần: giá trị}: mỗi module theo `name`, mỗi khoá gốc khác `modules` là `(khoá gốc) <khoá>`."""
    parts = {f"(khoá gốc) {k}": v for k, v in data.items() if k != "modules"}
    parts.update({m.get("name"): m for m in data.get("modules", [])})
    return parts


def json_drift_report(committed, fresh, label="docs/CODEMAP.json"):
    """Như `drift_report` cho JSON: so theo module (`modules[].name`) và khoá gốc, rồi đoạn diff đầu."""
    if committed == fresh:
        return ""
    try:
        lines = _named_drift(_json_parts(json.loads(committed)), _json_parts(json.loads(fresh)), label)
    except (ValueError, AttributeError, TypeError) as e:
        lines = [f"  - không đọc được JSON đã commit: {e}"]
    if not lines:
        lines = ["  - khác định dạng (không phải đầu ra của script)"]
    return "\n".join(lines + [""] + _diff_tail(committed, fresh, label))


def _same_path(a, b):
    """Hai đường dẫn cùng trỏ một tệp (so tuyệt đối, chuẩn hoá hoa/thường theo hệ điều hành, theo symlink)."""
    if os.path.normcase(os.path.realpath(a)) == os.path.normcase(os.path.realpath(b)):
        return True
    try:
        return os.path.samefile(a, b)
    except OSError:
        return False


class RelativeLinkError(ValueError):
    """Không có đường dẫn tương đối từ thư mục tệp ra tới gốc repo (vd. khác ổ đĩa trên Windows)."""


def relative_link_prefix(root, out_dir):
    """Gốc của liên kết tương đối trong Markdown: đường từ `out_dir` (thư mục tệp ra) tới `root`, dấu `/`. Không có
    đường tương đối (`os.path.relpath` ném `ValueError`, vd. khác ổ đĩa) thì ném `RelativeLinkError` nêu hai đường
    dẫn, KHÔNG đoán một gốc mặc định (liên kết sẽ trỏ sai im lặng)."""
    repo, out = os.path.abspath(root), os.path.abspath(out_dir)
    try:
        return os.path.relpath(repo, out).replace(os.sep, "/")
    except ValueError as e:
        raise RelativeLinkError(
            f"không sinh được liên kết tương đối từ thư mục tệp ra {out} tới gốc repo {repo} ({e}); "
            "đặt --out cùng ổ đĩa với --root."
        ) from e


def main(argv=None):
    # Trước argparse: `--help` và lỗi tham số in tiếng Việt ngay trong `parse_args`.
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=".", help="thư mục gốc repo (chứa crates/)")
    ap.add_argument("--out", default=None, help=f"tệp Markdown (mặc định {DEFAULT_OUT.as_posix()} dưới --root); JSON cùng tên đuôi .json")
    ap.add_argument("--check", action="store_true", help="không ghi; so hai tệp TRÊN ĐĨA với bản sinh lại, lệch thì thoát 1 (xác nhận tệp trong commit: dùng checkout sạch)")
    args = ap.parse_args(argv)
    root = Path(args.root)
    out_md = Path(args.out) if args.out else root / DEFAULT_OUT
    out_json = out_md.with_suffix(".json")
    if _same_path(out_md, out_json):  # vd. `--out map.json`: JSON sẽ ghi đè Markdown
        print(
            f"Không chạy được: --out {out_md.as_posix()} trùng đường dẫn JSON {out_json.as_posix()}; "
            "chọn tệp Markdown (vd. đuôi .md).", file=sys.stderr,
        )
        return 2
    try:  # liên kết trong Markdown tương đối thư mục của tệp ra
        prefix = relative_link_prefix(root, out_md.parent)
    except RelativeLinkError as e:
        print(f"Không chạy được: {e}", file=sys.stderr)
        return 2
    try:
        md, js = render_all(root, Links(prefix))
    except FileNotFoundError as e:
        print(f"Không chạy được: {e}", file=sys.stderr)
        return 2
    except (GroupError, ShaderError) as e:
        print(f"CODEMAP: {e}", file=sys.stderr)
        return 1
    targets = ((out_md, md, drift_report), (out_json, js, json_drift_report))
    if args.check:
        absent = [p for p, _, _ in targets if not p.is_file()]
        for p in absent:
            print(f"Không thấy {p.as_posix()}: chạy `python tools/generate_codemap.py` rồi commit.", file=sys.stderr)
        if absent:
            return 2
        bad = [(p, report(_read(p), fresh, p.as_posix())) for p, fresh, report in targets]
        bad = [(p, r) for p, r in bad if r]
        if bad:
            print("CODEMAP lệch mã: " + ", ".join(p.as_posix() for p, _ in bad) + " chưa được sinh lại sau khi đổi mã.")
            for p, r in bad:
                print(f"[{p.as_posix()}]")
                print(r)
            print("Sửa: python tools/generate_codemap.py  (rồi commit docs/CODEMAP.md và docs/CODEMAP.json)")
            return 1
        print("CODEMAP: khớp mã (" + ", ".join(p.as_posix() for p, _, _ in targets) + ")")
        return 0
    problem = write_pair([(p, text) for p, text, _ in targets])
    if problem:
        print(f"Không chạy được: {problem}", file=sys.stderr)
        return 2
    for p, _, _ in targets:
        print(f"Đã ghi {p.as_posix()}")
    return 0


def write_pair(outputs):
    """Ghi các cặp `(đường dẫn, nội dung)`: kiểm MỌI đích trước (không phải thư mục, thư mục cha có hoặc tạo được),
    ghi nội dung vào tệp tạm cùng thư mục rồi `os.replace` lần lượt. Nguyên tử theo TỪNG tệp, KHÔNG nguyên tử giữa
    các tệp. Lỗi trước bước thay thì không đích nào đổi; lỗi khi thay (hiếm: vd. đích bị khoá giữa chừng) thì khôi
    phục cố gắng hết sức các đích đã thay từ bản sao; khôi phục cũng lỗi thì thông báo nêu tệp chưa khôi phục được
    (cặp có thể lệch). Tiến trình bị dừng giữa hai lần thay cũng có thể để cặp lệch: chạy lại script (`--check` phát
    hiện lệch). Không có khoá bao cả cặp: hai lượt ghi đồng thời vào cùng đích có thể để cặp lệch (vd. thứ tự thay
    Markdown A, Markdown B, JSON B, JSON A: cả hai lượt trả thành công với Markdown của B và JSON của A); chạy một lượt
    tại một thời điểm, `--check` phát hiện lệch. Tệp tạm được dọn trong mọi trường hợp (cố gắng hết sức). Trả chuỗi
    lỗi (rỗng nếu xong), không ném `OSError`."""
    for p, _ in outputs:
        if p.is_dir():
            return f"đích {p.as_posix()} là thư mục"
        if p.parent.exists() and not p.parent.is_dir():
            return f"thư mục cha của {p.as_posix()} không phải thư mục"
    temps, backups, done = [], {}, []
    try:
        for p, text in outputs:
            p.parent.mkdir(parents=True, exist_ok=True)
            fd, tmp = tempfile.mkstemp(prefix=f".{p.name}.", suffix=".tmp", dir=p.parent)
            temps.append(tmp)
            with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
                f.write(text)
            backups[p] = p.read_bytes() if p.is_file() else None
        for (p, _), tmp in zip(outputs, temps):
            os.replace(tmp, p)
            done.append(p)
    except OSError as e:
        try:
            for p in done:
                if backups[p] is None:
                    p.unlink(missing_ok=True)
                else:
                    p.write_bytes(backups[p])
        except OSError as e2:
            return (
                f"không ghi được cặp đầu ra ({e}) và không khôi phục được {p.as_posix()} ({e2}); cặp có thể lệch: "
                "chạy lại `python tools/generate_codemap.py`"
            )
        return f"không ghi được cặp đầu ra ({e}); " + ("đã khôi phục các tệp đã thay" if done else "không tệp nào bị đổi")
    finally:
        for tmp in temps:
            try:
                os.unlink(tmp)
            except OSError:  # đã thay (không còn) hoặc không xoá được: không che lỗi chính
                pass
    return ""


if __name__ == "__main__":
    sys.exit(main())
