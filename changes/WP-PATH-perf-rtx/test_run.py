"""Test của run.py (driver đo GPU thật WP-PATH b9, issue #177): lịch, dòng lệnh, từ chối adapter, không đụng khoá,
không ghi đè, chế độ giả chạy trọn quy trình. Không cần GPU (chạy được trên home1).

Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import ast
import contextlib
import io
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import types
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gpulock as G  # noqa: E402
import kitlib as K  # noqa: E402
import proctree as T  # noqa: E402
import run as R  # noqa: E402
import test_gpulock as TG  # noqa: E402


def code_words(src):
    """Tên, thuộc tính và hằng chuỗi của mã Python, bỏ docstring và comment (để kiểm luật nguồn)."""
    tree = ast.parse(src)
    docs = set()
    for node in ast.walk(tree):
        if isinstance(node, (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)) and node.body:
            first = node.body[0]
            if isinstance(first, ast.Expr) and isinstance(first.value, ast.Constant) and \
                    isinstance(first.value.value, str):
                docs.add(id(first.value))
    parts = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Constant) and isinstance(node.value, str) and id(node) not in docs:
            parts.append(node.value)
        elif isinstance(node, ast.Name):
            parts.append(node.id)
        elif isinstance(node, ast.Attribute):
            parts.append(node.attr)
    return "\n".join(parts)


def driver(*args, cwd=None, env=None):
    """`run.py` trong tiến trình con; `--fake` luôn kèm `--fake-counters` (bộ đếm tổng hợp tất định: kết quả của test
    không phụ thuộc tải nền thật, kể cả trên Windows)."""
    if "--fake" in args and "--fake-counters" not in args:
        args = (*args, "--fake-counters")
    # Biến khoá của môi trường chạy test không lọt vào driver: chỉ `env` của test đặt khoá.
    full = {**os.environ, "MACON_GPU_LOCK": "", "MACON_GPU_LOCK_TAG": "", **(env or {})}
    p = subprocess.run([sys.executable, os.path.join(HERE, "run.py"), *args], capture_output=True, text=True,
                       encoding="utf-8", timeout=600, cwd=cwd, env=full)
    return p.returncode, p.stdout + p.stderr


def config_line(**over):
    """Dòng `PATHG config` của `frame_report path-gpu --adapter-only`: tên adapter do CHÍNH bộ vẽ báo, backend
    `unverified` (bộ vẽ không cho backend qua API công khai)."""
    name = over.pop("name", "NVIDIA GeForce RTX 5060")
    f = {"mode": "path-gpu", "msaa": "Off", "adapter": K.enc(name), "backend": "unverified", "software_flag": "0"}
    f.update(over)
    return ("PATHG config " + " ".join(f"{k}={v}" for k, v in f.items()) + "\nPATHG done\n").encode()


class ScheduleTest(unittest.TestCase):
    def test_each_round_runs_every_mode_once_path_first(self):
        for r in range(K.ROUNDS):
            s = K.schedule(r)
            self.assertEqual(len(s), 6)
            self.assertEqual(sorted(m for m, _ in s), sorted(K.MODES * 2))
            for k in range(3):
                self.assertEqual(s[2 * k][0], s[2 * k + 1][0])
                self.assertEqual((s[2 * k][1], s[2 * k + 1][1]), ("path", "path-gpu"))
            self.assertEqual(s[0][0], K.MODES[r % 3], "cấu hình đầu xoay theo vòng")

    def test_first_mode_rotates_over_the_rounds(self):
        firsts = [K.schedule(r)[0][0] for r in range(K.ROUNDS)]
        self.assertEqual(firsts, ["Off", "X4", "Auto", "Off", "X4"])

    def test_gpu_scene_order_matches_frame_report(self):
        # frame_report.rs: `scenes[(k + round) % n]`, scenes = [blank, H1, H2, H3].
        self.assertEqual(K.gpu_scene_order(0), ["blank", "H1", "H2", "H3"])
        self.assertEqual(K.gpu_scene_order(5), ["H1", "H2", "H3", "blank"])
        with open(os.path.join(R.REPO, "crates", "macon-engine", "examples", "frame_report.rs"), encoding="utf-8") as f:
            src = f.read()
        self.assertIn('vec![("blank", blank, 0)]', src)
        self.assertIn("let (name, list, paths) = &scenes[(k + round) % n];", src)

    def test_child_argv_is_the_registered_command(self):
        self.assertEqual(R.child_argv(["fr"], "path", 3, "X4"),
                         ["fr", "path", "--rounds", "1", "--frames", "60", "--first-round", "3", "--msaa", "x4"])
        self.assertEqual(R.child_argv(["fr"], "path-gpu", 0, "Auto"),
                         ["fr", "path-gpu", "--rounds", "1", "--first-round", "0", "--msaa", "auto"])


class EncodingTest(unittest.TestCase):
    def test_round_trip_and_rust_alphabet(self):
        for text in ["", "NVIDIA GeForce RTX 5060", "a=b c%d", "Tiếng Việt", "-", "x-y", "566.14 (r566_10)"]:
            e = K.enc(text)
            self.assertNotRegex(e, r"[\s=]")
            self.assertEqual(K.dec(e), text)
        self.assertEqual(K.enc("RTX 5060"), "RTX%205060")
        self.assertEqual(K.enc("-"), "%2D")
        with open(os.path.join(R.REPO, "crates", "macon-engine", "examples", "frame_report.rs"), encoding="utf-8") as f:
            src = f.read()
        self.assertIn('b"._()+:/".contains(&b)', src, "bảng ký tự an toàn của kv_text phải trùng kitlib._SAFE")

    def test_non_canonical_is_rejected(self):
        for bad in ["%41", "%2d", "a b", "%", "%G0", "a=b"]:
            with self.assertRaises(ValueError, msg=bad):
                K.dec(bad)


class AdapterRefusalTest(unittest.TestCase):
    def test_real_gpu_is_accepted(self):
        self.assertIsNone(R.adapter_refusal(config_line(), "RTX 5060"))

    def test_refusals(self):
        cases = {
            "llvmpipe": (config_line(name="llvmpipe (LLVM 15.0.7, 256 bits)"), "phần mềm"),
            "warp": (config_line(name="Microsoft Basic Render Driver"), "phần mềm"),
            "lavapipe": (config_line(name="lavapipe"), "phần mềm"),
            "software_flag": (config_line(software_flag="1"), "--software"),
            "expect": (config_line(name="NVIDIA GeForce RTX 4090"), "không chứa"),
            "missing": (b"PATHG done\n", "không có dòng PATHG config"),
        }
        for label, (out, words) in cases.items():
            with self.subTest(label):
                self.assertIn(words, R.adapter_refusal(out, "RTX 5060") or "")

    def test_a_claimed_backend_is_refused(self):
        # Mục 1 của Codex pathb9rtx-r2: bộ vẽ chỉ cho TÊN adapter; một dòng ghi backend cụ thể là tuyên bố không ai
        # kiểm được (đã từng lấy từ một lần chọn adapter riêng, không phải của bộ vẽ đang đo) ⇒ từ chối.
        for backend in ("Vulkan", "Dx12", "-"):
            with self.subTest(backend):
                self.assertIn("backend", R.adapter_refusal(config_line(backend=backend), "RTX 5060") or "")

    def test_fields_of_an_independent_adapter_query_are_refused(self):
        # Trường chỉ có được từ một lần chọn adapter khác bộ vẽ (loại thiết bị, tên wgpu chọn, same_name...) không còn
        # thuộc dòng config: có ⇒ từ chối (đầu ra không phải của frame_report này).
        for extra in ({"device_type": "DiscreteGpu"}, {"info_name": "x"}, {"same_name": "1"}):
            with self.subTest(extra):
                self.assertIsNotNone(R.adapter_refusal(config_line(**extra), "RTX 5060"))


class SourceRulesTest(unittest.TestCase):
    def read(self, name):
        with open(os.path.join(HERE, name), encoding="utf-8") as f:
            return f.read()

    def test_no_dev_machine_paths(self):
        # Kit và tài liệu dùng chỗ giữ chỗ (`<worktree>`, `<results>`, `<pm-tools>`), không đường dẫn của máy dev.
        dev = re.compile("(?i)(/d/" + "maconsw|[a-z]:[\\\\/]+" + "maconsw)")
        files = [os.path.join(HERE, n) for n in K.KIT_FILES] + [os.path.join(HERE, os.pardir, "WP-PATH-perf-rtx.md")]
        for path in files:
            with self.subTest(os.path.basename(path)), open(path, encoding="utf-8") as f:
                self.assertNotRegex(f.read(), dev)

    def test_driver_never_takes_or_removes_the_lock(self):
        for name in ("run.py", "gpulock.py"):
            src = self.read(name)
            self.assertNotRegex(src, r"os\.(remove|unlink|rename|replace)\(", name)
            self.assertNotRegex(src, r"open\([^)]*lock[^)]*, *[\"'][wax]", name)
            self.assertNotIn("shutil", src, name)
        # Tệp khoá chỉ được mở ở `gpulock.read_lock`, chế độ đọc (mặc định); run.py không mở khoá.
        self.assertEqual(len(re.findall(r"\bopen\(", self.read("run.py"))), 2, "open: Log (xb), sha_or_dash (rb)")
        lock_src = self.read("gpulock.py")
        self.assertEqual(len(re.findall(r"\bopen\(", lock_src)), 1, "gpulock: chỉ read_lock")
        self.assertIn('with open(path, encoding="utf-8", errors="replace") as f:', lock_src)

    def test_lock_is_checked_only_in_gpulock(self):
        # Mục 1-3 của Codex pathb9rtx-r3: run.py không đọc tệp khoá, không đọc bảng tiến trình, không tự so thẻ.
        words = set(code_words(self.read("run.py")).split("\n"))
        for word in ("read_lock", "process_table", "verify", "run_ps", "ps", "is_gpu_run", "ancestors"):
            self.assertNotIn(word, words)

    def test_no_linux_only_tools(self):
        # Chỉ xét mã (tên, thuộc tính, chuỗi không phải docstring); docstring và comment được nhắc tới các công cụ này
        # để nói rằng driver KHÔNG dùng chúng.
        for name in ("run.py", "gpulock.py", "kitlib.py", "fake_frame_report.py", "proctree.py"):
            src = code_words(self.read(name))
            for word in ("taskset", "/proc/", "LP_NUM_THREADS"):
                self.assertNotIn(word, src, f"{name}: {word}")
        self.assertIn("GetSystemTimes", code_words(self.read("run.py")))

    def test_log_is_opened_exclusive(self):
        self.assertIn('open(path, "xb")', self.read("run.py"))


# Thẻ đúng dạng cho các ca bị từ chối TRƯỚC khi xét chủ khoá (tệp, nội dung, biến). Ca chủ khoá (còn sống, tổ tiên,
# dòng lệnh gpu-run.sh) chạy với `ps` thật dưới gpu-run.sh giả ở `test_gpulock.StubIntegrationTest`, và trên bảng
# tiến trình giả ở `test_gpulock.LockModelTest`: pid trong thẻ phải ở không gian của `ps` (docstring của `gpulock`).
TAG = "gpu-pathb9-rtx-p1 12:34:56 pid=1"


class LockTest(unittest.TestCase):
    """Mục 2 của Codex pathb9rtx-r1 và mục 4 của r2, phía driver: lượt thật chỉ chạy khi tệp khoá có VÀ ghi đúng thẻ
    `MACON_GPU_LOCK_TAG` của gpu-run.sh (chủ khoá: `test_gpulock`); driver không tạo, sửa hay xoá khoá; khoá đổi giữa
    lượt ⇒ dừng."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.out = os.path.join(self.tmp.name, "out")

    def lockfile(self, content):
        path = os.path.join(self.tmp.name, "gpu.lock")
        with open(path, "w", encoding="utf-8") as f:
            f.write(content)
        return path

    def real(self, lock_file, tag, *extra):
        env = {} if tag is None else {"MACON_GPU_LOCK_TAG": tag}
        return driver("measure", *extra, "--run", "P1", "--out", self.out, "--lock-file", lock_file, env=env)

    def refused(self, code, out, words):
        self.assertEqual(code, 2, out)
        self.assertIn(words, out)
        self.assertIn("gpu-run.sh", out)
        self.assertFalse(os.path.exists(self.out) and os.listdir(self.out), "không ghi log khi khoá sai")

    def test_stale_lock_is_refused(self):
        # Khoá cũ: tệp còn thẻ của một lần gpu-run.sh trước (bị bỏ lại), biến là thẻ của lần này.
        self.refused(*self.real(self.lockfile("gpu-pathb9-rtx-p0 09:00:00 pid=1\n"), TAG), "khác thẻ")

    def test_lock_of_another_process_is_refused(self):
        self.refused(*self.real(self.lockfile("gpu-other-agent 12:34:50 pid=999\n"), TAG), "khác thẻ")

    def test_missing_tag_variable_is_refused(self):
        self.refused(*self.real(self.lockfile(TAG + "\n"), None), "thiếu MACON_GPU_LOCK_TAG")

    def test_missing_lock_variable_is_refused(self):
        self.refused(*self.real("", TAG), "thiếu MACON_GPU_LOCK")

    def test_arbitrary_file_is_refused(self):
        self.refused(*self.real(__file__, TAG), "khác thẻ")

    def test_missing_file_is_refused(self):
        self.refused(*self.real(os.path.join(self.tmp.name, "no.lock"), TAG), "không thấy khoá")

    def test_malformed_tag_is_refused(self):
        self.refused(*self.real(self.lockfile("gpu-x\n"), "gpu-x"), "sai dạng")

    def test_fake_run_with_a_wrong_tag_is_refused(self):
        self.refused(*self.real(self.lockfile("gpu-other 01:02:03 pid=7\n"), TAG, "--fake"), "khác thẻ")

    def test_lock_changed_mid_run_stops_the_run(self):
        # Một gpu-run.sh/driver khác ghi đè khoá giữa lượt (sau vòng 1): driver dừng ở LOCK_CHECK round1, mã 5. Bảng
        # tiến trình giả: chủ khoá là gpu-run.sh tổ tiên của driver.
        tag = "gpu-pathb9-rtx-p1 12:34:56 pid=4000"
        table = G.Table({4000: (1, "bash /pm/gpu-run.sh /wt pathb9-rtx-p1 python run.py"), 4001: (4000, "python")},
                        4001)
        path = self.lockfile(tag + "\n")
        other = "gpu-intruder 12:40:00 pid=77"
        nvsmi = R.nvsmi

        def steal(log, phase):
            nvsmi(log, phase)
            if phase == "round1":
                with open(path, "w", encoding="utf-8") as f:
                    f.write(other + "\n")

        argv = ["measure", "--fake", "--fake-counters", "--run", "P1", "--out", self.out, "--lock-file", path]
        err = io.StringIO()
        with mock.patch.dict(os.environ, {"MACON_GPU_LOCK_TAG": tag}), mock.patch.object(R, "nvsmi", steal), \
                mock.patch.object(G, "process_table", lambda: table), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
            code = R.main(argv)
        self.assertEqual(code, 5, err.getvalue())
        self.assertIn("[lock:other]", err.getvalue())
        with open(os.path.join(self.out, "rtx-P1.log"), encoding="utf-8") as f:
            text = f.read()
        self.assertIn(f"LOCK_CHECK phase=round1 tag={K.enc(other)}\n", text)
        self.assertRegex(text, r"RTX_END status=failed ended=\S+\n$")
        self.assertNotIn("== round 2 start", text)


