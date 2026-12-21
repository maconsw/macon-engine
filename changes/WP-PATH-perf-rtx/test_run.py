"""Test của run.py (driver đo GPU thật WP-PATH b9, issue #177): lịch, dòng lệnh, từ chối adapter, không đụng khoá,
không ghi đè, chế độ giả chạy trọn quy trình. Không cần GPU (chạy được trên home1).

Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import ast
import os
import re
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kitlib as K  # noqa: E402
import run as R  # noqa: E402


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
    p = subprocess.run([sys.executable, os.path.join(HERE, "run.py"), *args], capture_output=True, text=True,
                       encoding="utf-8", timeout=600, cwd=cwd, env=None if env is None else {**os.environ, **env})
    return p.returncode, p.stdout + p.stderr


def config_line(**over):
    name = over.pop("name", "NVIDIA GeForce RTX 5060")
    f = {"mode": "path-gpu", "msaa": "Off", "adapter": K.enc(name), "info_name": K.enc(over.pop("info", name)),
         "backend": "Vulkan", "device_type": "DiscreteGpu", "vendor": "4318", "device": "1", "driver": "NVIDIA",
         "driver_info": "1", "timestamps": "1", "software_flag": "0"}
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
            "llvmpipe": config_line(name="llvmpipe (LLVM 15.0.7, 256 bits)"),
            "warp": config_line(name="Microsoft Basic Render Driver"),
            "lavapipe": config_line(name="lavapipe"),
            "software_flag": config_line(software_flag="1"),
            "cpu": config_line(device_type="Cpu"),
            "integrated": config_line(device_type="IntegratedGpu"),
            "mismatch": config_line(info="NVIDIA GeForce RTX 4090"),
            "expect": config_line(name="NVIDIA GeForce RTX 4090"),
            "timestamps": config_line(timestamps="0"),
            "missing": b"PATHG done\n",
        }
        for label, out in cases.items():
            with self.subTest(label):
                self.assertIsNotNone(R.adapter_refusal(out, "RTX 5060"))


class SourceRulesTest(unittest.TestCase):
    def read(self, name):
        with open(os.path.join(HERE, name), encoding="utf-8") as f:
            return f.read()

    def test_driver_never_takes_or_removes_the_lock(self):
        src = self.read("run.py")
        self.assertNotRegex(src, r"os\.(remove|unlink|rename|replace)\(")
        self.assertNotRegex(src, r"open\(args\.lock_file, *[\"'][wax]")
        self.assertNotIn("shutil", src)
        self.assertIn('open(args.lock_file, encoding="utf-8", errors="replace")', src)

    def test_no_linux_only_tools(self):
        # Chỉ xét mã (tên, thuộc tính, chuỗi không phải docstring); docstring và comment được nhắc tới các công cụ này
        # để nói rằng driver KHÔNG dùng chúng.
        for name in ("run.py", "kitlib.py", "fake_frame_report.py"):
            src = code_words(self.read(name))
            for word in ("taskset", "/proc/", "LP_NUM_THREADS"):
                self.assertNotIn(word, src, f"{name}: {word}")
        self.assertIn("GetSystemTimes", code_words(self.read("run.py")))

    def test_log_is_opened_exclusive(self):
        self.assertIn('open(path, "xb")', self.read("run.py"))


class DriverTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.out = os.path.join(self.tmp.name, "out")

    def log(self, name):
        with open(os.path.join(self.out, name), encoding="utf-8") as f:
            return f.read()

    @unittest.skipIf(sys.platform == "win32", "ngoài Windows: đo thật phải bị từ chối")
    def test_real_run_needs_windows(self):
        code, out = driver("measure", "--run", "P1", "--out", self.out, "--lock-file", __file__)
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
        self.assertTrue(text.endswith("RTX_END status=ok\n"))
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
        self.assertTrue(text.endswith("RTX_END status=refused\n"))

    def test_integrated_gpu_is_refused(self):
        code, out = driver("measure", "--fake", "--run", "P1", "--out", self.out, "--fake-device-type",
                           "IntegratedGpu")
        self.assertEqual(code, 3, out)

    def test_gauge_seconds_are_registered(self):
        code, out = driver("gauge", "--out", self.out, "--seconds", "1")
        self.assertEqual(code, 2, out)
        self.assertIn("--seconds chỉ đổi được ở --fake", out)


if __name__ == "__main__":
    unittest.main()
