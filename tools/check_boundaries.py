#!/usr/bin/env python3
"""Kiểm tra ranh giới kiến trúc của macon-engine (docs/architecture/DEPENDENCY_RULES.md, ADR 0009).

Bản dành cho repo `macon-engine`; repo `macon-ui` có bản riêng (cùng cách chạy).
Hai kiểm tra:
  1. Engine không phụ thuộc crate Macon nào (đặc biệt `macon-ui`, `macon-inspector`): phụ thuộc một chiều UI -> Engine.
  2. API riêng của OS (kể cả raw window handle và phần mở rộng theo nền tảng của winit) chỉ được dùng trong
     module `platform`; các module khác (render, geometry, input, ...) không dùng trực tiếp.

Dùng:  python tools/check_boundaries.py [--root .]
Thoát 0 nếu sạch, 1 nếu có vi phạm, 2 nếu không chạy được `cargo metadata`.
"""
import argparse
import json
import re
import subprocess
import sys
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


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=".")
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
    errors = check_crate_dag(metadata) + check_workspace_os_api(metadata)
    if errors:
        print("Vi phạm ranh giới kiến trúc:")
        for e in errors:
            print("  - " + e)
        return 1
    print("Ranh giới kiến trúc: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
