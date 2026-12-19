"""Self-test của kit đột biến WP-PATH (`run.py`): không cargo, không GPU.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-PATH-mutations -p "test_*.py"

Năm phần: cây giả (tệp Rust nhỏ trong thư mục tạm, đầu ra cargo giả) cho từng nhánh của bộ phân loại, nhất là chỗ nào là
mã test (`src/**` theo `#[cfg(test)]`, cả tệp `tests/**`) và `debug_assert` là khoảng trống; cổng 6.5, so hai log, báo
cáo; bản chép tạm (cây gốc không bị ghi, bản chép bị xoá); đường dọn tiến trình sau timeout (lệnh python giả, chỉ POSIX);
và mã THẬT của repo: mỗi điểm vá khớp đúng một lần, mỗi oracle là một hàm `#[test]` có thật nằm trong mã test, mã đột
biến khớp bảng 6.5. Đổi mã mà quên kit thì test này đỏ.
"""

import contextlib
import io
import os
import re
import signal
import sys
import tempfile
import time
import unittest
import unittest.mock

import run

ENG = run.ENG
NAME = "offscreen::path_tests::case"

FAKE = {
    f"{ENG}/src/lib.rs": """\
mod offscreen;
mod gpu;
mod whole;
#[cfg(test)]
#[path = "elsewhere.rs"]
mod renamed;
""",
    f"{ENG}/src/offscreen.rs": """\
#[cfg(test)]
mod path_tests;
mod real;

fn product() {
    assert!(ok, "invariant");
}
""",
    f"{ENG}/src/offscreen/path_tests.rs": """\
#[test]
fn case() {
    assert_eq!(a, b, "bộ đếm");
    debug_assert!(c, "test");
    let image = r.render().expect("render");
    panic!("không phải assert"); // assert!(x)
    assert!(
        near > 0,
        "nhiều dòng"
    );
}

mod random;
""",
    f"{ENG}/src/offscreen/path_tests/random.rs": """\
pub(super) fn judge() {
    assert!(failures.is_empty(), "Oracle 1");
}
""",
    f"{ENG}/src/offscreen/real.rs": """\
fn real() {
    assert!(y, "sản phẩm");
}
""",
    f"{ENG}/src/gpu.rs": """\
mod path;
""",
    f"{ENG}/src/gpu/path.rs": """\
fn product() {
    debug_assert!(self.ok, "bất biến");
    assert!(self.ok, "sản phẩm");
}

#[cfg(test)]
fn helper() {
    assert_eq!(1, 1);
}

#[cfg(test)]
mod tests {
    #[test]
    fn unit() {
        assert!(false);
    }
}

fn after_tests() {
    assert!(after, "sản phẩm sau module test");
}
""",
    f"{ENG}/src/whole.rs": """\
#![cfg(test)]
fn f() {
    assert!(z);
}
""",
    f"{ENG}/src/elsewhere.rs": """\
fn g() {
    assert!(w);
}
""",
    f"{ENG}/tests/offscreen/path_random.rs": """\
fn out_of_domain() {
    assert_eq!(changed, [1, 0, 0, 0, 0], "{what}");
}
""",
    f"{ENG}/tests/common/mod.rs": """\
pub fn same() {
    assert_eq!(a, b, "{what}");
}
""",
}


def failed_output(path, line, *message, name=NAME, thread_id=False):
    """Đầu ra cargo của test `name` đỏ vì panic tại `path:line` với các dòng `message`."""
    tid = " (4242)" if thread_id else ""
    return "\n".join([
        "   Compiling macon-engine v0.1.0-alpha.1",
        "running 1 test",
        f"thread '{name}'{tid} panicked at {path}:{line}:9:",
        *message,
        "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
        f"test {name} ... FAILED",
        "",
        "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1700 filtered out",
    ]) + "\n"


def line_of(text, needle, nth=0):
    """Số dòng (từ 1) của lần xuất hiện thứ `nth` của `needle` trong `text`."""
    return [i + 1 for i, line in enumerate(text.split("\n")) if needle in line][nth]


def make_tree(root, files):
    for path, text in files.items():
        full = os.path.join(root, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)


