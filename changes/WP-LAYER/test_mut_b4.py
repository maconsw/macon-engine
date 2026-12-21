"""Self-test của bộ đột biến WP-LAYER b4 (`mut_b4.py`): không cargo, không GPU.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-LAYER -p "test_*.py"

Nạp được script (cú pháp), mã đột biến duy nhất, và với mã THẬT của repo: mỗi đoạn cần thay xuất hiện đúng một lần và
khác đoạn thay vào. Đổi mã mà quên bộ đột biến thì test này đỏ. Mã thoát (0 chỉ khi mọi đột biến bị bắt), cách phân
loại kết quả và giới hạn thời gian của `run` kiểm trên cây tạm với bộ chạy giả hay lệnh Python ngủ.
"""

import os
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

import mut_b4

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))


def fake(code=0, failed=(), compile_error=False, out="", timed_out=False):
    return mut_b4.Run(code, list(failed), compile_error, out, timed_out)


class MutationTable(unittest.TestCase):
    def test_ids_unique(self):
        ids = [m[0] for m in mut_b4.MUTATIONS]
        self.assertEqual(len(ids), len(set(ids)))

    def test_each_patch_matches_once(self):
        for mid, _, path, old, new, *rest in mut_b4.MUTATIONS:
            with self.subTest(mid):
                self.assertNotEqual(old, new)
                self.assertIn(rest, ([], ["compile"]))
                with open(os.path.join(ROOT, path), encoding="utf-8") as f:
                    self.assertEqual(f.read().count(old), 1, path)

    def test_selection(self):
        self.assertEqual(mut_b4.selected([]), mut_b4.MUTATIONS)
        self.assertEqual([m[0] for m in mut_b4.selected(["M18", "M2"])], ["M2", "M18"])
        with self.assertRaises(SystemExit):
            mut_b4.selected(["M99"])


class ExitCode(unittest.TestCase):
    """`main` trả 0 chỉ khi mọi đột biến được chọn bị bắt; tệp luôn được trả về nguyên trạng."""

    MUTS = [
        ("T1", "một", "a.rs", "alpha", "ALPHA"),
        ("T2", "hai", "a.rs", "beta", "BETA"),
        ("T3", "biên dịch", "a.rs", "gamma", "GAMMA", "compile"),
    ]
    KILLED = fake(101, ["x::t"])
    E0027 = fake(101, [], True, "error[E0027]: pattern does not mention field `x`\n  --> a.rs:1:7\n")

    def setUp(self):
        self.cwd = os.getcwd()
        self.tmp = tempfile.TemporaryDirectory()
        with open(os.path.join(self.tmp.name, "a.rs"), "w", encoding="utf-8", newline="") as f:
            f.write("alpha beta gamma\n")
        patcher = mock.patch.object(mut_b4, "MUTATIONS", self.MUTS)
        patcher.start()
        self.addCleanup(patcher.stop)

    def tearDown(self):
        os.chdir(self.cwd)
        self.tmp.cleanup()

    def main(self, results):
        """Chạy `main` với bộ chạy giả trả lần lượt baseline xanh rồi `results`."""
        queue = [fake()] + list(results)
        code = mut_b4.main([self.tmp.name], runner=lambda: queue.pop(0))
        self.assertEqual(queue, [], "mỗi đột biến chạy đúng một lần")
        with open(os.path.join(self.tmp.name, "a.rs"), encoding="utf-8") as f:
            self.assertEqual(f.read(), "alpha beta gamma\n", "tệp trả về nguyên trạng")
        return code

    def test_all_killed_exit_zero(self):
        self.assertEqual(self.main([self.KILLED, self.KILLED, self.E0027]), 0)

    def test_survived_exit_nonzero(self):
        self.assertEqual(self.main([self.KILLED, fake(), self.E0027]), 1)

    def test_none_killed_exit_nonzero(self):
        self.assertEqual(self.main([fake(), fake(), fake()]), 1)

    def test_compile_error_not_killed(self):
        other = fake(101, [], True, "error[E0308]: mismatched types")
        self.assertEqual(self.main([other, self.KILLED, self.E0027]), 1)

    def test_e0027_elsewhere_not_killed(self):
        # Dương tính giả (Codex layerb4-r8 mục 4): E0027 ở tệp khác tệp bị đột biến không phải là bắt.
        other = fake(101, [], True, "error[E0027]: pattern does not mention field `x`\n  --> b.rs:3:9\n")
        self.assertEqual(self.main([self.KILLED, self.KILLED, other]), 1)

    def test_compile_expected_but_built(self):
        self.assertEqual(self.main([self.KILLED, self.KILLED, fake()]), 1)

    def test_timeout_not_killed(self):
        self.assertEqual(self.main([self.KILLED, fake(timed_out=True), self.E0027]), 1)

    def test_invalid_not_killed(self):
        with mock.patch.object(mut_b4, "MUTATIONS", self.MUTS + [("T4", "lạ", "a.rs", "delta", "DELTA")]):
            self.assertEqual(self.main([self.KILLED, self.KILLED, self.E0027]), 1)

    def test_baseline_failed_or_timed_out(self):
        for base in (fake(101, ["x::t"]), fake(timed_out=True)):
            with self.subTest(base=base):
                self.assertEqual(mut_b4.main([self.tmp.name], runner=lambda b=base: b), 1)


