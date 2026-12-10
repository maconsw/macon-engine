#!/usr/bin/env python3
"""Sinh `docs/CODEMAP.md` (bản đồ module của macon-engine) từ mã nguồn; `--check` ép bản đã commit khớp mã.

Nguồn: CHỈ `crates/macon-engine/src/**/*.rs` và `crates/macon-engine/tests/*.rs`. Không đọc `target/`, artefact build,
registry cargo hay mã của dependency ngoài. Không bịa mô tả: nội dung "trách nhiệm" là đoạn đầu của `//!` ở tệp gốc
của module; thiếu `//!` thì ghi "(chưa có tài liệu module)" và liệt kê ở mục "Thiếu tài liệu module".

Với mỗi module cấp cao (`foo.rs` hoặc `foo/mod.rs`):
  - hiển thị (`pub mod` / `mod` ở lib.rs), trách nhiệm (`//!`), tệp;
  - API: mục `pub` ở cấp tệp gốc (module nội bộ: cả `pub(crate)`), cộng tên `pub use` ở tệp gốc và ở lib.rs;
  - phụ thuộc / được dùng bởi: đồ thị `crate::x` của `tools/check_boundaries.py` (dùng chung `module_edges`, bỏ qua
    `#[cfg(test)] mod`), chỉ giữ cạnh tới module có thật;
  - test: số `#[test]` trong chính module, và test tích hợp `tests/*.rs` ghép theo TÊN (`x.rs`, `x_*.rs`, lấy module có
    tên dài nhất khớp) hoặc theo IMPORT (`macon_engine::x`, hoặc tên re-export ở lib.rs).

Giới hạn (kiểm tra văn bản, không phải parser Rust): chỉ thấy `crate::x` viết tường minh; mục `pub` trong `impl` (phương
thức) không được liệt kê; macro sinh mục không thấy; test ghép theo import chỉ cho biết có dùng, không phải bao phủ.

Đầu ra tất định: sắp xếp ổn định, LF, không dấu thời gian, không đường dẫn máy.

Dùng:  python tools/generate_codemap.py [--root .] [--out docs/CODEMAP.md]            # ghi tệp
       python tools/generate_codemap.py --check                                       # so với tệp đã commit
Thoát 0 nếu ghi xong / khớp, 1 nếu --check lệch, 2 nếu không chạy được (thiếu src, thiếu tệp khi --check).
"""
import argparse
import difflib
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_boundaries as cb  # noqa: E402  (dùng chung đồ thị `crate::x`, bỏ comment/cfg(test), nhóm import)

CRATE_DIR = Path("crates") / cb.ENGINE
DEFAULT_OUT = Path("docs") / "CODEMAP.md"
NO_DOC = "(chưa có tài liệu module)"
KIND_ORDER = ("struct", "enum", "trait", "type", "fn", "const", "static", "mod")
KIND_LABEL = {"struct": "struct", "enum": "enum", "trait": "trait", "type": "type", "fn": "fn", "const": "const", "static": "static", "mod": "mod"}
MAX_DIFF_LINES = 60

_ITEM = re.compile(
    r"^pub(?P<crate>\(crate\))?[ \t]+(?:(?:async|const|unsafe|extern)[ \t]+)*(?P<kind>fn|struct|enum|trait|type|const|static|mod)[ \t]+(?P<name>\w+)",
    re.M,
)
_PUB_USE = re.compile(r"^pub(?:\(crate\))?[ \t]+use[ \t]+([^;]+);", re.M)
_MOD_DECL = re.compile(r"^[ \t]*(pub(?:\([^)]*\))?[ \t]+)?mod[ \t]+(\w+)[ \t]*;", re.M)
_TEST_ATTR = re.compile(r"^[ \t]*#\[test\]", re.M)
_ENGINE_REF = re.compile(r"\bmacon_engine::")


def _read(path):
    return Path(path).read_text(encoding="utf-8").replace("\r\n", "\n")


def doc_block(text):
    """Các dòng `//!` ở đầu tệp (bỏ tiền tố); dừng ở dòng mã đầu tiên."""
    lines = []
    for line in text.split("\n"):
        s = line.strip()
        if not s or s.startswith("#!"):
            if lines and not s:
                break
            continue
        if s.startswith("//!"):
            lines.append(s[3:].strip())
        else:
            break
    return lines


def first_paragraph(lines):
    para = []
    for line in lines:
        if not line:
            if para:
                break
            continue
        para.append(line)
    return " ".join(para)


