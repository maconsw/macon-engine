#!/usr/bin/env python3
"""Kiểm tra ranh giới kiến trúc của macon-engine (docs/architecture/DEPENDENCY_RULES.md, ADR 0009).

Bản dành cho repo `macon-engine`; repo `macon-ui` có bản riêng (cùng cách chạy).
Bốn kiểm tra:
  1. Engine không phụ thuộc crate Macon nào (đặc biệt `macon-ui`, `macon-inspector`): phụ thuộc một chiều UI -> Engine.
  2. API riêng của OS (kể cả raw window handle và phần mở rộng theo nền tảng của winit) chỉ được dùng trong
     module `platform`; các module khác (render, geometry, input, ...) không dùng trực tiếp.
  3. Không có vòng phụ thuộc giữa các module cấp cao của `crates/macon-engine/src` (đồ thị `crate::x`). Vòng đã biết
     nằm trong `CYCLE_ALLOW`, mỗi mục có lý do và hạn; quá hạn hoặc vòng lớn thêm đều là lỗi.
  4. Kiểu `wgpu`/`winit` không lộ trong chữ ký `pub` của API công khai (kiểm bằng văn bản, xem giới hạn ở `check_public_api`).

Giới hạn của kiểm tra 3 và 4 (kiểm tra văn bản, không phải parser Rust): bỏ qua `mod tests` có `#[cfg(test)]`;
chỉ thấy `crate::x` viết tường minh (không thấy đường dẫn qua `super::`/`self::` hay macro); module cấp cao là phần
tử đầu của đường dẫn dưới `src/`. Kiểm tra 4 chỉ xét mục `pub` trong module `pub mod` của `lib.rs` và các tên được
`pub use` ở `lib.rs`; không thấy kiểu lộ qua alias/`impl Trait` trả về từ macro, hay `pub` trong module riêng tư không
được re-export.

Dùng:  python tools/check_boundaries.py [--root .]
Thoát 0 nếu sạch, 1 nếu có vi phạm, 2 nếu không chạy được `cargo metadata`.
"""
import argparse
import json
import re
import subprocess
import sys
from datetime import date
from pathlib import Path

ENGINE = "macon-engine"
# Chỉ module này của macon-engine được dùng API OS.
PLATFORM_MODULE = "platform"
# Đường dẫn Rust (đứng trước `::`) coi là API OS. `winit::platform::` là phần mở rộng theo nền tảng của winit;
# `raw_window_handle::` (kể cả `winit::raw_window_handle::`) là handle thô của cửa sổ/display.
OS_PATHS = ("windows", "windows_sys", "winapi", "objc2", "ndk", "jni", "web_sys", "raw_window_handle")

_OS_USE = re.compile(r"\b(" + "|".join(OS_PATHS) + r"|winit::platform)::")
_LINE_COMMENT = re.compile(r"//.*")


def check_crate_dag(metadata):
    """metadata: kết quả `cargo metadata --no-deps`. Engine không được phụ thuộc bất kỳ crate `macon-*` nào."""
    errors = []
    for pkg in metadata["packages"]:
        name = pkg["name"]
        if not name.startswith("macon-"):
            continue
        if name != ENGINE:
            errors.append(f"repo engine chỉ chứa `{ENGINE}`, thấy crate `{name}` (ADR 0009: UI nằm ở repo macon-ui)")
        for dep in pkg["dependencies"]:
            if dep["name"].startswith("macon-"):
                errors.append(f"`{name}` không được phụ thuộc `{dep['name']}` (phụ thuộc một chiều UI -> Engine)")
    return errors


def check_os_api(src):
    """Quét mọi *.rs dưới `src`: ngoài module `platform` không được dùng API OS."""
    src = Path(src)
    if not src.is_dir():
        return [f"không thấy thư mục {src}"]
    errors = []
    for path in sorted(src.rglob("*.rs")):
        first = path.relative_to(src).parts[0]
        module = first[:-3] if first.endswith(".rs") else first
        if module == PLATFORM_MODULE:
            continue
        text = "\n".join(_LINE_COMMENT.sub("", line) for line in path.read_text(encoding="utf-8").splitlines())
        for m in _OS_USE.finditer(text):
            line = text.count("\n", 0, m.start()) + 1
            errors.append(f"{path.as_posix()}:{line}: API OS `{m.group(1)}::` chỉ được dùng trong module `{PLATFORM_MODULE}`")
    return errors


