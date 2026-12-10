"""Test cho tools/generate_codemap.py (cây giả trong thư mục tạm; không cần cargo)."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import generate_codemap as gc  # noqa: E402

SCRIPT = Path(gc.__file__).resolve()
SRC = "crates/macon-engine/src"
TESTS = "crates/macon-engine/tests"

BASE = {
    f"{SRC}/lib.rs": "//! Crate giả.\n\npub mod api;\nmod core;\npub use core::Hidden;\npub use error::Error;\npub mod error;\n",
    f"{SRC}/api.rs": "//! API công khai.\n//!\n//! Đoạn hai không vào CODEMAP.\n\nuse crate::core::Engine;\nuse crate::Error;\n\npub struct Api;\npub fn run() {}\npub(crate) fn inner() {}\n",
    f"{SRC}/core.rs": "//! Lõi nội bộ.\n\npub struct Hidden;\npub(crate) struct Engine;\npub(crate) const LIMIT: u32 = 1;\n#[cfg(test)]\nmod tests {\n    use crate::api::Api;\n    #[test]\n    fn t() {}\n}\n",
    f"{SRC}/error.rs": "//! Lỗi.\n\npub enum Error {}\n",
}


def make(root, files):
    root = Path(root)
    for rel, text in files.items():
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8", newline="")
    return root


def section(text, name):
    """Nội dung mục `## name` (đến mục kế)."""
    return gc._sections(text)[name]


class Render(unittest.TestCase):
    def render(self, files):
        with tempfile.TemporaryDirectory() as d:
            return gc.render(make(d, {**BASE, **files})), d

    def test_responsibility_is_first_doc_paragraph_only(self):
        out, _ = self.render({})
        sec = section(out, "api")
        self.assertIn("- Trách nhiệm: API công khai.\n", sec)
        self.assertNotIn("Đoạn hai", out)

    def test_missing_module_doc_is_marked_and_listed(self):
        out, _ = self.render({f"{SRC}/nodoc.rs": "pub struct X;\n", f"{SRC}/lib.rs": BASE[f"{SRC}/lib.rs"] + "mod nodoc;\n"})
        self.assertIn(f"- Trách nhiệm: {gc.NO_DOC}", section(out, "nodoc"))
        self.assertIn("- `src/nodoc.rs`", section(out, "Thiếu tài liệu module"))
        self.assertNotIn("src/api.rs", section(out, "Thiếu tài liệu module"))

    def test_all_documented_says_none_missing(self):
        out, _ = self.render({})
        self.assertIn("Không có", section(out, "Thiếu tài liệu module"))

    def test_description_is_never_invented_from_code(self):
        out, _ = self.render({f"{SRC}/nodoc.rs": "// chú thích thường, không phải //!\npub struct X;\n"})
        self.assertNotIn("chú thích thường", out)

    def test_visibility_from_lib_rs(self):
        out, _ = self.render({})
        self.assertIn("- Hiển thị: `pub mod`", section(out, "api"))
        self.assertIn("- Hiển thị: `mod` (nội bộ)", section(out, "core"))

    def test_module_not_declared_in_lib_rs_is_flagged(self):
        out, _ = self.render({f"{SRC}/stray.rs": "//! Lạc.\n"})
        self.assertIn("không khai báo ở lib.rs", section(out, "stray"))

    def test_public_items_for_pub_module_exclude_pub_crate(self):
        sec = section(self.render({})[0], "api")
        self.assertIn("struct `Api`", sec)
        self.assertIn("fn `run`", sec)
        self.assertNotIn("inner", sec)

    def test_internal_module_lists_pub_crate_too(self):
        sec = section(self.render({})[0], "core")
        self.assertIn("struct `Engine`, `Hidden`", sec)
        self.assertIn("const `LIMIT`", sec)

    def test_reexports_at_crate_root(self):
        out, _ = self.render({})
        self.assertIn("- Re-export ở lib.rs: `Hidden`", section(out, "core"))
        self.assertIn("- Re-export ở lib.rs: `Error`", section(out, "error"))

    def test_dependencies_follow_crate_paths_and_ignore_non_modules(self):
        out, _ = self.render({})
        sec = section(out, "api")
        self.assertIn("- Phụ thuộc: `core`", sec)  # `crate::Error` là tên re-export, không phải module → không có cạnh
        self.assertNotIn("`Error`,", sec)
        self.assertIn("- Được dùng bởi: `api`", section(out, "core"))
        self.assertIn("- Được dùng bởi: (không module nào trong crate)", section(out, "api"))

    def test_cfg_test_module_dependencies_are_ignored(self):
        # core.rs có `use crate::api::Api` chỉ trong #[cfg(test)] mod: không được tạo cạnh core -> api
        out, _ = self.render({})
        self.assertIn("- Phụ thuộc: (không module nào trong crate)", section(out, "core"))

    def test_unit_test_count_includes_cfg_test_module(self):
        self.assertIn("(`#[test]`): 1", section(self.render({})[0], "core"))

    def test_directory_module_lists_files_and_sub_docs(self):
        files = {
            f"{SRC}/lib.rs": BASE[f"{SRC}/lib.rs"] + "pub mod big;\n",
            f"{SRC}/big/mod.rs": "//! Module lớn.\n\nmod part;\npub use part::P;\npub struct Root;\n",
            f"{SRC}/big/part.rs": "//! Phần con.\n\npub struct P;\n",
            f"{SRC}/big/bare.rs": "pub struct B;\n",
            f"{SRC}/big/tests.rs": "use super::*;\n#[test]\nfn t() {}\n#[test]\nfn u() {}\n",
        }
        out, _ = self.render(files)
        sec = section(out, "big")
        self.assertIn("`src/big/part.rs`: Phần con.", sec)
        self.assertIn(f"`src/big/bare.rs`: {gc.NO_DOC}", sec)
        self.assertIn("`src/big/tests.rs`: (test đơn vị)", sec)
        self.assertIn("- `pub use` ở tệp gốc: `P`", sec)
        self.assertIn("(`#[test]`): 2", sec)
        missing = section(out, "Thiếu tài liệu module")
        self.assertIn("src/big/bare.rs", missing)
        self.assertNotIn("tests.rs", missing)  # tests.rs là test, không đòi `//!`

    def test_target_and_other_crates_are_not_indexed(self):
        files = {
            "target/debug/build/gen.rs": "//! DAU_VET_TARGET\npub struct Leak;\n",
            "crates/other/src/lib.rs": "//! DAU_VET_CRATE_KHAC\npub struct Leak2;\n",
            f"{SRC}/target/inner.rs": "",  # thư mục tên `target` bên trong src không phải module (không có mod.rs)
        }
        out, _ = self.render(files)
        self.assertNotIn("DAU_VET", out)
        self.assertNotIn("Leak", out)

    def test_other_directories_without_mod_rs_are_not_modules(self):
        out, _ = self.render({f"{SRC}/assets/readme.txt": "x", f"{SRC}/shaders/a.rs": "//! x\n"})
        self.assertNotIn("## assets", out)
        self.assertNotIn("## shaders", out)


class TestMapping(unittest.TestCase):
    def render(self, tests):
        with tempfile.TemporaryDirectory() as d:
            files = dict(BASE)
            files[f"{SRC}/lib.rs"] += "pub mod text;\npub mod text_index;\n"
            files[f"{SRC}/text.rs"] = "//! Chữ.\n"
            files[f"{SRC}/text_index.rs"] = "//! Chỉ số.\n"
            files.update({f"{TESTS}/{k}": v for k, v in tests.items()})
            return gc.render(make(d, files))

    def test_match_by_name_prefers_longest_module(self):
        out = self.render({"text_index.rs": "#[test]\nfn a() {}\n", "text_caret.rs": "#[test]\nfn b() {}\n#[test]\nfn c() {}\n"})
        self.assertIn("`text_index.rs` (theo tên; 1 test)", section(out, "text_index"))
        self.assertNotIn("text_index.rs", section(out, "text"))
        self.assertIn("`text_caret.rs` (theo tên; 2 test)", section(out, "text"))

    def test_prefix_without_underscore_boundary_does_not_match(self):
        out = self.render({"textual.rs": "#[test]\nfn a() {}\n"})
        self.assertIn("`textual.rs` (1 test)", section(out, "Test tích hợp không ghép được với module nào"))

    def test_match_by_import_direct_and_grouped_and_reexport(self):
        tests = {
            "uses.rs": "use macon_engine::api::Api;\nuse macon_engine::{core::X, text::T, Error};\n#[test]\nfn a() {}\n",
            "inline.rs": "fn f() { macon_engine::text_index::go(); }\n#[test]\nfn a() {}\n",
        }
        out = self.render(tests)
        self.assertIn("`uses.rs` (theo import; 1 test)", section(out, "api"))
        self.assertIn("`uses.rs` (theo import; 1 test)", section(out, "core"))
        self.assertIn("`uses.rs` (theo import; 1 test)", section(out, "text"))
        self.assertIn("`uses.rs` (theo import; 1 test)", section(out, "error"))  # Error: tên re-export ở lib.rs
        self.assertIn("`inline.rs` (theo import; 1 test)", section(out, "text_index"))
        self.assertNotIn("inline.rs", section(out, "api"))

    def test_import_in_comment_is_ignored(self):
        out = self.render({"c.rs": "// use macon_engine::api::Api;\n#[test]\nfn a() {}\n"})
        self.assertNotIn("c.rs", section(out, "api"))

    def test_name_match_wins_and_is_not_listed_twice(self):
        out = self.render({"text.rs": "use macon_engine::text::T;\n#[test]\nfn a() {}\n"})
        sec = section(out, "text")
        self.assertEqual(sec.count("`text.rs`"), 1, sec)
        self.assertIn("(theo tên", sec)

    def test_unmatched_test_file_is_listed_not_dropped(self):
        out = self.render({"lonely.rs": "#[test]\nfn a() {}\n#[test]\nfn b() {}\n"})
        self.assertIn("- `lonely.rs` (2 test)", section(out, "Test tích hợp không ghép được với module nào"))

    def test_helper_directories_under_tests_are_not_test_files(self):
        out = self.render({"common/mod.rs": "#[test]\nfn x() {}\n", "fonts/x.rs": ""})
        self.assertNotIn("common", out)

    def test_module_without_tests_says_so(self):
        out = self.render({})
        self.assertIn("(không có tệp ghép theo tên hay import)", section(out, "api"))


class Determinism(unittest.TestCase):
    def test_same_tree_same_output_and_no_machine_paths(self):
        with tempfile.TemporaryDirectory() as d1, tempfile.TemporaryDirectory() as d2:
            a = gc.render(make(d1, BASE))
            b = gc.render(make(d2, BASE))
            self.assertEqual(a, b)
            self.assertNotIn(d1, a)
            self.assertNotIn(d1.replace("\\", "/"), a)
            self.assertNotIn("\r", a)

    def test_file_creation_order_does_not_matter(self):
        with tempfile.TemporaryDirectory() as d1, tempfile.TemporaryDirectory() as d2:
            a = gc.render(make(d1, BASE))
            b = gc.render(make(d2, dict(reversed(list(BASE.items())))))
            self.assertEqual(a, b)

    def test_crlf_sources_give_same_output_as_lf(self):
        with tempfile.TemporaryDirectory() as d1, tempfile.TemporaryDirectory() as d2:
            a = gc.render(make(d1, BASE))
            b = gc.render(make(d2, {k: v.replace("\n", "\r\n") for k, v in BASE.items()}))
            self.assertEqual(a, b)

    def test_no_timestamp_or_year_in_output(self):
        with tempfile.TemporaryDirectory() as d:
            out = gc.render(make(d, BASE))
            self.assertNotRegex(out, r"20\d\d-\d\d-\d\d")


class CheckMode(unittest.TestCase):
    def run_cli(self, root, *args):
        r = subprocess.run([sys.executable, str(SCRIPT), "--root", str(root), *args], capture_output=True, text=True, encoding="utf-8")
        return r.returncode, r.stdout + r.stderr

    def test_write_then_check_passes_and_file_is_lf(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.assertEqual(self.run_cli(d)[0], 0)
            out = Path(d) / "docs/CODEMAP.md"
            self.assertTrue(out.is_file())
            self.assertNotIn(b"\r", out.read_bytes())
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 0, text)

    def test_check_does_not_write(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            out = Path(d) / "docs/CODEMAP.md"
            out.write_text("# tay sửa\n", encoding="utf-8")
            self.assertEqual(self.run_cli(d, "--check")[0], 1)
            self.assertEqual(out.read_text(encoding="utf-8"), "# tay sửa\n")

    def test_new_module_without_regeneration_is_drift_and_named(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            make(d, {f"{SRC}/newmod.rs": "//! Mới.\n", f"{SRC}/lib.rs": BASE[f"{SRC}/lib.rs"] + "pub mod newmod;\n"})
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 1, text)
            self.assertIn("newmod", text)
            self.assertIn("mục mới trong mã", text)
            self.assertIn("python tools/generate_codemap.py", text)
            self.assertEqual(self.run_cli(d)[0], 0)  # sinh lại
            self.assertEqual(self.run_cli(d, "--check")[0], 0)

    def test_removed_module_is_drift(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            (Path(d) / SRC / "error.rs").unlink()
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 1, text)
            self.assertIn("không còn trong mã", text)
            self.assertIn("error", text)

    def test_changed_doc_or_api_is_drift_in_that_module(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            make(d, {f"{SRC}/api.rs": BASE[f"{SRC}/api.rs"] + "pub fn extra() {}\n"})
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 1, text)
            self.assertIn("mục lệch: api", text)
            self.assertNotIn("mục lệch: core", text)

    def test_new_dependency_edge_is_drift(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            make(d, {f"{SRC}/error.rs": BASE[f"{SRC}/error.rs"] + "use crate::api::Api;\n"})
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 1, text)
            self.assertIn("mục lệch: error", text)

    def test_crlf_checkout_of_committed_file_still_matches(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            out = Path(d) / "docs/CODEMAP.md"
            out.write_bytes(out.read_bytes().replace(b"\n", b"\r\n"))
            self.assertEqual(self.run_cli(d, "--check")[0], 0)

    def test_check_without_committed_file_is_error_2(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 2, text)

    def test_wrong_root_is_error_2_with_message(self):
        with tempfile.TemporaryDirectory() as d:
            code, text = self.run_cli(d)
            self.assertEqual(code, 2, text)
            self.assertIn("lib.rs", text)

    def test_long_diff_is_truncated(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            files = {f"{SRC}/m{i:03}.rs": "//! x\n" for i in range(80)}
            files[f"{SRC}/lib.rs"] = BASE[f"{SRC}/lib.rs"] + "".join(f"mod m{i:03};\n" for i in range(80))
            make(d, files)
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 1)
            self.assertIn("còn", text.split("\n")[-4] + text.split("\n")[-3] + text.split("\n")[-2])
            self.assertLess(len(text.split("\n")), 80 + 70 + 10)


class RealTree(unittest.TestCase):
    def test_committed_codemap_matches_the_real_tree(self):
        repo = Path(gc.__file__).resolve().parent.parent
        committed = repo / "docs/CODEMAP.md"
        self.assertTrue(committed.is_file(), "thiếu docs/CODEMAP.md: chạy python tools/generate_codemap.py")
        report = gc.drift_report(gc._read(committed), gc.render(repo))
        self.assertEqual(report, "", report)


class UseParsing(unittest.TestCase):
    def test_split_use_handles_groups_alias_and_glob(self):
        self.assertEqual(gc._split_use("a::{B as C, d::{E, F}, *}"), ["a::C", "a::d::E", "a::d::F", "a::*"])
        self.assertEqual(gc._split_use("x::Y as Z"), ["x::Z"])
        self.assertEqual(gc._split_use("m::{\n    A,\n    B,\n}"), ["m::A", "m::B"])

    def test_doc_block_stops_at_code_and_skips_inner_attributes(self):
        self.assertEqual(gc.doc_block("#![forbid(unsafe_code)]\n//! Một\n//!\n//! Hai\nuse x;\n//! không tính\n"), ["Một", "", "Hai"])
        self.assertEqual(gc.doc_block("use x;\n//! muộn\n"), [])


if __name__ == "__main__":
    unittest.main()
