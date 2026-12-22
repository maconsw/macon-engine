"""Test của `session.sh` (cả buổi đo bằng một lệnh; tài liệu `changes/WP-PATH-perf-rtx.md` mục 3.5) bằng GIẢ LẬP: `python`,
`git`, `sleep` và gpu-run.sh đều là script giả ghi lại lời gọi, không bước thật nào của bộ công cụ chạy.

- Đúng thứ tự và đúng đối số của mọi bước; lời gọi thứ k lỗi (mọi k) ⇒ dừng ngay sau nó, mã khác 0.
- gpu-run.sh thoát 0 mà `GPU_EXIT` khác 0, hay không có log ⇒ dừng. Đối số hay cây sai ⇒ mã 2, chưa chạy gì.

Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "session.sh")
BASH = shutil.which("bash")
KIT = "changes/WP-PATH-perf-rtx"

# Ghi `<tên> <đối số>`; lời gọi thứ FAIL_N thoát FAIL_CODE. Không lỗi: `parse.py --allow-fake` thoát 7 như bản thật.
STUB = """#!/bin/sh
echo "${0##*/} $*" >> "$CALLS"
n=$(wc -l < "$CALLS")
[ "$n" -eq "${FAIL_N:-0}" ] && exit "${FAIL_CODE:-3}"
case "${0##*/} $*" in
  "git status"*) printf '%s' "${DIRTY:-}" ;;
  *) echo "đầu ra của lời gọi $n" ;;
