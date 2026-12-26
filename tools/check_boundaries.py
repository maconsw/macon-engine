#!/usr/bin/env python3
"""Kiểm tra ranh giới kiến trúc của macon-engine (docs/architecture/DEPENDENCY_RULES.md, ADR 0009).

Bản dành cho repo `macon-engine`; repo `macon-ui` có bản riêng (cùng cách chạy).
Sáu kiểm tra:
  1. Engine không phụ thuộc crate Macon nào (đặc biệt `macon-ui`, `macon-inspector`): phụ thuộc một chiều UI -> Engine.
  2. API riêng của OS (kể cả raw window handle và phần mở rộng theo nền tảng của winit) chỉ được dùng trong
     module `platform`; các module khác (render, geometry, input, ...) không dùng trực tiếp.
  3. Không có vòng phụ thuộc giữa các module cấp cao của `crates/macon-engine/src` (đồ thị `crate::x`). Vòng đã biết
     nằm trong `CYCLE_ALLOW`, mỗi mục có lý do và hạn; quá hạn hoặc vòng lớn thêm đều là lỗi.
  4. Kiểu `wgpu`/`winit`/`glam` không lộ trong chữ ký `pub` của API công khai (kiểm bằng văn bản, xem giới hạn ở `check_public_api`).
  5. Khoá hướng phụ thuộc của lớp runtime (`LAYER_RULES`): `runtime/` và `headless` không import `platform`, `render`/GPU,
     `winit`, `wgpu`; `platform` và `gpu` phụ thuộc runtime, không ngược lại (xem `check_layers`).
  6. Seam thời gian (ADR 0018 QĐ-2): `std::time::Instant` chỉ được nêu trong `src/time.rs`; mã khác (trừ test) lấy
     `crate::time::Instant` (xem `check_std_instant`).

Đồ thị module (kiểm tra 3 và 5) lấy từ `tools/rust_scan.py`; `tools/generate_codemap.py` dùng chung bộ quét nhưng ở
chế độ thường, nên CODEMAP có thể ít cạnh hơn đồ thị bảo thủ ở đây (xem dưới). Cây module
theo `mod x;` từ `lib.rs` (`foo.rs` + thư mục `foo/`, `foo/mod.rs`, `#[path]`); cạnh qua `crate::x` (cả trong biểu thức),
nhóm `use crate::{a, b::c}`, `super::`/`self::` quy về module cấp cao, bí danh `use .. as x`, `pub use`, tên re-export
ở `lib.rs`, `$crate::x` viết sẵn trong macro, `mod x { }` nội tuyến ở `lib.rs`; bỏ comment, chuỗi, các phạm vi
`cfg(test)` (bảng ở đầu `tools/rust_scan.py`: `#![cfg(test)]` trong `mod x { }` chỉ bỏ khối đó) và tệp chỉ nạp trong
phạm vi `cfg(test)` (tệp nạp cả trong test lẫn production vẫn tính). `use crate::x::*` tính là cạnh tới
`x`. Không thấy đường dẫn do macro ghép. Đồ thị dùng chế độ bảo thủ (`conservative=True`): một tệp còn thuộc module
theo đường dẫn dưới `src/` (như bộ quét cũ), `crate::x` luôn là cạnh tới tên `x` theo chữ, kể cả khi `x` không phải
module khai báo, và kết quả parser `use` được hợp với bộ quét cũ nguyên văn (`rust_scan.legacy_refs`) cùng mọi tên
module trong câu `use` mà parser không đọc trọn (`rust_scan.malformed_refs`); nên không ít cạnh hơn bộ quét cũ, trừ
mã test-only, comment và chuỗi. Phần "crate ngoài" của kiểm
tra 5 quét mọi tệp của module (mọi ngữ cảnh nạp, kể cả test-only), chỉ bỏ comment, chuỗi và phần `#[cfg(test)]`.
Kiểm tra 4 (kiểm tra văn bản) chỉ xét mục `pub` trong module `pub mod` của `lib.rs`, các tên được `pub use` ở `lib.rs` và
mục viết trong `lib.rs` (ở gốc hay trong `pub mod`
nội tuyến), cùng phần lộ ra qua `pub use` từ gốc crate hay module `pub` (`_Names.glob_exposed`). Bí danh, `pub use` và `type` cấp
module được lần theo qua các tệp (`_Names`). Mọi khối `impl` có kiểu `Self` là kiểu công khai (viết ở module nào cũng
vậy) được xét: `pub fn`/`pub const` của `impl` riêng, và kiểu liên kết cùng chữ ký `fn` của `impl Trait`, trừ khi trait
là trait của crate không công khai. Không thấy kiểu lộ qua macro, `impl` tổng quát (`impl<T> .. for T`), `const` liên
kết của `impl Trait`, ràng buộc trên đầu khối `impl` (`impl<T: Into<wgpu::X>> ..`), `impl From<KiểuCôngKhai> for wgpu::X`,
hay `pub` trong module riêng tư không được re-export. Ngoại lệ duy nhất: `AndroidApp` ở
`platform/android.rs` (`PUBLIC_REEXPORT_ALLOW`).

Dùng:  python tools/check_boundaries.py [--root .]
Thoát 0 nếu sạch, 1 nếu có vi phạm, 2 nếu không chạy được `cargo metadata` (lỗi, không thấy `cargo`, hoặc quá
`CARGO_METADATA_TIMEOUT` giây).
"""
import argparse
import json
import re
import subprocess
import sys
from datetime import date
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rust_scan as rs  # noqa: E402  (bộ quét văn bản Rust và đồ thị module dùng chung với generate_codemap.py)

