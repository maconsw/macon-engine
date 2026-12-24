"""Kit đột biến của lịch thử lại: `gpu/retry.rs` (bảng R-L, WP-LAYER b9) và `gpu/retry/book.rs` (bảng R-E, WP-LAYER-POOL
pc0).

Hai module chỉ cần `crate::time` và `std`, nên kit chép chúng cùng test vào thư mục tạm, biên dịch từng bản bằng
`rustc --test` (không cargo, không đụng cây nguồn) và chạy song song. Bản gốc phải xanh; mỗi đột biến phải làm ít nhất một
test đỏ. Đột biến không biên dịch được là lỗi của kit, không phải KILLED.

Chạy trên máy kiểm: python3 changes/WP-LAYER-b9/mut.py
Không có ở đây: PL-51, PL-57 (đếm danh tính khi duyệt list), PP-14 ở vòng lặp thật, PP-18, PP-20 (bản ghi khung).
"""

import pathlib
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

SRC = pathlib.Path(__file__).resolve().parents[2] / "crates/macon-engine/src"
SCHEDULE, BOOK = "gpu/retry.rs", "gpu/retry/book.rs"
FILES = ["time.rs", SCHEDULE, "gpu/retry/tests.rs", BOOK, "gpu/retry/book/tests.rs"]
JOBS = 4

MUTANTS = [
    (SCHEDULE, "PL-29 không thử theo hạn", "self.due.is_some_and(|due| now >= due)", "false"),
    (SCHEDULE, "PL-30 thử mỗi khung", "self.due.is_some_and(|due| now >= due)", "self.due.is_some()"),
    (SCHEDULE, "PL-31 không dừng sau N_RETRY_MAX", "(self.failures < N_RETRY_MAX)", "(self.failures < 99)"),
    (SCHEDULE, "PL-32 khoảng không gấp đôi", "1u32.checked_shl(k - 1).unwrap_or(u32::MAX)", "1 + 0 * k"),
    (SCHEDULE, "PL-33 đúng hạn mới thử", "self.due.is_some_and(|due| now >= due)", "self.due == Some(now)"),
    (SCHEDULE, "PL-34 hạn kế tính từ hạn cũ", ".then(|| ticket.at + retry_delay(self.failures + 1))",
     ".then(|| self.due.unwrap() + retry_delay(self.failures + 1))"),
    (SCHEDULE, "PL-35 phần tử mới không đặt lại lượt",
     "            self.failures = 0;\n            self.due = Some(", "            self.due = Some("),
    (SCHEDULE, "K2 lùi hạn đang chờ", "due.min(soonest)", "due.max(soonest)"),
    (SCHEDULE, "K2 bỏ khoảng từ lần thử trước", "self.last.map_or(due, |last| due.max(last + T_MIN))", "due"),
    (SCHEDULE, "PL-41 seen là tập trước", "let known = self.seen.len();", "self.seen.retain(|id| self.deficient.contains(id));\n        let known = self.seen.len();"),
    (SCHEDULE, "PL-45 seen không chặn", "if self.seen.len() == SEEN_MAX {", "if false {"),
    (SCHEDULE, "PL-46 K4 sinh hạn mới", "self.due = self.due.map(|due| due.max(ticket.at + T_MIN));",
     "self.due = Some(self.due.map_or(ticket.at + T_MIN, |due| due.max(ticket.at + T_MIN)));"),
    (SCHEDULE, "PL-47 P2 bỏ khoảng tối thiểu", "self.last.is_none_or(|last| now >= last + T_MIN)", "true"),
    (SCHEDULE, "PL-55 hạn đánh thức bỏ vế last", ".filter(|_| self.generation_pending(generation))", ".filter(|_| false)"),
    (SCHEDULE, "P3 nuốt thế hệ", "if kind != FrameKind::Deferred {", "if true {"),
    (SCHEDULE, "mất device không xoá lịch", "        self.deficient.clear();\n        self.end_episode(generation);",
     "        self.deficient.clear();"),
    (SCHEDULE, "danh tính trùng không gộp", "            self.deficient.dedup();\n", ""),
    (BOOK, "PP-13 không kẹp hạn đánh thức", ".map(|due| earliest.map_or(due, |at| due.max(at)))", ".map(|due| due)"),
    (BOOK, "PP-14 cửa sổ ẩn vẫn có hạn", ".filter(|_| visible)", ".filter(|_| true)"),
    (BOOK, "cửa sổ ẩn vẫn thử theo hạn", "m.visible && slot.due", "slot.due"),
    (BOOK, "PP-16 thử vì ngân sách tính lượt", "            due = due.map(|due| due.max(at + T_MIN));",
     "            failures += 1;\n            due = due.map(|due| due.max(at + T_MIN));"),
    (BOOK, "PP-17 quá lớn vẫn có hạn", "due: (!too_large).then(|| after(1))", "due: Some(after(1))"),
    (BOOK, "PP-19 E1 bỏ khoảng tối thiểu", "} else if !self.spaced(m.now) {", "} else if false {"),
    (BOOK, "PP-21 nhóm không tiêu lượt", "let (timed, fit) = (ticket.group_timed, ticket.group_fit);",
     "let (timed, fit) = (false, ticket.group_fit);"),
    (BOOK, "PP-24 rời nhóm thì đặt lại lượt", "self.group.filter(|_| self.is_missing(s.id))", "None"),
    (BOOK, "phần tử mới nhận lịch của nhóm", "self.group.filter(|_| self.is_missing(s.id))", "self.group"),
    (BOOK, "PP-42 thành viên nhóm đến hạn không vào damage", "map_or(group_due, is_due)", "is_some_and(is_due)"),
    (BOOK, "PP-42 đến hạn khi t > d", "m.now >= due", "m.now > due"),
    (BOOK, "PP-48 chỗ trống đúng biên không vừa", "s.cost_full <= headroom", "s.cost_full < headroom"),
    (BOOK, "thử khi thế hệ chưa đổi", "if generation == self.generation {", "if false {"),
    (BOOK, "P2 nuốt thế hệ", "} else if fit.is_empty() {", "} else {"),
    (BOOK, "xin khung trùng", "std::mem::replace(&mut self.asked, true)", "false"),
    (BOOK, "khung không xoá cờ đã xin", "        self.asked = false;\n", ""),
    (BOOK, "K6 không cho vào lại lịch", "was_too_large && failures < N_RETRY_MAX", "false"),
    (BOOK, "K6 cho thêm lượt khi đã hết", "was_too_large && failures < N_RETRY_MAX", "was_too_large"),
    (BOOK, "nhóm quá lớn khi một thành viên quá lớn", "group_too_large.unwrap_or(true) && s.too_large",
     "group_too_large.unwrap_or(false) || s.too_large"),
    (BOOK, "lịch riêng vượt SEEN_MAX", "let mut free = SEEN_MAX - kept;", "let mut free = SEEN_MAX;"),
    (BOOK, "mất device giữ nhóm", "        self.group = None;\n", ""),
]


