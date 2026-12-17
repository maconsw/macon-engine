"""Self-test của kit đột biến WP-MSAA (run.py, chép từ self-test của kit RT1): không cargo, không GPU.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-MSAA-mutations -p "test_*.py"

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
import signal
import sys
import tempfile
import time
import unittest
import unittest.mock

import run

ENG = run.ENG
# Id của bảng 6.4 đã tới bước của chúng: b1 (MS-1..MS-8, MS-21), b2 (MS-18), b4 (MS-9..MS-13, MS-15, MS-22, MS-23,
# MS-25), b5 (MS-14, MS-16, MS-17, MS-24, MS-26), b6 (MS-19), b7 (MS-20): từ b7 là mọi id của bảng.
PLANNED_IN_KIT = list(range(1, 27))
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
        self.assertTrue(run.in_test_code(f"{ENG}/src/gpu/format_tests.rs", 1))
        # b8: bộ ngẫu nhiên, tham chiếu CPU (cả tệp sau `#[cfg(test)]`) và tệp dò có oracle; tệp dò nạp bằng `#[path]`
        # (`tests/common/scissor_probe.rs`) không chứa oracle nên không phải mã test của kit.
        for oracle_file in ["src/offscreen/msaa_random_tests.rs", "src/graphics/golden_cpu.rs",
                            "src/gpu/msaa_probe_tests.rs"]:
            self.assertTrue(run.in_test_code(f"{ENG}/{oracle_file}", 1), oracle_file)
        for other in [f"{ENG}/src/gpu/targets/book.rs", f"{ENG}/src/gpu/plan.rs", f"{ENG}/src/gpu/targets.rs",
                      f"{ENG}/src/gpu/draw.rs", f"{ENG}/src/gpu/retained/policy.rs",
                      f"{ENG}/tests/common/scissor_probe.rs", f"{ENG}/src/gpu/retained.rs",
                      f"{ENG}/tests/offscreen/main.rs", f"{ENG}/src/offscreen/submit_tests.rs"]:
            self.assertFalse(run.in_test_code(other, 1), other)

    def test_every_test_file_is_a_source_of_oracles(self):
        sources = set(run.ORACLE_SOURCES.values())
        self.assertEqual(sorted(run.TEST_FILES), sorted(sources | set(run.HELPER_FILES)))

    def test_gpu_oracles_run_with_require_gpu(self):
        # Không có adapter thì test GPU in SKIPPED và qua; kit đặt MACON_REQUIRE_GPU=1 cho mọi lần chạy oracle.
        script = "import os, sys; print('running 1 test'); sys.exit(0 if os.environ.get('MACON_REQUIRE_GPU') == '1' else 3)"
        out, code, timed_out = run.run_command([sys.executable, "-c", script], 30)
        self.assertEqual((code, timed_out), (0, False), out)

    def test_oracles_never_see_the_golden_update_flag(self):
        # Codex b6 vòng 1: oracle golden của MS-129 ghi đè ảnh chuẩn khi tiến trình có MACON_UPDATE_GOLDEN (`tests/common/golden.rs`).
        # Biến đặt sẵn ở nơi gọi kit không được tới tiến trình con; môi trường của chính kit thì không đổi.
        script = "import os; print(sorted(k for k in os.environ if k.upper().startswith('MACON_')))"
        with unittest.mock.patch.dict(os.environ, {"MACON_UPDATE_GOLDEN": "1", "MACON_TEST_TIMEOUT_SECS": "300"}):
            out, code, timed_out = run.run_command([sys.executable, "-c", script], 30)
            self.assertEqual(os.environ["MACON_UPDATE_GOLDEN"], "1")
        self.assertEqual((code, timed_out), (0, False), out)
        self.assertEqual(out.strip(), "['MACON_REQUIRE_GPU', 'MACON_TEST_TIMEOUT_SECS']")

    def test_every_oracle_runs_alone_in_its_own_test_binary(self):
        for oracle in run.ALL_ORACLES:
            cmd = run.test_cmd(oracle)
            target = ["--lib"] if oracle[0] == "lib" else ["--test", oracle[0]]
            self.assertEqual(cmd[:-3], ["cargo", "test", "-p", "macon-engine", "--locked", *target, "--"], oracle[1])
            self.assertEqual(cmd[-3:], ["--exact", oracle[1], "--nocapture"])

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
    """Dọn tiến trình con nếu kit để sót (test đỏ): SIGKILL, bỏ qua lỗi."""
    try:
        os.kill(pid, signal.SIGKILL)
    except OSError:
        pass


@unittest.skipUnless(os.name == "posix", "kit chỉ chạy trên POSIX")
class CleanupTest(unittest.TestCase):
    """Đường dọn tiến trình sau timeout của `run`: lệnh giả (python), không cargo."""

    def run_fake(self, child, timeout=1, ready=None):
        """`run` với lệnh giả: tiến trình cha sinh con chạy `child` (giữ đầu ghi pipe), chờ tệp `ready` (nếu có,
        tối đa 10 s), in `running 1 test`, ngủ. Trả (loại, thời gian chạy)."""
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
        original = run.test_cmd
        run.test_cmd = lambda oracle: [sys.executable, "-c", script]
        self.addCleanup(setattr, run, "test_cmd", original)
        started = time.monotonic()
        verdict = run.run("SELF", ("lib", NAME), timeout, mutated=True)
        return verdict, time.monotonic() - started

    def test_timeout_kills_the_whole_group(self):
        # Review b1 r1: chỉ đòi TIMEOUT và thời gian thì vẫn xanh khi chỉ tiến trình cha bị giết (nhánh bỏ chờ pipe
        # trả về sau ~`DRAIN_TIMEOUT`). Con ghi pid của nó vào tệp trước khi cha in dòng đầu (đồng bộ: con chắc chắn
        # đã chạy trước timeout), rồi test đòi con đã dừng.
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
        self.assertTrue(os.path.exists(ready), "tiến trình con chưa khởi chạy trước timeout")
        with open(ready) as f:
            pid = int(f.read())
        self.addCleanup(kill_quietly, pid)
        deadline = time.monotonic() + 5
        while not process_gone(pid) and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertTrue(process_gone(pid), f"tiến trình con {pid} còn chạy sau timeout")
        # Cả nhóm bị giết thì pipe đóng ngay: không phải chờ hết `DRAIN_TIMEOUT`.
        self.assertLess(elapsed, timeout + run.DRAIN_TIMEOUT - 1)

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
            self.assertIn(binary, {b for b, _ in run.ORACLE_SOURCES}, name)
            # Tiền tố dài nhất khớp: mỗi oracle thuộc đúng một tệp test của kit.
            prefix = max((p for b, p in run.ORACLE_SOURCES if b == binary and name.startswith(p)), key=len)
            fn = name[len(prefix):]
            self.assertNotIn("::", fn, name)
            source = run.read(run.ORACLE_SOURCES[(binary, prefix)])
            self.assertRegex(source, r"#\[test\]\n(?:#\[[^\n]*\]\n)*fn " + re.escape(fn) + r"\(\)", name)

    def test_mutant_ids_are_unique_and_cover_every_id_of_the_plan(self):
        ids = [m[0] for m in run.MUTANTS]
        self.assertEqual(len(ids), len(set(ids)))
        # 6.4: MS-1..MS-8 và MS-21 kiểm được ở b1, MS-18 ở b2, MS-9..MS-13, MS-15, MS-22,
        # MS-23, MS-25 ở b4, MS-14, MS-16, MS-17, MS-24, MS-26 ở b5, MS-19 ở b6, MS-20 ở b7: kit có đủ mọi id của bảng.
        # (Codex b7 vòng 1: vòng "id chưa tới bước thì không có trong kit" không còn kiểm gì từ khi mọi id đã tới; bỏ.)
        for n in PLANNED_IN_KIT:
            self.assertIn(f"MS-{n}", ids)

    def test_extra_ids_do_not_reuse_ids_of_the_plan(self):
        # Review b1 r1: kit từng dùng MS-24..MS-26 cho đột biến khác với MS-24..MS-26 của bảng 6.4. Mỗi id một đột
        # biến: id của kit có trong bảng 6.4 chỉ là các id đã tới bước của chúng (`PLANNED_IN_KIT`); id thêm lớn hơn mọi id của bảng.
        with open(os.path.join("changes", "WP-MSAA.md"), encoding="utf-8") as f:
            section = f.read().split("\n### 6.4 ", 1)[1].split("\n### ", 1)[0]
        planned = set(re.findall(r"^\| (MS-\d+) \|", section, re.M))
        self.assertIn("MS-26", planned, "không đọc được bảng 6.4")
        reached = {f"MS-{n}" for n in PLANNED_IN_KIT}
        ids = {m[0] for m in run.MUTANTS}
        self.assertEqual(ids & planned, reached)
        top = max(int(i[3:]) for i in planned)
        extra = ids - reached
        self.assertTrue(all(int(i[3:]) > top for i in extra), sorted(extra))
        # Id cũ của kit: đều là id của 6.4 (lý do đổi), trong kit chỉ khi 6.4 đã tới bước của nó; id mới là của kit.
        self.assertTrue(set(run.RENAMED) <= planned)
        self.assertTrue(set(run.RENAMED) & ids <= reached)
        self.assertTrue(set(run.RENAMED.values()) <= extra)

    def test_report_reads_old_ids_of_a_saved_log(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        log = os.path.join(folder.name, "mut.log")
        name = run.T_BYTES[1]
        with open(log, "w", encoding="utf-8") as f:
            f.write(f"--- MS-25 {name}: exit 101, ran=True, verdict=KILLED (assertion)\n    x\nKIT_STATUS=0\n")
        blocks, status = run.parse_log(log)
        self.assertEqual(status, "KIT_STATUS=0")
        self.assertEqual(blocks[("MS-34", name)][2], "KILLED")
        self.assertNotIn(("MS-25", name), blocks)
        # Log từ b4 có dòng `KIT_IDS`: MS-25 là MS-25 của 6.4.
        with open(log, encoding="utf-8") as f:
            old = f.read()
        with open(log, "w", encoding="utf-8") as f:
            f.write(f"{run.KIT_IDS}\n{old}")
        blocks, _ = run.parse_log(log)
        self.assertEqual(list(blocks), [("MS-25", name)])

    def test_report_totals_match_its_rows_for_retired_mutants(self):
        # Codex b5 vòng 1: log của b3 còn MS-44, MS-45 (đã bỏ ở b5) và oracle đã bỏ; `--report` từng đếm chúng ở dòng
        # tổng mà không in hàng nào.
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        log = os.path.join(folder.name, "mut.log")
        gone = "offscreen::msaa_tests::x4_frames_with_viewports_or_a_scene_stay_single_sampled"
        cases = [("MS-43", run.OM_CLEAR[1], "KILLED"), ("MS-44", gone, "KILLED"), ("MS-44", run.OM_COUNTS[1], "KILLED"),
                 ("MS-45", gone, "KILLED"), ("MS-46", run.OM_FALLBACK[1], "SURVIVED"), ("MS-46", gone, "KILLED")]
        with open(log, "w", encoding="utf-8") as f:
            f.write(f"--- BASE {gone}: exit 0, ran=True, verdict=PASS (the one test passed)\n")
            for mid, name, verdict in cases:
                f.write(f"--- {mid} {name}: exit 101, ran=True, verdict={verdict} (x)\n    chi tiết {mid}\n")
            f.write("KIT_STATUS=1\n")
        text = run.report(log)
        total = {v: int(n) for v, n in re.findall(r"`(\w+)` (\d+)", text.split("\n", 1)[0])}
        self.assertEqual(total, {"KILLED": 5, "SURVIVED": 1})
        summary = text.split("## Bảng tóm tắt", 1)[1].split("\n## ", 1)[0]
        rows = re.findall(r"^\| (MS-\d+) \| .* \| `([^`]+)` \| `(\w+)` \|$", summary, re.M)
        self.assertEqual(sorted(rows), sorted(cases))
        # Chi tiết của từng lần chạy cũng có, kể cả của mã và oracle đã bỏ.
        self.assertEqual(text.count("chi tiết MS-44"), 2)
        self.assertEqual(text.count("chi tiết MS-45"), 1)
        self.assertEqual(text.count("chi tiết MS-46"), 2)

    def test_b2_extra_ids_follow_every_id_of_b1(self):
        # b2: đột biến thêm lấy id liền sau id lớn nhất đã dùng (MS-36 của kit b1 fix1), mỗi phép một id.
        b2 = [m[0] for m in run.MUTANTS if m[0] not in {f"MS-{n}" for n in PLANNED_IN_KIT}
              and int(m[0][3:]) > 36]
        # Id đã bỏ (`RETIRED`) không dùng lại và không còn trong kit.
        self.assertFalse(set(run.RETIRED) & {m[0] for m in run.MUTANTS})
        away = set(run.RETIRED)
        top = 37 + len(b2) + len(away)
        self.assertEqual(b2, [f"MS-{n}" for n in range(37, top) if f"MS-{n}" not in away])
        self.assertTrue(b2)

    def test_only_selects_mutants_and_their_oracles(self):
        mutants, oracles = run.select(None)
        self.assertEqual((mutants, oracles), (run.MUTANTS, run.ALL_ORACLES))
        mutants, oracles = run.select(["MS-39", "MS-18"])
        self.assertEqual([m[0] for m in mutants], ["MS-18", "MS-39"])
        self.assertEqual(oracles, [run.PT_OFF, run.PT_BUILDS])
        with self.assertRaises(ValueError):
            run.select(["MS-18", "MS-999"])

    def main_in_empty_folder(self, only):
        """(mã thoát, đầu ra) của `run.main(1, only)` trong thư mục tạm không có `.git`, nền tảng coi như POSIX."""
        original = run.platform_problem
        run.platform_problem = lambda: None
        self.addCleanup(setattr, run, "platform_problem", original)
        cwd = os.getcwd()
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        os.chdir(folder.name)
        self.addCleanup(os.chdir, cwd)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = run.main(1, only)
        return code, out.getvalue()

    def test_main_rejects_an_unknown_only_id(self):
        code, out = self.main_in_empty_folder(["MS-999"])
        self.assertEqual(code, 1)
        self.assertIn("INFRA_ERROR: unknown mutant ids: MS-999", out)
        self.assertNotIn("=== BASE", out)

    def test_main_rejects_an_only_list_without_ids(self):
        # Codex b2 vòng 1: `--only ""` và `--only ",,,"` thành danh sách rỗng; kit từng chạy 0 oracle nền, 0 đột
        # biến và in KIT_STATUS=0.
        for value in ["", ",,,"]:
            self.assertEqual(run.only_ids(value), [], repr(value))
            with self.assertRaises(ValueError, msg=repr(value)):
                run.select(run.only_ids(value))
            code, out = self.main_in_empty_folder(run.only_ids(value))
            self.assertEqual(code, 1, f"{value!r}: {out}")
            self.assertIn("INFRA_ERROR: --only names no mutant id", out, repr(value))
            self.assertIn("KIT_STATUS=1", out, repr(value))
            self.assertNotIn("KIT_STATUS=0", out, repr(value))
            self.assertNotIn("=== BASE", out, repr(value))
        self.assertEqual(run.only_ids("MS-18,,MS-39,"), ["MS-18", "MS-39"])

    def test_every_oracle_is_predicted_by_some_mutant(self):
        predicted = {o for _, _, _, oracles in run.MUTANTS for o in oracles}
        self.assertEqual(sorted(predicted), sorted(run.ALL_ORACLES))

    def test_the_random_suite_prints_the_probe_line_the_kit_reads(self):
        # `probe_verdict` đọc dòng `MEASURED` cuối của bộ ngẫu nhiên: đổi dạng dòng đó mà quên kit thì đỏ ở đây.
        source = run.read(run.RANDOM_SUITE)
        self.assertIn('"MEASURED msaa-random test={TEST} seed={SEED:#x} cases={} adapter=\\"{adapter}\\" '
                      'probe={verdicts:?} \\', source)
        self.assertIn('verdicts.push(format!("{verdict:?}"));', source)


PROBE_LINE = ('MEASURED msaa-random test=offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code '
              'seed=0x5eed0b084a4a2000 cases=2000 adapter="llvmpipe (LLVM 15.0.7, 256 bits)" probe={} seconds=182.0 '
              'four=1048 single=639')


class LineBufferedOutput(io.StringIO):
    """`io.StringIO` nhận `reconfigure` như `sys.stdout` (`run.main` bật đệm theo dòng)."""

    def reconfigure(self, **_):
        pass


class LeakOnlyTest(unittest.TestCase):
    """b8 fix1 (Codex b8 vòng 1): đột biến chỉ đổi vùng trừ của bộ ngẫu nhiên không đổi được kết quả trên adapter sạch.
    Kit đòi `KILLED` khi lượt nền của bộ ngẫu nhiên thấy `KnownLeak`, ghi `NOT_APPLICABLE` (không chạy, không làm lượt đỏ)
    khi thấy `Clean`, và `INFRA_ERROR` khi không đọc được kết quả dò."""

    def test_probe_verdict_reads_the_final_line(self):
        start = "MEASURED msaa-random start test=x seed=0x1 cases=2000\n"
        self.assertEqual(run.probe_verdict(start + PROBE_LINE.format('["KnownLeak", "KnownLeak"]')), "KnownLeak")
        self.assertEqual(run.probe_verdict(PROBE_LINE.format('["Clean", "Clean"]')), "Clean")
        self.assertIsNone(run.probe_verdict(PROBE_LINE.format('["Clean", "KnownLeak"]')))
        self.assertIsNone(run.probe_verdict(PROBE_LINE.format('["Other(\\"x\\")"]')))
        self.assertIsNone(run.probe_verdict(PROBE_LINE.format("[]")))
        self.assertIsNone(run.probe_verdict(start))
        self.assertIsNone(run.probe_verdict(""))

    def test_applicability_follows_the_base_probe(self):
        for mid, oracle in run.LEAK_ONLY:
            self.assertEqual(run.applicability(mid, oracle, {oracle: "KnownLeak"}), "run")
            self.assertEqual(run.applicability(mid, oracle, {oracle: "Clean"}), "not_applicable")
            self.assertEqual(run.applicability(mid, oracle, {oracle: None}), "infra")
            self.assertEqual(run.applicability(mid, oracle, {}), "infra")
        # Cặp ngoài `LEAK_ONLY` luôn chạy, kể cả cùng oracle trên adapter sạch (MS-145: bộ ngẫu nhiên phải đỏ ở mọi adapter).
        self.assertEqual(run.applicability("MS-145", run.RS_RANDOM, {run.RS_RANDOM: "Clean"}), "run")
        self.assertEqual(run.applicability("MS-152", run.RS_ZONE, {}), "run")

    def test_leak_only_pairs_are_leak_zone_mutants_with_an_adapter_free_oracle(self):
        self.assertEqual(run.LEAK_ONLY, {("MS-152", run.RS_RANDOM), ("MS-153", run.RS_RANDOM)})
        mutants = {mid: (patches, oracles) for mid, _, patches, oracles in run.MUTANTS}
        for mid, oracle in run.LEAK_ONLY:
            patches, oracles = mutants[mid]
            self.assertIn(oracle, oracles, mid)
            self.assertTrue(all(path == run.RANDOM_SUITE and "mark(" in old for path, old, _ in patches), mid)
            # Trên adapter sạch đột biến vẫn phải bị bắt: có oracle không phụ thuộc adapter.
            self.assertTrue([o for o in oracles if (mid, o) not in run.LEAK_ONLY], mid)

    def main_with_fake_runs(self, probe_line, only):
        """(mã thoát, đầu ra, các lần chạy) của `run.main` với lượt chạy giả: nền `PASS` (bộ ngẫu nhiên in `probe_line`),
        đột biến: bộ ngẫu nhiên `SURVIVED` (vùng trừ không dùng tới), oracle khác `KILLED`. Không cargo, không ghi tệp."""
        calls = []

        def fake_run_out(label, oracle, timeout, mutated):
            calls.append((label, oracle))
            if label == "BASE":
                return "PASS", (probe_line if oracle == run.RS_RANDOM else "")
            return ("SURVIVED" if oracle == run.RS_RANDOM else "KILLED"), ""

        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        cwd = os.getcwd()
        os.chdir(folder.name)
        self.addCleanup(os.chdir, cwd)
        out = LineBufferedOutput()
        with unittest.mock.patch.object(run, "platform_problem", lambda: None), \
                unittest.mock.patch.object(run, "run_out", fake_run_out), \
                unittest.mock.patch.object(run, "read", lambda path: "x"), \
                unittest.mock.patch.object(run, "patched", lambda mid, patches: {}), \
                contextlib.redirect_stdout(out):
            code = run.main(1, only)
        return code, out.getvalue(), calls

    def test_clean_adapter_marks_the_leak_runs_not_applicable(self):
        code, out, calls = self.main_with_fake_runs(PROBE_LINE.format('["Clean", "Clean"]'), ["MS-152", "MS-153"])
        self.assertEqual(code, 0, out)
        self.assertIn("KIT_STATUS=0", out)
        self.assertEqual(out.count("verdict=NOT_APPLICABLE"), 2, out)
        self.assertIn(f"MUTANT MS-152 | {dict((m[0], m[1]) for m in run.MUTANTS)['MS-152']} | {run.RS_RANDOM[1]} | "
                      "NOT_APPLICABLE", out)
        # Bộ ngẫu nhiên không chạy trên đột biến; oracle CPU của vùng trừ thì có.
        self.assertNotIn(("MS-152", run.RS_RANDOM), calls)
        self.assertIn(("MS-152", run.RS_ZONE), calls)
        self.assertIn(("MS-153", run.RS_ZONE), calls)

    def test_leaking_adapter_requires_the_random_suite_to_kill(self):
        code, out, calls = self.main_with_fake_runs(PROBE_LINE.format('["KnownLeak", "KnownLeak"]'), ["MS-152"])
        self.assertEqual(code, 1, out)
        self.assertIn("KIT_STATUS=1", out)
        self.assertIn(("MS-152", run.RS_RANDOM), calls)
        self.assertNotIn("NOT_APPLICABLE", out)

    def test_missing_probe_is_infra_error(self):
        code, out, calls = self.main_with_fake_runs("", ["MS-153"])
        self.assertEqual(code, 1, out)
        self.assertIn("verdict=INFRA_ERROR (no probe verdict", out)
        self.assertNotIn(("MS-153", run.RS_RANDOM), calls)

    def test_other_mutants_of_the_random_suite_still_run_on_a_clean_adapter(self):
        code, out, calls = self.main_with_fake_runs(PROBE_LINE.format('["Clean", "Clean"]'), ["MS-145"])
        self.assertEqual(code, 1, out)
        self.assertIn(("MS-145", run.RS_RANDOM), calls)

if __name__ == "__main__":
    unittest.main()