ENGINE = "macon-engine"
# Chỉ module này của macon-engine được dùng API OS.
PLATFORM_MODULE = "platform"
# Đường dẫn Rust (đứng trước `::`) coi là API OS. `winit::platform::` là phần mở rộng theo nền tảng của winit;
# `raw_window_handle::` (kể cả `winit::raw_window_handle::`) là handle thô của cửa sổ/display.
OS_PATHS = (
    "windows", "windows_sys", "winapi", "objc2", "ndk", "jni", "web_sys", "raw_window_handle",
    # Icon khay (ADR 0024): Win32 và D-Bus.
    "tray_icon", "muda", "winmsg_executor", "ksni",
)

# Giới hạn chờ `cargo metadata --no-deps` (giây): không đọc mạng, bình thường xong trong vài giây.
CARGO_METADATA_TIMEOUT = 120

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
# Hiện rỗng: A4 gỡ vòng cuối (frame/render/text_render/viewport) bằng cách gom GPU vào module `gpu` và đưa phần dùng
# chung xuống module lá; mọi vòng mới đều là lỗi.
CYCLE_ALLOW = []

def _strip_comments(text):
    return "\n".join(_LINE_COMMENT.sub("", line) for line in text.splitlines())


def _source(path):
    """Mã của tệp: comment, chuỗi và phần `#[cfg(test)]` thành khoảng trắng (giữ vị trí và số dòng)."""
    return rs.strip_cfg_test(rs.mask(rs.read_source(path)))


def _module_of(path, src):
    first = path.relative_to(src).parts[0]
    return first[:-3] if first.endswith(".rs") else first


def module_edges(src):
    """Cạnh `a -> b` giữa các module cấp cao (khác nhau) của cây `src`, theo `rust_scan.module_edges` ở chế độ bảo
    thủ (không tính mã test; không bao giờ ít cạnh hơn bộ quét theo đường dẫn + `crate::x` cũ). Trả
    {(a, b): [(tệp, dòng)]}."""
    return rs.module_edges(rs.Crate(src), conservative=True)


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
# Crate ngoài mà kiểu của nó không được lộ ở API công khai. `glam`: ADR 0020 QĐ-10 (ma trận là `[[f32; 4]; 4]`). Bốn crate
# cuối: icon khay, ADR 0024 QĐ-4.
_EXTERNAL_CRATES = ("wgpu", "winit", "glam", "tray_icon", "muda", "winmsg_executor", "ksni")
_EXTERNAL_LABEL = "/".join(_EXTERNAL_CRATES)
_EXTERNAL = "(?:" + "|".join(_EXTERNAL_CRATES) + ")"
_EXTERNAL_PATH = re.compile(rf"\b{_EXTERNAL}::|\buse\s+{_EXTERNAL}\b")
_EXTERN_CRATE = re.compile(r"(?:\b(pub)\s+)?\bextern\s+crate\s+(?:r#)?(\w+)(?:\s+as\s+(\w+))?\s*;")


def _external_imports(text):
    """Những gì `text` (đã che) nhập từ `wgpu`/`winit`/`glam`: (tên, imports, globs).

    `tên`: tên hoặc bí danh đưa vào phạm vi (kể cả bí danh của chính crate, và `use` đi tiếp qua bí danh đó).
    `imports`: [(vị trí, có `pub` trần, tên gắn, đường dẫn)] của `use`/`extern crate`. `globs`: [(vị trí, đường dẫn)]."""
    leaves, imports, globs, names = [], [], [], set()
    for m in _EXTERN_CRATE.finditer(text):
        public, crate, alias = m.groups()
        if crate in _EXTERNAL_CRATES:
            names.add(alias or crate)
            imports.append((m.start(), bool(public), alias or crate, crate))
    for st in rs.use_statements(text):
        for segs, alias, _pos in st.leaves:
            if len(segs) > 1 and segs[-1] == "self":
                segs = segs[:-1]
            leaves.append((st.start, st.vis == "pub", segs, alias))
    while leaves:  # lặp vì bí danh có thể khai báo sau câu dùng nó
        rest = []
        for leaf in leaves:
            pos, public, segs, alias = leaf
            if segs[0] not in _EXTERNAL_CRATES and segs[0] not in names:
                rest.append(leaf)
            elif segs[-1] == "*":
                globs.append((pos, "::".join(segs)))
            else:
                name = alias or segs[-1]
                if name != "_":
                    names.add(name)
                imports.append((pos, public, name, "::".join(segs)))
        if len(rest) == len(leaves):
            break
        leaves = rest
    return names, imports, globs