class FakeTreeTest(unittest.TestCase):
    """Từng nhánh của `classify` trên cây giả."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        make_tree(folder.name, FAKE)
        cwd = os.getcwd()
        os.chdir(folder.name)
        self.addCleanup(os.chdir, cwd)

    def verdict(self, path, needle, nth=0, code=101, thread_id=False):
        line = line_of(FAKE[path], needle, nth)
        return run.classify(failed_output(path, line, "msg", thread_id=thread_id), code, False, NAME, True)

    def assertVerdict(self, want, path, needle, **kw):
        verdict, reason = self.verdict(path, needle, **kw)
        self.assertEqual(verdict, want, f"{path} `{needle}`: {reason}")
        return reason

    def test_assertion_of_a_test_module_file_is_killed(self):
        path = f"{ENG}/src/offscreen/path_tests.rs"
        reason = self.assertVerdict("KILLED", path, "assert_eq!(a, b")
        self.assertIn(f"{path}:3", reason)
        # Khẳng định nhiều dòng: Rust báo dòng của tên macro (lần thứ ba của chuỗi, sau `debug_assert!` và comment).
        self.assertVerdict("KILLED", path, "assert!(", nth=2)
        self.assertEqual(FAKE[path].split("\n")[line_of(FAKE[path], "assert!(", 2) - 1], "    assert!(")
        # Định dạng luồng có số hiệu (Rust mới): `thread 'x' (4242) panicked at`.
        self.assertVerdict("KILLED", path, "assert_eq!(a, b", thread_id=True)

    def test_module_of_a_test_module_is_test_code(self):
        # `mod random;` không có `#[cfg(test)]` nhưng tệp cha là module test.
        self.assertVerdict("KILLED", f"{ENG}/src/offscreen/path_tests/random.rs", "assert!(failures")

    def test_integration_test_files_are_test_code(self):
        # Bài học b7: PA16 đỏ ở `tests/offscreen/path_random.rs` mà kit cũ chỉ nhận `src/`.
        self.assertVerdict("KILLED", f"{ENG}/tests/offscreen/path_random.rs", "assert_eq!(changed")
        self.assertVerdict("KILLED", f"{ENG}/tests/common/mod.rs", "assert_eq!(a, b")

    def test_inline_cfg_test_items_are_test_code(self):
        path = f"{ENG}/src/gpu/path.rs"
        self.assertVerdict("KILLED", path, "assert!(false)")
        self.assertVerdict("KILLED", path, "assert_eq!(1, 1)")
        self.assertVerdict("KILLED", f"{ENG}/src/whole.rs", "assert!(z)")

    def test_product_assertions_are_infra_error(self):
        path = f"{ENG}/src/gpu/path.rs"
        for needle in ['assert!(self.ok, "sản phẩm")', "assert!(after"]:
            reason = self.assertVerdict("INFRA_ERROR", path, needle)
            self.assertIn("outside test code", reason)
        self.assertIn("outside test code", self.assertVerdict("INFRA_ERROR", f"{ENG}/src/offscreen.rs", "assert!(ok"))
        # Module sản phẩm cạnh module test.
        self.assertVerdict("INFRA_ERROR", f"{ENG}/src/offscreen/real.rs", "assert!(y")
        # Khai bằng `#[path]`: không nhận ra là mã test, nên bảo thủ.
        self.assertVerdict("INFRA_ERROR", f"{ENG}/src/elsewhere.rs", "assert!(w)")

    def test_debug_assert_is_a_gap_not_a_kill(self):
        for path, needle in [(f"{ENG}/src/gpu/path.rs", "debug_assert!(self.ok"),
                             (f"{ENG}/src/offscreen/path_tests.rs", "debug_assert!(c")]:
            reason = self.assertVerdict("DEBUG_ASSERT_GAP", path, needle)
            self.assertIn("not counted", reason)

    def test_expect_and_panic_are_infra_error(self):
        path = f"{ENG}/src/offscreen/path_tests.rs"
        self.assertIn("not an assertion", self.assertVerdict("INFRA_ERROR", path, '.expect("render")'))
        # `assert!` chỉ trong comment không tính.
        self.assertIn("not an assertion", self.assertVerdict("INFRA_ERROR", path, "panic!("))

    def test_panic_outside_the_engine_is_infra_error(self):
        out = failed_output("/home/u/.cargo/registry/src/wgpu-27.0.1/src/backend/wgpu_core.rs", 3000,
                            "wgpu error: Validation Error")
        verdict, reason = run.classify(out, 101, False, NAME, True)
        self.assertEqual(verdict, "INFRA_ERROR")
        self.assertIn("outside macon-engine", reason)

    def test_other_outcomes(self):
        ok = f"running 1 test\ntest {NAME} ... ok\n\ntest result: ok. 1 passed; 0 failed; 0 ignored\n"
        self.assertEqual(run.classify(ok, 0, False, NAME, False)[0], "PASS")
        self.assertEqual(run.classify(ok, 0, False, NAME, True)[0], "SURVIVED")
        self.assertEqual(run.classify("running 1 test\nSKIPPED: x\n" + ok, 0, False, NAME, True)[0], "INFRA_ERROR")
        self.assertEqual(run.classify("SKIPPED-CAPABILITY: msaa-scissor-leak\n" + ok, 0, False, NAME, False)[0],
                         "INFRA_ERROR")
        self.assertEqual(run.classify("running 0 tests\n", 0, False, NAME, True)[0], "INFRA_ERROR")
        self.assertEqual(run.classify("", -9, True, NAME, True)[0], "TIMEOUT")
        self.assertEqual(run.classify("error[E0308]: mismatched types\n", 101, False, NAME, True)[0], "BUILD_ERROR")
        # Đỏ ở khẳng định của test nhưng mã thoát lạ (tiến trình chết): không tính.
        path = f"{ENG}/src/offscreen/path_tests.rs"
        self.assertVerdict("INFRA_ERROR", path, "assert_eq!(a, b", code=134)
        # Test đỏ mà không có dòng panic của chính luồng đó.
        out = failed_output(path, 3, "x", name="other::test").replace("test other::test ... FAILED",
                                                                     f"test {NAME} ... FAILED")
        self.assertEqual(run.classify(out, 101, False, NAME, True)[0], "INFRA_ERROR")


class GateTest(unittest.TestCase):
    """Cổng 6.5 (`gate`): đột biến KILLED khi mọi oracle dự kiến KILLED; khoảng trống `debug_assert` không tính."""

    def table(self, verdicts):
        return [(f"PA-{i}", "d", [("t", v) for v in vs]) for i, vs in enumerate(verdicts, start=1)]

    def test_fifteen_killed_mutants_pass_the_gate(self):
        status, killed, gaps, survived = run.gate(self.table([["KILLED"]] * 15), True)
        self.assertEqual((status, len(killed), gaps, survived), (0, 15, [], []))

    def test_fourteen_killed_mutants_fail_the_full_gate(self):
        self.assertEqual(run.gate(self.table([["KILLED"]] * 14), True)[0], 1)
        # Lượt `--only` không áp ngưỡng (chỉ đòi mọi lần chạy KILLED).
        self.assertEqual(run.gate(self.table([["KILLED"]] * 2), False)[0], 0)

    def test_a_gap_or_a_survivor_is_reported_and_fails(self):
        table = self.table([["KILLED"]] * 16 + [["KILLED", "DEBUG_ASSERT_GAP"], ["SURVIVED"], ["INFRA_ERROR"]])
        status, killed, gaps, survived = run.gate(table, True)
        self.assertEqual(status, 1)
        self.assertEqual(len(killed), 16)
        self.assertEqual(gaps, ["PA-17"])
        self.assertEqual(survived, ["PA-18"])


LOG = """\
=== BASE (timeout 1500 s per run)
--- BASE {t1}: exit 0, ran=True, verdict=PASS (the one test passed), 3 s
    test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1700 filtered out; finished in 0.10s