esac
case "$*" in *--allow-fake*) exit "${FAKE_CODE:-7}" ;; esac
exit 0
"""
# Như bản thật: mã của lệnh chỉ nằm ở `GPU_EXIT=` của log, bản thân script thoát 0.
GPU_RUN = """#!/bin/bash
echo "gpu-run $1 $2 $4" >> "$CALLS"
n=$(wc -l < "$CALLS")
[ "$n" -eq "${FAIL_N:-0}" ] && exit 3
[ -n "${NO_LOG:-}" ] && exit 0
cd "$1" || exit 2
{ bash -c "$3"; echo "GPU_EXIT=$?"; echo "== done"; } > "$LOGS/gpu-$2.log" 2>&1
"""


@unittest.skipUnless(BASH and sys.platform != "win32", "cần bash trên POSIX")
class SessionTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rtx-session-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.wt, self.results, self.logs, stubs = (os.path.join(self.tmp, x) for x in ("wt", "results", "logs", "bin"))
        for d in (os.path.join(self.wt, KIT), self.logs, stubs):
            os.makedirs(d)
        self.write(os.path.join(self.wt, KIT, "run.py"), "")
        for name in ("python", "git", "sleep"):
            self.write(os.path.join(stubs, name), STUB)
        self.gpu_run = os.path.join(self.tmp, "gpu-run.sh")
        self.write(self.gpu_run, GPU_RUN)
        self.calls = os.path.join(self.tmp, "calls")
        self.env = {**os.environ, "PATH": stubs + os.pathsep + os.environ["PATH"], "CALLS": self.calls, "LOGS": self.logs}

    def write(self, path, text):
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        os.chmod(path, 0o755)

    def session(self, *args, **env):
        """`(mã, đầu ra, các lời gọi)`; mỗi lần một thư mục kết quả và log mới, giờ của buổi thay bằng `STAMP`."""
        for d in (self.results, self.logs):
            shutil.rmtree(d, True)
        os.makedirs(self.logs)
        self.write(self.calls, "")
        args = args or (self.wt, self.results, self.gpu_run, self.logs)
        p = subprocess.run([BASH, SCRIPT, *args], capture_output=True, text=True, encoding="utf-8", timeout=120,
                           env={**self.env, **env})
        with open(self.calls, encoding="utf-8") as f:
            calls = re.sub(r"[0-9]{8}-[0-9]{6}", "STAMP", f.read()).splitlines()
        return p.returncode, p.stdout + p.stderr, calls

    def expected(self):
        out = f"{self.results}/pathb9-rtx-STAMP"
        real, tree = f"{out}/real", f"--tree-check {out}/tree-check.txt"

        def gpu(name, limit):
            return f"gpu-run {self.wt} pathb9-rtx-STAMP-{name} {limit}"

        return [
            "git status --porcelain --untracked-files=all", "git rev-parse HEAD",
            gpu("fake", 900), f"python {KIT}/run.py measure --fake --repo . --run P1 --out {out}/fake",
            f"python {KIT}/parse.py --allow-fake --run {out}/fake/rtx-P1.log",
            f"python -c import sys; sys.path.insert(0, '{KIT}'); import test_proctree as t; sys.exit(t.manual_tree_check())",
            f"python {KIT}/sysquery.py tree",
            f"python {KIT}/run.py gauge --out {real}", f"python {KIT}/parse.py --gauge {real}/rtx-gauge.log {tree}",
            gpu("p1", 5400), f"python {KIT}/run.py measure --run P1 --out {real}",
            f"python {KIT}/parse.py --run {real}/rtx-P1.log {tree}",
            "sleep 300",
            gpu("p2", 5400), f"python {KIT}/run.py measure --run P2 --out {real}",
            f"python {KIT}/parse.py --run {real}/rtx-P2.log {tree}",
            f"python {KIT}/parse.py --verdict {real}/rtx-P1.log {real}/rtx-P2.log --gauge {real}/rtx-gauge.log {tree}"]

    def test_syntax(self):
        p = subprocess.run([BASH, "-n", SCRIPT], capture_output=True, text=True, timeout=60)
        self.assertEqual((p.returncode, p.stderr), (0, ""))

    def test_steps_run_in_order(self):
        code, text, calls = self.session()
        self.assertEqual(code, 0, text)
        self.assertEqual(calls, self.expected())
        [name] = os.listdir(self.results)
        with open(os.path.join(self.results, name, "tree-check.txt"), encoding="utf-8") as f:
            self.assertEqual(f.read(), "đầu ra của lời gọi 6\nđầu ra của lời gọi 7\n", "hai lệnh của bước 6 vào một tệp")
        with open(os.path.join(self.results, name, "session.log"), encoding="utf-8") as f:
            self.assertIn("XONG", f.read())

    def test_any_failure_stops_the_session(self):
        want = self.expected()
        for n in range(1, len(want) + 1):
            if want[n - 1] == "git rev-parse HEAD":  # chỉ in ra; driver tự ghim HEAD và từ chối khi không đọc được
                continue
            with self.subTest(want[n - 1]):
                code, text, calls = self.session(FAIL_N=str(n))
                self.assertEqual(code, 2 if n == 1 else 1, text)
                self.assertEqual(calls, want[:n])
                self.assertIn("DỪNG: ", text)
                self.assertNotIn("XONG", text)

    def test_fake_report_must_exit_7_or_8(self):
        for fake, want in (("8", 0), ("0", 1), ("2", 1)):
            with self.subTest(fake):
                self.assertEqual(self.session(FAKE_CODE=fake)[0], want)

    def test_missing_gpu_log_stops(self):
        code, text, calls = self.session(NO_LOG="1")
        self.assertEqual((code, len(calls)), (1, 3), text)
        self.assertIn("không có log", text)

    def test_bad_arguments_run_nothing(self):
        good = [self.wt, self.results, self.gpu_run, self.logs]
        cases = {"thiếu đối số": good[:3], "thừa đối số": [*good, "x"], "tương đối": ["wt", *good[1:]],
                 "khoảng trắng": [good[0], self.tmp + "/a b", *good[2:]], "ký tự shell": [good[0], self.tmp + "/a;b", *good[2:]],
                 "kết quả trong worktree": [good[0], self.wt + "/out", *good[2:]],
                 "không phải gpu-run.sh": [*good[:2], self.calls, good[3]], "không có gpu-run.sh": [*good[:2], self.tmp + "/x/gpu-run.sh", good[3]],
                 "không có thư mục log": [*good[:3], self.tmp + "/khong-co"], "không phải worktree": [self.tmp + "/bin", *good[1:]]}
        for label, args in cases.items():
            with self.subTest(label):
                code, text, calls = self.session(*args)
                self.assertEqual((code, calls), (2, []), text)
                self.assertFalse(os.path.exists(self.results))

    def test_dirty_tree_runs_nothing(self):
        code, text, calls = self.session(DIRTY="?? x.rs")
        self.assertEqual((code, len(calls)), (2, 1), text)
        self.assertIn("?? x.rs", text)

    def test_source_touches_no_process_or_file_of_others(self):
        with open(SCRIPT, encoding="utf-8") as f:
            code = "\n".join(x for x in f.read().splitlines() if not x.lstrip().startswith("#"))
        self.assertNotRegex(code, r"(?i)\b(kill|pkill|killall|taskkill|rm|mv|stash|checkout|oom)\b")


if __name__ == "__main__":
    unittest.main()