def _name_pattern(names):
    """Mẫu tìm tên đã nhập trong chữ ký: kiểu (viết hoa) khớp tên trần; module/bí danh crate chỉ khớp đầu đường dẫn."""
    parts = [rf"\b{n}\b" if n[0].isupper() else rf"(?<![\w:]){n}::" for n in sorted(names - {"_"})]
    return re.compile("|".join(parts)) if parts else None


def _trait_body(text, start):
    """Thân trait mở tại `text[start] == "{"`, bỏ nội dung mọi khối lồng (thân mặc định không thuộc chữ ký)."""
    out, depth = [], 0
    for c in text[start:]:
        depth -= c == "}"
        if depth <= 1:
            out.append(c)
        depth += c == "{"
        if depth == 0:
            break
    return "".join(out)


def _pub_fields(body):
    """Văn bản kiểu của từng trường `pub name: Type` trong thân struct (Type kết thúc ở `,` ngoài cặp ngoặc/`<>`)."""
    fields = []
    for m in re.finditer(r"\bpub\s+\w+\s*:\s*", body):
        depth, j = 0, m.end()
        while j < len(body):
            c = body[j]
            if body.startswith("->", j):  # `>` của `fn() -> T` không đóng ngoặc nào
                j += 2
                continue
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



# Ngoại lệ HẸP của kiểm tra 4 (issue #296, changes/WP-MOBILE.md M1): vòng lặp sự kiện trên Android bắt buộc có
# `AndroidApp`, nên API công khai phải nêu kiểu đó. Mỗi mục: tệp (tương đối `src/`) -> đúng MỘT câu `pub use`, so nguyên
# văn. Câu đó bị bỏ qua, và vì vậy tên nó nhập dùng được trong chữ ký của CHÍNH tệp đó; mọi thứ khác vẫn bị bắt.
PUBLIC_REEXPORT_ALLOW = {"platform/android.rs": "pub use winit::platform::android::activity::AndroidApp;"}


_SIGNATURE_TOKEN = re.compile(r"->|[()\[\]{}<>;]")


def _signature_end(text, start):
    """Vị trí `{` mở thân hoặc `;` kết mục của chữ ký bắt đầu tại `start`. `;` trong `[T; N]` và `{` trong tham số
    const (`[u8; {N}]`, `W<{ N }>`) không kết thúc chữ ký. `<`/`>` chỉ được xét cho `{`, vì trong biểu thức khởi tạo
    của `const` chúng là phép so sánh."""
    depth = angle = 0
    for m in _SIGNATURE_TOKEN.finditer(text, start):
        c = m.group()
        if c == "{" and depth == 0 and angle == 0 or c == ";" and depth == 0:
            return m.start()
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        elif c == "<" and depth == 0:
            angle += 1
        elif c == ">" and depth == 0:
            angle = max(0, angle - 1)
    return len(text)


_TYPE_ALIAS = re.compile(r"(?<![\w$#])type\s+(?:r#)?(\w+)")
_DECLARED = re.compile(r"(?<![\w$#])(?:struct|enum|trait|union|mod)\s+(?:r#)?(\w+)")
_PUB_MOD = re.compile(r"(?<![\w$#])pub\s+mod\s+(?:r#)?(\w+)")
_ANY_PATH = re.compile(r"(?:r#)?[^\W\d]\w*(?:\s*::\s*(?:r#)?[^\W\d]\w*)*")


