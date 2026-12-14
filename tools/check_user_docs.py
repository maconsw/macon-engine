#!/usr/bin/env python3
"""Kiểm tra tài liệu người dùng không chứa tham chiếu nội bộ (số hiệu ADR, số quyết định).

`docs/SDK.md` và `docs/RELEASE_NOTES.md` dành cho người dùng SDK, được đồng bộ lên trang web công khai. Hồ sơ quyết định
thiết kế (ADR) là tài liệu nội bộ, người dùng không có ngữ cảnh, nên hai tệp này không được ghi `ADR NNNN` hay `QĐ-N`.

Chỉ chạy tay, KHÔNG nằm trong CI.

Dùng:  python tools/check_user_docs.py [--root .]
Thoát 0 nếu sạch, 1 nếu có vi phạm hoặc thiếu tệp.
"""
import argparse
import re
import sys
from pathlib import Path

USER_DOCS = ("docs/SDK.md", "docs/RELEASE_NOTES.md")
FORBIDDEN = re.compile(r"ADR [0-9]{4}|QĐ-[0-9]+")


def check_text(name, text):
    """Trả về danh sách lỗi `name:dòng: ...` cho mỗi dòng chứa tham chiếu nội bộ."""
    errors = []
    for number, line in enumerate(text.splitlines(), start=1):
        for match in FORBIDDEN.finditer(line):
            errors.append(f"{name}:{number}: tham chiếu nội bộ `{match.group(0)}` trong tài liệu người dùng")
    return errors


def check(root):
    errors = []
    for rel in USER_DOCS:
        path = Path(root) / rel
        if not path.is_file():
            errors.append(f"{rel}: không thấy tệp")
            continue
        errors.extend(check_text(rel, path.read_text(encoding="utf-8")))
    return errors


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", default=".", help="thư mục gốc repo (mặc định: thư mục hiện tại)")
    args = parser.parse_args(argv)
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    errors = check(args.root)
    for error in errors:
        print(error, file=sys.stderr)
    if errors:
        print(f"check_user_docs: {len(errors)} vi phạm", file=sys.stderr)
        return 1
    print("check_user_docs: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