def check_workspace_os_api(metadata):
    errors = []
    for pkg in metadata["packages"]:
        if pkg["name"] == ENGINE:
            errors += check_os_api(Path(pkg["manifest_path"]).parent / "src")
    return errors


# Vòng phụ thuộc đã biết giữa các module cấp cao. Mỗi mục: tập module của MỘT thành phần liên thông mạnh, lý do, hạn (ISO).
# Vòng lớn hơn/khác tập này, hoặc mục quá hạn, là lỗi. Gỡ mục khi vòng được phá.
CYCLE_ALLOW = [
    {
        "modules": ("frame", "render", "text_render", "viewport"),
        "reason": "vòng còn lại sau A1 (đã gỡ resource khỏi vòng): frame<->render (frame dùng kiểu của render, render "
        "dùng frame), render->text_render->render, render->viewport->text_render. Phá vòng bằng cách chuyển các "
        "kiểu dùng chung xuống một module lá (A4 tách ngữ cảnh GPU khỏi render.rs).",
        "until": "2027-03-31",
    },
]

_CFG_TEST_MOD = re.compile(r"#\[cfg\(test\)\]\s*(?:pub\s+)?mod\s+\w+\s*\{")
_CRATE_REF = re.compile(r"\bcrate::(\w+)")
_CRATE_GROUP = re.compile(r"\bcrate::\{")


def _strip_comments(text):
    return "\n".join(_LINE_COMMENT.sub("", line) for line in text.splitlines())


def _strip_cfg_test(text):
    """Bỏ các khối `#[cfg(test)] mod x { ... }` (giữ số dòng bằng dòng trống)."""
    out, i = [], 0
    while True:
        m = _CFG_TEST_MOD.search(text, i)
        if not m:
            out.append(text[i:])
            return "".join(out)
        out.append(text[i:m.start()])
        depth, j = 1, m.end()
        while j < len(text) and depth:
            depth += (text[j] == "{") - (text[j] == "}")
            j += 1
        out.append("\n" * text.count("\n", m.start(), j))
        i = j


def _source(path):
    return _strip_cfg_test(_strip_comments(path.read_text(encoding="utf-8")))


def _module_of(path, src):
    first = path.relative_to(src).parts[0]
    return first[:-3] if first.endswith(".rs") else first


def _group_heads(text, start):
    """Phần tử đầu (module) của từng mục trong nhóm `{a::x, b::{y, z}}` mở tại `start` (ngay sau `{`)."""
    heads, depth, token, j = [], 1, "", start
    while j < len(text) and depth:
        c = text[j]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
        if depth == 1 and c in ",}" or depth == 0:
            m = re.match(r"\s*(\w+)", token)
            if m:
                heads.append(m.group(1))
            token = ""
        elif depth >= 1 and (depth == 1 or c not in ""):
            if depth == 1:
                token += c
        j += 1
    return heads


def module_edges(src):
    """Cạnh `a -> b` giữa các module cấp cao (khác nhau) theo `crate::b` viết trong module `a`. Trả {(a, b): [(tệp, dòng)]}."""
    src = Path(src)
    edges = {}
    for path in sorted(src.rglob("*.rs")):
        mod = _module_of(path, src)
        if mod == "lib":
            continue
        text = _source(path)

        def add(target, pos):
            if target != mod and target not in ("self", "super"):
                edges.setdefault((mod, target), []).append((path.as_posix(), text.count("\n", 0, pos) + 1))

        for m in _CRATE_REF.finditer(text):
            add(m.group(1), m.start())
        for m in _CRATE_GROUP.finditer(text):
            for head in _group_heads(text, m.end()):
                add(head, m.start())
    return edges