class _Names:
    """Tên ở cấp module của cả crate, để thấy kiểu của crate ngoài đi qua `use`, `pub use` hay `type` khai ở tệp khác.

    `walk(scope, segments)` lần theo đường dẫn viết ở module `scope`: trả None nếu nó dẫn tới crate ngoài, ngược lại
    trả đường dẫn module tuyệt đối (tuple). `type` trong `impl`/`fn` không tính (kiểu liên kết, kiểu cục bộ)."""

    def __init__(self, crate, texts):
        """`texts`: {rel: mã đã che và bỏ `cfg(test)`} của các tệp production."""
        self.external, self.bindings, self.types, self.declared, self.globs = set(), {}, {}, set(), {}
        self.modules, self.pub_mods, self.pub_uses = set(), {}, {}
        self.inline = {}
        for rel, text in texts.items():
            self.inline[rel] = rs._inline_mods(text)
            depth = rs._Depth(text)
            at_module = lambda pos: depth.at(pos) == sum(s[0] < pos < s[1] for s in self.inline[rel])
            path = tuple(crate.files[rel].modpath)
            self.modules.update(path[:n] for n in range(len(path) + 1))
            self.modules.update(self.scope(crate, rel, s[0] + 1) for s in self.inline[rel])
            for m in _PUB_MOD.finditer(text):
                if at_module(m.start()):
                    self.pub_mods.setdefault(self.scope(crate, rel, m.start()), []).append(m.group(1))
            for st in rs.use_statements(text):
                if not at_module(st.start):
                    continue
                scope = self.scope(crate, rel, st.start)
                for segs, alias, _pos in st.leaves:
                    if len(segs) > 1 and segs[-1] == "self":
                        segs = segs[:-1]
                    if st.vis == "pub":
                        self.pub_uses.setdefault(scope, []).append(segs)
                    if segs[-1] == "*":
                        self.globs.setdefault(scope, []).append(segs[:-1])
                    elif (alias or segs[-1]) != "_":
                        self.bindings[(scope, alias or segs[-1])] = segs
            for m in _EXTERN_CRATE.finditer(text):
                if m.group(2) in _EXTERNAL_CRATES:
                    self.external.add((self.scope(crate, rel, m.start()), m.group(3) or m.group(2)))
            for m in _DECLARED.finditer(text):
                if at_module(m.start()):
                    self.declared.add((self.scope(crate, rel, m.start()), m.group(1)))
            for m in _TYPE_ALIAS.finditer(text):
                if at_module(m.start()):
                    rhs = text[m.end():_signature_end(text, m.end())].partition("=")[2]
                    self.types[(self.scope(crate, rel, m.start()), m.group(1))] = rhs

    def scope(self, crate, rel, pos):
        """Đường dẫn module (tuple) tại vị trí `pos` của tệp `rel`."""
        names = [s[2] for s in self.inline[rel] if s[0] < pos < s[1]]
        return tuple(crate.files[rel].modpath + names)

    def glob_exposed(self, public_mods):
        """(module, mục): phần của crate lộ ra qua `pub use` viết ở gốc crate hay module `pub` (`public_mods`).
        `module`: tập đường dẫn module mà MỌI mục `pub` là công khai (gồm `pub mod` và `pub use ..::*` bên trong, bắc
        cầu) và module được re-export đích danh; `mục`: {(module, tên)} được re-export đích danh, hay là enum bị
        `pub use ..::E::*`."""
        modules, items = set(), set()
        todo = [
            (scope, segs) for scope, uses in self.pub_uses.items() for segs in uses
            if not scope or scope[0] in public_mods
        ]
        while todo:
            scope, segs = todo.pop()
            glob = segs[-1] == "*"
            target = self.walk(scope, segs[:-1] if glob else segs) if segs != ["*"] else None
            if not target:  # crate ngoài (đã báo ở chỗ `use`)
                continue
            if target not in self.modules:
                items.add((target[:-1], target[-1]))  # glob trên enum: cả enum lộ ra
            elif target not in modules:
                modules.add(target)
                todo += [(target, use) for use in self.pub_uses.get(target, ())]
                todo += [(target, [name]) for name in self.pub_mods.get(target, ())]
        return modules, items

    def walk(self, scope, segments, seen=frozenset()):
        head, rest = segments[0], list(segments[1:])
        if head in ("crate", "$crate"):
            current = ()
        elif head == "self":
            current = scope
        elif head == "super":
            current = scope[:-1]
            while rest[:1] == ["super"]:
                current, rest = current[:-1], rest[1:]
        elif head in _EXTERNAL_CRATES:
            return None
        else:
            current, rest = scope, [head] + rest
        for name in rest:
            current = self.lookup(current, name, seen)
            if current is None:
                return None
        return current

    def lookup(self, module, name, seen=frozenset()):
        """Như `walk`, cho một tên trong `module`."""
        key = (module, name)
        here = module + (name,)
        if key in seen:
            return here
        seen = seen | {key}
        if key in self.external:
            return None
        if key in self.types:
            return None if self.mentions_external(module, self.types[key], seen) else here
        if key in self.bindings:
            segs = self.bindings[key]
            if segs == [name]:  # `use winit;`
                return None if name in _EXTERNAL_CRATES else here
            return self.walk(module, segs, seen)
        if key not in self.declared:
            for target in self.globs.get(module, ()):
                base = self.walk(module, target, seen)
                if base is None:
                    continue
                found = self.lookup(base, name, seen)
                if found != base + (name,) or any((base, name) in t for t in (self.types, self.declared)):
                    return found
        return here

    def mentions_external(self, scope, text, seen=frozenset()):
        """Đường dẫn đầu tiên trong `text` dẫn tới crate ngoài, hoặc None. Một định danh đơn chỉ xét khi viết hoa (như
        `_name_pattern`), để tên tham số hay trường không trùng nhầm tên module."""
        for m in _ANY_PATH.finditer(text):
            segs = [rs._unraw(s.strip()) for s in m.group().split("::")]
            if (len(segs) > 1 or segs[0][0].isupper()) and self.walk(scope, segs, seen) is None:
                return m.group()
        return None


