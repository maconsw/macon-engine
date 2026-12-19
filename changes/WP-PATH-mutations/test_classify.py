"""Self-test của kit đột biến WP-PATH (`run.py`): không cargo, không GPU.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-PATH-mutations -p "test_*.py"

Năm phần: cây giả (tệp Rust nhỏ trong thư mục tạm, đầu ra cargo giả) cho từng nhánh của bộ phân loại, nhất là chỗ nào là
mã test (`src/**` theo `#[cfg(test)]`, cả tệp `tests/**`), macro nào bắt đầu ở CỘT panic (chuỗi, comment khối, biểu thức
con không tính), tệp oracle đã khai và `debug_assert` là khoảng trống; cổng 6.5, so hai log (log phải đủ), báo cáo; bản
chép tạm (cây gốc không bị ghi kể cả qua symlink, thư mục tạm ngoài repo, bản chép bị xoá hoặc lượt đỏ); đường dọn tiến
trình sau timeout (lệnh python giả, chỉ POSIX); và mã THẬT của repo: mỗi điểm vá khớp đúng một lần, mỗi oracle là một hàm
`#[test]` có thật nằm trong mã test, mã đột biến khớp bảng 6.5. Đổi mã mà quên kit thì test này đỏ.
"""

import contextlib
import io
import os
import re
import shutil
import signal
import subprocess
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
mod columns;
""",
    # Cột của panic: rustc báo dòng và cột của ĐẦU lời gọi macro gây panic. Mọi dòng dưới đây có chữ `assert` ở chỗ không
    # phải lời gọi đó (chuỗi, chuỗi thô, comment khối lồng nhau, biểu thức con), hay là biến thể macro khác.
    f"{ENG}/src/offscreen/path_tests/columns.rs": """\
fn columns() {
    panic!("assert!(false)");
    /* assert!(y) /* lồng */ assert!(z) */ panic!("khối");
    let raw = r#"assert_eq!(a, b) " // "#; panic!("thô");
    assert!(value.unwrap() > 0, "unwrap trong assert");
    let t = 1; assert!(t == 2);
    assert_ne!(a, b);
    assert_matches!(x, Some(_));
    std::assert!(q);
    debug_assert_eq!(a, b);
    debug_assert_ne!(a, b);
    debug_assert_matches!(x, Some(_));
    assert!
    (
        multi
    );
}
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


