"""Kit đột biến của bước pb1 (`changes/WP-LAYER-POOL.md` 6.5): sổ bóng của pool, tiến độ GPU, hẹn bảo trì nội bộ.

Mỗi đột biến sửa mã sản phẩm trong một bản chép của cây, dựng lại bộ test của crate rồi chạy các test của pb1; phải có ít
nhất một test đỏ. Bản gốc phải xanh. Đột biến không biên dịch được là lỗi của kit, không phải KILLED. Các bản dựng song song
trong thư mục riêng; test thì chạy LẦN LƯỢT dưới một khoá, vì chúng dùng GPU (CLAUDE.md mục 4).

Chạy ở gốc repo trên máy kiểm: python3 changes/WP-LAYER-POOL-pb1/mut.py [PP-xx ...]

Không có ở đây: PP-58, PP-67 (xin khung sau bảo trì: chưa có mã, thuộc pc1); bản "sổ không tự kiểm" của PP-46 (thứ tự nằm gọn
trong `end_frame`, từ ngoài không quan sát được).
"""

import json
import os
import pathlib
import queue
import re
import shutil
import subprocess
import sys
import tempfile
import threading
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parents[2]
SRC = "crates/macon-engine/src/"
JOBS = 4
FILTER = ["targets::tests::ledger", "platform::maintenance", "proxy_maint_bit", "pool_ledger_oom",
          "the_window_loop_schedules_idle"]

BOOK, SHADOW, PROGRESS = "gpu/targets/book.rs", "gpu/targets/shadow.rs", "gpu/targets/progress.rs"
LEDGER, TEXTURES = "resource/ledger.rs", "gpu/textures.rs"

# (tên, tệp, đoạn gốc, đoạn thay, số lần đoạn gốc phải có)
MUTANTS = [
    ("PP-9 thả ô không begin_release", SHADOW,
     "            Creation::Committed(id) => match", "            Creation::Committed(_) if self.submit < u64::MAX => return,\n"
     "            Creation::Committed(id) => match", 1),
    ("PP-10 retain không tầng 3", LEDGER, "        entry.tier3 = entry.gpu;\n", "        entry.tier3 = 0;\n", 1),
    ("PP-11/44 khoản chờ bỏ qua thế hệ device", LEDGER, "epoch != self.epoch || ", "", 1),
    ("PP-12 ô tạo trong lần thử không commit", BOOK, "        self.shadow.commit_created();\n", "", 1),
    ("PP-23 thả ô Pending với submit 0", SHADOW, "held.begin_release(entry.last_submit)", "held.begin_release(0)", 1),
    ("PP-26 đặt trước hạn mức hai lần", BOOK, "self.shadow.retain(i, memory.cache()).then_some(true)",
     "(memory.cache().link().try_reserve(slot.desc.bytes()).is_granted()\n"
     "                    && self.shadow.retain(i, memory.cache())).then_some(true)", 1),
    ("PP-45 báo hoàn tất bỏ qua thế hệ device", LEDGER, "if epoch == self.progress.epoch", "if epoch <= self.progress.epoch", 1),
    ("PP-46 thả ô trước khi nhả pin", BOOK, "        self.in_frame = false;\n        // Bước 0", "        // Bước 0", 1),
    ("PP-47 mốc của chủ sổ không rút ô tiến độ", PROGRESS, "        self.marks.drain(ledger)\n",
     "        let _ = &self.marks;\n        0\n", 1),
    ("PP-50 byte của báo giữa bị mất", TEXTURES, "        ledger.complete_up_to(epoch, mark)\n",
     "        ledger.complete_up_to(epoch, mark.saturating_sub(1));\n        ledger.complete_up_to(epoch, mark)\n", 1),
    ("PP-55 hẹn ngay, không cách T_MIN", PROGRESS, "now.checked_add(T_MIN)", "Some(now)", 2),
    ("PP-56 báo lặp tính là có byte", PROGRESS, "        let freed = self.drain(ledger);\n",
     "        let freed = self.drain(ledger).max(1);\n", 1),
    ("PP-57 callback muộn ghi vào ô của device mới", TEXTURES, "        self.progress = Arc::default();\n", "", 1),
    ("PP-59 đang thoát vẫn còn hẹn", "platform/maintenance.rs", ".filter(|_| !exiting)", ".filter(|_| exiting || !exiting)", 2),
    ("PP-60 trừ byte chờ trước khi GPU báo", PROGRESS, "        let freed = self.drain(ledger);\n",
     "        let freed = self.marks.finish(self.marks.issued(), ledger);\n", 1),
    ("PP-61 hẹn khi không còn byte chờ", PROGRESS,
     "if self.note_device_lost(ledger) || ledger.pending_release() == 0 {", "if self.note_device_lost(ledger) {", 1),
    ("PP-62 không gộp tín hiệu Proxy", "runtime/scheduler.rs", "if previous == 0 && ", "if previous < u8::MAX && ", 1),
    ("PP-64 không đọc cờ mất device sau poll", PROGRESS, "        let freed = self.drain(ledger);\n",
     "        let freed = self.marks.drain(ledger);\n", 1),
    ("PP-65 báo mất device nhiều lần", PROGRESS, "            self.lost_noted = true;\n", "", 1),
    ("PP-66 quyết hẹn trước khi ghi nhận mất device", PROGRESS,
     "if self.note_device_lost(ledger) || ledger.pending_release() == 0 {", "if ledger.pending_release() == 0 {", 1),
    ("PP-68 không đặt hẹn khi còn byte chờ", PROGRESS,
     "        if self.due.is_none() {\n            self.due = now.checked_add(T_MIN);\n        }\n", "", 1),
    ("PP-71 GPU xong đánh thức vòng lặp native", "platform/mod.rs",
     "        if cfg!(target_arch = \"wasm32\") {\n            let proxy", "        if self.config.msaa != self.config.msaa || true {\n            let proxy", 1),
    ("PP-72 poll device đã mất", PROGRESS,
     "        self.due = None;\n        // Trước `poll`: không hỏi một device đã mất.\n"
     "        if self.note_device_lost(ledger) {\n            return 0;\n        }\n", "        self.due = None;\n", 1),
    ("submit không ghi vào R bị pin", BOOK, " || scene == Some(i)", "", 1),
    ("submit không ghi vào ô bị pin", SHADOW, "                entry.last_submit = mark;\n", "                let _ = &entry;\n", 1),
    ("không nhờ GPU báo", PROGRESS, "        self.watch(queue, ledger);\n        #[cfg(test)]", "        #[cfg(test)]", 1),
    ("sổ dồn lệch mảng ô", BOOK, "        self.shadow.compact();\n", "", 1),
]