_IMPL_ITEM = re.compile(r"(?<![\w$#])(?:(pub)\s+)?(?:(?:async|const|unsafe)\s+)*(fn|const|type)\s+(?:r#)?(\w+)")
_TYPE_PATH = re.compile(r"(?:&\s*(?:'\w+\s*)?(?:mut\s+)?|dyn\s+)*(?:::\s*)?([\w#$]+(?:\s*::\s*[\w#$]+)*)\s*(?:<|$)")


def _resolve_type(table, scope, text):
    """Đường dẫn tuyệt đối (tuple) của kiểu hay trait viết là `text` ở module `scope`, đi tiếp qua bí danh `type`; None
    nếu `text` không phải đường dẫn đơn giản (tuple, slice) hay dẫn tới crate ngoài."""
    target, seen = None, set()
    while True:
        m = _TYPE_PATH.match(text.strip())
        if not m:
            return target
        found = table.walk(scope, [rs._unraw(s.strip()) for s in m.group(1).split("::")])
        if found is None or found in seen or (found[:-1], found[-1]) not in table.types:
            return found
        seen.add(found)
        target, scope, text = found, found[:-1], table.types[(found[:-1], found[-1])]


def _impl_items(text):
    """Mục trực tiếp của mọi khối `impl` trong `text` (đã che): (phần đầu (trait, Self), vị trí `impl`, match)."""
    depth = rs._Depth(text)
    for m in rs._IMPL.finditer(text):
        before = text[:m.start()].rstrip()
        if before and before[-1] not in "};]{":
            continue  # `impl Trait` trong kiểu
        brace = _signature_end(text, m.end())
        if text[brace:brace + 1] != "{":
            continue
        header = rs.impl_parts(text[m.end():brace])
        inside = depth.at(brace) + 1
        for item in _IMPL_ITEM.finditer(text, brace + 1, rs._match_brace(text, brace)):
            if depth.at(item.start()) == inside:
                yield header, m.start(), item


