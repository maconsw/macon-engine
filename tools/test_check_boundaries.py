import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import check_boundaries as cb


def pkg(name, deps=(), manifest="/x/crates/c/Cargo.toml"):
    return {"name": name, "dependencies": [{"name": d} for d in deps], "manifest_path": manifest}


class CrateDag(unittest.TestCase):
    def test_clean(self):
        self.assertEqual(cb.check_crate_dag({"packages": [pkg("macon-engine", ["wgpu", "winit"])]}), [])

    def test_engine_must_not_depend_on_ui(self):
        errs = cb.check_crate_dag({"packages": [pkg("macon-engine", ["macon-ui"])]})
        self.assertEqual(len(errs), 1)
        self.assertIn("macon-ui", errs[0])

    def test_engine_must_not_depend_on_inspector(self):
        self.assertEqual(len(cb.check_crate_dag({"packages": [pkg("macon-engine", ["macon-inspector"])]})), 1)

    def test_ui_crate_must_not_live_in_engine_repo(self):
        errs = cb.check_crate_dag({"packages": [pkg("macon-engine"), pkg("macon-ui", ["macon-engine"])]})
        self.assertEqual(len(errs), 2)  # crate lạ + phụ thuộc macon-*

    def test_non_macon_name_prefix_not_flagged(self):
        self.assertEqual(cb.check_crate_dag({"packages": [pkg("macon-engine", ["maconsw", "macon"])]}), [])


class OsApi(unittest.TestCase):
    def run_check(self, files):
        with tempfile.TemporaryDirectory() as d:
            src = Path(d)
            for rel, content in files.items():
                p = src / rel
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_text(content, encoding="utf-8")
            return cb.check_os_api(src)

    def test_clean(self):
        self.assertEqual(self.run_check({"lib.rs": "pub mod render;", "render.rs": "use crate::geometry::Rect;"}), [])

    def test_platform_may_use_os(self):
        self.assertEqual(self.run_check({"platform.rs": "use windows::Win32::Foundation::HWND;"}), [])
        self.assertEqual(self.run_check({"platform/win.rs": "use winit::platform::windows::WindowExtWindows;"}), [])
        self.assertEqual(self.run_check({"platform.rs": "use winit::raw_window_handle::HasWindowHandle; use raw_window_handle::X;"}), [])

    def test_other_module_must_not_use_os(self):
        for stmt in (
            "let _ = winapi::um::winuser::GetDC;",
            "use windows_sys::Win32::X;",
            "use objc2::rc::Id;",
            "use ndk::native_window::NativeWindow;",
            "use jni::JNIEnv;",
            "use web_sys::Window;",
        ):
            errs = self.run_check({"render.rs": stmt})
            self.assertEqual(len(errs), 1, stmt)
            self.assertIn("platform", errs[0])

    def test_raw_window_handle_outside_platform(self):
        self.assertEqual(len(self.run_check({"render.rs": "use winit::raw_window_handle::HasWindowHandle;"})), 1)
        self.assertEqual(len(self.run_check({"render.rs": "use raw_window_handle::HasWindowHandle;"})), 1)

    def test_winit_platform_extension_outside_platform(self):
        errs = self.run_check({"render.rs": "use winit::platform::windows::WindowExtWindows;"})
        self.assertGreaterEqual(len(errs), 1)

    def test_plain_winit_type_is_not_flagged(self):
        # Hiện render dùng kiểu `winit::window::Window` để tạo surface wgpu; đó là quyết định thiết kế ngoài phạm vi script.
        self.assertEqual(self.run_check({"render.rs": "use winit::window::Window;"}), [])

    def test_nested_module_and_line_number(self):
        errs = self.run_check({"text/shape.rs": "fn a() {}\n\nuse objc2::rc::Id;"})
        self.assertIn(":3:", errs[0])

    def test_module_named_like_platform_prefix_not_exempt(self):
        self.assertEqual(len(self.run_check({"platform_extra.rs": "use windows::X;"})), 1)

    def test_comment_is_ignored(self):
        self.assertEqual(self.run_check({"render.rs": "// khong dung windows::X o day"}), [])

    def test_similar_identifier_not_flagged(self):
        self.assertEqual(self.run_check({"render.rs": "use crate::windows_layout::X; let jnix::y = 1;"}), [])

    def test_missing_dir(self):
        self.assertEqual(len(cb.check_os_api("khong-ton-tai")), 1)


class EndToEnd(unittest.TestCase):
    """Chạy script thật trên workspace giả (không cần mạng)."""

    def make(self, d, src_files, extra_dep=""):
        d = Path(d)
        (d / "crates/macon-engine/src").mkdir(parents=True)
        (d / "Cargo.toml").write_text('[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n', encoding="utf-8")
        (d / "crates/macon-engine/Cargo.toml").write_text(
            f'[package]\nname = "macon-engine"\nversion = "0.0.1"\nedition = "2024"\n[dependencies]\n{extra_dep}\n', encoding="utf-8"
        )
        for rel, content in src_files.items():
            p = d / "crates/macon-engine/src" / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(content, encoding="utf-8")

    def run_script(self, d):
        script = Path(cb.__file__).resolve()
        return subprocess.run([sys.executable, str(script), "--root", str(d)], capture_output=True, text=True, encoding="utf-8")

    def test_clean_exit_0(self):
        with tempfile.TemporaryDirectory() as d:
            self.make(d, {"lib.rs": "pub mod platform;", "platform.rs": "use windows::X;"})
            r = self.run_script(d)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_violation_exit_1(self):
        with tempfile.TemporaryDirectory() as d:
            self.make(d, {"lib.rs": "pub mod render;", "render.rs": "use windows::X;"})
            r = self.run_script(d)
            self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
            self.assertIn("render.rs:1", r.stdout)

    def test_engine_depends_on_ui_exit_1(self):
        with tempfile.TemporaryDirectory() as d:
            self.make(d, {"lib.rs": ""}, 'macon-ui = { git = "https://github.com/maconsw/macon-ui", rev = "0000000" }')
            r = self.run_script(d)
            self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
            self.assertIn("macon-ui", r.stdout)

    def test_wrong_root_exit_2(self):
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "Cargo.toml").write_text('[workspace]\nmembers = []\n', encoding="utf-8")
            self.assertEqual(self.run_script(d).returncode, 2)

    def test_broken_manifest_exit_2(self):
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "Cargo.toml").write_text("not toml [", encoding="utf-8")
            self.assertEqual(self.run_script(d).returncode, 2)


if __name__ == "__main__":
    unittest.main()