def failed_output(path, line, *message, name=NAME, thread_id=False, col=9):
    """Đầu ra cargo của test `name` đỏ vì panic tại `path:line:col` với các dòng `message`."""
    tid = " (4242)" if thread_id else ""
    return "\n".join([
        "   Compiling macon-engine v0.1.0-alpha.1",
        "running 1 test",
        f"thread '{name}'{tid} panicked at {path}:{line}:{col}:",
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
        # Oracle giả `NAME` khai mọi tệp của cây giả là tệp khẳng định của nó (phép kiểm tệp có test riêng ở dưới).
        files = unittest.mock.patch.object(run, "assertion_files", lambda name: set(FAKE) if name == NAME else set(),
                                           create=True)
        files.start()
        self.addCleanup(files.stop)

    def verdict(self, path, needle, nth=0, code=101, thread_id=False, col=None):
        """`classify` của panic tại dòng có `needle` (lần thứ `nth`); cột mặc định là cột đầu của `needle` (từ 1)."""
        line = line_of(FAKE[path], needle, nth)
        if col is None:
            col = FAKE[path].split("\n")[line - 1].index(needle) + 1
        out = failed_output(path, line, "msg", thread_id=thread_id, col=col)
        return run.classify(out, code, False, NAME, True)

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

    def test_only_the_macro_at_the_panic_column_counts(self):
        # Codex pathb8-r1: kit cũ tìm `assert*!` ở bất kỳ đâu trên dòng (chỉ bỏ `//`), nên chuỗi, comment khối và biểu
        # thức con chứa `assert` biến panic khác thành `KILLED`.
        path = f"{ENG}/src/offscreen/path_tests/columns.rs"
        for needle, nth in [('panic!("assert!(false)")', 0), ('panic!("khối")', 0), ('panic!("thô")', 0),
                            ("unwrap()", 0)]:
            reason = self.assertVerdict("INFRA_ERROR", path, needle, nth=nth)
            self.assertIn("not an assertion", reason)
        # Dòng có `assert!` thật nhưng panic ở cột khác (đầu dòng `let`).
        self.assertVerdict("INFRA_ERROR", path, "let t = 1;")
        # Đúng cột của macro: giữa dòng, `assert_ne!`, `assert_matches!`, đường dẫn `std::`.
        for needle in ["assert!(t == 2)", "assert_ne!(a, b)", "assert_matches!(x", "std::assert!(q)"]:
            self.assertVerdict("KILLED", path, needle)
        # Macro nhiều dòng, ngoặc mở ở dòng sau: rustc báo dòng và cột của tên macro.
        line = FAKE[path].split("\n").index("    assert!") + 1
        verdict, reason = run.classify(failed_output(path, line, "msg", col=5), 101, False, NAME, True)
        self.assertEqual(verdict, "KILLED", reason)
        for needle in ["debug_assert_eq!", "debug_assert_ne!", "debug_assert_matches!"]:
            self.assertIn("not counted", self.assertVerdict("DEBUG_ASSERT_GAP", path, needle))

    def test_assertion_outside_the_oracle_files_is_reported_apart(self):
        # Codex pathb8-r1: 6.5 đòi khẳng định của TỆP oracle đã khai; kit cũ nhận mọi tệp mã test.
        own = f"{ENG}/src/offscreen/path_tests.rs"
        with unittest.mock.patch.object(run, "assertion_files", lambda name: {own}, create=True):
            reason = self.assertVerdict("FOREIGN_ASSERT", f"{ENG}/tests/common/mod.rs", "assert_eq!(a, b")
            self.assertIn("not in the oracle's assertion files", reason)
            self.assertVerdict("FOREIGN_ASSERT", f"{ENG}/src/offscreen/path_tests/random.rs", "assert!(failures")
            self.assertVerdict("KILLED", own, "assert_eq!(a, b")
            # Khẳng định của sản phẩm vẫn là `INFRA_ERROR`, `debug_assert` vẫn là khoảng trống, ở tệp nào cũng vậy.
            self.assertVerdict("INFRA_ERROR", f"{ENG}/src/gpu/path.rs", 'assert!(self.ok, "sản phẩm")')
            self.assertVerdict("DEBUG_ASSERT_GAP", f"{ENG}/src/gpu/path.rs", "debug_assert!(self.ok")
        # Tên oracle không có trong kit: không tệp nào hợp lệ.
        with unittest.mock.patch.object(run, "assertion_files", lambda name: set(), create=True):
            self.assertVerdict("FOREIGN_ASSERT", own, "assert_eq!(a, b")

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
        status, killed, gaps, survived = run.gate(self.table([["KILLED"]] * 15), True)[:4]
        self.assertEqual((status, len(killed), gaps, survived), (0, 15, [], []))

    def test_an_assertion_outside_the_oracle_files_fails_and_is_listed(self):
        table = self.table([["KILLED"]] * 16 + [["KILLED", "FOREIGN_ASSERT"]])
        status, killed, _gaps, _survived, foreign = run.gate(table, True)
        self.assertEqual((status, len(killed), foreign), (1, 16, ["PA-17"]))

    def test_fourteen_killed_mutants_fail_the_full_gate(self):
        self.assertEqual(run.gate(self.table([["KILLED"]] * 14), True)[0], 1)
        # Lượt `--only` không áp ngưỡng (chỉ đòi mọi lần chạy KILLED).
        self.assertEqual(run.gate(self.table([["KILLED"]] * 2), False)[0], 0)

    def test_a_gap_or_a_survivor_is_reported_and_fails(self):
        table = self.table([["KILLED"]] * 16 + [["KILLED", "DEBUG_ASSERT_GAP"], ["SURVIVED"], ["INFRA_ERROR"]])
        status, killed, gaps, survived = run.gate(table, True)[:4]
        self.assertEqual(status, 1)
        self.assertEqual(len(killed), 16)
        self.assertEqual(gaps, ["PA-17"])
        self.assertEqual(survived, ["PA-18"])


SITE = f"{ENG}/src/graphics/path.rs:1774"


def log_text(only=None, site=SITE, status="0", skip=(), extra=()):
    """Log của một lượt như `run_kit` in (nền, rồi mỗi đột biến): mọi lần chạy dự kiến của `select(only)` trừ các khoá
    `skip`, cộng khối `extra` ở cuối; dòng `KIT_STATUS={status}` (None: không có dòng đó, như log bị cắt)."""
    mutants, oracles = run.select(only)
    lines = []
    if only is not None:
        lines.append(f"=== ONLY {','.join(m[0] for m in mutants)}")
    lines.append("=== BASE (timeout 1500 s per run)")

    def block(label, name, head, detail):
        if (label, name) not in skip:
            lines.extend([f"--- {label} {name}: {head}"] + ["    " + d for d in detail])

    for _, name in oracles:
        block("BASE", name, "exit 0, ran=True, verdict=PASS (the one test passed), 3 s",
              ["test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1700 filtered out; finished in 0.10s"])
    for mid, _, desc, _, predicted in mutants:
        lines.append(f"=== MUTANT {mid}: {desc}")
        for _, name in predicted:
            block(mid, name, f"exit 101, ran=True, verdict=KILLED (assertion at {site}), 95 s",
                  [f"| thread '{name}' panicked at {site}:9:", "| msg"])
    for label, name in extra:
        block(label, name, f"exit 101, ran=True, verdict=KILLED (assertion at {site}), 95 s", [])
    lines += ["", "=== TABLE"]
    if status is not None:
        lines.append(f"KIT_STATUS={status}")
    return "\n".join(lines) + "\n"


class LogTest(unittest.TestCase):
    """`parse_log`, `compare_logs` (tất định qua hai lượt), `report`."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def write(self, name, text):
        path = os.path.join(self.folder, name)
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        return path

    def pair(self, a, b):
        return self.write("a.log", a), self.write("b.log", b)

    def test_same_runs_compare_equal(self):
        self.assertEqual(run.compare_logs(*self.pair(log_text(), log_text())), [])
        self.assertEqual(run.compare_logs(*self.pair(log_text(["PA-1"]), log_text(["PA-1"]))), [])

    def test_another_assertion_site_is_a_difference(self):
        a, b = self.pair(log_text(), log_text(site=f"{ENG}/src/graphics/path.rs:1775"))
        self.assertEqual(len(run.compare_logs(a, b)), sum(len(m[4]) for m in run.MUTANTS))

    def test_another_kit_status_is_a_difference(self):
        a, b = self.pair(log_text(status="0"), log_text(status="1"))
        self.assertEqual(run.compare_logs(a, b), ["KIT_STATUS: KIT_STATUS=0 != KIT_STATUS=1"])

    def test_logs_that_cannot_be_compared_are_an_error(self):
        # Codex pathb8-r1: kit cũ cho `SAME=yes (0 differences)` với hai log rỗng, hai log cùng bị cắt, khoá trùng.
        first = (run.MUTANTS[0][0], run.MUTANTS[0][4][0][1])
        cases = {
            "rỗng": ("", ""),
            "cắt (không KIT_STATUS, thiếu khối cuối)": (log_text(status=None, skip=[first]),) * 2,
            "thiếu KIT_STATUS": (log_text(status=None),) * 2,
            "khoá trùng": (log_text(extra=[first]),) * 2,
            "thiếu một lần chạy dự kiến": (log_text(skip=[first]),) * 2,
            "lần chạy ngoài dự kiến": (log_text(["PA-1"], extra=[first]),) * 2,
            "khác tập đột biến": (log_text(), log_text(["PA-1"])),
            "thiếu nền": (log_text(skip=[("BASE", run.ALL_ORACLES[0][1])]),) * 2,
        }
        for what, (a, b) in cases.items():
            with self.subTest(what), self.assertRaises(ValueError):
                run.compare_logs(*self.pair(a, b))

    def test_compare_command_exit_codes(self):
        for (a, b), want, line in [((log_text(), log_text()), 0, "SAME=yes (0 differences)"),
                                   ((log_text(status="0"), log_text(status="1")), 1, "SAME=no (1 differences)"),
                                   (("", ""), 2, "SAME=unknown")]:
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = run.compare_command(*self.pair(a, b))
            self.assertEqual(code, want, out.getvalue())
            self.assertIn(line, out.getvalue())
        self.assertIn("INVALID", out.getvalue())

    def test_expected_runs_follow_the_selection(self):
        full = run.expected_runs(None)
        self.assertEqual(len([k for k in full if k[0] == "BASE"]), len(run.ALL_ORACLES))
        self.assertEqual(len([k for k in full if k[0] != "BASE"]), sum(len(m[4]) for m in run.MUTANTS))

    def test_report_lists_every_mutant_and_the_run_verdicts(self):
        text = run.report(self.write("a.log", log_text(["PA-31"])))
        self.assertTrue(text.startswith("Đếm theo loại (lần chạy oracle dự kiến trên đột biến): `KILLED` 1."), text[:200])
        summary = text.split("## Bảng tóm tắt", 1)[1].split("\n## ", 1)[0]
        rows = re.findall(r"^\| (PA-\d+) \| .* \| `([^`]+)` \| `(\w[\w ]*)` \| `([^`]*)` \|$", summary, re.M)
        self.assertEqual(len(rows), sum(len(m[4]) for m in run.MUTANTS))
        self.assertIn(("PA-31", run.PR_DIAGONAL[1], "KILLED", "src/graphics/path.rs:1774"), rows)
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

    def run_main(self, fake_run_kit=None):
        """`run.main(1)` trên cây giả `self.root`: (mã, đầu ra)."""
        out = io.StringIO()
        with unittest.mock.patch.object(run, "platform_problem", lambda: None), \
                unittest.mock.patch.object(run, "REPO", self.root), \
                unittest.mock.patch.object(run, "run_kit", fake_run_kit or (lambda *a: 0)), \
                unittest.mock.patch.object(sys, "stdout", out):
            out.reconfigure = lambda **_: None
            code = run.main(1)
        return code, out.getvalue()

    def test_a_temporary_folder_inside_the_repository_is_refused(self):
        # Codex pathb8-r1: `TMPDIR` trong repo làm `copy_tree` chép cả đích vào chính nó.
        inner = os.path.join(self.root, "a", "tmp")
        os.makedirs(inner)
        with unittest.mock.patch.object(tempfile, "tempdir", inner), \
                unittest.mock.patch.object(run, "copy_tree", lambda *a: self.fail("đã chép")):
            code, out = self.run_main()
        self.assertEqual(code, 1, out)
        self.assertIn("inside the repository", out)
        self.assertIn("KIT_STATUS=1", out)
        self.assertEqual(os.listdir(inner), [], "thư mục tạm vẫn được tạo trong repo")

    def test_a_failed_cleanup_fails_the_run(self):
        # Codex pathb8-r1: `rmtree(..., ignore_errors=True)` cho lượt thành công dù bản chép còn lại.
        real_rmtree = shutil.rmtree
        seen = {}

        def fake_run_kit(*_args):
            seen["copy"] = os.path.dirname(os.getcwd())
            return 0

        def failing_rmtree(path, ignore_errors=False, **_kw):
            if not ignore_errors:
                raise OSError("bận")

        with unittest.mock.patch.object(shutil, "rmtree", failing_rmtree):
            code, out = self.run_main(fake_run_kit)
        self.addCleanup(real_rmtree, seen["copy"], True)
        self.assertTrue(os.path.isdir(seen["copy"]))
        self.assertEqual(code, 1, out)
        self.assertIn("CLEANUP_ERROR", out)
        self.assertTrue(out.rstrip().endswith("KIT_STATUS=1 (cleanup failed)"), out)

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

    def test_a_patch_site_linked_out_of_the_copy_is_refused(self):
        # Codex pathb8-r1: bản chép giữ symlink và `write` đi theo liên kết, nên một điểm vá (hay thư mục cha của nó) là
        # liên kết tuyệt đối ra ngoài thì kit ghi vào cây ngoài.
        outside = tempfile.TemporaryDirectory()
        self.addCleanup(outside.cleanup)
        target = os.path.join(outside.name, "x.rs")
        make_tree(outside.name, {"x.rs": "let a = 1;\n"})
        try:
            os.symlink(target, "link.rs")
            os.symlink(outside.name, "dir")
        except (OSError, NotImplementedError) as e:
            self.skipTest(f"không tạo được symlink: {e}")
        oracle = ("lib", "m::t")
        for path in ["link.rs", os.path.join("dir", "x.rs")]:
            seen = []

            def fake_run(label, oracle_, timeout, mutated, env):
                with open(target, encoding="utf-8") as f:
                    seen.append(f.read())
                return "PASS" if label == "BASE" else "KILLED"

            mutants = [("PA-1", "cache", "d", [(path, "let a = 1;\n", "let a = 9;\n")], [oracle])]
            out = io.StringIO()
            with unittest.mock.patch.object(run, "run", fake_run), contextlib.redirect_stdout(out):
                code = run.run_kit(mutants, [oracle], 1, {}, False, time.time())
            with self.subTest(path):
                self.assertEqual(code, 1, out.getvalue())
                self.assertIn("outside the copy", out.getvalue())
                self.assertNotIn("let a = 9;\n", seen, "kit đã ghi qua liên kết ra ngoài bản chép")
                self.assertEqual(run.read(target), "let a = 1;\n")
        # Liên kết nằm trong bản chép thì được.
        self.assertTrue(run.inside_copy("x.rs", os.getcwd()))
        self.assertFalse(run.inside_copy("link.rs", os.getcwd()))
        self.assertFalse(run.inside_copy(os.path.join("dir", "x.rs"), os.getcwd()))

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


def children_of_self():
    """PID các tiến trình con trực tiếp của tiến trình test (Linux, `/proc/self/task/*/children`; rỗng nếu không đọc
    được)."""
    pids = set()
    try:
        tasks = os.listdir("/proc/self/task")
    except OSError:
        return pids
    for tid in tasks:
        try:
            with open(f"/proc/self/task/{tid}/children", encoding="utf-8") as f:
                pids |= {int(p) for p in f.read().split()}
        except OSError:
            pass
    return pids


def wait_gone(pid, seconds=5):
    deadline = time.monotonic() + seconds
    while not process_gone(pid) and time.monotonic() < deadline:
        time.sleep(0.05)
    return process_gone(pid)


# Thời gian tối đa chờ tiến trình cháu sẵn sàng (ghi PID) TRƯỚC khi đồng hồ timeout của `run` bắt đầu.
READY_TIMEOUT = 60


@unittest.skipUnless(os.name == "posix", "kit chỉ chạy trên POSIX")
class CleanupTest(unittest.TestCase):
    """Đường dọn tiến trình sau timeout của `run`: lệnh giả (python), không cargo (chép từ kit WP-MSAA).

    Lệnh giả mở một tiến trình cháu; cháu ghi PID của nó vào tệp rồi ngủ. `Popen` của kit được bọc để chỉ trả về khi tệp
    PID đã có, nên đồng hồ timeout của `run` (`communicate(timeout=..)`) chỉ chạy khi cháu đã sẵn sàng, dù máy chậm. Mỗi
    PID cháu được dọn ở cleanup (kể cả khi test đỏ), và sau test không còn tiến trình con nào của tiến trình test."""

    def setUp(self):
        before = children_of_self()
        # Đăng ký TRƯỚC mọi cleanup khác nên chạy SAU cùng (LIFO): sau khi đã dọn PID cháu.
        self.addCleanup(lambda: self.assertEqual(children_of_self() - before, set(), "còn tiến trình con sau test"))
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.pid_file = os.path.join(folder.name, "child.pid")

    def reap(self, pid):
        kill_quietly(pid)
        self.assertTrue(wait_gone(pid), f"không dọn được tiến trình {pid}")

    def child(self, body, delay=0.0):
        """Mã của tiến trình cháu: chờ `delay` giây (khởi động chậm), chạy `body`, ghi PID (nguyên tử), ngủ 60 s."""
        tmp = self.pid_file + ".tmp"
        return (f"import os, time\ntime.sleep({delay})\n{body}\n"
                f"with open({tmp!r}, 'w') as f:\n    f.write(str(os.getpid()))\n"
                f"os.replace({tmp!r}, {self.pid_file!r})\ntime.sleep(60)\n")

    def run_fake(self, child, timeout):
        """(loại, giây từ lúc cháu sẵn sàng tới khi `run` trả, PID cháu) của `run` với lệnh giả mở cháu `child`."""
        script = ("import subprocess, sys, time\n"
                  f"subprocess.Popen([sys.executable, '-c', {child!r}])\n"
                  "print('running 1 test', flush=True)\n"
                  "time.sleep(60)\n")
        real_popen = subprocess.Popen
        ready = {}

        def popen_when_ready(*args, **kwargs):
            proc = real_popen(*args, **kwargs)
            deadline = time.monotonic() + READY_TIMEOUT
            while not os.path.exists(self.pid_file) and time.monotonic() < deadline:
                time.sleep(0.01)
            if os.path.exists(self.pid_file):
                with open(self.pid_file, encoding="utf-8") as f:
                    ready["pid"] = int(f.read())
                self.addCleanup(self.reap, ready["pid"])
            ready["at"] = time.monotonic()
            return proc

        with unittest.mock.patch.object(run, "test_cmd", lambda oracle: [sys.executable, "-c", script]), \
                unittest.mock.patch.object(run.subprocess, "Popen", popen_when_ready), \
                contextlib.redirect_stdout(io.StringIO()):
            verdict = run.run("SELF", ("lib", NAME), timeout, True, dict(os.environ))
        self.assertIn("pid", ready, f"tiến trình cháu không sẵn sàng sau {READY_TIMEOUT} s")
        return verdict, time.monotonic() - ready["at"], ready["pid"]

    def test_timeout_kills_the_whole_group(self):
        # Cháu khởi động chậm hơn timeout (4 s > 3 s): đồng hồ chỉ chạy khi cháu đã sẵn sàng.
        timeout = 3
        verdict, elapsed, pid = self.run_fake(self.child("", delay=4), timeout)
        self.assertEqual(verdict, "TIMEOUT")
        self.assertTrue(wait_gone(pid), f"tiến trình cháu {pid} còn chạy sau timeout")
        self.assertLess(elapsed, timeout + run.DRAIN_TIMEOUT - 1)

    def test_timeout_does_not_wait_for_a_pipe_holder_outside_the_group(self):
        # Cháu tách nhóm (`setsid`) và giữ pipe: `run` không chờ nó quá `DRAIN_TIMEOUT`; cleanup dọn nó.
        timeout = 1
        verdict, elapsed, pid = self.run_fake(self.child("os.setsid()"), timeout)
        self.assertEqual(verdict, "TIMEOUT")
        self.assertLess(elapsed, timeout + 2 * run.DRAIN_TIMEOUT + 1)
        self.assertFalse(process_gone(pid), "tiền đề: cháu tách nhóm không bị giết cùng nhóm")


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

    def test_every_oracle_declares_its_assertion_files(self):
        for binary, name in run.ALL_ORACLES:
            files = run.assertion_files(name)
            source = run.oracle_source((binary, name))
            self.assertIn(source, files, name)
            # Thân oracle trong `source` là mã test (test dưới); helper khai thêm phải là mã test cả tệp.
            for path in files - {source}:
                self.assertTrue(os.path.isfile(path), f"{name}: {path}")
                self.assertTrue(run.in_test_code(path, 1), f"{name}: {path}")
        # Helper dùng chung khai có chủ đích, chỉ cho oracle dùng nó (b8: PA-23 đỏ ở `assert_exact` của
        # `path_tests.rs`; golden G-1/G-2 đỏ ở `golden_cpu::check`).
        helper = f"{run.SRC}/offscreen/path_tests.rs"
        self.assertIn(helper, run.assertion_files(run.OG_OFFSET[1]))
        self.assertNotIn(helper, run.assertion_files(run.OG_FALLBACK[1]))
        self.assertIn(f"{run.SRC}/graphics/golden_cpu.rs", run.assertion_files(run.PR_GOLDENS[1]))
        self.assertEqual(run.assertion_files("không::có"), set())

    def test_planned_oracles_of_pa_1_and_pa_2_run(self):
        # 6.5: PA-1 đỏ ở G-1/G-2 ô sao, PA-2 ở G-1 ô zigzag 1,25–2x. Test GPU G-1/G-2 so với tham chiếu dựng từ CÙNG lưới
        # sản phẩm nên không thấy đột biến của phép tessellation; golden G-1/G-2 (ảnh đã duyệt) thì thấy.
        predicted = {m[0]: m[4] for m in run.MUTANTS}
        self.assertIn(run.PR_GOLDENS, predicted["PA-1"])
        self.assertIn(run.PR_GOLDENS, predicted["PA-2"])

    def test_pa_42_constant_is_the_any_four_sample_pass_flag(self):
        # PA-42 truyền hằng `true` ("có pass nào xin 4 mẫu") cho `pass_samples`. Tương đương chỉ đúng khi điểm vá chỉ tới
        # được lúc có ít nhất một pass xin nhiều mẫu: `Off` trả sớm, không pass nào xin thì `sizes` rỗng và trả sớm, nhánh
        # `Single` trả sớm. Đổi cấu trúc này thì phải xét lại PA-42.
        source = run.read(run.DRAW).replace("\r\n", "\n")
        body = source.split("    fn msaa_attachments(", 1)[1].split("\n    fn ", 1)[0]
        site = body.index("pass_samples(msaa, choice, root_path)")
        for guard in ["if msaa == Msaa::Off {\n            return (Vec::new(), 1);",
                      ".map(|has_path| requested_samples(msaa, has_path) > 1)",
                      ".filter_map(|(layer, size)| (every || flags[layer]).then_some(size))",
                      "if sizes.is_empty() {\n            return (Vec::new(), 1);",
                      "if choice == SampleChoice::Single {\n            return (Vec::new(), 1);"]:
            self.assertIn(guard, body[:site])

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
        self.assertEqual(oracles, [run.GR_RULE, run.PR_GOLDENS, run.TR_DOMAIN])
        with self.assertRaises(ValueError):
            run.select(["PA-1", "PA-999"])


if __name__ == "__main__":
    unittest.main()