def check_public_api(src, allow=None):
    """Chữ ký/trường `pub` của API công khai không được nhắc kiểu `wgpu::`/`winit::`/`glam::` (hoặc tên đã nhập từ chúng),
    gồm chữ ký trong `pub trait`; không `pub use`/`pub extern crate` chúng. Glob (`use glam::*`) bị cấm ở mọi tệp không
    phải test-only, vì không biết nó đưa tên nào vào phạm vi.

    `allow`: danh sách chuỗi `"tệp.rs:tên_mục"` được miễn (kèm lý do ở chỗ gọi). Mặc định không miễn mục nào.
    """
    src = Path(src)
    lib = src / "lib.rs"
    if not lib.is_file():
        return [f"không thấy {lib}"]
    lib_text = _strip_comments(lib.read_text(encoding="utf-8"))
    public_mods = set(re.findall(r"^pub mod (\w+);", lib_text, re.M))
    reexported, lib_names = set(), set()
    for m in re.finditer(r"^pub use ([^;]+);", lib_text, re.M):
        reexported |= set(re.findall(r"\b([A-Z]\w*)\b", m.group(1)))
        lib_names |= set(re.findall(r"\w+", m.group(1)))
    allow = set(allow or ())
    errors = []
    crate = rs.Crate(src)
    paths = {path.relative_to(src).as_posix(): path for path in sorted(src.rglob("*.rs"))}
    texts = {rel: _source(path) for rel, path in paths.items()}
    table = _Names(crate, {rel: t for rel, t in texts.items() if not crate.files[rel].test_only})
    public_mods |= set(table.pub_mods.get((), ()))  # gồm cả `pub mod a { }` nội tuyến ở `lib.rs`
    exposed, exposed_items = table.glob_exposed(public_mods)
    # Kiểu/trait công khai và mọi trait của crate (đường dẫn tuyệt đối), cho lượt xét `impl` sau vòng lặp.
    public_types, traits, checked, per_file = set(), set(), set(), []

    def report(rel, text, allowed_names, scope, start, head_end, body, kind, name, name_pat):
        """Báo nếu chữ ký `text[start:end]` + `body` của mục `kind name` nhắc kiểu ngoài."""
        end = _signature_end(text, head_end)
        sig = text[start:end] + body
        found = _EXTERNAL_PATH.search(sig) or (name_pat.search(sig) if name_pat else None)
        hit = found.group(0).rstrip(":") if found else None
        if not hit and scope is not None:
            # Bỏ phần đầu `pub <loại> <tên>`: tên của chính mục không phải một chỗ nhắc kiểu.
            rest = text[head_end:end] + body
            if allowed_names:  # tên của ngoại lệ `PUBLIC_REEXPORT_ALLOW`, chỉ trong chính tệp đó
                rest = re.sub(rf"\b(?:{'|'.join(allowed_names)})\b", "", rest)
            hit = table.mentions_external(scope, rest)
        if hit:
            line = text.count("\n", 0, start) + 1
            errors.append(
                f"{paths[rel].as_posix()}:{line}: API công khai `{kind} {name}` lộ kiểu `{hit}` "
                f"của {_EXTERNAL_LABEL} trong chữ ký"
            )

    for rel, path in paths.items():
        mod = _module_of(path, src)
        text = texts[rel]
        test_only = crate.files[rel].test_only
        stmt = PUBLIC_REEXPORT_ALLOW.get(rel)
        allowed_names = set()
        if stmt:
            allowed_names = _external_imports(stmt)[0]
            text = text.replace(stmt, " " * len(stmt))  # giữ độ dài để số dòng không lệch
        external, imports, globs = _external_imports(text)
        # `pub use` một bí danh hay `type` của crate ngoài khai ở tệp khác. `lib.rs` không cần: tên nó re-export đã làm
        # chỗ khai báo bị xét (`lib_names`, `reexported`), báo thêm ở đây là báo hai lần.
        if not test_only and mod != "lib":
            for st in rs.use_statements(text):
                for segs, alias, _pos in st.leaves:
                    if st.vis == "pub" and segs[-1] != "*" and segs[0] not in _EXTERNAL_CRATES:
                        if table.walk(table.scope(crate, rel, st.start), segs) is None:
                            imports.append((st.start, True, alias or segs[-1], "::".join(segs)))
        at = lambda pos: f"{path.as_posix()}:{text.count(chr(10), 0, pos) + 1}"
        scope_at = lambda pos: None if test_only else table.scope(crate, rel, pos)
        if not test_only:
            for pos, target in globs:
                errors.append(f"{at(pos)}: glob `{target}` của {_EXTERNAL_LABEL} không kiểm được: nhập từng tên")
        reported = set()
        for pos, public, bound, target in imports:
            if not public or pos in reported or f"{path.name}:{bound}" in allow:
                continue
            if mod == "lib" or mod in public_mods or bound in lib_names or scope_at(pos) in exposed:
                reported.add(pos)
                errors.append(f"{at(pos)}: `pub` re-export `{target}` của {_EXTERNAL_LABEL}")
        name_pat = _name_pattern(external)
        if not test_only:
            per_file.append((rel, text, allowed_names, name_pat))
            for m in _DECLARED.finditer(text):
                if m.group(0).startswith("trait"):
                    traits.add(scope_at(m.start()) + (m.group(1),))
        for m in _PUB_DECL.finditer(text):
            kind, name = m.groups()
            if kind == "use":
                continue  # đã xét theo cây `use` ở trên
            scope = scope_at(m.start())
            if mod == "lib":  # mã viết trong `lib.rs`: ở gốc crate, hay trong `pub mod` nội tuyến
                named = scope is not None and (not scope or scope[0] in public_mods)
            else:
                named = mod in public_mods or name in reexported
            if not (named or scope in exposed or (scope, name) in exposed_items):
                continue
            if kind in ("struct", "enum", "trait", "type") and scope is not None:
                public_types.add(scope + (name,))
            checked.add((rel, m.start(2)))
            if f"{path.name}:{name}" in allow:
                continue
            end = _signature_end(text, m.end())
            body = ""
            if kind in ("struct", "enum") and text[end:end + 1] == "{":
                depth, j = 1, end + 1
                while j < len(text) and depth:
                    depth += (text[j] == "{") - (text[j] == "}")
                    j += 1
                body = text[end:j]
                if kind == "struct":  # chỉ trường `pub`; enum thì mọi biến thể là công khai
                    body = "\n".join(_pub_fields(body))
            elif kind == "trait" and text[end:end + 1] == "{":
                body = _trait_body(text, end)
            report(rel, text, allowed_names, scope, m.start(), m.end(), body, kind, name, name_pat)
    for rel, text, allowed_names, name_pat in per_file:
        for (trait, self_type), impl_pos, m in _impl_items(text):
            scope = table.scope(crate, rel, impl_pos)
            public, kind, name = m.groups()
            if _resolve_type(table, scope, self_type) not in public_types:
                continue
            if trait is None:
                if not public:
                    continue
            else:
                target = _resolve_type(table, scope, trait)
                if kind == "const" or target in traits and target not in public_types:
                    continue
            if (rel, m.start(3)) in checked or f"{paths[rel].name}:{name}" in allow:
                continue
            body = ""
            if trait is not None:  # header cũng là chữ ký: `impl From<wgpu::Error> for T`
                body = " " + trait
            report(rel, text, allowed_names, scope, m.start(), m.end(), body, kind, name, name_pat)
    return errors


