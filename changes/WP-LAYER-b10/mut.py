"""Kit đột biến X18 (9) cho phần thuần của WP-LAYER b10 (`gpu/effect_budget.rs`).

Module chỉ cần `crate::time::Instant` và `std`, nên kit chép nó cùng test vào thư mục tạm, biên dịch từng bản bằng
`rustc --test` (không cargo, không đụng cây nguồn) và chạy song song. Bản gốc phải xanh; mỗi đột biến phải làm ít nhất một
test đỏ. Đột biến không biên dịch được là lỗi của kit, không phải KILLED.

Chạy trên máy kiểm: python3 changes/WP-LAYER-b10/mut.py
Hai đột biến của X18 (9) không có ở đây vì nằm ở phần nối: "thu hồi ngay lúc hạ" và "lấy U từ sổ lúc kết quả tới".
"""

import pathlib
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parents[2]
SRC = ROOT / "crates/macon-engine/src/gpu/effect_budget.rs"
TESTS = ROOT / "crates/macon-engine/src/gpu/effect_budget/tests.rs"
JOBS = 4

MUTANTS = [
    ("hạ theo B_eff thay min(B_eff, U_k)", "bytes(self.budget).min(used)", "bytes(self.budget)"),
    ("bỏ sàn P_sạch", "unwrap_or(from).max(self.clean)", "unwrap_or(from)"),
    ("hạ khi validation", "FrameResult::Validation => {\n",
     "FrameResult::Validation => {\n                self.lower(1, now);\n"),
    ("hạ lại vì khung lập trước lần hạ", "label.lowering == self.lowering && ", ""),
    ("OOM ở ngân sách của lần thử đã đóng vẫn hạ",
     " && bytes(label.budget) <= bytes(self.budget)", ""),
    ("phục hồi mọi bậc một lần", "let restored = self.stack.pop().flatten();",
     "self.stack.clear();\n                    let restored = None;"),
    ("bỏ khoảng 0,5 s", "let spaced = self.last?.checked_add(T_RETRY_MIN)?;", "let spaced = self.last?;"),
    ("xét OOM cũ theo g_B", "label.lowering == self.lowering", "label.lowering == self.generation"),
    ("sạch tới sau khi lần thử thất bại vẫn nâng",
     "let settles = self.open.is_some() && label.probe == self.open;",
     "let settles = label.probe.is_some() && !self.stack.is_empty();"),
    ("OOM của lần thử đã thất bại tính thất bại lần nữa", "FrameResult::Oom { .. } if settles => {",
     "FrameResult::Oom { .. } if settles || (label.probe == Some(self.probes) && self.failures > 0) => {"),
    ("không huỷ lần thử khi khung cũ OOM", "if used > 0 && current {\n                    self.open = None;",
     "if used > 0 && current {"),
    ("P_sạch theo thứ tự tới", "is_none_or(|frame| label.frame > frame)", "is_none_or(|_| true)"),
    ("không lọc kết quả của device cũ", "if label.device != self.device {", "if false {"),
    ("lọc device theo h_B", "if label.device != self.device {", "if label.lowering != self.lowering {"),
    ("OOM của khung U = 0 vẫn hạ", "if used > 0 && current", "if current"),
    ("lần thử thất bại không tính lượt", "self.failures = self.failures.saturating_add(1);", ""),
    ("không trần số lần thử", "if self.failures >= N_RETRY_MAX {", "if false {"),
    ("set_budget không cho thử lại", "self.outside_change = self.budget.is_some();", ""),
    ("cờ set_budget không bị tiêu", "            self.outside_change = false;\n", ""),
    ("thử khi không thiếu gì", "if deficient && self.due(now)", "if self.due(now)"),
    ("mất device giữ sàn", "            frames: self.frames,\n",
     "            frames: self.frames,\n            clean: self.clean,\n"),
    ("chạm sàn vẫn đẩy bậc", "if lowered >= bytes(self.budget) {", "if lowered > bytes(self.budget) {"),
]

LIB = """#![allow(dead_code)]
mod time { pub use std::time::Instant; }
mod effect_budget;
"""


def run(item):
    """Trả (tên, trạng thái, chi tiết) của một bản."""
    index, name, source = item
    with tempfile.TemporaryDirectory(prefix=f"b10-mut-{index}-") as tmp:
        tmp = pathlib.Path(tmp)
        (tmp / "effect_budget").mkdir()
        (tmp / "lib.rs").write_text(LIB, encoding="utf-8")
        (tmp / "effect_budget.rs").write_text(source, encoding="utf-8")
        (tmp / "effect_budget/tests.rs").write_text(TESTS.read_text(encoding="utf-8"), encoding="utf-8")
        built = subprocess.run(
            ["rustc", "--edition", "2024", "--test", "-C", "opt-level=1", "-C", "debug-assertions=on",
             "-A", "warnings", "-o", "t", "lib.rs"],
            cwd=tmp, capture_output=True, text=True, encoding="utf-8")
        if built.returncode:
            return name, "BUILD", built.stderr[-600:]
        try:
            ran = subprocess.run([str(tmp / "t"), "--test-threads=2"], cwd=tmp, capture_output=True, text=True,
                                 encoding="utf-8", timeout=60)
        except subprocess.TimeoutExpired:
            return name, "KILLED", "quá 60 s"
    failed = re.findall(r"^test effect_budget::tests::(\S+) \.\.\. FAILED", ran.stdout, re.M)
    if ran.returncode == 0:
        return name, "SURVIVED", ""
    return (name, "KILLED", ", ".join(failed)) if failed else (name, "CRASH", ran.stderr[-600:])


def main():
    original = SRC.read_text(encoding="utf-8")
    items = [(0, "bản gốc", original)]
    for index, (name, old, new) in enumerate(MUTANTS, 1):
        if original.count(old) != 1:
            sys.exit(f"neo của «{name}» xuất hiện {original.count(old)} lần")
        items.append((index, name, original.replace(old, new)))
    with ThreadPoolExecutor(JOBS) as pool:
        results = list(pool.map(run, items))
    bad = 0
    for index, (name, state, detail) in enumerate(results):
        expected = "KILLED" if index else "SURVIVED"
        bad += state != expected
        print(f"{'OK ' if state == expected else 'SAI'} M{index:02} {state}: {name}" + (f" [{detail}]" if detail else ""))
    print(f"MUT b10 {len(MUTANTS)} đột biến, {bad} sai")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
