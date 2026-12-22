#!/usr/bin/env python3
"""Ghép mã khảo sát ISSUE-162 vào một BẢN CHÉP của cây (không dùng trên cây sẽ commit).

    python3 apply.py <cây>        chép hai mô-đun và khai báo chúng; thêm dòng in của bộ lọc (chỉ khi có D162TRACE)
    python3 apply.py --count LOG  đếm dòng in của bộ lọc trong log của các test golden
"""

import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent


def patch(path, old, new):
    text = path.read_text(encoding="utf-8")
    if text.count(old) != 1:
        sys.exit(f"{path.name}: cần đúng một chỗ khớp {old!r}, có {text.count(old)}")
    path.write_text(text.replace(old, new), encoding="utf-8", newline="\n")


def copy(name, target):
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes((HERE / name).read_bytes().replace(b"\r\n", b"\n"))


def apply(tree):
    graphics = pathlib.Path(tree) / "crates/macon-engine/src/graphics"
    path_rs = graphics / "path.rs"
    ref_rs = graphics / "path_ref.rs"
    patch(
        path_rs,
        "    mesh.indices.truncate(3 * kept);\n}\n",
        "    #[cfg(test)]\n"
        '    if std::env::var_os("D162TRACE").is_some() {\n'
        "        println!(\n"
        '            "D162G {} tg={} bo={}",\n'
        '            std::thread::current().name().unwrap_or("?"),\n'
        "            mesh.indices.len() / 3,\n"
        "            mesh.indices.len() / 3 - kept\n"
        "        );\n"
        "    }\n"
        "    mesh.indices.truncate(3 * kept);\n}\n"
        "\n#[cfg(test)]\npub(crate) mod survey162;\n",
    )
    patch(ref_rs, "\nmod tests {\n", "\nmod tests {\n    mod survey162;\n\n")
    copy("path_survey.rs", graphics / "path/survey162.rs")
    copy("ref_survey.rs", graphics / "path_ref/tests/survey162.rs")


def count(log):
    text = pathlib.Path(log).read_text(encoding="utf-8", errors="replace")
    found = re.findall(r"D162G (\S+) tg=(\d+) bo=(\d+)", text)
    passed = re.findall(r"test result: ok\. (\d+) passed", text)
    print(
        f"test_qua={'+'.join(passed)} test_co_dung_luoi={len({f[0] for f in found})} "
        f"lan_loc={len(found)} luoi_bi_bo_tam_giac={sum(int(f[2]) > 0 for f in found)}"
    )


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--count":
        count(sys.argv[2])
    elif len(sys.argv) == 2:
        apply(sys.argv[1])
    else:
        sys.exit(__doc__)
