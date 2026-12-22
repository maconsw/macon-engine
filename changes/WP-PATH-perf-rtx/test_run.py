"""Test của run.py (driver đo GPU thật WP-PATH b9, issue #177): lịch, dòng lệnh, từ chối adapter, không đụng khoá,
không ghi đè, chế độ giả chạy trọn quy trình. Không cần GPU (chạy được trên home1).

Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import ast
import contextlib
import io
import os
import re
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gpulock as G  # noqa: E402
import kitlib as K  # noqa: E402
import run as R  # noqa: E402
import test_gpulock as TG  # noqa: E402
import test_proctree as TP  # noqa: E402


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

    def test_malformed_output_is_refused_before_measuring(self):
        good = config_line()
        line = good.split(b"\n")[0]
        other = config_line(name="llvmpipe").split(b"\n")[0]
        cases = {
            "hai dòng config": line + b"\n" + good,
            "dòng config sau che dòng trước": other + b"\n" + good,
            "trường lặp": line + b" software_flag=0\nPATHG done\n",
            "trường lặp che giá trị trước": line.replace(b"software_flag=0", b"software_flag=1 software_flag=0")
            + b"\nPATHG done\n",
            "thiếu dấu kết thúc": line + b"\n",
            "dòng sau dấu kết thúc": good + b"x\n",
            "cấu hình khác": config_line(msaa="X4"),
            "chế độ khác": config_line(mode="path"),
        }
        for label, out in cases.items():
            with self.subTest(label):
                self.assertIsNotNone(R.adapter_refusal(out, "RTX 5060"))
        self.assertIsNone(R.adapter_refusal(good.replace(b"\n", b"\r\n"), "RTX 5060"), "stdout CRLF của Windows")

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
    def test_kit_hash_covers_every_python_file(self):
        self.assertEqual(K.KIT_FILES, sorted(n for n in os.listdir(HERE) if n.endswith(".py")))

    def test_document_counts_match_the_tests(self):
        import test_gpulock as TG
        import test_proctree as TT
        import test_provenance as TV
        import test_sysquery as TS

        doc = " ".join(self.read(os.path.join(os.pardir, "WP-PATH-perf-rtx.md")).replace("#    ", "").split())
        for text in (f"{len(TT.TREE_CHECKS)} dòng `TREE_CHECK <tên> ok`", f"{len(TT.TREE_MUTANTS)} đột biến (`TREE_MUTANTS`",
                     f"{len(TS.BAD_TABLES)} bảng mã 0", f"{len(TS.MUTANTS)} đột biến phải bị bắt. Trên Windows",
                     f"{len(TV.MUTANTS)} đột biến phải bị bắt: bỏ kiểm cuối lượt",
                     f"{len(TG.MUTANTS)} đột biến của `gpulock.py`/`run.py`",
                     f"{len(TG.WATCH_MUTANTS)} đột biến chỉ thấy với tiến trình thật"):
            with self.subTest(text):
                self.assertEqual(doc.count(text), 1)

    def read(self, name):
        with open(os.path.join(HERE, name), encoding="utf-8") as f:
            return f.read()

    def test_no_dev_machine_paths(self):
        # Kit và tài liệu dùng chỗ giữ chỗ (`<worktree>`, `<results>`, `<pm-tools>`), không đường dẫn của máy dev.
        dev = re.compile("(?i)(/d/" + "maconsw|[a-z]:[\\\\/]+" + "maconsw)")
        files = [os.path.join(HERE, n) for n in [*K.KIT_FILES, "session.sh", os.path.join(os.pardir, "WP-PATH-perf-rtx.md")]]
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
        for name in ("run.py", "gpulock.py", "kitlib.py", "fake_frame_report.py", "proctree.py",
                     "sysquery.py"):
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
    con chạy tiếp (spinner `while True`, benchmark đang đo). Tiến trình "không thu hồi được" giả lập bằng backend mà
    `kill` (dừng cây) không dừng gì và báo lỗi (`test_proctree.failing`), như một công cụ dừng hỏng."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.created = []
        self.addCleanup(self.reap)

    def reap(self):
        # Dọn của test: gốc chưa được thu hồi (pid còn bị giữ) nên dừng qua `Popen` an toàn.
        for p in self.created:
            if p.returncode is None:
                p.kill()
                p.wait(timeout=60)

    def popen_class(self, fail_spin=None, stuck_spin=None, stuck=False):
        """`Popen` ghi lại mọi tiến trình con của driver. `fail_spin`: lần tạo spinner thứ n lỗi; `stuck_spin`/`stuck`:
        spinner thứ n / mọi tiến trình được đánh dấu `stuck` (backend `stuck_backend` không dừng được cây của nó). Lần
        đọc bảng nhóm của `proctree` (`ps`, cũng qua `subprocess.Popen` đã vá) đi thẳng, không ghi."""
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
        return Recording

    @staticmethod
    def stuck_backend():
        return TP.failing(R, when=lambda proc: getattr(proc, "stuck", False))

    @staticmethod
    def interrupt():
        raise KeyboardInterrupt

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
        self.assertEqual([p.returncode is not None for p in spins], [True, True], "spinner đã tạo phải bị dừng")

    def test_interrupt_during_a_run_kills_the_child(self):
        log = R.Log(os.path.join(self.tmp.name, "x.log"))
        self.addCleanup(log.close)
        argv = [sys.executable, "-c", "import time; time.sleep(120)"]
        with mock.patch.object(R.subprocess, "Popen", self.popen_class()), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(KeyboardInterrupt):
                R.run_child(log, R.FakeSampler(0.0), argv, None, 60, 0, 0, "-", "busy", watch=self.interrupt)
        self.assertEqual(len(self.created), 1)
        self.assertIsNotNone(self.created[0].returncode, "tiến trình con phải bị dừng và thu hồi")

    def test_interrupt_with_an_unreapable_child_reports_it(self):
        # Mục 4 của Codex pathb9rtx-r3: đường thoát vì lỗi cũng báo tiến trình không thu hồi được (pid, lỗi của công cụ
        # dừng, lỗi gốc), mã 6, không chỉ đường thường.
        log = R.Log(os.path.join(self.tmp.name, "x.log"))
        self.addCleanup(log.close)
        argv = [sys.executable, "-c", "import time; time.sleep(120)"]
        with mock.patch.object(R.subprocess, "Popen", self.popen_class(stuck=True)), self.stuck_backend(), \
                mock.patch.object(R, "REAP_TIMEOUT", 0.2), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(R.Stop) as e:
                R.run_child(log, R.FakeSampler(0.0), argv, None, 60, 0, 0, "-", "busy", watch=self.interrupt)
        self.assertEqual(e.exception.code, 6)
        text = str(e.exception)
        self.assertIn(f"pid {self.created[0].pid}", text)
        self.assertIn("giả lập: dừng cây lỗi", text)
        self.assertIn("KeyboardInterrupt", text)
        self.assertIsInstance(e.exception.__cause__, KeyboardInterrupt, "lỗi gốc không bị nuốt")

    def test_failed_spinner_creation_with_an_unreapable_spinner_reports_it(self):
        out = os.path.join(self.tmp.name, "g2")
        args = R.parser().parse_args(["gauge", "--fake", "--fake-counters", "--out", out, "--seconds", "0.1"])
        # Vòng 2 (k = 2): spinner 2 không thu hồi được, spinner 3 lỗi khi tạo ⇒ đường ngoại lệ phải báo spinner 2.
        with mock.patch.object(R.subprocess, "Popen", self.popen_class(fail_spin=3, stuck_spin=2)), \
                self.stuck_backend(), mock.patch.object(R, "REAP_TIMEOUT", 0.2), \
                contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(R.Stop) as e:
                R.cmd_gauge(args)
        self.assertEqual(e.exception.code, 6)
        stuck = [p for p in self.created if p.args[-1] == "spin"][1]
        self.assertIn(f"pid {stuck.pid}", str(e.exception))
        self.assertIn("OSError", str(e.exception))
        with open(os.path.join(out, "rtx-gauge.log"), encoding="utf-8") as f:
            self.assertRegex(f.read(), r"\nRTX_END status=failed ended=\S+\n\Z")


def unreapable(target):
    """`default_backend` mà cây của lần chạy có `target(argv)` đúng không bao giờ trống: dừng cây lỗi, phép đếm luôn
    còn 1 tiến trình. Tiến trình thật bên dưới thoát bình thường, không để lại gì."""
    real = R.T.default_backend

    def make():
        inner = real()

        class Unreapable:
            stuck = False

            def __getattr__(self, name):
                return getattr(inner, name)

            def attach(self, proc):
                inner.attach(proc)
                self.stuck = target(list(proc.args))

            def kill(self, proc):
                if not self.stuck:
                    return inner.kill(proc)
                raise OSError("giả lập: dừng cây lỗi")

            def count(self, timeout):
                return 1 if self.stuck else inner.count(timeout)

        return Unreapable()

    return mock.patch.object(R.T, "default_backend", make)


class ReapTest(unittest.TestCase):
    """Mục 3 của Codex pathb9rtx-r2: sau quá hạn, chờ thu hồi tiến trình con có giới hạn; không thu hồi được ⇒ dừng với
    mã riêng (6), báo lỗi của công cụ dừng, log kết thúc `failed`."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.created = []
        self.addCleanup(self.reap)

    def reap(self):
        for p in self.created:
            if p.returncode is None:
                p.kill()
                p.wait(timeout=60)

    def recording(self):
        real, created = subprocess.Popen, self.created

        class Recording(real):
            def __init__(self, args, *a, **kw):
                super().__init__(args, *a, **kw)
                if list(args)[:1] != ["ps"]:
                    created.append(self)
        return Recording

    def test_child_that_cannot_be_reaped_stops_with_its_own_code(self):
        log = R.Log(os.path.join(self.tmp.name, "x.log"))
        self.addCleanup(log.close)
        argv = [sys.executable, "-c", "import time; time.sleep(120)"]
        t0 = time.monotonic()
        with mock.patch.object(R.subprocess, "Popen", self.recording()), TP.failing(R), \
                mock.patch.object(R, "REAP_TIMEOUT", 0.2), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(R.Stop) as e:
                R.run_child(log, R.FakeSampler(0.0), argv, None, 0.1, 0, 0, "-", "busy")
        self.assertLess(time.monotonic() - t0, 90, "chờ sau khi dừng cây phải có giới hạn")
        self.assertEqual(e.exception.code, 6)
        self.assertIn("không thu hồi được", str(e.exception))
        self.assertIn("giả lập: dừng cây lỗi", str(e.exception), "lỗi của công cụ dừng không bị nuốt")

    def test_measure_with_an_unreapable_child_ends_failed_with_code_6(self):
        out = os.path.join(self.tmp.name, "out")
        argv = ["measure", "--fake", "--fake-counters", "--run", "P1", "--out", out, "--child-timeout", "5"]
        with unreapable(lambda a: "path-gpu" in a and "--first-round" in a), \
                mock.patch.object(R, "REAP_TIMEOUT", 0.2), \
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
            bad = ["nan", "NaN", "inf", "-inf", "infinity", "-1", "-0.5", "x", "86400.1", "1e300"] + (["0", "0.0", "-0"] if positive else [])
            for value in bad:
                with self.subTest(flag=flag, cmd=base[0], value=value):
                    with self.assertRaises(SystemExit) as e:
                        self.parse([*base, f"{flag}={value}"])
                    self.assertEqual(e.exception.code, 2)
            ok = ["0.5", "1800", "86400"] + ([] if positive else ["0"])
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

    def test_bound_is_only_for_path_modes(self):
        # Mục nhỏ 6 của Codex pathb9rtx-r8: giới hạn chỉ áp cho họ `path` (`path`, `path-gpu`); chế độ cũ giữ hành vi CLI
        # cũ: số vòng lớn không bị từ chối vì giới hạn. Mỗi ca dừng ở luật `--first-round` (không chạm GPU).
        for mode in ("overhead", "copy", "window", "gradient", "shadow", "viewports"):
            for rounds in ("1000001", str(2**64 - 1)):
                with self.subTest(mode=mode, rounds=rounds):
                    code, out = self.run_fr(mode, "--rounds", rounds, "--first-round", "0")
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