class Classify(unittest.TestCase):
    def test_statuses(self):
        self.assertEqual(mut_b4.classify(fake(101, ["x::t"])), "KILLED")
        self.assertEqual(mut_b4.classify(fake(101, [])), "SURVIVED")
        self.assertEqual(mut_b4.classify(fake()), "SURVIVED")
        self.assertEqual(mut_b4.classify(fake(101, [], True, "error[E0308]")), "COMPILE_ERROR")
        self.assertEqual(mut_b4.classify(fake(timed_out=True)), "TIMEOUT")
        here = "error[E0027]: pattern does not mention field `x`\n   --> crates/a/src/x.rs:12:9\n"
        self.assertEqual(mut_b4.classify(fake(101, [], True, here), "compile", "crates/a/src/x.rs"), "KILLED")
        windows = "error[E0027]: pattern does not mention field `x`\n   --> crates\\a\\src\\x.rs:12:9\n"
        self.assertEqual(mut_b4.classify(fake(101, [], True, windows), "compile", "crates/a/src/x.rs"), "KILLED")
        # Chỉ chuỗi E0027, không vị trí; hay vị trí ở tệp khác (cả khi tệp bị đột biến có lỗi khác): không bắt.
        self.assertEqual(mut_b4.classify(fake(101, [], True, "error[E0027]"), "compile", "x.rs"), "COMPILE_ERROR")
        elsewhere = ("error[E0027]: pattern does not mention field `x`\n   --> crates/a/src/y.rs:4:5\n"
                     "error[E0308]: mismatched types\n   --> crates/a/src/x.rs:12:9\n")
        self.assertEqual(mut_b4.classify(fake(101, [], True, elsewhere), "compile", "crates/a/src/x.rs"),
                         "COMPILE_ERROR")
        self.assertEqual(mut_b4.e0027_sites(elsewhere), [("crates/a/src/y.rs", 4)])
        self.assertEqual(mut_b4.classify(fake(101, [], True, "error[E0308]"), "compile"), "COMPILE_ERROR")
        self.assertEqual(mut_b4.classify(fake(), "compile"), "SURVIVED")
        self.assertEqual(mut_b4.classify(fake(timed_out=True), "compile"), "TIMEOUT")


