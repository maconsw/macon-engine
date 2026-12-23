"""Kiểm và băm MỌI tệp đầu vào của một lượt đo (b9 fix8). run.sh gọi; danh sách tệp không viết tay.

  inputs.py verify  <gốc cây>
      Trước khi dựng: cây đo đúng từng byte với `.bench/manifest` do prepare.sh ghi (thiếu, thừa, khác, symlink ⇒ mã 1).
      Bỏ qua đúng `target` ở gốc (thư mục dựng) và chính manifest.
  inputs.py collect <gốc cây> <Off|Auto|path> --tree <nhãn> <thư mục cây> <tệp rustc -vV> <tệp .d>...  (một --tree mỗi cây)
      Sau khi dựng: tập tệp THẬT của từng cây = mọi tệp trong dep-info của cargo/rustc cho đúng nhị phân được đo (mã, mod,
      `#[path]`, `include_*!`, kể cả thư viện), cộng cấu hình dựng mà dep-info không ghi: `Cargo.toml` ở mọi thư mục cha
      (trong cây) của các tệp đó, `Cargo.lock`, `rust-toolchain[.toml]`, `.cargo/config[.toml]` của cây, của các thư mục
      chứa cây và của CARGO_HOME, và `rustc -vV` (kênh `stable` không cố định trình biên dịch). In bảng
      `KIT_INPUT <nhãn> <sha256> <tên>` rồi `INPUTS_SHA256=<băm của bảng>` (trường `inputs` của KIT_META).
      Từ chối (mã 1, không in băm) khi: tệp ngoài cây hay ngoài manifest, khác manifest (đổi trong lúc dựng); A' khác A ở
      bất kỳ đầu vào nào; B khác A ở đầu vào không phải mã sản phẩm (`src/`, `Cargo.toml`, `Cargo.lock`; Auto: thêm
      frame_report.rs, run.sh kiểm riêng dòng vá); cây path có đầu vào ngoài `examples/` mà HEAD khác A (`.bench/a-diff`).

Crate đăng ký (crates.io) không có trong dep-info của cargo: `Cargo.lock` giữ checksum và run.sh dựng `--locked`.
"""
import hashlib
import os
import re
import sys

ENGINE = "crates/macon-engine"
FRAME_REPORT = f"{ENGINE}/examples/frame_report.rs"
MANIFEST = ".bench/manifest"
MANIFEST_LINE = re.compile(r"([0-9a-f]{64}) [ *]\./(.+)")
CARGO_CONFIG = (".cargo/config", ".cargo/config.toml")
ROOT_CONFIG = ("Cargo.lock", "rust-toolchain", "rust-toolchain.toml") + CARGO_CONFIG
RUSTC = "[rustc -vV]"


class InputError(Exception):
    pass