def _sccs(nodes, adj):
    """Tarjan: các thành phần liên thông mạnh có hơn một nút."""
    index, low, on, stack, out, counter = {}, {}, set(), [], [], [0]

    def visit(v):
        index[v] = low[v] = counter[0]
        counter[0] += 1
        stack.append(v)
        on.add(v)
        for w in sorted(adj.get(v, ())):
            if w not in index:
                visit(w)
                low[v] = min(low[v], low[w])
            elif w in on:
                low[v] = min(low[v], index[w])
        if low[v] == index[v]:
            comp = []
            while True:
                w = stack.pop()
                on.discard(w)
                comp.append(w)
                if w == v:
                    break
            if len(comp) > 1:
                out.append(tuple(sorted(comp)))

    for v in sorted(nodes):
        if v not in index:
            visit(v)
    return sorted(out)


def check_module_cycles(src, today=None, allow=None):
    """Không có vòng phụ thuộc giữa module cấp cao ngoài `allow` (mặc định `CYCLE_ALLOW`)."""
    src = Path(src)
    if not src.is_dir():
        return [f"không thấy thư mục {src}"]
    allow = CYCLE_ALLOW if allow is None else allow
    today = today or date.today()
    errors = []
    allowed = {}
    for entry in allow:
        key = tuple(sorted(entry["modules"]))
        try:
            until = date.fromisoformat(entry["until"])
        except (KeyError, ValueError):
            errors.append(f"ngoại lệ vòng {key}: thiếu hoặc sai `until` (ISO yyyy-mm-dd)")
            continue
        if not str(entry.get("reason", "")).strip():
            errors.append(f"ngoại lệ vòng {key}: thiếu `reason`")
            continue
        if until < today:
            errors.append(f"ngoại lệ vòng {key} đã quá hạn {entry['until']}: gỡ vòng hoặc gia hạn có lý do")
            continue
        allowed[key] = entry
    edges = module_edges(src)
    adj = {}
    for a, b in edges:
        adj.setdefault(a, set()).add(b)
    nodes = set(adj) | {b for a, b in edges}
    comps = _sccs(nodes, adj)
    for key in sorted(set(allowed) - set(comps)):
        errors.append(
            f"ngoại lệ vòng {key} không còn khớp vòng nào trong mã: gỡ mục khỏi CYCLE_ALLOW hoặc sửa đúng tập module "
            "còn lại trong vòng"
        )
    for comp in comps:
        if comp in allowed:
            continue
        inside = sorted((a, b) for (a, b) in edges if a in comp and b in comp)
        detail = "; ".join(f"{a}->{b} ({edges[(a, b)][0][0]}:{edges[(a, b)][0][1]})" for a, b in inside)
        errors.append(f"vòng phụ thuộc giữa module {', '.join(comp)}: {detail}")
    return errors


_PUB_DECL = re.compile(
    r"^[ \t]*pub[ \t]+(?:(?:async|const|unsafe)[ \t]+)*(fn|struct|enum|trait|type|const|static|use)[ \t]+(\w+)", re.M
)
_EXTERNAL_USE = re.compile(r"\buse\s+(?:wgpu|winit)::([^;]*);")
_EXTERNAL_PATH = re.compile(r"\b(?:wgpu|winit)::")


def _external_names(text):
    """Tên (hoặc bí danh) nhập từ `wgpu`/`winit` bằng `use`: dùng tên trần trong chữ ký vẫn là lộ kiểu."""
    names = set()
    for m in _EXTERNAL_USE.finditer(text):
        stmt = re.sub(r"\b\w+\s+as\s+(\w+)", r"\1", m.group(1))  # `X as Y` chỉ gắn tên `Y` vào phạm vi
        names |= set(re.findall(r"\b([A-Z]\w*)\b", stmt))
    return names


def _pub_fields(body):
    """Văn bản kiểu của từng trường `pub name: Type` trong thân struct (Type kết thúc ở `,` ngoài cặp ngoặc/`<>`)."""
    fields = []
    for m in re.finditer(r"\bpub\s+\w+\s*:\s*", body):
        depth, j = 0, m.end()
        while j < len(body):
            c = body[j]
            if c in "<([{":
                depth += 1
            elif c in ">)]}":
                if depth == 0:
                    break
                depth -= 1
            elif c == "," and depth == 0:
                break
            j += 1
        fields.append(body[m.start():j])
    return fields