# Lớp runtime (A3): vòng lặp, hẹn giờ, thời gian ảo, input, ngữ cảnh. Không biết cửa sổ hay GPU; `platform` (winit) và
# `gpu` (wgpu, A4) đứng trên nó. Mỗi luật: module `forbid` (không được có cạnh `crate::<m>`), crate ngoài `external`
# (không được dùng đường dẫn `winit::`/`wgpu::`), và `reason` (in kèm khi vi phạm).
_GPU_MODULES = ("gpu", "offscreen")  # gpu/ (A4) gom render, khung, atlas chữ, viewport, timer; offscreen dùng gpu/
LAYER_RULES = {
    "runtime": {
        "forbid": ("platform", "headless") + _GPU_MODULES,
        "external": ("winit", "wgpu"),
        "reason": "runtime là lớp thấp nhất, không biết cửa sổ hay GPU; platform/headless/render đứng trên nó",
    },
    "headless": {
        # Ngoại lệ có chủ đích: headless dựng ảnh qua `offscreen` (đường vẽ không cửa sổ, wgpu nằm sau offscreen).
        # Không được đi tắt vào platform hoặc các module GPU khác, và không dùng winit/wgpu trực tiếp.
        "forbid": ("platform",) + tuple(m for m in _GPU_MODULES if m != "offscreen"),
        "external": ("winit", "wgpu"),
        "reason": "headless chỉ phụ thuộc runtime (và offscreen để dựng ảnh), không import gpu/platform trực tiếp hay dùng winit/wgpu",
    },
}


def check_layers(src, rules=None):
    """Khoá hướng phụ thuộc của các lớp trong `rules` (mặc định `LAYER_RULES`): cạnh `crate::x` tới module bị cấm và
    đường dẫn `winit::`/`wgpu::` trong mã của lớp đều là lỗi (báo tệp:dòng). Bỏ comment, chuỗi và phạm vi `cfg(test)`.
    Cạnh lấy từ `rust_scan.module_edges` (xem đầu tệp); phần crate ngoài quét mọi tệp của module, kể cả tệp test-only.
    Giới hạn: kiểm tra văn bản; module vắng trong cây thì luật không có gì để kiểm."""
    src = Path(src)
    if not src.is_dir():
        return [f"không thấy thư mục {src}"]
    rules = LAYER_RULES if rules is None else rules
    errors = []
    crate = rs.Crate(src)
    edges = rs.module_edges(crate, conservative=True)
    scopes = {}
    for layer in sorted(rules):
        rule = rules[layer]
        forbid = set(rule.get("forbid", ()))
        why = rule.get("reason", "")
        for (a, b), places in sorted(edges.items()):
            if a == layer and b in forbid:
                for path, line in places:
                    errors.append(f"{path}:{line}: lớp `{layer}` import `crate::{b}`: {why}")
        ext = tuple(rule.get("external", ()))
        if not ext:
            continue
        pat = re.compile(r"\b(" + "|".join(ext) + r")::|\buse\s+(" + "|".join(ext) + r")\b|\bextern\s+crate\s+(" + "|".join(ext) + r")\b")
        for rel in sorted(crate.files):
            f = crate.files[rel]
            text = f.code
            if rel not in scopes:  # mọi ngữ cảnh nạp tệp, kể cả test-only và ngữ cảnh theo đường dẫn
                scopes[rel] = rs.modules_at(crate, f, text, conservative=True, include_tests=True)
            for m in pat.finditer(text):
                if layer not in scopes[rel](m.start()):
                    continue
                name = next(g for g in m.groups() if g)
                line = text.count("\n", 0, m.start()) + 1
                errors.append(f"{f.path.as_posix()}:{line}: lớp `{layer}` dùng crate ngoài `{name}`: {why}")
    return errors


# Seam thời gian (ADR 0018 QĐ-2): tệp DUY NHẤT được nêu `std::time::Instant` (tương đối `src/`). Trên wasm32
# `std::time::Instant::now()` panic; mọi chỗ khác lấy `Instant` từ `crate::time`.
TIME_SEAM = "time.rs"
_STD_TIME = ["std", "time"]