def sha(path):
    try:
        with open(path, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()
    except OSError as e:
        raise InputError(f"không đọc được {path}: {e.strerror}") from None


def text_of(path):
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except (OSError, UnicodeDecodeError) as e:
        raise InputError(f"không đọc được {path}: {e}") from None


def read_manifest(top):
    """`.bench/manifest` ⇒ {tên tương đối: sha256}."""
    out = {}
    for line in text_of(os.path.join(top, MANIFEST)).splitlines():
        m = MANIFEST_LINE.fullmatch(line)
        if not m or m.group(2) in out:
            raise InputError(f"dòng manifest sai dạng hay lặp: {line!r}")
        out[m.group(2)] = m.group(1)
    if not out:
        raise InputError("manifest rỗng")
    return out


def verify(top):
    want, seen, bad = read_manifest(top), set(), []
    for d, dirs, files in os.walk(top):
        if d == top and "target" in dirs:
            dirs.remove("target")
        for name in dirs + files:
            path = os.path.join(d, name)
            rel = os.path.relpath(path, top).replace(os.sep, "/")
            if rel == MANIFEST or (name in dirs and not os.path.islink(path)):
                continue
            seen.add(rel)
            if os.path.islink(path) or not os.path.isfile(path):
                bad.append(f"không phải tệp thường: {rel}")
            elif rel not in want:
                bad.append(f"tệp thừa: {rel}")
            elif sha(path) != want[rel]:
                bad.append(f"khác manifest: {rel}")
    bad += [f"thiếu tệp: {rel}" for rel in sorted(set(want) - seen)]
    if bad:
        raise InputError("cây đo khác lúc prepare.sh dựng: " + "; ".join(sorted(bad)))
    print(f"INPUTS_VERIFIED {len(want)} tệp")


def dep_files(path):
    """Mọi tệp phụ thuộc trong một tệp dep-info (dạng Makefile của cargo/rustc)."""
    found = []
    for line in text_of(path).splitlines():
        if line.startswith("#") or ": " not in line:
            continue
        found += [p.replace("\\ ", " ") for p in re.findall(r"(?:\\ |[^ ])+", line.split(": ", 1)[1])]
    if not found:
        raise InputError(f"dep-info rỗng: {path}")
    return found


def tree_inputs(top, manifest, folder, rustc, deps):
    """{tên: sha256} của một cây: tên tương đối trong cây; mục ngoài cây có tên bắt đầu bằng `[`."""
    root = os.path.realpath(os.path.join(top, folder))
    names = set()
    for dep in deps:
        for p in dep_files(dep):
            real = os.path.realpath(os.path.join(root, p))
            rel = os.path.relpath(real, root).replace(os.sep, "/") if real.startswith(root + os.sep) else None
            if rel is None:
                raise InputError(f"tệp được biên dịch nằm ngoài cây: {p}")
            names.add(rel)
    for rel in list(names):
        while "/" in rel:
            rel = rel.rsplit("/", 1)[0]
            if os.path.exists(os.path.join(root, rel, "Cargo.toml")):
                names.add(f"{rel}/Cargo.toml")
    names |= {n for n in ("Cargo.toml",) + ROOT_CONFIG if os.path.exists(os.path.join(root, n))}
    prefix = os.path.relpath(root, top).replace(os.sep, "/") + "/" if root != top else ""
    out = {}
    for rel in names:
        if prefix + rel not in manifest:
            raise InputError(f"đầu vào không có trong manifest: {prefix}{rel}")
        out[rel] = sha(os.path.join(root, rel))
        if out[rel] != manifest[prefix + rel]:
            raise InputError(f"đầu vào khác manifest (đổi sau prepare.sh): {prefix}{rel}")
    version = text_of(rustc)
    if not version.startswith("rustc "):
        raise InputError(f"đầu ra rustc -vV không hợp lệ: {version[:40]!r}")
    out[RUSTC] = hashlib.sha256(version.encode()).hexdigest()
    return out


def outer_config(top):
    """Cấu hình cargo có hiệu lực từ ngoài cây: thư mục cha của gốc cây và CARGO_HOME. Tên không chứa đường dẫn máy."""
    out, d, k = {}, os.path.dirname(top), 1
    while True:
        for name in CARGO_CONFIG:
            if os.path.exists(os.path.join(d, name)):
                out[f"[cha {k}]/{name}"] = sha(os.path.join(d, name))
        if os.path.dirname(d) == d:
            break
        d, k = os.path.dirname(d), k + 1
    home = os.environ.get("CARGO_HOME") or os.path.join(os.path.expanduser("~"), ".cargo")
    for name in ("config", "config.toml"):
        if os.path.exists(os.path.join(home, name)):
            out[f"[$CARGO_HOME]/{name}"] = sha(os.path.join(home, name))
    return out


def is_product(name):
    return name.startswith(f"{ENGINE}/src/") or name.rsplit("/", 1)[-1] in ("Cargo.toml", "Cargo.lock")


def different(a, b):
    return sorted(n for n in set(a) | set(b) if a.get(n) != b.get(n))


def collect(top, config, trees):
    manifest = read_manifest(top)
    want = ["A"] if config == "path" else ["A", "B", "A2"]
    if [t[0] for t in trees] != want:
        raise InputError(f"cần đúng các cây {want}")
    rows = {label: tree_inputs(top, manifest, folder, rustc, deps) for label, folder, rustc, *deps in trees}
    if config == "path":
        changed = set(text_of(os.path.join(top, ".bench/a-diff")).splitlines())
        bad = sorted(n for n in rows["A"] if n in changed and not n.startswith(f"{ENGINE}/examples/"))
        if bad:
            raise InputError(f"cây path không đo đúng mã của A, HEAD khác A ở: {', '.join(bad)}")
    else:
        bad = different(rows["A"], rows["A2"])
        if bad:
            raise InputError(f"A và A2 khác nhau ở: {', '.join(bad)}")
        bad = [n for n in different(rows["A"], rows["B"])
               if not is_product(n) and not (config == "Auto" and n == FRAME_REPORT)]
        if bad:
            raise InputError(f"A và B khác nhau ở đầu vào không phải mã sản phẩm: {', '.join(bad)}")
    rows["host"] = outer_config(top)
    lines = [f"KIT_INPUT {label} {rows[label][n]} {n}" for label in want + ["host"] for n in sorted(rows[label])]
    print("\n".join(lines))
    print("INPUTS_SHA256=" + hashlib.sha256(("\n".join(lines) + "\n").encode()).hexdigest())


def main(argv):
    try:
        if len(argv) == 2 and argv[0] == "verify":
            verify(os.path.realpath(argv[1]))
        elif len(argv) > 3 and argv[0] == "collect" and argv[2] in ("Off", "Auto", "path") and argv[3] == "--tree":
            trees = []
            for a in argv[3:]:
                if a == "--tree":
                    trees.append([])
                else:
                    trees[-1].append(a)
            if any(len(t) < 4 for t in trees):
                raise InputError("--tree cần nhãn, thư mục, tệp rustc và ít nhất một tệp .d")
            collect(os.path.realpath(argv[1]), argv[2], trees)
        else:
            print(__doc__, file=sys.stderr)
            return 2
    except InputError as e:
        print(f"inputs.py: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", newline="\n")
    sys.exit(main(sys.argv[1:]))