class CleanupTest(unittest.TestCase):
    """Mục 7, 8 của Codex pathb9rtx-r1: lỗi khi tạo tiến trình bận hay huỷ giữa một lần chạy không để lại tiến trình
    con chạy tiếp (spinner `while True`, benchmark đang đo)."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.created = []
        self.addCleanup(self.reap)

    def reap(self):
        for p in self.created:
            p.stuck = False
            if p.poll() is None:
                p.kill()
            p.wait()

    def popen_class(self, fail_spin=None, interrupt=False, stuck_spin=None, stuck=False):
        """`Popen` ghi lại mọi tiến trình con của driver. `fail_spin`: lần tạo spinner thứ n lỗi; `interrupt`:
        `communicate` có hạn giờ bị huỷ (Ctrl+C); `stuck_spin`/`stuck`: spinner thứ n / mọi tiến trình không thu hồi được
        (kill lỗi, `wait` quá hạn), như một tiến trình treo trong driver. Lần đọc bảng tiến trình của `proctree` (`ps`,
        cũng qua `subprocess.Popen` đã vá) đi thẳng, không ghi, không giả lập lỗi: nó không phải tiến trình con."""
        real, created = subprocess.Popen, self.created

        class Recording(real):
            spins = 0

            def __init__(self, args, *a, **kw):
                self.tool = list(args)[:1] == ["ps"]
                self.stuck = stuck and not self.tool
                if not self.tool and args[-1] == "spin":
                    Recording.spins += 1
                    if Recording.spins == fail_spin:
                        raise OSError("giả lập: không tạo được tiến trình bận")
                    self.stuck = stuck or Recording.spins == stuck_spin
                super().__init__(args, *a, **kw)
                if not self.tool:
                    created.append(self)

            def communicate(self, input=None, timeout=None):
                if interrupt and timeout is not None and not self.tool:
                    raise KeyboardInterrupt
                return super().communicate(input, timeout)

            def kill(self):
                if self.stuck:
                    raise OSError("giả lập: kill lỗi")
                super().kill()

            def wait(self, timeout=None):
                if self.stuck:
                    raise subprocess.TimeoutExpired(self.args, timeout)
                return super().wait(timeout)
        return Recording

    def test_failed_spinner_creation_stops_the_ones_already_started(self):
        args = R.parser().parse_args(["gauge", "--fake", "--fake-counters", "--out", os.path.join(self.tmp.name, "g"),
                                      "--seconds", "0.1"])
        # Vòng 1 (k = 1) tạo spinner 1; vòng 2 (k = 2) tạo spinner 2 rồi lỗi ở spinner 3.
        with mock.patch.object(R.subprocess, "Popen", self.popen_class(fail_spin=3)), \
                contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(OSError):
                R.cmd_gauge(args)
        spins = [p for p in self.created if p.args[-1] == "spin"]
        self.assertEqual(len(spins), 2)
        self.assertEqual([p.poll() is not None for p in spins], [True, True], "spinner đã tạo phải bị dừng")

    def test_interrupt_during_a_run_kills_the_child(self):
        log = R.Log(os.path.join(self.tmp.name, "x.log"))
        self.addCleanup(log.close)
        argv = [sys.executable, "-c", "import time; time.sleep(120)"]
        with mock.patch.object(R.subprocess, "Popen", self.popen_class(interrupt=True)), \
                contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(KeyboardInterrupt):
                R.run_child(log, R.FakeSampler(0.0), argv, None, 60, 0, 0, "-", "busy")
        self.assertEqual(len(self.created), 1)
        self.assertIsNotNone(self.created[0].poll(), "tiến trình con phải bị dừng và thu hồi")

    def test_interrupt_with_an_unreapable_child_reports_it(self):
        # Mục 4 của Codex pathb9rtx-r3: đường thoát vì lỗi cũng báo tiến trình không thu hồi được (pid, lỗi kill, lỗi
        # gốc), mã 6, không chỉ đường thường.
        log = R.Log(os.path.join(self.tmp.name, "x.log"))
        self.addCleanup(log.close)
        argv = [sys.executable, "-c", "import time; time.sleep(120)"]
        with mock.patch.object(R.subprocess, "Popen", self.popen_class(interrupt=True, stuck=True)), \
                mock.patch.object(R, "REAP_TIMEOUT", 0.2), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(R.Stop) as e:
                R.run_child(log, R.FakeSampler(0.0), argv, None, 60, 0, 0, "-", "busy")
        self.assertEqual(e.exception.code, 6)
        text = str(e.exception)
        self.assertIn(f"pid {self.created[0].pid}", text)
        self.assertIn("giả lập: kill lỗi", text)
        self.assertIn("KeyboardInterrupt", text)
        self.assertIsInstance(e.exception.__cause__, KeyboardInterrupt, "lỗi gốc không bị nuốt")

    def test_failed_spinner_creation_with_an_unreapable_spinner_reports_it(self):
        out = os.path.join(self.tmp.name, "g2")
        args = R.parser().parse_args(["gauge", "--fake", "--fake-counters", "--out", out, "--seconds", "0.1"])
        # Vòng 2 (k = 2): spinner 2 không thu hồi được, spinner 3 lỗi khi tạo ⇒ đường ngoại lệ phải báo spinner 2.
        with mock.patch.object(R.subprocess, "Popen", self.popen_class(fail_spin=3, stuck_spin=2)), \
                mock.patch.object(R, "REAP_TIMEOUT", 0.2), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(R.Stop) as e:
                R.cmd_gauge(args)
        self.assertEqual(e.exception.code, 6)
        stuck = [p for p in self.created if p.args[-1] == "spin"][1]
        self.assertIn(f"pid {stuck.pid}", str(e.exception))
        self.assertIn("OSError", str(e.exception))
        with open(os.path.join(out, "rtx-gauge.log"), encoding="utf-8") as f:
            self.assertRegex(f.read(), r"\nRTX_END status=failed ended=\S+\n\Z")


NEVER_DIES = "rtx-test-never-dies"


def never_dies_class(created, target):
    """`Popen` mà lần chạy có `target(args)` đúng không thu hồi được: mọi `communicate` có hạn giờ đều quá hạn (ống còn
    bị giữ, như một tiến trình cháu không chết), `kill` lỗi `OSError`, và `communicate` KHÔNG hạn giờ là lỗi của test
    (driver sẽ treo ở đó). Tiến trình thật bên dưới được test dừng ở `addCleanup`."""
    real = subprocess.Popen

    class NeverDies(real):
        def __init__(self, args, *a, **kw):
            super().__init__(args, *a, **kw)
            self.stuck = target(list(args))
            created.append(self)

        def communicate(self, input=None, timeout=None):
            if not self.stuck:
                return super().communicate(input, timeout)
            if timeout is None:
                raise AssertionError("communicate() không hạn giờ sau kill: driver treo ở đây")
            raise subprocess.TimeoutExpired(self.args, timeout)

        def kill(self):
            if self.stuck:
                raise OSError("giả lập: kill lỗi")
            super().kill()

    return NeverDies


class ReapTest(unittest.TestCase):
    """Mục 3 của Codex pathb9rtx-r2: sau quá hạn, chờ thu hồi tiến trình con có giới hạn; không thu hồi được ⇒ dừng với
    mã riêng (6), báo lỗi kill, log kết thúc `failed`."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.created = []
        self.addCleanup(self.reap)

    def reap(self):
        for p in self.created:
            p.stuck = False
            if p.poll() is None:
                p.kill()
            p.wait(timeout=60)

    def test_child_that_cannot_be_reaped_stops_with_its_own_code(self):
        log = R.Log(os.path.join(self.tmp.name, "x.log"))
        self.addCleanup(log.close)
        argv = [sys.executable, "-c", "import time; time.sleep(120)", NEVER_DIES]
        cls = never_dies_class(self.created, lambda a: a[-1] == NEVER_DIES)
        t0 = time.monotonic()
        with mock.patch.object(R.subprocess, "Popen", cls), mock.patch.object(R, "REAP_TIMEOUT", 0.2), \
                contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(R.Stop) as e:
                R.run_child(log, R.FakeSampler(0.0), argv, None, 0.1, 0, 0, "-", "busy")
        self.assertLess(time.monotonic() - t0, 90, "chờ sau kill phải có giới hạn")
        self.assertEqual(e.exception.code, 6)
        self.assertIn("không thu hồi được", str(e.exception))
        self.assertIn("giả lập: kill lỗi", str(e.exception), "lỗi của kill không bị nuốt")

    def test_measure_with_an_unreapable_child_ends_failed_with_code_6(self):
        out = os.path.join(self.tmp.name, "out")
        cls = never_dies_class(self.created, lambda a: "path-gpu" in a and "--first-round" in a)
        # Hạn ngắn: lần chạy không thu hồi được quay vòng chờ (giám sát khoá mỗi lát) tới hết hạn rồi mới thu hồi.
        argv = ["measure", "--fake", "--fake-counters", "--run", "P1", "--out", out, "--child-timeout", "5"]
        with mock.patch.object(R.subprocess, "Popen", cls), mock.patch.object(R, "REAP_TIMEOUT", 0.2), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            code = R.main(argv)
        self.assertEqual(code, 6)
        with open(os.path.join(out, "rtx-P1.log"), encoding="utf-8") as f:
            text = f.read()
        self.assertRegex(text, r"\nRTX_END status=failed ended=\S+\n\Z")