def _split_use(stmt):
    """Mọi đường dẫn lá (`a::b::C`) của một câu `use`, `X as Y` ghi `Y`, `*` ghi `a::*`."""
    stmt = re.sub(r"\s+", " ", stmt.strip())

    def parse(s, prefix):
        out, depth, token = [], 0, ""
        parts = []
        for c in s:
            if c == "{":
                depth += 1
            elif c == "}":
                depth -= 1
            if c == "," and depth == 0:
                parts.append(token)
                token = ""
            else:
                token += c
        parts.append(token)
        for part in parts:
            part = part.strip()
            if not part:
                continue
            m = re.match(r"^(.*?)::\{(.*)\}$", part)
            if m:
                out += parse(m.group(2), prefix + [x for x in m.group(1).split("::") if x])
            elif part.startswith("{") and part.endswith("}"):
                out += parse(part[1:-1], prefix)
            else:
                if " as " in part:
                    left, alias = part.rsplit(" as ", 1)
                    segs = [x for x in left.split("::") if x]
                    part = "::".join(segs[:-1] + [alias.strip()])
                out.append("::".join(prefix + [x for x in part.split("::") if x]))
        return out

    return parse(stmt, [])


def _leaf(path):
    return path.rsplit("::", 1)[-1] if not path.endswith("::*") else path


def scan_items(text, private):
    """{kind: [tên]} các mục `pub` (và `pub(crate)` nếu `private`) ở cấp tệp, tên đã sắp xếp."""
    items = {}
    for m in _ITEM.finditer(text):
        if m.group("crate") and not private:
            continue
        items.setdefault(m.group("kind"), set()).add(m.group("name"))
    return {k: sorted(v) for k, v in items.items()}


def scan_reexports(text):
    names = set()
    for m in _PUB_USE.finditer(text):
        for p in _split_use(m.group(1)):
            names.add(_leaf(p))
    return sorted(names)


class Module:
    def __init__(self, name, files, root):
        self.name = name
        self.files = files  # Path tuyệt đối, đã sắp xếp
        self.root = root
        self.visibility = "không khai báo ở lib.rs"
        self.doc = []
        self.items = {}
        self.reexports = []
        self.crate_reexports = []
        self.deps = []
        self.used_by = []
        self.unit_tests = 0
        self.tests_by_name = {}
        self.tests_by_import = {}
        self.missing_docs = []


def discover(src):
    """Module cấp cao: `foo.rs` (tệp gốc) hoặc thư mục `foo/` (gốc `foo/mod.rs`). Bỏ qua `lib.rs`."""
    mods = {}
    for p in sorted(src.iterdir()):
        if p.is_file() and p.suffix == ".rs" and p.stem != "lib":
            mods[p.stem] = Module(p.stem, (p,), p)
        elif p.is_dir() and (p / "mod.rs").is_file():
            files = tuple(sorted(f for f in p.rglob("*.rs")))
            mods[p.name] = Module(p.name, files, p / "mod.rs")
    return mods


def _rel(path, src):
    return "src/" + Path(path).relative_to(src).as_posix()