def run(item):
    """Trả (tên, trạng thái, chi tiết) của một bản."""
    index, name, sources = item
    with tempfile.TemporaryDirectory(prefix=f"b9-mut-{index}-") as tmp:
        tmp = pathlib.Path(tmp)
        for path, text in sources.items():
            (tmp / path).parent.mkdir(parents=True, exist_ok=True)
            (tmp / path).write_text(text, encoding="utf-8")
        (tmp / "lib.rs").write_text("#![allow(dead_code)]\nmod time;\nmod gpu { mod retry; }\n", encoding="utf-8")
        built = subprocess.run(
            ["rustc", "--edition", "2024", "--test", "-C", "opt-level=1", "-C", "debug-assertions=on",
             "-A", "warnings", "-o", "t", "lib.rs"],
            cwd=tmp, capture_output=True, text=True, encoding="utf-8")
        if built.returncode:
            return name, "BUILD", built.stderr[-900:]
        try:
            ran = subprocess.run([str(tmp / "t"), "--test-threads=2", "retry"], cwd=tmp, capture_output=True,
                                 text=True, encoding="utf-8", timeout=60)
        except subprocess.TimeoutExpired:
            return name, "KILLED", "quá 60 s"
    failed = re.findall(r"^test gpu::retry::(\S+) \.\.\. FAILED", ran.stdout, re.M)
    if ran.returncode == 0:
        return name, "SURVIVED", ""
    return (name, "KILLED", ", ".join(failed)) if failed else (name, "CRASH", ran.stderr[-600:])


def main():
    original = {path: (SRC / path).read_text(encoding="utf-8") for path in FILES}
    items = [(0, "bản gốc", original)]
    for index, (path, name, old, new) in enumerate(MUTANTS, 1):
        if original[path].count(old) != 1:
            sys.exit(f"neo của «{name}» xuất hiện {original[path].count(old)} lần")
        items.append((index, name, original | {path: original[path].replace(old, new)}))
    with ThreadPoolExecutor(JOBS) as pool:
        results = list(pool.map(run, items))
    bad = 0
    for index, (name, state, detail) in enumerate(results):
        expected = "KILLED" if index else "SURVIVED"
        bad += state != expected
        print(f"{'OK ' if state == expected else 'SAI'} M{index:02} {state}: {name}" + (f" [{detail}]" if detail else ""))
    print(f"MUT b9 {len(MUTANTS)} đột biến, {bad} sai")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