class SourcePinTest(unittest.TestCase):
    """Mục 5 của Codex pathb9rtx-r2: HEAD và băm nguồn ghim TRƯỚC build, kiểm lại sau build (trước khi đo) và cuối
    lượt; đổi ⇒ từ chối (trước đo: mã 2, chưa ghi log; cuối lượt: mã 7, `RTX_END status=failed`). Metadata ghi HEAD đã
    ghim."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.out = os.path.join(self.tmp.name, "out")

    def run_with_pins(self, pins):
        seq = iter(pins)
        argv = ["measure", "--fake", "--fake-counters", "--run", "P1", "--out", self.out]
        with mock.patch.object(R, "source_pin", lambda repo, exempt: dict(next(seq))), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            return R.main(argv)

    def pin(self, head):
        return {"head": head, "tree": "d" * 40, "dirty": (), "rustc": "rustc x", "cargo": "cargo x",
                "workload": "f" * 64}

    def test_unchanged_pin_records_the_pinned_head(self):
        a = "a" * 40
        self.assertEqual(self.run_with_pins([self.pin(a)] * 3), 0)
        with open(os.path.join(self.out, "rtx-P1.log"), encoding="utf-8") as f:
            self.assertIn(f" head={a} tree={'d' * 40} tree_clean=1 ", f.readline())

    def test_change_during_build_is_refused_before_measuring(self):
        code = self.run_with_pins([self.pin("a" * 40), self.pin("b" * 40)])
        self.assertEqual(code, 2)
        self.assertFalse(os.path.exists(os.path.join(self.out, "rtx-P1.log")), "chưa ghi log")

    def test_change_during_measuring_fails_the_run(self):
        code = self.run_with_pins([self.pin("a" * 40)] * 2 + [self.pin("c" * 40)])
        self.assertEqual(code, 7)
        with open(os.path.join(self.out, "rtx-P1.log"), encoding="utf-8") as f:
            self.assertRegex(f.read(), r"\nRTX_END status=failed ended=\S+\n\Z")

    def test_source_hash_change_is_caught(self):
        changed = dict(self.pin("a" * 40), workload="0" * 64)
        self.assertEqual(self.run_with_pins([self.pin("a" * 40)] * 2 + [changed]), 7)


class DriverTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.out = os.path.join(self.tmp.name, "out")

    def log(self, name):
        with open(os.path.join(self.out, name), encoding="utf-8") as f:
            return f.read()

    @unittest.skipUnless(TG.POSIX_BASH, "ngoài Windows, có bash: đo thật phải bị từ chối")
    def test_real_run_needs_windows(self):
        # Khoá đúng (gpu-run.sh giả, kiểm trước) để tới phép kiểm hệ điều hành.
        lock = os.path.join(self.tmp.name, "gpu.lock")
        code, out = TG.under_stub(self.tmp.name, "pathb9-rtx-p1",
                                  TG.driver_argv("measure", "--run", "P1", "--out", self.out), lock)
        self.assertEqual(code, 2, out)
        self.assertIn("chỉ chạy trên Windows", out)
        self.assertFalse(os.path.exists(self.out) and os.listdir(self.out))

    def test_real_run_needs_the_lock_held_by_pm(self):
        code, out = driver("measure", "--run", "P1", "--out", self.out, "--lock-file",
                           os.path.join(self.tmp.name, "no.lock"))
        self.assertEqual(code, 2, out)
        self.assertIn("gpu-run.sh", out)

    def test_fake_counters_need_fake(self):
        code, out = driver("measure", "--fake-counters", "--run", "P1", "--out", self.out)
        self.assertEqual(code, 2, out)
        self.assertIn("--fake-counters chỉ dùng với --fake", out)

    def test_fake_counters_are_marked_in_the_log(self):
        code, out = driver("measure", "--fake", "--fake-counters", "--run", "P1", "--out", self.out)
        self.assertEqual(code, 0, out)
        self.assertIn(" counters=fake ", self.log("rtx-P1.log").split("\n", 1)[0])

    def test_bad_run_label(self):
        code, out = driver("measure", "--fake", "--run", "P3", "--out", self.out)
        self.assertEqual(code, 2, out)

    def test_fake_run_and_no_overwrite(self):
        code, out = driver("measure", "--fake", "--run", "P1", "--out", self.out)
        self.assertEqual(code, 0, out)
        self.assertIn("status=ok", out)
        text = self.log("rtx-P1.log")
        self.assertTrue(text.startswith("RTX_META meta=1 kind=measure run=P1 rounds=5 modes=Off,X4,Auto frames=60 "))
        self.assertIn(" fake=1 ", text.split("\n", 1)[0])
        self.assertEqual(len(re.findall(r"(?m)^=== round [0-9] run ", text)), 30)
        self.assertEqual(text.count("PATHG done"), 1 + 15)
        self.assertRegex(text, r"\nRTX_END status=ok ended=[0-9T:-]+\.[0-9]{6}Z\n\Z")
        code, out = driver("measure", "--fake", "--run", "P1", "--out", self.out)
        self.assertEqual(code, 2, out)
        self.assertIn("không ghi đè", out)

    def test_software_adapter_is_refused_and_logged(self):
        code, out = driver("measure", "--fake", "--run", "P1", "--out", self.out, "--fake-adapter",
                           "llvmpipe (LLVM 15.0.7, 256 bits)")
        self.assertEqual(code, 3, out)
        text = self.log("rtx-P1.log")
        self.assertIn("REFUSED reason=", text)
        self.assertIn("llvmpipe", K.dec(re.search(r"REFUSED reason=(\S+)", text).group(1)))
        self.assertIn(K.enc("llvmpipe (LLVM 15.0.7, 256 bits)"), text, "tên adapter nằm trong dữ liệu thô")
        self.assertNotIn("=== round", text)
        self.assertRegex(text, r"\nRTX_END status=refused ended=[0-9T:-]+\.[0-9]{6}Z\n\Z")

    def test_adapter_name_without_the_expected_text_is_refused(self):
        # Không còn `device_type` (chỉ có từ một lần chọn adapter khác bộ vẽ): GPU tích hợp hay GPU khác bị từ chối vì
        # tên do bộ vẽ báo không chứa `--expect-adapter`.
        code, out = driver("measure", "--fake", "--run", "P1", "--out", self.out, "--fake-adapter",
                           "Intel(R) UHD Graphics 770")
        self.assertEqual(code, 3, out)
        self.assertIn("REFUSED reason=", self.log("rtx-P1.log"))

    def test_fake_sleep_reaches_the_fake_frame_report(self):
        # Kịch bản kiểm tay giám sát khoá (tài liệu mục 7) cần lần chạy giả đủ dài để xoá khoá khi nó đang chạy.
        args = R.parser().parse_args(["measure", "--fake", "--run", "P1", "--out", self.out, "--fake-sleep", "0.6"])
        env = R.child_env(args)
        self.assertEqual(env["RTX_FAKE_SLEEP"], "0.6")
        t0 = time.monotonic()
        p = subprocess.run([sys.executable, R.FAKE_BIN, "path-gpu", "--adapter-only", "--msaa", "off"],
                           capture_output=True, env=env, timeout=120)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertGreaterEqual(time.monotonic() - t0, 0.6)
        self.assertIn(b"PATHG done", p.stdout)

    def test_gauge_seconds_are_registered(self):
        code, out = driver("gauge", "--out", self.out, "--seconds", "1")
        self.assertEqual(code, 2, out)
        self.assertIn("--seconds chỉ đổi được ở --fake", out)


# --- Thu hồi cả cây tiến trình (mục 1, 2 của Codex pathb9rtx-r5) ----------------------------------------------------
#
# Cây thật: tiến trình cha (tạo qua `run.spawn`, như mọi tiến trình con của driver) tạo một tiến trình cháu ngủ 120 s,
# ghi pid của cháu vào một tệp rồi ngủ `linger` giây. Công cụ dừng giả thất bại (`failing_stop`, đứng thay `taskkill`
# thất bại: không dừng gì, báo lỗi) để cháu còn sống sau khi cha bị `proc.kill()`: driver PHẢI báo sót (mã 6). Kiểm
# cháu còn sống bằng `ps` riêng của test (`pid_alive`), độc lập với `proctree`.

POSIX = not T.WINDOWS


def failing_stop(root, pids):
    """Công cụ dừng thất bại (như `taskkill` lỗi): không dừng tiến trình nào, chỉ báo lỗi."""
    return ["taskkill mã 1: giả lập, không dừng gì"]


def family_argv(pidfile, escape, linger):
    """Dòng lệnh của tiến trình cha: tạo cháu (`escape`: cháu ra nhóm/phiên riêng, như một tiến trình tự `setsid`),
    ghi pid của cháu vào `pidfile`, rồi ngủ `linger` giây."""
    code = ("import os, subprocess, sys, time\n"
            "g = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(120)'], stdin=subprocess.DEVNULL, "
            f"stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session={escape!r})\n"
            f"with open({pidfile!r} + '.tmp', 'w') as f:\n"
            "    f.write(str(g.pid))\n"
            f"os.replace({pidfile!r} + '.tmp', {pidfile!r})\n"
            f"time.sleep({linger!r})\n")
    return [sys.executable, "-c", code]


def read_pid(pidfile, timeout=60):
    deadline = time.monotonic() + timeout
    while not os.path.exists(pidfile):
        if time.monotonic() > deadline:
            raise AssertionError("tiến trình cha không ghi pid của cháu")
        time.sleep(0.02)
    with open(pidfile, encoding="utf-8") as f:
        return int(f.read())


def pid_alive(pid):
    """Pid còn sống, độc lập với `proctree`: POSIX `ps -o stat= -p` (zombie coi như đã dừng); Windows `tasklist`."""
    if T.WINDOWS:
        p = subprocess.run(["tasklist", "/FI", f"PID eq {pid}", "/FO", "CSV", "/NH"], capture_output=True, text=True,
                           timeout=60)
        return f'"{pid}"' in p.stdout
    p = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True, timeout=30)
    stat = p.stdout.strip()
    return p.returncode == 0 and bool(stat) and not stat.startswith("Z")


def kill_quietly(pid):
    if T.WINDOWS:
        subprocess.run(["taskkill", "/F", "/PID", str(pid)], capture_output=True, timeout=60)
        return
    try:
        os.kill(pid, signal.SIGKILL)
    except OSError:
        pass


@contextlib.contextmanager
def family(Rm, tmp, escape, linger, **kw):
    """`(proc cha, pid cháu)`; dọn cả hai khi ra khỏi khối."""
    pidfile = os.path.join(tmp, f"g{time.monotonic_ns()}.pid")
    proc = Rm.spawn(family_argv(pidfile, escape, linger), stdin=subprocess.DEVNULL, **kw)
    g = None
    try:
        g = read_pid(pidfile)
        yield proc, g
    finally:
        if g is not None:
            kill_quietly(g)
        if proc.poll() is None:
            proc.kill()
        proc.wait(timeout=60)
        for stream in (proc.stdout, proc.stderr):
            if stream:
                stream.close()


def reported(left, g):
    return any(item.startswith(f"pid {g} ") for item in left)


# Mỗi kiểm nhận (mô-đun run, thư mục tạm) và trả mô tả chỗ sai hay None (dùng cho test thường và test đột biến).


def check_tool_failure_grandchild(Rm, tmp):
    """`taskkill` thất bại nhưng cha vẫn dừng được (`proc.kill`), cháu cùng nhóm còn sống ⇒ PHẢI báo sót cháu."""
    with family(Rm, tmp, escape=False, linger=120) as (proc, g), mock.patch.object(Rm.T, "stop", failing_stop), \
            mock.patch.object(Rm, "REAP_TIMEOUT", 1.0):
        left = Rm.stop_all([proc])
        if proc.poll() is None:
            return "cha chưa dừng"
        if not pid_alive(g):
            return "ca kiểm hỏng: cháu đã chết dù công cụ dừng không làm gì"
        if not reported(left, g) or "giả lập" not in " ".join(left):
            return f"cháu {g} còn sống mà không bị báo (kèm lỗi công cụ): {left}"
    return None


def check_escaped_grandchild(Rm, tmp):
    """Cháu ra nhóm riêng (`setsid`), cha bị dừng sau đó: chỉ danh sách pid thu TRƯỚC khi dừng (cháu còn là con của cha)
    biết cháu thuộc cây ⇒ PHẢI báo sót."""
    with family(Rm, tmp, escape=True, linger=120) as (proc, g), mock.patch.object(Rm.T, "stop", failing_stop), \
            mock.patch.object(Rm, "REAP_TIMEOUT", 1.0):
        left = Rm.stop_all([proc])
        if not reported(left, g):
            return f"cháu {g} ra nhóm riêng còn sống mà không bị báo: {left}"
    return None


def check_orphan(Rm, tmp):
    """Cháu mồ côi: cha đã thoát TRƯỚC khi liệt kê (POSIX đổi cha của cháu) ⇒ tìm theo nhóm của gốc, PHẢI báo sót."""
    with family(Rm, tmp, escape=False, linger=0) as (proc, g), mock.patch.object(Rm.T, "stop", failing_stop), \
            mock.patch.object(Rm, "REAP_TIMEOUT", 1.0):
        proc.wait(timeout=60)
        left = Rm.stop_all([proc])
        if not reported(left, g):
            return f"cháu mồ côi {g} còn sống mà không bị báo: {left}"
    return None


def check_real_stop_reaps_the_tree(Rm, tmp):
    """Công cụ dừng thật: cháu cùng nhóm, cháu ra nhóm riêng và cháu mồ côi đều bị dừng, không mục sót nào."""
    for escape, linger in [(False, 120), (True, 120), (False, 0)]:
        with family(Rm, tmp, escape=escape, linger=linger) as (proc, g):
            if linger == 0:
                proc.wait(timeout=60)
            left = Rm.stop_all([proc])
            if left or pid_alive(g):
                return f"escape={escape} linger={linger}: còn sót {left}, cháu sống {pid_alive(g)}"
    return None


def check_reap_after_timeout(Rm, tmp):
    """Lần chạy quá hạn (`run_child` → `reap`), `taskkill` thất bại, cháu còn sống ⇒ `Stop(6)` nêu pid cháu."""
    log = Rm.Log(os.path.join(tmp, f"reap{time.monotonic_ns()}.log"))
    pidfile = os.path.join(tmp, f"r{time.monotonic_ns()}.pid")
    try:
        with mock.patch.object(Rm.T, "stop", failing_stop), mock.patch.object(Rm, "REAP_TIMEOUT", 1.0), \
                contextlib.redirect_stdout(io.StringIO()):
            try:
                Rm.run_child(log, Rm.FakeSampler(0.0), family_argv(pidfile, False, 120), None, 0.5, 0, 0, "-", "busy")
            except Rm.Stop as e:
                g = read_pid(pidfile)
                if e.code != 6 or f"pid {g} " not in str(e):
                    return f"Stop({e.code}) không nêu cháu {g}: {e}"
                return None
            return "lần chạy quá hạn với cháu còn sống không dừng lượt"
    finally:
        log.close()
        if os.path.exists(pidfile):
            kill_quietly(read_pid(pidfile))


def check_build_timeout(Rm, tmp):
    """Build quá hạn (mục 2): công cụ dừng thật ⇒ `Stop(11)` và cả cây của build đã dừng; công cụ dừng thất bại, cháu
    còn sống ⇒ `Stop(6)` nêu pid cháu. Tiến trình cha ngủ 20 s: một driver không có hạn build chờ hết rồi báo lỗi khác."""
    for failing in (False, True):
        pidfile = os.path.join(tmp, f"b{time.monotonic_ns()}.pid")
        patches = [mock.patch.object(Rm, "BUILD_TIMEOUT", 1.0), mock.patch.object(Rm, "REAP_TIMEOUT", 1.0)]
        if failing:
            patches.append(mock.patch.object(Rm.T, "stop", failing_stop))
        try:
            with contextlib.ExitStack() as stack, contextlib.redirect_stdout(io.StringIO()):
                for p in patches:
                    stack.enter_context(p)
                try:
                    Rm.build(family_argv(pidfile, False, 20))
                    return f"failing={failing}: build quá hạn không dừng lượt"
                except Rm.Stop as e:
                    g = read_pid(pidfile)
                    want = 6 if failing else 11
                    if e.code != want or (failing and f"pid {g} " not in str(e)):
                        return f"failing={failing}: Stop({e.code}) (cần {want}): {e}"
                    if not failing and pid_alive(g):
                        return "build quá hạn: cháu của build còn sống sau Stop(11)"
        finally:
            if os.path.exists(pidfile):
                kill_quietly(read_pid(pidfile))
    return None


TREE_CHECKS = [check_tool_failure_grandchild, check_escaped_grandchild, check_orphan, check_real_stop_reaps_the_tree,
               check_reap_after_timeout, check_build_timeout]


def manual_tree_check():
    """Kiểm tay của PM trên Windows (tài liệu mục 7, bước 6): chạy mọi kiểm của `TREE_CHECKS` với cây tiến trình thật
    (Toolhelp32, `taskkill /T /F`, `OpenProcess`); trên Windows `start_new_session` bị bỏ qua nên ca "ra nhóm riêng"
    giống ca cháu thường. In `TREE_CHECK <tên> ok|<chỗ sai>` mỗi kiểm và `TREE_CHECK_ALL ok|failed`; trả mã thoát."""
    bad = 0
    with tempfile.TemporaryDirectory() as tmp:
        for check in TREE_CHECKS:
            try:
                problem = check(R, tmp)
            except Exception as e:  # noqa: BLE001 - lỗi của kiểm là kết quả sai, in ra cho PM
                problem = f"ngoại lệ {type(e).__name__}: {e}"
            bad += problem is not None
            print(f"TREE_CHECK {check.__name__} {'ok' if problem is None else K.enc(problem)}", flush=True)
    print(f"TREE_CHECK_ALL {'ok' if bad == 0 else 'failed'} platform={sys.platform}", flush=True)
    return 0 if bad == 0 else 1


@unittest.skipUnless(POSIX, "cây thật dùng nhóm tiến trình POSIX và `ps`; Windows: kiểm tay (tài liệu mục 7)")
class TreeReapTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def test_tool_failure_with_a_living_grandchild_is_reported(self):
        self.assertIsNone(check_tool_failure_grandchild(R, self.tmp.name))

    def test_grandchild_that_left_the_group_is_reported(self):
        self.assertIsNone(check_escaped_grandchild(R, self.tmp.name))

    def test_orphan_grandchild_is_reported(self):
        self.assertIsNone(check_orphan(R, self.tmp.name))

    def test_real_stop_reaps_every_descendant(self):
        self.assertIsNone(check_real_stop_reaps_the_tree(R, self.tmp.name))

    def test_timed_out_run_with_a_living_grandchild_stops_with_code_6(self):
        self.assertIsNone(check_reap_after_timeout(R, self.tmp.name))

    def test_build_has_its_own_deadline_and_reaps_its_tree(self):
        self.assertIsNone(check_build_timeout(R, self.tmp.name))

    def test_ps_parser(self):
        self.assertEqual(T.parse_ps("  10     1    10 Ss\n  11    10    10 Z+\n"),
                         {10: (1, 10, False), 11: (10, 10, True)})
        self.assertIsNone(T.parse_ps("x y\n"))
        rows = {10: (1, 10, False), 11: (10, 10, False), 12: (1, 10, False), 13: (12, 99, False), 14: (1, 1, False),
                15: (10, 10, True)}
        self.assertEqual(T.members(10, rows), {10, 11, 12, 13})


# Đột biến của phần thu hồi (mục 1 của Codex pathb9rtx-r5): mỗi cái phải làm ít nhất một kiểm của `TREE_CHECKS` sai.
TREE_MUTANTS = [
    ("run.py", "chỉ kiểm cha", [("        left += tree_left(p.pid, pids, problems)\n", ""),
                                ("    left = tree_left(proc.pid, pids, problems)\n", "    left = []\n")]),
    ("run.py", "bỏ thu danh sách trước (liệt kê sau khi dừng)",
     [("    pids = T.tree(proc.pid)\n    problems = T.stop(proc.pid, pids if pids is not None else {proc.pid})\n",
       "    problems = T.stop(proc.pid, {proc.pid})\n"),
      ("            problems.append(f\"kill: {e}\")\n    return pids, problems\n",
       "            problems.append(f\"kill: {e}\")\n    pids = T.tree(proc.pid)\n    return pids, problems\n")]),
    ("run.py", "tin mã thoát của công cụ dừng (không thăm dò pid)",
     [("    alive = T.survivors(set(pids) - {root}, REAP_TIMEOUT)\n", "    alive = []\n")]),
    ("run.py", "build không hạn", [("out, _ = proc.communicate(timeout=BUILD_TIMEOUT)", "out, _ = proc.communicate()")]),
    ("run.py", "tiến trình con không ở nhóm riêng", [("    return subprocess.Popen(argv, **kw, **T.spawn_options())\n",
                                                      "    return subprocess.Popen(argv, **kw)\n")]),
    ("proctree.py", "bỏ thành viên cùng nhóm (cháu mồ côi)",
     [("        if pgid == root and not zombie:\n", "        if False:\n")]),
    ("proctree.py", "bỏ hậu duệ theo pid cha", [("            if ppid in found and pid not in found",
                                                  "            if False and ppid in found and pid not in found")]),
]


def load_mutant(file, pairs, name):
    path = os.path.join(HERE, file)
    with open(path, encoding="utf-8") as f:
        src = f.read()
    for old, new in pairs:
        if src.count(old) != 1:
            raise AssertionError(f"{file}: mẫu đột biến xuất hiện {src.count(old)} lần: {old!r}")
        src = src.replace(old, new)
    mod = types.ModuleType(name)
    mod.__file__ = path
    exec(compile(src, path, "exec"), mod.__dict__)  # noqa: S102 - mã của chính kit
    return mod


@unittest.skipUnless(POSIX, "cây thật dùng nhóm tiến trình POSIX và `ps`")
class TreeMutationTest(unittest.TestCase):
    def test_every_mutant_is_killed(self):
        summary = []
        for file, label, pairs in TREE_MUTANTS:
            with self.subTest(label), tempfile.TemporaryDirectory() as tmp:
                mod = load_mutant(file, pairs, f"{file[:-3]}_mutant")
                Rm, ctx = (R, mock.patch.object(R, "T", mod)) if file == "proctree.py" else (mod, contextlib.nullcontext())
                killed = None
                with ctx:
                    for check in TREE_CHECKS:
                        try:
                            problem = check(Rm, tmp)
                        except Exception as e:  # noqa: BLE001 - đột biến làm driver lỗi cũng là bị bắt
                            problem = f"ngoại lệ {type(e).__name__}: {e}"
                        if problem:
                            killed = check.__name__
                            break
                self.assertIsNotNone(killed, f"đột biến sống: {label}")
                summary.append(f"{label}: {killed}")
        print(f"\nTREE_MUTANTS {len(summary)}/{len(TREE_MUTANTS)} bị bắt: " + " | ".join(summary), file=sys.stderr)


class TimeFlagTest(unittest.TestCase):
    """Mục 6 của Codex pathb9rtx-r5: cờ thời gian phải là số hữu hạn (> 0; `--fake-sleep` ≥ 0); `nan` làm phép so
    `left <= 0` của vòng chờ luôn sai (chờ vô hạn), `inf` không bao giờ hết hạn."""

    FLAGS = [(["measure", "--out", "o", "--run", "P1"], "--child-timeout", True),
             (["gauge", "--out", "o"], "--child-timeout", True),
             (["gauge", "--out", "o"], "--seconds", True),
             (["busy"], "--seconds", True),
             (["measure", "--out", "o", "--run", "P1"], "--fake-sleep", False),
             (["gauge", "--out", "o"], "--fake-sleep", False)]

    def parse(self, argv):
        with contextlib.redirect_stderr(io.StringIO()):
            return R.parser().parse_args(argv)

    def test_non_finite_and_non_positive_values_are_refused(self):
        for base, flag, positive in self.FLAGS:
            bad = ["nan", "NaN", "inf", "-inf", "infinity", "-1", "-0.5", "x"] + (["0", "0.0", "-0"] if positive else [])
            for value in bad:
                with self.subTest(flag=flag, cmd=base[0], value=value):
                    with self.assertRaises(SystemExit) as e:
                        self.parse([*base, f"{flag}={value}"])
                    self.assertEqual(e.exception.code, 2)
            ok = ["0.5", "1800"] + ([] if positive else ["0"])
            for value in ok:
                with self.subTest(flag=flag, cmd=base[0], value=value):
                    args = self.parse([*base, flag, value])
                    self.assertEqual(getattr(args, flag[2:].replace("-", "_")), float(value))

    def test_driver_refuses_nan_timeout_before_running(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = os.path.join(tmp, "out")
            code, text = driver("measure", "--fake", "--run", "P1", "--out", out, "--child-timeout", "nan")
            self.assertEqual(code, 2, text)
            self.assertIn("--child-timeout", text)
            self.assertFalse(os.path.exists(out))


BOUND = "--first-round + --rounds phải ≤ 1000000"


class RoundRangeTest(unittest.TestCase):
    """Số vòng cực đại của `frame_report` bị từ chối khi đọc đối số (mã 2), trước mọi phép cộng số vòng.

    Chạy tệp `frame_report` thật ở `RTX_FRAME_REPORT` (build release); không đặt biến thì bỏ qua. Mọi ca dừng ở
    `parse_args`, không chạm GPU."""

    def setUp(self):
        self.exe = os.environ.get("RTX_FRAME_REPORT")
        if not self.exe:
            self.skipTest("RTX_FRAME_REPORT chưa đặt")

    def run_fr(self, *args):
        p = subprocess.run([self.exe, *args], capture_output=True, text=True, encoding="utf-8", timeout=120)
        return p.returncode, p.stdout + p.stderr

    def test_maximal_rounds_are_refused(self):
        big = str(2**64 - 1)
        cases = [
            ("path", "--first-round", big, "--rounds", "1"),
            ("path-gpu", "--first-round", big, "--adapter-only"),
            ("path-gpu", "--first-round", big, "--rounds", big),
            ("path", "--rounds", big),
            ("path", "--first-round", "999999", "--rounds", "2"),
            ("path-gpu", "--first-round", "1000000", "--rounds", "1"),
            ("overhead", "--rounds", "1000001"),
        ]
        for argv in cases:
            with self.subTest(argv):
                code, out = self.run_fr(*argv)
                self.assertEqual(code, 2, out)
                self.assertIn(BOUND, out)
                self.assertNotIn("panicked", out)

    def test_bound_itself_is_accepted(self):
        # first_round + rounds = 1000000 qua phép kiểm cận; `overhead` rồi dừng ở luật `--first-round` (không chạm GPU).
        code, out = self.run_fr("overhead", "--first-round", "999999", "--rounds", "1")
        self.assertEqual(code, 2, out)
        self.assertNotIn(BOUND, out)
        self.assertIn("--first-round chỉ dùng cho chế độ path", out)

    def test_number_beyond_usize_is_a_parse_error(self):
        code, out = self.run_fr("path", "--first-round", str(2**64))
        self.assertEqual(code, 2, out)
        self.assertNotIn("panicked", out)


class RoundRangeSourceTest(unittest.TestCase):
    def test_round_sums_are_bounded_before_use(self):
        with open(os.path.join(R.REPO, "crates", "macon-engine", "examples", "frame_report.rs"), encoding="utf-8") as f:
            src = f.read()
        self.assertIn("const MAX_ROUND_END: usize = 1_000_000;", src)
        check = src.index(".checked_add(args.rounds)")
        self.assertLess(check, src.index("    Ok(args)\n}"))
        self.assertIn(".is_none_or(|end| end > MAX_ROUND_END)", src)


if __name__ == "__main__":
    unittest.main()