def build(root):
    """Dựng mô hình từ cây tại `root` (thư mục chứa `crates/`). Trả (crate_doc, modules, orphan_tests, lib_reexports)."""
    crate = Path(root) / CRATE_DIR
    src = crate / "src"
    if not (src / "lib.rs").is_file():
        raise FileNotFoundError(f"không thấy {CRATE_DIR.as_posix()}/src/lib.rs dưới {root}")
    lib_text = _read(src / "lib.rs")
    lib_code = cb._strip_comments(lib_text)
    mods = discover(src)

    for m in _MOD_DECL.finditer(lib_code):
        mod = mods.get(m.group(2))
        if mod:
            mod.visibility = "`pub mod`" if (m.group(1) or "").strip() == "pub" else "`mod` (nội bộ)"

    # tên re-export ở lib.rs -> module
    lib_reexport = {}
    for m in _PUB_USE.finditer(lib_code):
        for p in _split_use(m.group(1)):
            segs = [s for s in p.split("::") if s not in ("crate", "self")]
            if segs and segs[0] in mods:
                lib_reexport[_leaf(p)] = segs[0]
                mods[segs[0]].crate_reexports.append(_leaf(p))

    edges = cb.module_edges(src)
    for (a, b) in edges:
        if a in mods and b in mods:
            mods[a].deps.append(b)
            mods[b].used_by.append(a)

    for mod in mods.values():
        root_text = _read(mod.root)
        mod.doc = doc_block(root_text)
        code = cb._source(mod.root)
        private = mod.visibility != "`pub mod`"
        mod.items = scan_items(code, private)
        mod.reexports = scan_reexports(code)
        mod.crate_reexports = sorted(set(mod.crate_reexports))
        mod.deps = sorted(set(mod.deps))
        mod.used_by = sorted(set(mod.used_by))
        mod.unit_tests = sum(len(_TEST_ATTR.findall(cb._strip_comments(_read(f)))) for f in mod.files)
        for f in mod.files:
            if f.name == "tests.rs":
                continue
            if not doc_block(_read(f)):
                mod.missing_docs.append(_rel(f, src))

    # test tích hợp: chỉ tests/*.rs ở cấp ngoài cùng (không vào tests/common, tests/fonts, tests/golden)
    tests = {}
    tests_dir = crate / "tests"
    if tests_dir.is_dir():
        for t in sorted(tests_dir.glob("*.rs")):
            text = cb._strip_comments(_read(t))
            n = len(_TEST_ATTR.findall(text))
            by_name = None
            for name in sorted(mods, key=lambda x: (-len(x), x)):
                if t.stem == name or t.stem.startswith(name + "_"):
                    by_name = name
                    break
            imported = set()
            for m in _ENGINE_REF.finditer(text):
                if text[m.end():m.end() + 1] == "{":
                    heads = cb._group_heads(text, m.end() + 1)
                else:
                    h = re.match(r"\w+", text[m.end():])
                    heads = [h.group(0)] if h else []
                for head in heads:
                    if head in mods:
                        imported.add(head)
                    elif head in lib_reexport:
                        imported.add(lib_reexport[head])
            tests[t.name] = (n, by_name, sorted(imported))
    orphans = []
    for tname, (n, by_name, imported) in sorted(tests.items()):
        linked = False
        if by_name:
            mods[by_name].tests_by_name[tname] = n
            linked = True
        for name in imported:
            if name != by_name:
                mods[name].tests_by_import[tname] = n
            linked = True
        if not linked:
            orphans.append((tname, n))
    return doc_block(lib_text), mods, orphans, src


def render(root):
    crate_doc, mods, orphans, src = build(root)
    out = []
    w = out.append
    w(f"# CODEMAP: {cb.ENGINE}")
    w("")
    w(
        "<!-- Sinh tự động bởi `tools/generate_codemap.py`: KHÔNG sửa tay. Sinh lại: "
        "`python tools/generate_codemap.py`; CI chạy `--check` và đỏ nếu tệp này lệch mã. -->"
    )
    w("")
    if crate_doc:
        w(first_paragraph(crate_doc))
        w("")
    w("Nguồn: `crates/macon-engine/src` và `crates/macon-engine/tests` (không gồm `target/` hay dependency ngoài). "
      "Phụ thuộc lấy từ `crate::x` viết tường minh (bỏ `#[cfg(test)]`); API chỉ liệt kê mục `pub` cấp tệp gốc của module "
      "(module nội bộ: cả `pub(crate)`) và tên `pub use`, không gồm phương thức trong `impl`.")
    w("")
    w("## Mục lục")
    w("")
    for name in sorted(mods):
        w(f"- [`{name}`](#{name}): {mods[name].visibility}")
    w("")
    w("## Thiếu tài liệu module")
    w("")
    missing = sorted(p for m in mods.values() for p in m.missing_docs)
    if missing:
        w("Các tệp sau chưa có `//!` ở đầu tệp (dev bổ sung):")
        w("")
        for p in missing:
            w(f"- `{p}`")
    else:
        w("Không có: mọi module và tệp con đều có `//!`.")
    w("")
    for name in sorted(mods):
        mod = mods[name]
        w(f"## {name}")
        w("")
        w(f"- Hiển thị: {mod.visibility}")
        para = first_paragraph(mod.doc)
        w(f"- Trách nhiệm: {para if para else NO_DOC}")
        if len(mod.files) == 1:
            w(f"- Tệp: `{_rel(mod.files[0], src)}`")
        else:
            w("- Tệp:")
            for f in mod.files:
                if f.name == "tests.rs":
                    w(f"  - `{_rel(f, src)}`: (test đơn vị)")
                    continue
                if f == mod.root:
                    w(f"  - `{_rel(f, src)}`: (gốc module, mô tả ở trên)")
                    continue
                d = first_paragraph(doc_block(_read(f)))
                w(f"  - `{_rel(f, src)}`: {d if d else NO_DOC}")
        shown = [f"{KIND_LABEL[k]} " + ", ".join(f"`{n}`" for n in mod.items[k]) for k in KIND_ORDER if k in mod.items]
        w("- Điểm vào (mục `pub` cấp tệp gốc): " + ("; ".join(shown) if shown else "(không có)"))
        if mod.reexports:
            w("- `pub use` ở tệp gốc: " + ", ".join(f"`{n}`" for n in mod.reexports))
        if mod.crate_reexports:
            w("- Re-export ở lib.rs: " + ", ".join(f"`{n}`" for n in mod.crate_reexports))
        w("- Phụ thuộc: " + (", ".join(f"`{d}`" for d in mod.deps) if mod.deps else "(không module nào trong crate)"))
        w("- Được dùng bởi: " + (", ".join(f"`{d}`" for d in mod.used_by) if mod.used_by else "(không module nào trong crate)"))
        w(f"- Test đơn vị trong module (`#[test]`): {mod.unit_tests}")
        if mod.tests_by_name or mod.tests_by_import:
            w("- Test tích hợp (`tests/`):")
            for t in sorted(mod.tests_by_name):
                w(f"  - `{t}` (theo tên; {mod.tests_by_name[t]} test)")
            for t in sorted(mod.tests_by_import):
                w(f"  - `{t}` (theo import; {mod.tests_by_import[t]} test)")
        else:
            w("- Test tích hợp (`tests/`): (không có tệp ghép theo tên hay import)")
        w("")
    w("## Test tích hợp không ghép được với module nào")
    w("")
    if orphans:
        for t, n in orphans:
            w(f"- `{t}` ({n} test)")
    else:
        w("Không có.")
    w("")
    return "\n".join(out)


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


