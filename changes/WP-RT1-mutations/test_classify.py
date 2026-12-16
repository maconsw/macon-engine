"""Self-test của kit đột biến WP-RT1 (run.py, RT1-a và RT1-b): không cargo, không GPU.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-RT1-mutations -p "test_*.py"

Bốn phần: cây giả (tệp Rust nhỏ dựng trong thư mục tạm, đầu ra cargo giả) cho từng nhánh của bộ phân loại; kiểm
nền tảng (kit chỉ chạy trên POSIX); đường dọn tiến trình sau timeout (lệnh python giả, chỉ chạy trên POSIX); và mã
THẬT của repo cho các điểm mà kit dựa vào: mỗi điểm vá khớp đúng một lần (kiểm trong bộ nhớ, không ghi tệp), mỗi
oracle là một hàm `#[test]` có thật, và mọi oracle dự kiến đều nằm trong danh sách chạy ở lượt nền. Đổi mã mà quên
kit thì test này đỏ.
"""

import contextlib
import io
import os
import re
import sys
import tempfile
import time
import unittest

import run

ENG = run.ENG
NAME = "gpu::targets::tests::random_pool_operations_match_the_model"
REPO = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))

FAKE = {
    f"{ENG}/src/gpu/targets/tests.rs": """\
fn compare(at: &str, a: u64, b: u64) {
    assert_eq!(a, b, "{at}: tập ô");
}

#[test]
fn random_pool_operations_match_the_model() {
    let got = book.acquire(desc).expect("cấp");
    assert!(
        held <= quota,
        "P-1"
    );
    panic!("không phải assert"); // assert!(x)
}
""",
    f"{ENG}/src/gpu/targets/book.rs": """\
fn end_frame() {
    debug_assert!(self.in_frame, "end_frame không có begin_frame (E-1)");
    let x = self.slots[i].unwrap();
}

#[cfg(test)]
mod tests {
    #[test]
    fn unit() {
        assert!(false);
    }
}

fn after_tests() {
    assert!(self.ok, "production sau module test");
}
""",
}


def failed_output(path, line, *message, name=NAME):
    """Đầu ra cargo của một test `name` đỏ vì panic tại `path:line` với các dòng thông báo `message`."""
    return "\n".join([
        "   Compiling macon-engine v0.1.0-alpha.1",
        "running 1 test",
        f"thread '{name}' panicked at {path}:{line}:9:",
        *message,
        "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
        f"test {name} ... FAILED",
        "",
        "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 864 filtered out",
    ]) + "\n"


def line_of(text, needle, nth=0):
    """Số dòng (từ 1) của lần xuất hiện thứ `nth` của `needle` trong `text`."""
    hits = [i + 1 for i, line in enumerate(text.split("\n")) if needle in line]
    return hits[nth]