RUN = threading.Lock()


def cargo(tree):
    """Dựng bộ test của crate trong `tree`; trả (đường dẫn tệp chạy, lỗi)."""
    env = dict(os.environ, CARGO_TARGET_DIR=str(tree / "target"), CARGO_PROFILE_TEST_DEBUG="0", CARGO_BUILD_JOBS="4",
               RUSTFLAGS="-A warnings")
    built = subprocess.run(["cargo", "test", "-p", "macon-engine", "--lib", "--locked", "--no-run",
                            "--message-format=json"], cwd=tree, env=env, capture_output=True, text=True)
    messages = [json.loads(line) for line in built.stdout.splitlines() if line.startswith("{")]
    if built.returncode:
        errors = [m["message"]["rendered"] for m in messages
                  if m.get("reason") == "compiler-message" and m["message"]["level"] == "error"]
        return None, "".join(errors)[-1200:] or built.stderr[-1200:]
    return next(m["executable"] for m in messages if m.get("executable")), ""


def judge(tree, name):
    exe, error = cargo(tree)
    if exe is None:
        return name, "BUILD", error
    env = dict(os.environ, MACON_REQUIRE_GPU="1")
    with RUN:
        try:
            ran = subprocess.run([exe, *FILTER], cwd=tree / "crates/macon-engine", env=env, capture_output=True,
                                 text=True, timeout=180)
        except subprocess.TimeoutExpired:
            return name, "KILLED", "quá 180 s"
    failed = re.findall(r"^test (?:\S+::)?(\S+) \.\.\. FAILED", ran.stdout, re.M)
    if ran.returncode == 0:
        count = re.search(r"(\d+) passed", ran.stdout)
        return name, "SURVIVED", f"{count.group(1)} test" if count else ""
    return (name, "KILLED", ", ".join(failed)) if failed else (name, "CRASH", ran.stderr[-600:])


def main():
    chosen = [m for m in MUTANTS if len(sys.argv) == 1 or any(m[0].split()[0] == a for a in sys.argv[1:])]
    for name, path, old, _, count in chosen:
        found = (ROOT / SRC / path).read_text(encoding="utf-8").count(old)
        if found != count:
            sys.exit(f"neo của «{name}» xuất hiện {found} lần, chờ {count}")
    with tempfile.TemporaryDirectory(prefix="pb1-mut-", dir=ROOT.parent) as tmp:
        ignore = shutil.ignore_patterns("target", ".git", ".strix")
        base = pathlib.Path(tmp) / "0"
        shutil.copytree(ROOT, base, ignore=ignore)
        results = [judge(base, "bản gốc")]
        print(*results[0], flush=True)
        trees = queue.Queue()
        trees.put(base)
        for i in range(1, JOBS):
            tree = pathlib.Path(tmp) / str(i)
            # Chép cả `target`: phụ thuộc đã dựng được dùng lại.
            shutil.copytree(base, tree)
            trees.put(tree)

        def run(mutant):
            name, path, old, new, _ = mutant
            tree = trees.get()
            target = tree / SRC / path
            original = target.read_text(encoding="utf-8")
            try:
                target.write_text(original.replace(old, new), encoding="utf-8")
                return judge(tree, name)
            finally:
                target.write_text(original, encoding="utf-8")
                trees.put(tree)

        with ThreadPoolExecutor(JOBS) as pool:
            results += pool.map(run, chosen)
    bad = 0
    for index, (name, state, detail) in enumerate(results):
        good = state == ("KILLED" if index else "SURVIVED")
        bad += not good
        print(f"{'OK ' if good else 'SAI'} {state}: {name} [{detail}]")
    print(f"MUT pb1 {len(chosen)} đột biến, {bad} sai")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