def drift_report(committed, fresh, label="docs/CODEMAP.md"):
    """Chuỗi mô tả chỗ lệch (rỗng nếu khớp): các mục thêm/bỏ/đổi và đoạn diff đầu."""
    if committed == fresh:
        return ""
    a, b = _sections(committed), _sections(fresh)
    lines = []
    for name in sorted(set(a) | set(b)):
        if name not in a:
            lines.append(f"  - mục mới trong mã (thiếu ở {label}): {name}")
        elif name not in b:
            lines.append(f"  - mục không còn trong mã (thừa ở {label}): {name}")
        elif a[name] != b[name]:
            lines.append(f"  - mục lệch: {name}")
    diff = list(difflib.unified_diff(committed.split("\n"), fresh.split("\n"), f"{label} (đã commit)", f"{label} (sinh lại từ mã)", lineterm="", n=0))
    shown = diff[:MAX_DIFF_LINES]
    more = len(diff) - len(shown)
    return "\n".join(lines + [""] + shown + ([f"... còn {more} dòng diff nữa"] if more > 0 else []))


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=".", help="thư mục gốc repo (chứa crates/)")
    ap.add_argument("--out", default=None, help=f"tệp đầu ra (mặc định {DEFAULT_OUT.as_posix()} dưới --root)")
    ap.add_argument("--check", action="store_true", help="không ghi; so tệp đã commit với bản sinh lại, lệch thì thoát 1")
    args = ap.parse_args(argv)
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    root = Path(args.root)
    out = Path(args.out) if args.out else root / DEFAULT_OUT
    try:
        fresh = render(root)
    except FileNotFoundError as e:
        print(f"Không chạy được: {e}", file=sys.stderr)
        return 2
    if args.check:
        if not out.is_file():
            print(f"Không thấy {out.as_posix()}: chạy `python tools/generate_codemap.py` rồi commit.", file=sys.stderr)
            return 2
        report = drift_report(_read(out), fresh, out.as_posix())
        if report:
            print(f"CODEMAP lệch mã: {out.as_posix()} chưa được sinh lại sau khi đổi cấu trúc module.")
            print(report)
            print("Sửa: python tools/generate_codemap.py  (rồi commit docs/CODEMAP.md)")
            return 1
        print("CODEMAP: khớp mã")
        return 0
    out.parent.mkdir(parents=True, exist_ok=True)
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write(fresh)
    print(f"Đã ghi {out.as_posix()}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