def check_public_api(src, allow=None):
    """Chữ ký/trường `pub` của API công khai không được nhắc kiểu `wgpu::`/`winit::` (hoặc tên đã nhập từ chúng).

    `allow`: danh sách chuỗi `"tệp.rs:tên_mục"` được miễn (kèm lý do ở chỗ gọi). Mặc định không miễn mục nào.
    """
    src = Path(src)
    lib = src / "lib.rs"
    if not lib.is_file():
        return [f"không thấy {lib}"]
    lib_text = _strip_comments(lib.read_text(encoding="utf-8"))
    public_mods = set(re.findall(r"^pub mod (\w+);", lib_text, re.M))
    reexported = set()
    for m in re.finditer(r"^pub use ([^;]+);", lib_text, re.M):
        reexported |= set(re.findall(r"\b([A-Z]\w*)\b", m.group(1)))
        if re.search(r"\b(?:wgpu|winit)::", m.group(1)):
            return [f"lib.rs: `pub use` re-export kiểu wgpu/winit: {m.group(0).strip()}"]
    allow = set(allow or ())
    errors = []
    for path in sorted(src.rglob("*.rs")):
        mod = _module_of(path, src)
        if mod == "lib":
            continue
        text = _source(path)
        external = _external_names(text)
        name_pat = re.compile(r"\b(" + "|".join(map(re.escape, sorted(external))) + r")\b") if external else None
        for m in _PUB_DECL.finditer(text):
            kind, name = m.groups()
            if not (mod in public_mods or name in reexported):
                continue
            if f"{path.name}:{name}" in allow:
                continue
            end = len(text)
            for ch in "{;":
                k = text.find(ch, m.end())
                if k != -1:
                    end = min(end, k)
            body = ""
            if kind in ("struct", "enum") and text[end:end + 1] == "{":
                depth, j = 1, end + 1
                while j < len(text) and depth:
                    depth += (text[j] == "{") - (text[j] == "}")
                    j += 1
                body = text[end:j]
                if kind == "struct":  # chỉ trường `pub`; enum thì mọi biến thể là công khai
                    body = "\n".join(_pub_fields(body))
            sig = text[m.start():end] + body
            hit = _EXTERNAL_PATH.search(sig) or (name_pat.search(sig) if name_pat else None)
            if hit:
                line = text.count("\n", 0, m.start()) + 1
                errors.append(
                    f"{path.as_posix()}:{line}: API công khai `{kind} {name}` lộ kiểu `{hit.group(0).rstrip(':')}` "
                    "của wgpu/winit trong chữ ký"
                )
    return errors


def check_workspace_modules(metadata, today=None, allow=None):
    errors = []
    for pkg in metadata["packages"]:
        if pkg["name"] == ENGINE:
            src = Path(pkg["manifest_path"]).parent / "src"
            errors += check_module_cycles(src, today, allow) + check_public_api(src)
    return errors


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=".")
    ap.add_argument(
        "--no-cycle-allow", action="store_true",
        help="bỏ mọi ngoại lệ trong CYCLE_ALLOW (chặt hơn; dùng cho test với cây mã giả, không có vòng thật của repo)",
    )
    args = ap.parse_args(argv)
    # Console Windows mặc định cp1252 không in được tiếng Việt.
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=Path(args.root), capture_output=True, text=True, check=False,
    )
    if out.returncode != 0:
        print("cargo metadata thất bại:\n" + out.stderr, file=sys.stderr)
        return 2
    metadata = json.loads(out.stdout)
    if not any(p["name"] == ENGINE for p in metadata["packages"]):
        print(f"Không thấy crate `{ENGINE}` trong workspace tại {args.root}: sai --root?", file=sys.stderr)
        return 2
    errors = check_crate_dag(metadata) + check_workspace_os_api(metadata) + check_workspace_modules(metadata, allow=[] if args.no_cycle_allow else None)
    if errors:
        print("Vi phạm ranh giới kiến trúc:")
        for e in errors:
            print("  - " + e)
        return 1
    print("Ranh giới kiến trúc: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
