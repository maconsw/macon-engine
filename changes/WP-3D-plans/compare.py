#!/usr/bin/env python3
"""So kế hoạch của mọi khung 2D trong test giữa hai commit (bằng chứng ADR 0020 QĐ-8, `changes/WP-3D.md` mục 15).

    git archive fcda0a45 | tar -x -C TRƯỚC      # cây trước khi nối ô 3D; TRƯỚC và SAU là hai thư mục mới
    git archive HEAD | tar -x -C SAU
    python3 compare.py --apply TRƯỚC            # chỉ dùng trên BẢN CHÉP của cây
    python3 compare.py --apply SAU
    (ở mỗi cây) MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --nocapture > LOG
    python3 compare.py TRƯỚC.log SAU.log        # mã thoát 1 nếu có khác biệt

Mỗi lần vẽ in một dòng: tên test và mã băm của kế hoạch, đường vẽ, lý do đi đường D, nút bị bỏ. So từng test có ở cả hai
cây, theo thứ tự khung. Test chỉ có ở một cây thì chỉ đếm. Hai lần chạy phải cùng máy, cùng toolchain.
"""

import pathlib
import re
import sys

ANCHOR = "        let root_samples = plan.root_samples();\n"
PROBE = """        {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{plan:?} {:?} {:?} {skipped:?}", decision.path, decision.reason).hash(&mut h);
            let thread = std::thread::current();
            println!("\\nPLAN3D {} {:016x}", thread.name().unwrap_or("?"), h.finish());
        }
"""


def apply(tree):
    path = pathlib.Path(tree) / "crates/macon-engine/src/gpu/draw.rs"
    text = path.read_bytes().decode("utf-8").replace("\r\n", "\n")
    if text.count(ANCHOR) != 1:
        sys.exit(f"{path}: cần đúng một chỗ khớp, có {text.count(ANCHOR)}")
    path.write_bytes(text.replace(ANCHOR, PROBE + ANCHOR).encode("utf-8"))


def read(log):
    plans = {}
    for line in pathlib.Path(log).read_text(encoding="utf-8", errors="replace").splitlines():
        if m := re.search(r"PLAN3D (\S+) ([0-9a-f]{16})$", line):
            plans.setdefault(m[1], []).append(m[2])
    return plans


def compare(before, after):
    a, b = read(before), read(after)
    both = sorted(a.keys() & b.keys())
    differ = [name for name in both if a[name] != b[name]]
    for name in differ:
        pairs = sum(x != y for x, y in zip(a[name], b[name]))
        print(f"KHÁC {name}: {len(a[name])} và {len(b[name])} kế hoạch, {pairs} cặp khác")
    plans = sum(len(a[name]) for name in both)
    print(f"{len(both)} test, {plans} kế hoạch, {len(differ)} test khác; "
          f"chỉ ở cây trước {len(a.keys() - b.keys())}, chỉ ở cây sau {len(b.keys() - a.keys())}")
    return 1 if differ or not both else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    if sys.argv[1] == "--apply":
        apply(sys.argv[2])
    else:
        sys.exit(compare(sys.argv[1], sys.argv[2]))