=== MUTANT PA-1: x
--- PA-1 {t1}: exit 101, ran=True, verdict=KILLED (assertion at {site}), 95 s
    | thread '{t1}' panicked at {site}:1:
    | msg
KIT_STATUS={status}
"""


class LogTest(unittest.TestCase):
    """`parse_log`, `compare_logs` (tất định qua hai lượt), `report`."""

    def write(self, folder, name, **kw):
        values = dict(t1=run.GR_RULE[1], site=f"{ENG}/src/graphics/path.rs:1774", status=0)
        values.update(kw)
        path = os.path.join(folder, name)
        with open(path, "w", encoding="utf-8") as f:
            f.write(LOG.format(**values))
        return path

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def test_same_runs_compare_equal(self):
        a = self.write(self.folder, "a.log")
        b = self.write(self.folder, "b.log")
        self.assertEqual(run.compare_logs(a, b), [])

    def test_another_assertion_site_is_a_difference(self):
        a = self.write(self.folder, "a.log")
        b = self.write(self.folder, "b.log", site=f"{ENG}/src/graphics/path.rs:1775")
        self.assertEqual(len(run.compare_logs(a, b)), 1)

    def test_report_lists_every_mutant_and_the_run_verdicts(self):
        text = run.report(self.write(self.folder, "a.log"))
        self.assertTrue(text.startswith("Đếm theo loại (lần chạy oracle dự kiến trên đột biến): `KILLED` 1."), text[:200])
        summary = text.split("## Bảng tóm tắt", 1)[1].split("\n## ", 1)[0]
        rows = re.findall(r"^\| (PA-\d+) \| .* \| `([^`]+)` \| `(\w[\w ]*)` \| `([^`]*)` \|$", summary, re.M)
        self.assertEqual(len(rows), sum(len(m[4]) for m in run.MUTANTS))
        self.assertIn(("PA-1", run.GR_RULE[1], "KILLED", "src/graphics/path.rs:1774"), rows)
        self.assertEqual(sum(1 for r in rows if r[2] == "KHÔNG CHẠY"), len(rows) - 1)
        self.assertIn("Dòng kết luận của lượt: `KIT_STATUS=0`.", text)


class CopyTest(unittest.TestCase):
    """Kit tự dựng bản chép tạm: cây gốc không bị ghi, bản chép bỏ `target`/`.git` và bị xoá sau lượt."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = os.path.join(folder.name, "repo")
        make_tree(self.root, {"a/b.rs": "fn main() {}\n", "target/debug/x": "rác", ".git/HEAD": "ref",
                              "a/target/y": "rác"})

    def test_copy_skips_target_and_git(self):
        dest = os.path.join(tempfile.mkdtemp(prefix="wp-path-mut-test-"), "tree")
        self.addCleanup(lambda: __import__("shutil").rmtree(os.path.dirname(dest), ignore_errors=True))
        run.copy_tree(self.root, dest)
        self.assertTrue(os.path.isfile(os.path.join(dest, "a", "b.rs")))
        for gone in ["target", ".git", os.path.join("a", "target")]:
            self.assertFalse(os.path.exists(os.path.join(dest, gone)), gone)

    def test_main_patches_only_the_copy_and_removes_it(self):
        seen = {}

        def fake_run_kit(mutants, oracles, timeout, env, full, started):
            seen["cwd"] = os.getcwd()
            seen["env"] = env
            seen["full"] = full
            with open(os.path.join("a", "b.rs"), "w", encoding="utf-8") as f:
                f.write("đột biến\n")
            return 0

        out = io.StringIO()
        with unittest.mock.patch.object(run, "platform_problem", lambda: None), \
                unittest.mock.patch.object(run, "REPO", self.root), \
                unittest.mock.patch.object(run, "run_kit", fake_run_kit), \
                unittest.mock.patch.object(sys, "stdout", out):
            out.reconfigure = lambda **_: None
            code = run.main(1)
        self.assertEqual(code, 0)
        self.assertNotEqual(os.path.realpath(seen["cwd"]), os.path.realpath(self.root))
        self.assertFalse(os.path.realpath(seen["cwd"]).startswith(os.path.realpath(self.root) + os.sep))
        self.assertEqual(seen["env"]["CARGO_TARGET_DIR"], os.path.join(seen["cwd"], "target"))
        self.assertTrue(seen["full"])
        with open(os.path.join(self.root, "a", "b.rs"), encoding="utf-8") as f:
            self.assertEqual(f.read(), "fn main() {}\n", "cây gốc bị ghi")
        self.assertFalse(os.path.exists(os.path.dirname(seen["cwd"])), "bản chép không bị xoá")
        self.assertIn("exists afterwards: False", out.getvalue())

    def test_child_env_forces_the_gpu_and_drops_golden_and_case_selection(self):
        with unittest.mock.patch.dict(os.environ, {"MACON_UPDATE_GOLDEN": "1", "MACON_PATH_RANDOM_CASE": "1:66",
                                                   "MACON_TEST_TIMEOUT_SECS": "300"}):
            env = run.child_env("/tmp/x/target")
        self.assertEqual(env["MACON_REQUIRE_GPU"], "1")
        self.assertEqual(env["CARGO_TARGET_DIR"], "/tmp/x/target")
        self.assertNotIn("MACON_UPDATE_GOLDEN", env)
        self.assertNotIn("MACON_PATH_RANDOM_CASE", env)
        self.assertEqual(env["MACON_TEST_TIMEOUT_SECS"], "300")


