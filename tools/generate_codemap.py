#!/usr/bin/env python3
"""Sinh `docs/CODEMAP.md` và `docs/CODEMAP.json` (bản đồ module của macon-engine) từ mã nguồn; `--check` xác nhận cả hai
tệp TRÊN ĐĨA khớp mã (dùng checkout sạch khi cần xác nhận hai tệp trong commit).

Hai tệp sinh cùng lúc từ CÙNG một mô hình dữ liệu (`build_model`): JSON là mô hình đó (khoá sắp xếp, LF), Markdown là
bản đọc cho người. Nguồn: CHỈ cây module của `crates/macon-engine/src` (theo `mod x;` từ `lib.rs`, kể cả tệp nạp bằng
`#[path]`) và `crates/macon-engine/tests/*.rs`. Không đọc `target/`, artefact build hay mã của dependency ngoài. Không
bịa mô tả: "trách nhiệm" là đoạn đầu của `//!` ở tệp gốc của module; thiếu thì ghi "(chưa có tài liệu module)".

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
Thoát 0 nếu ghi xong / khớp, 1 nếu --check lệch, 2 nếu không chạy được (thiếu src, thiếu tệp khi --check, `--out`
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
            files.append({"path": _crate_rel(mod.root, crate_dir), "class": cls, "doc": first_paragraph(doc_block(mod.text)), "declared": True})
            unit += len(_TEST_ATTR.findall(mod.masked))
            if not mod.test_only:
                impls += _impls(mod.text, mod.masked, mod.test_only, mod.experimental, _crate_rel(mod.root, crate_dir), mod.visibility)
        for f in mod.files:  # tệp nạp ở nhiều module có mặt ở từng module, nhãn theo ngữ cảnh nạp của module đó
            rel = _crate_rel(f.path, crate_dir)
            lines = doc_block(f.text)
            cls = f.class_in(name)
            files.append({"path": rel, "class": cls, "doc": first_paragraph(lines), "declared": f.declared})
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
        modules.append({
            "name": name,
            "visibility": mod.visibility,
            "doc": first_paragraph(doc_block(mod.text)),
            "root": root_rel,
            "files": files,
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
        "unmatched_integration_tests": _LIST, "src_tests": _INT,
    },
    "module": {
        "name": _STR, "visibility": _STR, "doc": _STR, "root": _STR, "files": _LIST, "api": _LIST, "methods": _LIST,
        "reexported_at_crate_root": _LIST, "depends_on": _LIST, "used_by": _LIST, "tests": _DICT,
    },
    "file": {"path": _STR, "class": _STR, "doc": _STR, "declared": _BOOL},
    "api": {"kind": _STR, "name": _STR, "path": _STR, "line": _INT, "class": _STR, "vis": _STR},
    "impl": {"impl": _STR, "type": _STR, "trait": (_STR, type(None)), "path": _STR, "line": _INT, "class": _STR, "methods": _LIST},
    "method": {"name": _STR, "line": _INT, "class": _STR, "vis": _STR},
    "tests": {"unit": _INT, "integration": _LIST},
    "integration": {"file": _STR, "tests": _INT, "match": _STR},
    "unmatched": {"file": _STR, "tests": _INT},
}
_ENUMS = {("module", "visibility"): VISIBILITY, ("impl", "impl"): ("inherent", "trait"), ("integration", "match"): ("name", "import")}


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
    for i, mod in enumerate(_items(data, "modules")):
        where = f"$.modules[{i}]"
        if not _check_obj(mod, "module", where, errors):
            continue
        for key in ("reexported_at_crate_root", "depends_on", "used_by"):
            if not all(isinstance(s, str) for s in _items(mod, key)):
                errors.append(f"{where}.{key}: phải là danh sách chuỗi")
        for j, f in enumerate(_items(mod, "files")):
            _check_obj(f, "file", f"{where}.files[{j}]", errors)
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
- API: mục `pub` cấp tệp gốc của module (module nội bộ: mọi `pub(..)`) và lá `pub use`, kèm dòng (`L12`).
- Phương thức: `impl Type` liệt kê phương thức hiển thị như API; `impl Trait for Type` liệt kê mọi `fn`. Chỉ khối `impl` cấp tệp trong tệp không phải test-only (với module nội tuyến `mod m { }` ở `lib.rs`: khối `impl` trực tiếp trong thân khối).
- Phụ thuộc: cạnh `a -> b` khi mã không phải test của `a` nhắc tới `b` qua `crate::b` (cả trong biểu thức), nhóm `use crate::{..}`, `super::`/`self::`, bí danh `use .. as x`, tên re-export ở `lib.rs`, `$crate::b`, `pub use`. `tools/check_boundaries.py` dùng chung bộ quét này nhưng ở chế độ bảo thủ (thêm module theo vị trí tệp và tên viết sau `crate::`), nên đồ thị của cổng kiến trúc có thể có thêm cạnh không có ở đây.
- Test đơn vị: số `#[test]` trong mọi tệp của module (kể cả test-only); test tích hợp ghép theo tên tệp hoặc theo import `macon_engine::x`.

Giới hạn (quét văn bản, không phải parser Rust): mục và đường dẫn do macro sinh không thấy (trừ `$crate::x` viết sẵn); `use crate::x::*` tính là cạnh tới `x`; bí danh có hiệu lực cả tệp; `cfg` khác `#[cfg(test)]` không được đánh giá; `impl` lồng trong hàm hay `mod { }` không được liệt kê, trừ `impl` trực tiếp trong thân module nội tuyến cấp cao `mod m { }` ở `lib.rs`; không xét hiển thị của kiểu khi liệt kê phương thức; test ghép theo import chỉ cho biết có dùng, không phải bao phủ; ghi: nguyên tử theo từng tệp, không nguyên tử giữa hai tệp và không có khoá, hai lượt ghi đồng thời vào cùng đích có thể để cặp lệch: chạy một lượt tại một thời điểm; `--check` phát hiện lệch (so hai tệp trên đĩa, không so commit)."""