class Timeout(unittest.TestCase):
    def test_run_kills_after_timeout(self):
        start = time.monotonic()
        result = mut_b4.run([sys.executable, "-c", "import time; time.sleep(60)"], timeout=1)
        self.assertTrue(result.timed_out)
        self.assertLess(time.monotonic() - start, 30, "tiến trình bị giết, không đợi hết 60 s")

    # Tiến trình con tạo một cháu ngủ (cháu kế thừa stdout/stderr, tức pipe của `run`), ghi PID cháu ra tệp (ghi tệp
    # tạm rồi đổi tên: tệp có mặt là đủ nội dung) rồi tự ngủ: giết riêng con thì cháu còn giữ pipe và `communicate()`
    # không hạn chờ tới khi cháu thoát (như cargo/rustc).
    TREE = ("import os, subprocess, sys, time; "
            "g = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(90)']); "
            "f = open(sys.argv[1] + '.tmp', 'w'); f.write(str(g.pid)); f.close(); "
            "os.replace(sys.argv[1] + '.tmp', sys.argv[1]); time.sleep(90)")

    # Giây tối đa chờ tín hiệu sẵn sàng (tệp PID của cháu) trước khi đồng hồ `timeout` của `run` bắt đầu.
    READY_S = 120.0

    def run_tree(self, timeout):
        """`run` trên cây con + cháu; trả (kết quả, giây từ lúc cháu sẵn sàng tới khi `run` trả). Dọn cháu nếu nó còn sống.

        Đồng hồ `timeout` chỉ bắt đầu khi cháu đã có (tệp PID): lần `communicate` đầu của `run` thăm dò tệp đó tối đa
        `READY_S` giây trước khi chờ, nên máy bận khởi động chậm không làm cây bị giết trước khi có cháu (test sẽ không
        kiểm gì) và không làm test đỏ giả.
        """
        with tempfile.TemporaryDirectory() as tmp:
            pid_file = os.path.join(tmp, "grandchild.pid")
            ready = []
            ready_s = self.READY_S

            class Synced(subprocess.Popen):
                def communicate(self, input=None, timeout=None):
                    if not ready:
                        deadline = time.monotonic() + ready_s
                        while (not os.path.exists(pid_file) and self.poll() is None
                               and time.monotonic() < deadline):
                            time.sleep(0.05)
                        ready.append(time.monotonic())
                    return super().communicate(input, timeout)

            with mock.patch.object(mut_b4.subprocess, "Popen", Synced):
                result = mut_b4.run([sys.executable, "-c", self.TREE, pid_file], timeout=timeout)
            elapsed = time.monotonic() - ready[0]
            self.assertTrue(os.path.exists(pid_file), f"cháu chưa sẵn sàng sau {self.READY_S:g} s")
            with open(pid_file) as f:
                pid = int(f.read())
            try:
                os.kill(pid, signal.SIGTERM)
            except OSError:
                pass
        return result, elapsed

    def test_run_kills_tree_holding_pipe(self):
        result, elapsed = self.run_tree(timeout=5)
        self.assertTrue(result.timed_out)
        # Giết cả cây thì pipe đóng ngay: xa dưới `timeout + DRAIN_S`.
        self.assertLess(elapsed, 5 + mut_b4.DRAIN_S / 2, "cháu còn giữ pipe: cây tiến trình chưa bị giết")

    def test_run_bounded_when_pipe_stays_held(self):
        # Giết riêng con (giả lập cháu thoát khỏi cây): đọc nốt pipe có hạn `DRAIN_S`, trả TIMEOUT, không treo.
        with mock.patch.object(mut_b4, "kill_tree", lambda p: p.kill()), mock.patch.object(mut_b4, "DRAIN_S", 2.0):
            result, elapsed = self.run_tree(timeout=5)
        self.assertTrue(result.timed_out)
        self.assertEqual(mut_b4.classify(result), "TIMEOUT")
        self.assertLess(elapsed, 5 + 2 + 20, "chờ pipe không hạn")

    def test_run_within_timeout(self):
        result = mut_b4.run([sys.executable, "-c", "print('test a::b ... FAILED')"], timeout=60)
        self.assertFalse(result.timed_out)
        self.assertEqual((result.code, result.failed), (0, ["a::b"]))


if __name__ == "__main__":
    unittest.main()