class RunKitTest(unittest.TestCase):
    """`run_kit` với lần chạy giả: vá rồi khôi phục tệp, bảng và trạng thái."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        make_tree(folder.name, {"x.rs": "let a = 1;\nlet b = 2;\n"})
        cwd = os.getcwd()
        os.chdir(folder.name)
        self.addCleanup(os.chdir, cwd)

    def kit(self, verdicts, n=1):
        oracle = ("lib", "m::t")
        mutants = [(f"PA-{i}", "cache", "d", [("x.rs", "let a = 1;\n", f"let a = {i + 2};\n")], [oracle])
                   for i in range(n)]
        seen = []

        def fake_run(label, oracle_, timeout, mutated, env):
            if label == "BASE":
                return "PASS"
            with open("x.rs", encoding="utf-8") as f:
                seen.append(f.read())
            return verdicts(label)

        out = io.StringIO()
        with unittest.mock.patch.object(run, "run", fake_run), contextlib.redirect_stdout(out):
            code = run.run_kit(mutants, [oracle], 1, {}, n >= run.GATE_KILLED, time.time())
        with open("x.rs", encoding="utf-8") as f:
            self.assertEqual(f.read(), "let a = 1;\nlet b = 2;\n", "tệp không được khôi phục")
        return code, out.getvalue(), seen

    def test_every_mutant_is_applied_then_restored(self):
        code, out, seen = self.kit(lambda label: "KILLED", n=run.GATE_KILLED)
        self.assertEqual(code, 0, out)
        self.assertEqual(seen[0], "let a = 2;\nlet b = 2;\n")
        self.assertIn(f"KILLED_MUTANTS={run.GATE_KILLED}/{run.GATE_KILLED}", out)
        self.assertIn("KIT_STATUS=0", out)

    def test_a_gap_fails_the_kit_and_is_listed(self):
        code, out, _ = self.kit(lambda label: "DEBUG_ASSERT_GAP" if label == "PA-3" else "KILLED",
                                n=run.GATE_KILLED + 1)
        self.assertEqual(code, 1)
        self.assertIn("DEBUG_ASSERT_GAPS=PA-3", out)

    def test_a_patch_that_does_not_match_is_an_error(self):
        out = io.StringIO()
        mutants = [("PA-1", "cache", "d", [("x.rs", "không có\n", "x\n")], [("lib", "m::t")])]
        with unittest.mock.patch.object(run, "run", lambda *a: "PASS"), contextlib.redirect_stdout(out):
            code = run.run_kit(mutants, [("lib", "m::t")], 1, {}, False, time.time())
        self.assertEqual(code, 1)
        self.assertIn("PATCH_ERROR", out.getvalue())


class PlatformTest(unittest.TestCase):
    """Kit chỉ chạy trên POSIX; dòng lệnh."""

    def test_platform_problem(self):
        self.assertIsNone(run.platform_problem("posix", True))
        self.assertIn("POSIX", run.platform_problem("nt", False))
        self.assertIn("POSIX", run.platform_problem("posix", False))

    def test_main_stops_with_infra_error_off_posix_before_copying(self):
        out = io.StringIO()
        with unittest.mock.patch.object(run, "platform_problem", lambda: "the kit runs on POSIX only"), \
                unittest.mock.patch.object(run, "copy_tree", lambda *a: self.fail("đã chép")), \
                contextlib.redirect_stdout(out):
            self.assertEqual(run.main(1), 1)
        self.assertIn("INFRA_ERROR: the kit runs on POSIX only", out.getvalue())
        self.assertIn("KIT_STATUS=1", out.getvalue())

    def test_unknown_or_empty_only_is_rejected_before_copying(self):
        for only, message in [(["PA-999"], "unknown mutant ids: PA-999"), ([], "--only names no mutant id")]:
            out = io.StringIO()
            with unittest.mock.patch.object(run, "platform_problem", lambda: None), \
                    unittest.mock.patch.object(run, "copy_tree", lambda *a: self.fail("đã chép")), \
                    contextlib.redirect_stdout(out):
                self.assertEqual(run.main(1, only), 1)
            self.assertIn(f"INFRA_ERROR: {message}", out.getvalue())
            self.assertNotIn("KIT_STATUS=0", out.getvalue())
        self.assertEqual(run.only_ids(",,PA-1,,PA-5,"), ["PA-1", "PA-5"])

    def test_arguments(self):
        self.assertEqual(run.parse_args([]), ("run", (run.DEFAULT_TIMEOUT, None, False)))
        self.assertEqual(run.parse_args(["--only", "PA-1", "--timeout", "9", "--keep"]),
                         ("run", (9, ["PA-1"], True)))
        self.assertEqual(run.parse_args(["--report", "x.log"]), ("report", "x.log"))
        self.assertEqual(run.parse_args(["--compare", "a", "b"]), ("compare", ("a", "b")))
        with self.assertRaises(ValueError):
            run.parse_args(["--bogus"])


def process_gone(pid):
    """Tiến trình `pid` không còn chạy: không tồn tại, hoặc là zombie chờ được thu (Linux, `/proc`)."""
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return True
    except PermissionError:
        return False
    try:
        with open(f"/proc/{pid}/stat", encoding="utf-8") as f:
            return f.read().rsplit(")", 1)[1].split()[0] == "Z"
    except (OSError, IndexError):
        return False


def kill_quietly(pid):
    try:
        os.kill(pid, signal.SIGKILL)
    except OSError:
        pass


@unittest.skipUnless(os.name == "posix", "kit chỉ chạy trên POSIX")
class CleanupTest(unittest.TestCase):
    """Đường dọn tiến trình sau timeout của `run`: lệnh giả (python), không cargo (chép từ kit WP-MSAA)."""

    def run_fake(self, child, timeout=1, ready=None):
        wait = ""
        if ready:
            wait = ("deadline = time.monotonic() + 10\n"
                    f"while not os.path.exists({ready!r}) and time.monotonic() < deadline:\n"
                    "    time.sleep(0.01)\n")
        script = ("import os, subprocess, sys, time\n"
                  f"subprocess.Popen([sys.executable, '-c', {child!r}])\n"
                  + wait
                  + "print('running 1 test', flush=True)\n"
                  "time.sleep(60)\n")
        started = time.monotonic()
        with unittest.mock.patch.object(run, "test_cmd", lambda oracle: [sys.executable, "-c", script]), \
                contextlib.redirect_stdout(io.StringIO()):
            verdict = run.run("SELF", ("lib", NAME), timeout, True, dict(os.environ))
        return verdict, time.monotonic() - started

    def test_timeout_kills_the_whole_group(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        ready = os.path.join(folder.name, "child.pid")
        child = ("import os, time\n"
                 f"with open({ready!r} + '.tmp', 'w') as f:\n"
                 "    f.write(str(os.getpid()))\n"
                 f"os.replace({ready!r} + '.tmp', {ready!r})\n"
                 "time.sleep(60)\n")
        timeout = 3
        verdict, elapsed = self.run_fake(child, timeout=timeout, ready=ready)
        self.assertEqual(verdict, "TIMEOUT")
        with open(ready) as f:
            pid = int(f.read())
        self.addCleanup(kill_quietly, pid)
        deadline = time.monotonic() + 5
        while not process_gone(pid) and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertTrue(process_gone(pid), f"tiến trình con {pid} còn chạy sau timeout")
        self.assertLess(elapsed, timeout + run.DRAIN_TIMEOUT - 1)

    def test_timeout_does_not_wait_for_a_pipe_holder_outside_the_group(self):
        verdict, elapsed = self.run_fake("import os, time; os.setsid(); time.sleep(20)")
        self.assertEqual(verdict, "TIMEOUT")
        self.assertLess(elapsed, 15)


class RealTreeTest(unittest.TestCase):
    """Các điểm kit dựa vào có trong mã thật của repo."""

    def setUp(self):
        cwd = os.getcwd()
        os.chdir(run.REPO)
        self.addCleanup(os.chdir, cwd)

    def test_every_patch_site_matches_exactly_once(self):
        for mid, _, _, patches, _ in run.MUTANTS:
            files = run.patched(mid, patches)
            for path, (original, mutated) in files.items():
                self.assertNotEqual(original, mutated, f"{mid}: {path}")
                self.assertEqual(run.read(path), original, f"{mid}: patched() không được ghi tệp")

    def test_every_oracle_is_a_real_test_in_test_code(self):
        self.assertEqual(len(run.ALL_ORACLES), len(set(run.ALL_ORACLES)))
        for binary, name in run.ALL_ORACLES:
            prefix = max((p for b, p in run.ORACLE_SOURCES if b == binary and name.startswith(p)), key=len)
            fn = name[len(prefix):]
            self.assertNotIn("::", fn, name)
            path = run.ORACLE_SOURCES[(binary, prefix)]
            source = run.read(path).replace("\r\n", "\n")
            m = re.search(r"^[ \t]*#\[test\]\n(?:[ \t]*#\[[^\n]*\]\n)*[ \t]*fn " + re.escape(fn) + r"\(\)",
                          source, re.M)
            self.assertIsNotNone(m, name)
            # Thân oracle là mã test theo chính luật của bộ phân loại (khẳng định của nó tính được là KILLED).
            line = source[:m.end()].count("\n") + 1
            self.assertTrue(run.in_test_code(path, line), f"{name}: {path}:{line}")
            self.assertTrue(run.in_test_code(path, line + 1), f"{name}: {path}:{line + 1}")

    def test_every_oracle_is_predicted_and_every_prediction_runs_at_base(self):
        predicted = {o for m in run.MUTANTS for o in m[4]}
        self.assertEqual(sorted(predicted), sorted(run.ALL_ORACLES))
        for mid, _, _, _, oracles in run.MUTANTS:
            self.assertTrue(oracles, mid)

    def test_real_test_code_boundaries(self):
        yes = [(f"{run.SRC}/offscreen/path_tests.rs", 1), (f"{run.SRC}/offscreen/path_tests/random.rs", 1),
               (f"{run.SRC}/offscreen/path_tests/random/winding_oracle.rs", 1),
               (f"{run.SRC}/offscreen/msaa_budget_tests.rs", 1), (f"{run.SRC}/graphics/path_ref.rs", 1),
               (f"{run.TESTS}/offscreen/path_random.rs", 1), (f"{run.TESTS}/offscreen.rs", 1)]
        for path, line in yes:
            self.assertTrue(run.in_test_code(path, line), path)
        # Sản phẩm: thân `place_path`, `PathKey::new`, `Path::eq`, `requested_samples`, `select` của `R`.
        no = [(run.DRAW, "fn place_path("), (run.GPU_PATH, "pub(crate) fn new(path: &Path"),
              (run.GRAPHICS_PATH, "fn eq(&self, other: &Self)"), (run.SAMPLES, "pub(crate) fn requested_samples"),
              (run.POLICY, "if input.samples > 1 || !input.caps.partial")]
        for path, needle in no:
            line = line_of(run.read(path).replace("\r\n", "\n"), needle)
            self.assertFalse(run.in_test_code(path, line), f"{path}:{line}")
            self.assertFalse(run.module_is_test(path), path)

    def test_mutant_ids_follow_the_6_5_table(self):
        ids = [m[0] for m in run.MUTANTS]
        self.assertEqual(len(ids), len(set(ids)))
        with open(os.path.join("changes", "WP-PATH.md"), encoding="utf-8") as f:
            section = f.read().split("\n### 6.5 ", 1)[1].split("\n### ", 1)[0]
        planned = set(re.findall(r"^\| (PA-\d+) \|", section, re.M))
        self.assertIn("PA-44", planned, "không đọc được bảng 6.5")
        top = max(int(i[3:]) for i in planned)
        extra = sorted((int(i[3:]) for i in ids if i not in planned))
        # Mã thêm của kit: liền nhau sau mã lớn nhất của bảng.
        self.assertEqual(extra, list(range(top + 1, top + 1 + len(extra))))

    def test_scope_of_b8_is_covered(self):
        # Phạm vi b8: ≥ 20 đột biến, mỗi vùng của `AREAS` ít nhất một.
        self.assertGreaterEqual(len(run.MUTANTS), 20)
        self.assertEqual({m[1] for m in run.MUTANTS}, set(run.AREAS))
        self.assertGreaterEqual(len(run.MUTANTS), run.GATE_KILLED)

    def test_only_selects_mutants_and_their_oracles(self):
        mutants, oracles = run.select(None)
        self.assertEqual((mutants, oracles), (run.MUTANTS, run.ALL_ORACLES))
        mutants, oracles = run.select(["PA-16", "PA-1", "PA-15"])
        self.assertEqual([m[0] for m in mutants], ["PA-1", "PA-15", "PA-16"])
        self.assertEqual(oracles, [run.GR_RULE, run.TR_DOMAIN])
        with self.assertRaises(ValueError):
            run.select(["PA-1", "PA-999"])


if __name__ == "__main__":
    unittest.main()