def _names_std_instant(segments):
    """Đường dẫn đầy đủ (đã chuẩn hoá `r#`, bỏ `::` đầu) chỉ tới `std::time::Instant` (hay mục bên trong nó), hoặc là
    glob `std::time::*` (đưa `Instant` vào phạm vi). Bí danh không liên quan: `Duration as Instant` không vi phạm,
    `Instant as I` vi phạm."""
    return segments[:3] == _STD_TIME + ["Instant"] or segments == _STD_TIME + ["*"]


def _blank_leading_colons(code):
    """Thay `::` mở đầu đường dẫn (ký tự không trắng ngay trước không phải định danh hay `>`) bằng khoảng trắng, giữ
    độ dài: `::std::time::Instant::now()` thành đường dẫn `std::..` mà `rust_scan.paths_in` đọc được (bộ quét biểu
    thức không bắt đầu một đường dẫn ngay sau `::`). Bảo thủ: `<T>::std::..` cũng thành đường dẫn `std::..`."""
    out = list(code)
    for m in re.finditer(r"::", code):
        k = m.start() - 1
        while k >= 0 and code[k].isspace():
            k -= 1
        if k < 0 or not (code[k].isalnum() or code[k] in "_$>"):
            out[m.start()] = out[m.start() + 1] = " "
    return "".join(out)


def std_instant_refs(code):
    """Vị trí (đã sắp, không trùng) của mọi chỗ nêu `std::time::Instant` trong `code` (đã che comment/chuỗi). Dùng
    bộ quét chung `rust_scan`: câu `use` qua parser theo ngữ pháp (nhóm lồng, `self`, `::` đầu, `r#`, bí danh), báo
    tại đầu câu; đường dẫn trong biểu thức/kiểu, báo tại đoạn đầu. Fail-safe: câu `use` parser không phân tích trọn
    (`ok = False`) mà có định danh `Instant` bị báo (bảo thủ)."""
    code = _blank_leading_colons(code)
    stmts = rs.use_statements(code)
    found = set()
    for st in stmts:
        if any(_names_std_instant(segs) for segs, _alias, _pos in st.leaves) or (
            not st.ok and any(name == "Instant" for name, _pos in st.idents)
        ):
            found.add(st.start)
    found |= {p.pos for p in rs.paths_in(code, stmts) if not p.in_use and _names_std_instant(p.segments)}
    return sorted(found)


def check_std_instant(src):
    """Cấm `std::time::Instant` ngoài seam `TIME_SEAM` (ADR 0018 QĐ-2), theo đường dẫn đầy đủ (`std_instant_refs`).
    Bỏ comment, chuỗi, phạm vi `cfg(test)` và tệp chỉ nạp trong test (test chỉ chạy native, giữ `std`). Giới hạn:
    không phân giải tên; không thấy bí danh của module (`use std::time as t; t::Instant`,
    `use std::time; time::Instant`), đường dẫn do macro ghép, hay `core`/`alloc` (không có `Instant`). Chỉ quét
    `src/`: ví dụ và test tích hợp là chương trình native."""
    src = Path(src)
    if not src.is_dir():
        return [f"không thấy thư mục {src}"]
    errors = []
    crate = rs.Crate(src)
    for rel in sorted(crate.files):
        f = crate.files[rel]
        if rel == TIME_SEAM or f.test_only:
            continue
        text = f.code
        for pos in std_instant_refs(text):
            line = text.count("\n", 0, pos) + 1
            errors.append(
                f"{f.path.as_posix()}:{line}: `std::time::Instant` chỉ được nêu trong `{TIME_SEAM}` "
                "(seam thời gian, ADR 0018 QĐ-2): dùng `crate::time::Instant`"
            )
    return errors


def check_workspace_modules(metadata, today=None, allow=None):
    errors = []
    for pkg in metadata["packages"]:
        if pkg["name"] == ENGINE:
            src = Path(pkg["manifest_path"]).parent / "src"
            errors += (
                check_module_cycles(src, today, allow) + check_public_api(src) + check_layers(src) + check_std_instant(src)
            )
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
    cmd = ["cargo", "metadata", "--format-version", "1", "--no-deps"]
    try:
        out = subprocess.run(cmd, cwd=Path(args.root), capture_output=True, text=True, check=False, timeout=CARGO_METADATA_TIMEOUT)
    except subprocess.TimeoutExpired:
        print(f"`{' '.join(cmd)}` (thư mục {args.root}) quá {CARGO_METADATA_TIMEOUT} s, đã dừng.", file=sys.stderr)
        return 2
    except OSError as e:
        print(f"không chạy được `{' '.join(cmd)}` (thư mục {args.root}): {e}", file=sys.stderr)
        return 2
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