class FakeTreeTest(unittest.TestCase):
    """Từng nhánh của `classify` trên cây giả."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        for path, text in FAKE.items():
            full = os.path.join(folder.name, path)
            os.makedirs(os.path.dirname(full), exist_ok=True)
            with open(full, "w", encoding="utf-8", newline="\n") as f:
                f.write(text)
        cwd = os.getcwd()
        os.chdir(folder.name)
        self.addCleanup(os.chdir, cwd)

    def verdict(self, path, needle, *message, nth=0, code=101):
        line = line_of(FAKE[path], needle, nth)
        return run.classify(failed_output(path, line, *message), code, False, NAME, True)

    def test_assertion_of_a_test_helper_is_killed(self):
        path = f"{ENG}/src/gpu/targets/tests.rs"
        verdict, reason = self.verdict(path, "assert_eq!(a, b", "seed 3 bước 7: tập ô")
        self.assertEqual(verdict, "KILLED", reason)

    def test_multiline_assertion_is_killed_at_its_first_line(self):
        path = f"{ENG}/src/gpu/targets/tests.rs"
        verdict, reason = self.verdict(path, "assert!(", "P-1")
        self.assertEqual(verdict, "KILLED", reason)

    def test_debug_assert_of_the_engine_is_infra_error(self):
        path = f"{ENG}/src/gpu/targets/book.rs"
        verdict, reason = self.verdict(path, "debug_assert!(self.in_frame", "end_frame không có begin_frame")
        self.assertEqual(verdict, "INFRA_ERROR", reason)
        self.assertIn("outside test code", reason)
        # Module test nội tuyến không được phân tích: chỉ hai tệp test của oracle tính là mã test.
        verdict, reason = self.verdict(path, "assert!(false)", "assertion failed: false")
        self.assertEqual(verdict, "INFRA_ERROR", reason)

    def test_assertion_after_the_test_module_is_infra_error(self):
        # Review r1: assertion production sau dấu `}` đóng `mod tests` từng bị tính là KILLED.
        path = f"{ENG}/src/gpu/targets/book.rs"
        verdict, reason = self.verdict(path, "assert!(self.ok", "production sau module test")
        self.assertEqual(verdict, "INFRA_ERROR", reason)
        self.assertIn("outside test code", reason)

    def test_only_the_oracle_test_files_are_test_code(self):
        self.assertTrue(run.in_test_code(f"{ENG}/src/gpu/plan/tests.rs", 1))
        self.assertTrue(run.in_test_code(f"{ENG}/src/gpu/targets/tests.rs", 1))
        # RT1-b: module test của offscreen ở tệp riêng và tệp test tích hợp headless.
        self.assertTrue(run.in_test_code(f"{ENG}/src/offscreen/submit_tests.rs", 1))
        self.assertTrue(run.in_test_code(f"{ENG}/src/offscreen/stats_tests.rs", 1))
        self.assertTrue(run.in_test_code(f"{ENG}/tests/headless.rs", 1))
        for other in [f"{ENG}/src/gpu/targets/book.rs", f"{ENG}/src/gpu/viewport_tests.rs",
                      f"{ENG}/tests/offscreen/main.rs", f"{ENG}/src/text/tests.rs",
                      f"{ENG}/src/gpu/context.rs", f"{ENG}/src/gpu/draw.rs", f"{ENG}/src/offscreen.rs",
                      f"{ENG}/src/headless.rs", f"{ENG}/tests/common/mod.rs",
                      f"{ENG}/src/offscreen/shadow_tests.rs"]:
            self.assertFalse(run.in_test_code(other, 1), other)

    def test_every_test_file_is_a_source_of_oracles(self):
        self.assertEqual(sorted(run.TEST_FILES), sorted(set(run.ORACLE_SOURCES.values())))

    def test_gpu_oracles_run_with_require_gpu(self):
        # Không có adapter thì test GPU in SKIPPED và qua; kit đặt MACON_REQUIRE_GPU=1 cho mọi lần chạy oracle.
        script = "import os, sys; print('running 1 test'); sys.exit(0 if os.environ.get('MACON_REQUIRE_GPU') == '1' else 3)"
        out, code, timed_out = run.run_command([sys.executable, "-c", script], 30)
        self.assertEqual((code, timed_out), (0, False), out)

    def test_integration_oracles_use_their_test_binary(self):
        self.assertEqual(run.test_cmd(run.H_IDLE)[:7],
                         ["cargo", "test", "-p", "macon-engine", "--locked", "--test", "headless"])
        self.assertIn("--lib", run.test_cmd(run.G_SUBMITS))

    def test_unwrap_expect_and_panic_are_infra_error(self):
        verdict, _ = self.verdict(f"{ENG}/src/gpu/targets/book.rs", ".unwrap()", "called `Option::unwrap()`")
        self.assertEqual(verdict, "INFRA_ERROR")
        verdict, _ = self.verdict(f"{ENG}/src/gpu/targets/tests.rs", '.expect("cấp")', "cấp: lỗi")
        self.assertEqual(verdict, "INFRA_ERROR")
        verdict, _ = self.verdict(f"{ENG}/src/gpu/targets/tests.rs", 'panic!("không phải assert")', "x")
        self.assertEqual(verdict, "INFRA_ERROR")

    def test_panic_outside_the_engine_is_infra_error(self):
        out = failed_output("/rustc/abc/library/core/src/slice/index.rs", 10, "index out of bounds")
        self.assertEqual(run.classify(out, 101, False, NAME, True)[0], "INFRA_ERROR")

    def test_other_outcomes(self):
        ok = f"running 1 test\ntest {NAME} ... ok\n\ntest result: ok. 1 passed; 0 failed; 0 ignored\n"
        self.assertEqual(run.classify(ok, 0, False, NAME, False)[0], "PASS")
        self.assertEqual(run.classify(ok, 0, False, NAME, True)[0], "SURVIVED")
        self.assertEqual(run.classify("running 1 test\nSKIPPED: x\n" + ok, 0, False, NAME, True)[0], "INFRA_ERROR")
        self.assertEqual(run.classify("running 0 tests\n", 0, False, NAME, True)[0], "INFRA_ERROR")
        self.assertEqual(run.classify("", -9, True, NAME, True)[0], "TIMEOUT")
        self.assertEqual(run.classify("error[E0308]: mismatched types\n", 101, False, NAME, True)[0], "BUILD_ERROR")
        path = f"{ENG}/src/gpu/targets/tests.rs"
        verdict, _ = self.verdict(path, "assert_eq!(a, b", "x", code=134)
        self.assertEqual(verdict, "INFRA_ERROR")


class PlatformTest(unittest.TestCase):
    """Kit chỉ chạy trên POSIX: kiểm nền tảng trước mọi việc khác."""

    def test_platform_problem(self):
        self.assertIsNone(run.platform_problem("posix", True))
        self.assertIn("POSIX", run.platform_problem("nt", False))
        self.assertIn("POSIX", run.platform_problem("posix", False))

    def test_main_stops_with_infra_error_off_posix(self):
        original = run.platform_problem
        run.platform_problem = lambda: "the kit runs on POSIX only"
        self.addCleanup(setattr, run, "platform_problem", original)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = run.main(1)
        self.assertEqual(code, 1)
        self.assertIn("INFRA_ERROR: the kit runs on POSIX only", out.getvalue())
        self.assertIn("KIT_STATUS=1", out.getvalue())
        self.assertNotIn("=== BASE", out.getvalue())


@unittest.skipUnless(os.name == "posix", "kit chỉ chạy trên POSIX")
class CleanupTest(unittest.TestCase):
    """Đường dọn tiến trình sau timeout của `run`: lệnh giả (python), không cargo."""

    def run_fake(self, child):
        """`run` với lệnh giả: tiến trình cha in `running 1 test`, sinh con chạy `child` (giữ đầu ghi pipe), ngủ."""
        script = ("import subprocess, sys, time\n"
                  f"subprocess.Popen([sys.executable, '-c', {child!r}])\n"
                  "print('running 1 test', flush=True)\n"
                  "time.sleep(60)\n")
        original = run.test_cmd
        run.test_cmd = lambda oracle: [sys.executable, "-c", script]
        self.addCleanup(setattr, run, "test_cmd", original)
        started = time.monotonic()
        verdict = run.run("SELF", ("lib", NAME), 1, mutated=True)
        return verdict, time.monotonic() - started

    def test_timeout_kills_the_whole_group(self):
        verdict, elapsed = self.run_fake("import time; time.sleep(60)")
        self.assertEqual(verdict, "TIMEOUT")
        self.assertLess(elapsed, 15)

    def test_timeout_does_not_wait_for_a_pipe_holder_outside_the_group(self):
        # Cháu tự tách phiên (killpg không tới) và giữ pipe 20 s: `run` không được chờ EOF.
        verdict, elapsed = self.run_fake("import os, time; os.setsid(); time.sleep(20)")
        self.assertEqual(verdict, "TIMEOUT")
        self.assertLess(elapsed, 15)


class RealTreeTest(unittest.TestCase):
    """Các điểm kit dựa vào có trong mã thật của repo."""

    def setUp(self):
        cwd = os.getcwd()
        os.chdir(REPO)
        self.addCleanup(os.chdir, cwd)

    def test_every_patch_site_matches_exactly_once(self):
        for mid, _, patches, _ in run.MUTANTS:
            files = run.patched(mid, patches)
            for path, (original, mutated) in files.items():
                self.assertNotEqual(original, mutated, f"{mid}: {path}")
                self.assertEqual(run.read(path), original, f"{mid}: patched() không được ghi tệp")

    def test_every_oracle_is_a_real_test_and_runs_at_base(self):
        for mid, _, _, oracles in run.MUTANTS:
            self.assertTrue(oracles, mid)
            for oracle in oracles:
                self.assertIn(oracle, run.ALL_ORACLES, f"{mid}: {oracle[1]} không chạy ở lượt nền")
        self.assertEqual(len(run.ALL_ORACLES), len(set(run.ALL_ORACLES)))
        for binary, name in run.ALL_ORACLES:
            self.assertIn(binary, ("lib", "headless"), name)
            # Tiền tố dài nhất khớp: mỗi oracle thuộc đúng một tệp test của kit.
            prefix = max((p for b, p in run.ORACLE_SOURCES if b == binary and name.startswith(p)), key=len)
            fn = name[len(prefix):]
            self.assertNotIn("::", fn, name)
            source = run.read(run.ORACLE_SOURCES[(binary, prefix)])
            self.assertRegex(source, r"#\[test\]\n(?:#\[[^\n]*\]\n)*fn " + re.escape(fn) + r"\(\)", name)

    def test_mutant_ids_are_unique_and_cover_the_ids_of_the_plan(self):
        ids = [m[0] for m in run.MUTANTS]
        self.assertEqual(len(ids), len(set(ids)))
        for n in list(range(1, 10)) + [21, 22, 23, 25, 26]:
            self.assertIn(f"M-{n}", ids)
        # RT1-b (b8): mọi id RT1-b của 7.4 trừ M-13 và M-19 (chỉ `debug_assert` của engine bắt, xem run.py), và
        # ít nhất 12 đột biến mới.
        rt1b = [10, 11, 12, 14, 15, 16, 17, 18, 20, 24]
        for n in rt1b:
            self.assertIn(f"M-{n}", ids)
        self.assertNotIn("M-13", ids)
        self.assertNotIn("M-19", ids)
        new = [i for i in ids if int(i[2:]) in rt1b or int(i[2:]) >= 51]
        self.assertGreaterEqual(len(new), 12)

    def test_rt1b_mutants_use_only_rt1b_oracles(self):
        # Đột biến RT1-b chỉ được dự đoán bằng oracle GPU (tệp test của RT1-b), để KILLED là khẳng định của test đó.
        # Ngoại lệ: đột biến chỉ vá sổ thuần CPU (`book.rs`, như RT1-a; fix1 M-63) được dùng thêm oracle CPU của sổ.
        rt1b_files = set(run.TEST_FILES[2:])
        for mid, _, patches, oracles in run.MUTANTS:
            n = int(mid[2:])
            book_only = all(path == run.BOOK for path, _, _ in patches)
            if (n in (10, 11, 12, 14, 15, 16, 17, 18, 20, 24) or n >= 51) and not book_only:
                for oracle in oracles:
                    prefix = max((p for b, p in run.ORACLE_SOURCES if b == oracle[0] and oracle[1].startswith(p)),
                                 key=len)
                    self.assertIn(run.ORACLE_SOURCES[(oracle[0], prefix)], rt1b_files, f"{mid}: {oracle[1]}")


if __name__ == "__main__":
    unittest.main()