SCHEMA_DOC = """Sinh cùng lúc và từ cùng mô hình dữ liệu với tệp này; khoá sắp xếp, LF, không dấu thời gian. `schema_version` 1:

- gốc: `schema_version` (int), `crate`, `doc` (str), `modules` (list), `missing_docs` (list str), `unmatched_integration_tests` (list `{file, tests}`), `src_tests` (int: số `#[test]` trong mọi tệp `.rs` dưới `src/`, mỗi tệp một lần, gồm `lib.rs`; khác tổng `tests.unit` của các module, vốn đếm theo thân khối và theo từng module nạp tệp).
- `modules[]`: `name`, `visibility` (`pub` | `private` | `undeclared`), `doc` (đoạn đầu `//!` của tệp gốc, rỗng nếu thiếu), `root` (tệp gốc), `files[]` `{path, class, doc, declared}`, `api[]` `{kind, name, path, line, class, vis}`, `methods[]` `{impl (inherent | trait), type, trait (str | null), path, line, class, methods[] {name, line, class, vis}}`, `reexported_at_crate_root` (list str), `depends_on`, `used_by` (list str), `tests` `{unit (int), integration[] {file, tests, match (name | import)}}`.
- `class`: `production` | `test-only` | `experimental`. Bỏ hay đổi kiểu một khoá thì tăng `schema_version`."""


MISSING_DOCS_SCOPE = (
    "Tệp được kiểm: mọi tệp của các module dưới `src/`. Ngoại lệ (không kiểm): tệp tên `tests.rs` (test đơn vị; "
    "`//!` là quy ước, không bị lint ép, xem CLAUDE.md) và tệp ngoài `src/` nạp bằng `#[path]`."
)


def _label(cls):
    return "" if cls == rs.CLASS_PRODUCTION else f" ({cls})"


def render_md(model):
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
    w(HEADER)
    w("")
    w("## Dữ liệu máy đọc (`docs/CODEMAP.json`)")
    w("")
    w(SCHEMA_DOC)
    w("")
    w("## Mục lục")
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
        _render_module(w, mod)
    w("## Test tích hợp không ghép được với module nào")
    w("")
    if model["unmatched_integration_tests"]:
        for t in model["unmatched_integration_tests"]:
            w(f"- `{t['file'].split('/', 1)[1]}` ({t['tests']} test)")
    else:
        w("Không có.")
    w("")
    return "\n".join(out)


def _render_module(w, mod):
    w(f"## {mod['name']}")
    w("")
    w(f"- Hiển thị: {VIS_LABEL[mod['visibility']]}")
    w(f"- Trách nhiệm: {mod['doc'] or NO_DOC}")
    root = next(f for f in mod["files"] if f["path"] == mod["root"])
    if len(mod["files"]) == 1:
        w(f"- Tệp: `{root['path']}`{_label(root['class'])}")
    else:
        w("- Tệp:")
        for f in mod["files"]:
            if f is root:
                desc = "(gốc module, mô tả ở trên)"
            elif f["path"].endswith("/tests.rs"):
                desc = "(test đơn vị)"
            else:
                desc = f["doc"] or NO_DOC
            undeclared = "" if f["declared"] else " (không có khai báo `mod` dẫn tới)"
            w(f"  - `{f['path']}`{_label(f['class'])}{undeclared}: {desc}")
    if mod["api"]:
        w(f"- API (mục `pub` cấp tệp gốc `{root['path']}`):")
        for kind in KIND_ORDER:
            entries = [a for a in mod["api"] if a["kind"] == kind]
            if entries:
                label = "`pub use`" if kind == "use" else kind
                w(f"  - {label}: " + ", ".join(f"`{a['name']}` L{a['line']}{_label(a['class'])}" for a in entries))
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


def render_json(model):
    return json.dumps(model, ensure_ascii=False, indent=2, sort_keys=True) + "\n"


def render_all(root):
    """(Markdown, JSON) sinh từ cùng một mô hình. Mô hình sai schema là lỗi của script (ValueError)."""
    model = build_model(root)
    errors = schema_errors(model)
    if errors:
        raise ValueError("mô hình CODEMAP sai schema: " + "; ".join(errors[:5]))
    return render_md(model), render_json(model)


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


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=".", help="thư mục gốc repo (chứa crates/)")
    ap.add_argument("--out", default=None, help=f"tệp Markdown (mặc định {DEFAULT_OUT.as_posix()} dưới --root); JSON cùng tên đuôi .json")
    ap.add_argument("--check", action="store_true", help="không ghi; so hai tệp TRÊN ĐĨA với bản sinh lại, lệch thì thoát 1 (xác nhận tệp trong commit: dùng checkout sạch)")
    args = ap.parse_args(argv)
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    root = Path(args.root)
    out_md = Path(args.out) if args.out else root / DEFAULT_OUT
    out_json = out_md.with_suffix(".json")
    if _same_path(out_md, out_json):  # vd. `--out map.json`: JSON sẽ ghi đè Markdown
        print(
            f"Không chạy được: --out {out_md.as_posix()} trùng đường dẫn JSON {out_json.as_posix()}; "
            "chọn tệp Markdown (vd. đuôi .md).", file=sys.stderr,
        )
        return 2
    try:
        md, js = render_all(root)
    except FileNotFoundError as e:
        print(f"Không chạy được: {e}", file=sys.stderr)
        return 2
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
