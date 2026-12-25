"""Test cho tools/generate_codemap.py (cây giả trong thư mục tạm; không cần cargo)."""
import contextlib
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import generate_codemap as gc  # noqa: E402
import test_rust_scan as trs  # noqa: E402  (bộ sinh crate ngẫu nhiên của mô hình tham chiếu)

SCRIPT = Path(gc.__file__).resolve()
CLI_TIMEOUT = 60  # giây cho mỗi lần chạy script thật
REPO = SCRIPT.parent.parent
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


def model_of(files):
    with tempfile.TemporaryDirectory() as d:
        return gc.build_model(make(d, files))


def module(model, name):
    return next(m for m in model["modules"] if m["name"] == name)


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

    def test_all_documented_says_none_missing_and_states_the_exceptions(self):
        # hồi quy Codex codemap-r1: không khẳng định "mọi tệp đều có //!" khi `tests.rs` được miễn
        out, _ = self.render({})
        sec = section(out, "Thiếu tài liệu module")
        self.assertIn("Không thiếu `//!` trong các tệp được kiểm.", sec)
        self.assertIn("`tests.rs`", sec)
        self.assertNotIn("mọi module và tệp con đều có", out)

    def test_inline_module_in_lib_rs_is_listed_from_its_block(self):
        lib = BASE[f"{SRC}/lib.rs"] + "pub mod inl {\n    //! Nội tuyến.\n    pub struct S;\n    impl S {\n        pub fn go(&self) {}\n    }\n    #[test]\n    fn t() {}\n}\n"
        with tempfile.TemporaryDirectory() as d:
            md, js = gc.render_all(make(d, {**BASE, f"{SRC}/lib.rs": lib}))
        inl = module(json.loads(js), "inl")
        self.assertEqual((inl["root"], inl["doc"], inl["visibility"]), ("src/lib.rs", "Nội tuyến.", "pub"))
        self.assertEqual([(a["kind"], a["name"]) for a in inl["api"]], [("struct", "S")])
        self.assertEqual([m["name"] for im in inl["methods"] for m in im["methods"]], ["go"])
        self.assertEqual(inl["tests"]["unit"], 1)
        self.assertIn("- Trách nhiệm: Nội tuyến.", section(md, "inl"))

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

    def test_public_items_for_pub_module_exclude_pub_crate_and_carry_lines(self):
        sec = section(self.render({})[0], "api")
        self.assertIn("- API (mục `pub` cấp tệp gốc `src/api.rs`):", sec)
        self.assertIn("  - struct: `Api` [L8](../crates/macon-engine/src/api.rs#L8)\n", sec)
        self.assertIn("  - fn: `run` [L9](../crates/macon-engine/src/api.rs#L9)\n", sec)
        self.assertNotIn("inner", sec)

    def test_internal_module_lists_pub_crate_too(self):
        sec = section(self.render({})[0], "core")
        self.assertIn("  - struct: `Engine` [L4](../crates/macon-engine/src/core.rs#L4), `Hidden` [L3](../crates/macon-engine/src/core.rs#L3)\n", sec)
        self.assertIn("  - const: `LIMIT` [L5](../crates/macon-engine/src/core.rs#L5)\n", sec)

    def test_reexports_at_crate_root(self):
        out, _ = self.render({})
        self.assertIn("- Re-export ở lib.rs: `Hidden`", section(out, "core"))
        self.assertIn("- Re-export ở lib.rs: `Error`", section(out, "error"))

    def test_dependencies_follow_crate_paths_and_crate_root_reexports(self):
        out, _ = self.render({})
        # `crate::core::Engine` -> core; `crate::Error` là tên re-export ở lib.rs của module `error` -> error
        self.assertIn("- Phụ thuộc: `core`, `error`\n", section(out, "api"))
        self.assertIn("- Được dùng bởi: `api`", section(out, "core"))
        self.assertIn("- Được dùng bởi: `api`", section(out, "error"))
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
            f"{SRC}/big/mod.rs": "//! Module lớn.\n\nmod bare;\nmod part;\n#[cfg(test)]\nmod tests;\npub use part::P;\npub struct Root;\n",
            f"{SRC}/big/part.rs": "//! Phần con.\n\npub struct P;\n",
            f"{SRC}/big/bare.rs": "pub struct B;\n",
            f"{SRC}/big/tests.rs": "use super::*;\n#[test]\nfn t() {}\n#[test]\nfn u() {}\n",
        }
        out, _ = self.render(files)
        sec = section(out, "big")
        self.assertIn("`src/big/mod.rs`: (gốc module, mô tả ở trên)", sec)
        self.assertIn("`src/big/part.rs`: Phần con.", sec)
        self.assertIn(f"`src/big/bare.rs`: {gc.NO_DOC}", sec)
        self.assertIn("`src/big/tests.rs` (test-only): (test đơn vị)", sec)
        self.assertIn("  - `pub use`: `P` [L7](../crates/macon-engine/src/big/mod.rs#L7)\n", sec)
        self.assertIn("  - struct: `Root` [L8](../crates/macon-engine/src/big/mod.rs#L8)\n", sec)
        self.assertIn("(`#[test]`): 2", sec)
        missing = section(out, "Thiếu tài liệu module")
        self.assertIn("src/big/bare.rs", missing)
        self.assertNotIn("src/big/tests.rs", missing)  # tests.rs là test, không đòi `//!`

    def test_undeclared_file_under_module_directory_is_listed_and_marked(self):
        files = {f"{SRC}/lib.rs": BASE[f"{SRC}/lib.rs"] + "mod big;\n", f"{SRC}/big.rs": "//! Lớn.\n", f"{SRC}/big/orphan.rs": "//! Mồ côi.\n"}
        sec = section(self.render(files)[0], "big")
        self.assertIn("`src/big/orphan.rs` (không có khai báo `mod` dẫn tới): Mồ côi.", sec)

    def test_file_module_with_sibling_directory_includes_its_files_and_tests(self):
        # kiểu `foo.rs` + `foo/` KHÔNG có `foo/mod.rs` (như `damage`): tệp dưới `foo/` thuộc `foo`, được khai báo
        # từ `foo.rs` (không rơi về nhánh "không khai báo"), và test-only theo `#[cfg(test)] mod`
        files = {
            f"{SRC}/lib.rs": BASE[f"{SRC}/lib.rs"] + "mod dmg;\n",
            f"{SRC}/dmg.rs": "//! Damage giả.\n\npub(crate) mod merge;\n#[cfg(test)]\npub(crate) mod model;\n#[cfg(test)]\nmod tests;\n",
            f"{SRC}/dmg/merge.rs": "//! Gộp.\n\n#[cfg(test)]\nmod tests;\n",
            f"{SRC}/dmg/merge/tests.rs": "#[test]\nfn a() {}\n#[test]\nfn b() {}\n",
            f"{SRC}/dmg/model.rs": "//! Mô hình (chỉ test).\nuse crate::api::Api;\n",
            f"{SRC}/dmg/tests.rs": "#[test]\nfn c() {}\n",
        }
        sec = section(self.render(files)[0], "dmg")
        self.assertIn("  - `src/dmg/merge.rs`: Gộp.\n", sec)
        self.assertIn("  - `src/dmg/merge/tests.rs` (test-only): (test đơn vị)\n", sec)
        self.assertIn("  - `src/dmg/model.rs` (test-only): Mô hình (chỉ test).\n", sec)
        self.assertIn("  - `src/dmg/tests.rs` (test-only): (test đơn vị)\n", sec)
        self.assertNotIn("không có khai báo", sec)
        self.assertIn("(`#[test]`): 3", sec)
        self.assertIn("- Phụ thuộc: (không module nào trong crate)", sec)  # model.rs là test-only

    def test_three_module_layouts_side_by_side(self):
        # `a.rs` đơn; `b/mod.rs` + `b/x.rs`; `c.rs` + `c/y.rs` + `c/y/z.rs` (lẫn kiểu: `c/y` là `y.rs` + thư mục `y/`)
        files = {
            f"{SRC}/lib.rs": "//! Crate.\nmod a;\nmod b;\nmod c;\n",
            f"{SRC}/a.rs": "//! A.\n#[test]\nfn t() {}\n",
            f"{SRC}/b/mod.rs": "//! B.\nmod x;\n",
            f"{SRC}/b/x.rs": "//! X.\n#[test]\nfn t() {}\n#[test]\nfn u() {}\n",
            f"{SRC}/c.rs": "//! C.\nmod y;\n",
            f"{SRC}/c/y.rs": "//! Y.\nmod z;\n",
            f"{SRC}/c/y/z.rs": "//! Z.\n#[test]\nfn t() {}\n#[test]\nfn u() {}\n#[test]\nfn v() {}\n",
        }
        with tempfile.TemporaryDirectory() as d:
            out = gc.render(make(d, files))
        self.assertIn("(`#[test]`): 1", section(out, "a"))
        self.assertIn("(`#[test]`): 2", section(out, "b"))
        self.assertIn("(`#[test]`): 3", section(out, "c"))
        self.assertIn("`src/c/y/z.rs`: Z.", section(out, "c"))
        self.assertNotIn("không có khai báo", out)
        self.assertNotIn("## y", out)

    def test_path_attribute_file_is_listed_under_declaring_module(self):
        files = {
            f"{SRC}/lib.rs": BASE[f"{SRC}/lib.rs"] + "mod t;\n",
            f"{SRC}/t.rs": '//! T.\n#[cfg(test)]\n#[path = "../examples/w.rs"]\nmod w;\n',
            "crates/macon-engine/examples/w.rs": "//! Tải dùng chung.\n#[test]\nfn x() {}\n",
        }
        sec = section(self.render(files)[0], "t")
        self.assertIn("`examples/w.rs` (test-only): Tải dùng chung.", sec)
        self.assertIn("(`#[test]`): 1", sec)

    def test_modules_sharing_one_root_file_render_in_markdown_and_json(self):
        # hồi quy Codex codemap-r2: hai `#[path = "shared.rs"] mod a;`/`mod b;` cấp cao cùng tệp gốc, và module
        # `fixture` test-only của r1 có tệp gốc là tệp production của `runtime`: mỗi module có mục tệp gốc, nhãn theo ngữ cảnh
        files = {
            f"{SRC}/lib.rs": (
                '//! C.\n#[path = "shared.rs"]\npub mod a;\n#[cfg(test)]\n#[path = "shared.rs"]\nmod b;\n'
                '#[cfg(test)]\n#[path = "runtime/worker.rs"]\nmod fixture;\nmod runtime;\n'
            ),
            f"{SRC}/shared.rs": "//! Dùng chung.\npub struct S;\nimpl S {\n    pub fn go(&self) {}\n}\n",
            f"{SRC}/runtime/mod.rs": "//! R.\nmod worker;\n",
            f"{SRC}/runtime/worker.rs": "//! W.\n",
        }
        with tempfile.TemporaryDirectory() as d:
            md, js = gc.render_all(make(d, files))
        data = {m["name"]: m for m in json.loads(js)["modules"]}
        self.assertEqual(data["a"]["root"], data["b"]["root"])
        self.assertEqual(data["a"]["files"], [{"path": "src/shared.rs", "class": "production", "doc": "Dùng chung.", "doc_items": [], "declared": True}])
        self.assertEqual([(f["path"], f["class"]) for f in data["b"]["files"]], [("src/shared.rs", "test-only")])
        self.assertEqual([m["type"] for m in data["a"]["methods"]], ["S"])
        self.assertEqual(data["b"]["methods"], [])
        self.assertEqual([(f["path"], f["class"]) for f in data["fixture"]["files"]], [("src/runtime/worker.rs", "test-only")])
        self.assertIn(("src/runtime/worker.rs", "production"), [(f["path"], f["class"]) for f in data["runtime"]["files"]])
        self.assertIn("- Tệp: `src/shared.rs`\n", section(md, "a"))
        self.assertIn("- Tệp: `src/shared.rs` (test-only)\n", section(md, "b"))
        self.assertIn("- Tệp: `src/runtime/worker.rs` (test-only)\n", section(md, "fixture"))

    def test_every_generated_tree_renders_with_a_root_entry_per_module(self):
        # cây ngẫu nhiên của mô hình tham chiếu (tệp dùng chung, module song song, mod nội tuyến ở lib.rs)
        for seed in range(60):
            gen = trs.ScopeGen(seed)
            with tempfile.TemporaryDirectory() as d:
                md, js = gc.render_all(make(d, {f"{SRC}/{rel}": text for rel, text in gen.files.items()}))
            for mod in json.loads(js)["modules"]:
                self.assertIn(mod["root"], [f["path"] for f in mod["files"]], (seed, mod["name"]))
                self.assertIn(f"## {mod['name']}\n", md)

    def test_target_and_other_crates_are_not_indexed(self):
        files = {
            "target/debug/build/gen.rs": "//! DAU_VET_TARGET\npub struct Leak;\n",
            "crates/other/src/lib.rs": "//! DAU_VET_CRATE_KHAC\npub struct Leak2;\n",
            f"{SRC}/target/inner.rs": "",  # thư mục tên `target` bên trong src không phải module (không có tệp gốc)
        }
        out, _ = self.render(files)
        self.assertNotIn("DAU_VET", out)
        self.assertNotIn("Leak", out)

    def test_other_directories_without_mod_rs_are_not_modules(self):
        out, _ = self.render({f"{SRC}/assets/readme.txt": "x", f"{SRC}/shaders/a.rs": "//! x\n"})
        self.assertNotIn("## assets", out)
        self.assertNotIn("## shaders", out)


class MethodsAndClasses(unittest.TestCase):
    FILES = {
        f"{SRC}/lib.rs": "//! Crate.\npub mod api;\nmod core;\n",
        f"{SRC}/api.rs": (
            "//! API.\n"
            "pub struct S;\n"                                     # 2
            "impl S {\n"                                          # 3
            "    pub fn open() -> Self { S }\n"                   # 4
            "    pub(crate) fn inner(&self) {}\n"                 # 5
            "    fn private(&self) {}\n"                          # 6
            "    #[cfg(test)]\n"                                  # 7
            "    pub fn probe(&self) {}\n"                        # 8
            "}\n"                                                 # 9
            "impl Drop for S {\n"                                 # 10
            "    fn drop(&mut self) {}\n"                         # 11
            "}\n"                                                 # 12
            "#[doc(hidden)]\n"                                    # 13
            "pub fn hidden() {}\n"                                # 14
            "#[cfg(test)]\n"                                      # 15
            "pub fn test_helper() {}\n"                           # 16
        ),
        f"{SRC}/core.rs": "//! Lõi.\npub(crate) struct C;\nimpl C {\n    pub(crate) fn go(&self) {}\n    fn hide(&self) {}\n}\n",
    }

    def test_inherent_and_trait_impls_are_separate_with_file_and_line(self):
        api = module(model_of(self.FILES), "api")
        inh = [m for m in api["methods"] if m["impl"] == "inherent"]
        tr = [m for m in api["methods"] if m["impl"] == "trait"]
        self.assertEqual([(m["type"], m["path"], m["line"]) for m in inh], [("S", "src/api.rs", 3)])
        self.assertEqual([(m["name"], m["line"], m["class"]) for m in inh[0]["methods"]], [("open", 4, "production"), ("probe", 8, "test-only")])
        self.assertEqual([(m["trait"], m["type"], m["line"], [x["name"] for x in m["methods"]]) for m in tr], [("Drop", "S", 10, ["drop"])])

    def test_internal_module_shows_pub_crate_methods_only(self):
        core = module(model_of(self.FILES), "core")
        self.assertEqual([[x["name"] for x in m["methods"]] for m in core["methods"]], [["go"]])

    def test_markdown_lists_methods_and_labels(self):
        with tempfile.TemporaryDirectory() as d:
            sec = section(gc.render(make(d, self.FILES)), "api")
        self.assertIn("- Phương thức (`impl Type`):\n  - `S` (`src/api.rs:3`): `open` L4, `probe` L8 (test-only)\n", sec)
        self.assertIn("- `impl Trait for Type`:\n  - `Drop for S` (`src/api.rs:10`): `drop`\n", sec)
        self.assertIn("`hidden` [L14](../crates/macon-engine/src/api.rs#L14) (experimental)", sec)
        self.assertIn("`test_helper` [L16](../crates/macon-engine/src/api.rs#L16) (test-only)", sec)

    def test_item_classes_in_json(self):
        api = module(model_of(self.FILES), "api")
        self.assertEqual({a["name"]: a["class"] for a in api["api"]}, {"S": "production", "hidden": "experimental", "test_helper": "test-only"})

    def test_experimental_file_flag_and_doc_hidden_module(self):
        files = {
            f"{SRC}/lib.rs": "//! Crate.\npub mod a;\n",
            f"{SRC}/a.rs": "//! A.\npub mod beta;\n#[doc(hidden)]\npub mod hid;\npub fn f() {}\n",
            f"{SRC}/a/beta.rs": "//! Bản thử.\n//!\n//! Trạng thái: experimental\nimpl X {\n    pub fn b(&self) {}\n}\n",
            f"{SRC}/a/hid.rs": "//! Ẩn.\n",
        }
        a = module(model_of(files), "a")
        self.assertEqual({f["path"]: f["class"] for f in a["files"]}, {"src/a.rs": "production", "src/a/beta.rs": "experimental", "src/a/hid.rs": "experimental"})
        self.assertEqual([m["class"] for m in a["methods"]], ["experimental"])

    def test_test_only_files_have_no_methods_listed(self):
        files = {f"{SRC}/lib.rs": "//! C.\npub mod a;\n", f"{SRC}/a.rs": "//! A.\n#[cfg(test)]\nmod probe;\n", f"{SRC}/a/probe.rs": "//! P.\nimpl X {\n    pub fn p(&self) {}\n}\n"}
        self.assertEqual(module(model_of(files), "a")["methods"], [])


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
            "alias.rs": "use macon_engine as me;\nfn f() { me::api::run(); }\n#[test]\nfn a() {}\n",
        }
        out = self.render(tests)
        self.assertIn("`uses.rs` (theo import; 1 test)", section(out, "api"))
        self.assertIn("`uses.rs` (theo import; 1 test)", section(out, "core"))
        self.assertIn("`uses.rs` (theo import; 1 test)", section(out, "text"))
        self.assertIn("`uses.rs` (theo import; 1 test)", section(out, "error"))  # Error: tên re-export ở lib.rs
        self.assertIn("`inline.rs` (theo import; 1 test)", section(out, "text_index"))
        self.assertNotIn("inline.rs", section(out, "api"))
        self.assertIn("`alias.rs` (theo import; 1 test)", section(out, "api"))

    def test_import_in_comment_or_string_is_ignored(self):
        out = self.render({"c.rs": '// use macon_engine::api::Api;\nconst S: &str = "macon_engine::api::run";\n#[test]\nfn a() {}\n'})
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
            a = gc.render_all(make(d1, BASE))
            b = gc.render_all(make(d2, BASE))
            self.assertEqual(a, b)
            for text in a:
                self.assertNotIn(d1, text)
                self.assertNotIn(d1.replace("\\", "/"), text)
                self.assertNotIn("\r", text)

    def test_file_creation_order_does_not_matter(self):
        with tempfile.TemporaryDirectory() as d1, tempfile.TemporaryDirectory() as d2:
            a = gc.render_all(make(d1, BASE))
            b = gc.render_all(make(d2, dict(reversed(list(BASE.items())))))
            self.assertEqual(a, b)

    def test_crlf_sources_give_same_output_as_lf(self):
        with tempfile.TemporaryDirectory() as d1, tempfile.TemporaryDirectory() as d2:
            a = gc.render_all(make(d1, BASE))
            b = gc.render_all(make(d2, {k: v.replace("\n", "\r\n") for k, v in BASE.items()}))
            self.assertEqual(a, b)

    def test_no_timestamp_or_year_in_output(self):
        with tempfile.TemporaryDirectory() as d:
            for text in gc.render_all(make(d, BASE)):
                self.assertNotRegex(text, r"20\d\d-\d\d-\d\d")

    def test_json_has_sorted_keys_and_trailing_newline(self):
        with tempfile.TemporaryDirectory() as d:
            js = gc.render_all(make(d, BASE))[1]
        data = json.loads(js)
        self.assertEqual(js, json.dumps(data, ensure_ascii=False, indent=2, sort_keys=True) + "\n")


class SrcTests(unittest.TestCase):
    def test_src_test_total_counts_each_file_once_including_lib_rs(self):
        # test ở gốc lib.rs và hai `mod m { }` nội tuyến (chung khoá `src/lib.rs`), tệp mồ côi, comment và chuỗi
        lib = (
            "//! Crate.\n"
            "mod a {\n    #[test]\n    fn x() {}\n}\n"
            "mod b {\n    #[test]\n    fn y() {}\n}\n"
            "#[test]\nfn root() {}\n"
            "// #[test] trong comment\n"
            "const S: &str = \"\n#[test]\n\";\n"
            "pub mod api;\n"
        )
        files = {
            f"{SRC}/lib.rs": lib,
            f"{SRC}/api.rs": "//! API.\n#[test]\nfn t() {}\n/*\n#[test]\n*/\n",
            f"{SRC}/stray/orphan.rs": "#[test]\nfn o() {}\n",  # tệp mồ côi dưới src/, không thuộc module nào
        }
        with tempfile.TemporaryDirectory() as d:
            root = make(d, files)
            model = gc.build_model(root)
            independent = sum(
                len(re.findall(r"(?m)^[ \t]*#\[test\]", gc.rs.mask(p.read_text(encoding="utf-8"))))
                for p in (root / SRC).rglob("*.rs")
            )
        self.assertEqual(independent, 5)  # a, b, gốc lib.rs, api.rs, orphan.rs
        self.assertEqual(model["src_tests"], independent)
        self.assertEqual(gc.schema_errors(model), [])
        # số theo thân khối của từng module nội tuyến giữ nguyên
        self.assertEqual([module(model, n)["tests"]["unit"] for n in ("a", "b", "api")], [1, 1, 1])

    def test_src_tests_is_in_the_json_and_documented_in_the_schema_text(self):
        with tempfile.TemporaryDirectory() as d:
            md, js = gc.render_all(make(d, BASE))
        self.assertEqual(json.loads(js)["src_tests"], 1)  # BASE: một `#[test]` trong `core.rs`
        self.assertIn("`src_tests`", gc.SCHEMA_DOC)
        self.assertIn("`src_tests`", md)
        self.assertEqual(gc.SCHEMA_VERSION, 1)


class WriteAndCheckNotes(unittest.TestCase):
    """(c)(d): giới hạn ghi đồng thời và ý nghĩa của `--check` được nói rõ ở docstring, trợ giúp CLI và bản đồ."""

    def test_header_limits_state_concurrent_writes_and_check_scope(self):
        with tempfile.TemporaryDirectory() as d:
            md = " ".join(gc.render(make(d, BASE)).split())
        self.assertIn("hai lượt ghi đồng thời vào cùng đích có thể để cặp lệch: chạy một lượt tại một thời điểm", md)
        self.assertIn("`--check` phát hiện lệch (so hai tệp trên đĩa, không so commit)", md)

    def test_write_pair_docstring_and_module_docstring_state_them(self):
        doc = " ".join(gc.write_pair.__doc__.split())
        self.assertIn("hai lượt ghi đồng thời vào cùng đích có thể để cặp lệch", doc)
        self.assertIn("chạy một lượt tại một thời điểm", doc)
        top = " ".join(gc.__doc__.split())
        self.assertIn("hai lượt ghi đồng thời vào cùng đích có thể để cặp lệch", top)
        self.assertIn("`--check` xác nhận cả hai tệp TRÊN ĐĨA khớp mã (dùng checkout sạch", top)

    def test_cli_help_says_check_compares_files_on_disk(self):
        r = subprocess.run([sys.executable, str(SCRIPT), "--help"], capture_output=True, text=True, encoding="utf-8", timeout=CLI_TIMEOUT)
        self.assertEqual(r.returncode, 0)
        out = " ".join(r.stdout.split())
        self.assertIn("so hai tệp TRÊN ĐĨA với bản sinh lại", out)
        self.assertIn("xác nhận tệp trong commit: dùng checkout sạch", out)
        self.assertNotIn("đã commit với bản sinh lại", out)

    def test_cli_help_prints_on_a_cp1252_console(self):
        # Console Windows mặc định là cp1252; ép mã hoá đó để test đỏ được cả trên Linux (issue #345).
        env = {**os.environ, "PYTHONIOENCODING": "cp1252", "PYTHONUTF8": "0"}
        r = subprocess.run([sys.executable, str(SCRIPT), "--help"], capture_output=True, env=env, timeout=CLI_TIMEOUT)
        self.assertEqual(r.returncode, 0, r.stderr.decode("utf-8", "replace"))
        self.assertIn("so hai tệp TRÊN ĐĨA", " ".join(r.stdout.decode("utf-8").split()))

    def test_claude_md_says_check_confirms_disk_content(self):
        text = " ".join((REPO / "CLAUDE.md").read_text(encoding="utf-8").split())
        self.assertIn("`--check` xác nhận nội dung trên đĩa; dùng checkout sạch khi cần xác nhận hai tệp trong commit", text)


class Schema(unittest.TestCase):
    def valid(self):
        return model_of({**BASE, f"{SRC}/core.rs": BASE[f"{SRC}/core.rs"] + "impl Engine {\n    pub(crate) fn go(&self) {}\n}\nimpl Drop for Engine {\n    fn drop(&mut self) {}\n}\n", f"{TESTS}/api_x.rs": "#[test]\nfn a() {}\n", f"{TESTS}/lone.rs": ""})

    def test_generated_model_matches_schema_and_covers_every_level(self):
        data = self.valid()
        self.assertEqual(gc.schema_errors(data), [])
        self.assertEqual(data["schema_version"], gc.SCHEMA_VERSION)
        core = module(data, "core")
        self.assertTrue(core["api"] and core["methods"] and core["methods"][0]["methods"])
        self.assertTrue(module(data, "api")["tests"]["integration"])
        self.assertTrue(data["unmatched_integration_tests"])

    def test_required_keys_are_enforced_at_every_level(self):
        for path in (("schema_version",), ("modules", 0, "files"), ("modules", 0, "files", 0, "class"), ("modules", 0, "api", 0, "line"),
                     ("modules", 1, "methods", 0, "trait"), ("modules", 1, "methods", 0, "methods", 0, "vis"), ("modules", 0, "tests", "unit"),
                     ("modules", 0, "tests", "integration", 0, "match"), ("unmatched_integration_tests", 0, "tests"), ("src_tests",)):
            with self.subTest(path=path):
                data = self.valid()
                obj = data
                for k in path[:-1]:
                    obj = obj[k]
                del obj[path[-1]]
                errs = gc.schema_errors(data)
                self.assertTrue(any(f"thiếu khoá `{path[-1]}`" in e for e in errs), errs)

    def test_types_and_enumerations_are_enforced(self):
        cases = [
            (lambda d: d.__setitem__("schema_version", "1"), "schema_version"),
            (lambda d: d["modules"][0]["api"][0].__setitem__("line", True), "line"),
            (lambda d: d["modules"][0]["api"][0].__setitem__("line", "8"), "line"),
            (lambda d: d["modules"][0].__setitem__("depends_on", [1]), "depends_on"),
            (lambda d: d["modules"][0]["files"][0].__setitem__("declared", 1), "declared"),
            (lambda d: d["modules"][0]["files"][0].__setitem__("class", "planned"), "class"),
            (lambda d: d["modules"][0].__setitem__("visibility", "public"), "visibility"),
            (lambda d: d["modules"][1]["methods"][0].__setitem__("impl", "both"), "impl"),
            (lambda d: d["modules"][1]["methods"][0].__setitem__("trait", 3), "trait"),
            (lambda d: d["modules"][0]["tests"]["integration"][0].__setitem__("match", "path"), "match"),
            (lambda d: d["modules"][0].__setitem__("extra", 1), "extra"),
            (lambda d: d.__setitem__("schema_version", 2), "schema_version"),
            (lambda d: d.__setitem__("src_tests", "3"), "src_tests"),
            (lambda d: d.__setitem__("src_tests", True), "src_tests"),
        ]
        for change, key in cases:
            with self.subTest(key=key):
                data = self.valid()
                change(data)
                errs = gc.schema_errors(data)
                self.assertTrue(any(key in e for e in errs), errs)

    def test_non_object_root_is_reported(self):
        self.assertTrue(gc.schema_errors([]))

    def test_list_fields_of_wrong_non_empty_type_are_errors_not_exceptions(self):
        # hồi quy Codex codemap-r1: trường danh sách sai kiểu (khác rỗng) trả lỗi, không ném TypeError
        cases = [
            (lambda d: d.__setitem__("modules", 1), "$.modules"),
            (lambda d: d.__setitem__("missing_docs", 3), "$.missing_docs"),
            (lambda d: d.__setitem__("unmatched_integration_tests", {"a": 1}), "$.unmatched_integration_tests"),
            (lambda d: d["modules"][0].__setitem__("files", "x"), ".files"),
            (lambda d: d["modules"][0].__setitem__("api", {"k": 1}), ".api"),
            (lambda d: d["modules"][1].__setitem__("methods", 5), ".methods"),
            (lambda d: d["modules"][1]["methods"][0].__setitem__("methods", "m"), ".methods"),
            (lambda d: d["modules"][0].__setitem__("depends_on", 7), ".depends_on"),
            (lambda d: d["modules"][0]["tests"].__setitem__("integration", "y"), ".integration"),
        ]
        for change, where in cases:
            with self.subTest(where=where):
                data = self.valid()
                change(data)
                errs = gc.schema_errors(data)
                self.assertTrue(any(where in e and "sai kiểu" in e for e in errs), errs)


class SameModel(unittest.TestCase):
    def test_markdown_and_json_agree(self):
        with tempfile.TemporaryDirectory() as d:
            md, js = gc.render_all(make(d, BASE))
        data = json.loads(js)
        for mod in data["modules"]:
            sec = section(md, mod["name"])
            self.assertIn(f"(`#[test]`): {mod['tests']['unit']}\n", sec)
            deps = ", ".join(f"`{x}`" for x in mod["depends_on"]) or "(không module nào trong crate)"
            self.assertIn(f"- Phụ thuộc: {deps}\n", sec)
            for a in mod["api"]:
                self.assertIn(f"`{a['name']}` [L{a['line']}](../crates/macon-engine/{a['path']}#L{a['line']})", sec)


class CheckMode(unittest.TestCase):
    def run_cli(self, root, *args):
        # giới hạn chờ: quá thì subprocess.TimeoutExpired nêu lệnh và test đỏ, không treo
        r = subprocess.run([sys.executable, str(SCRIPT), "--root", str(root), *args], capture_output=True, text=True, encoding="utf-8", timeout=CLI_TIMEOUT)
        return r.returncode, r.stdout + r.stderr

    def test_write_then_check_passes_and_files_are_lf(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.assertEqual(self.run_cli(d)[0], 0)
            for name in ("docs/CODEMAP.md", "docs/CODEMAP.json"):
                out = Path(d) / name
                self.assertTrue(out.is_file(), name)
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

    def test_json_drift_alone_fails_and_names_only_the_json(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            js = Path(d) / "docs/CODEMAP.json"
            data = json.loads(js.read_text(encoding="utf-8"))
            module(data, "api")["depends_on"] = []
            js.write_text(json.dumps(data, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 1, text)
            first = text.split("\n")[0]
            self.assertIn("CODEMAP.json", first)
            self.assertNotIn("CODEMAP.md", first)
            self.assertIn("mục lệch: api", text)

    def test_markdown_drift_alone_names_only_the_markdown(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            md = Path(d) / "docs/CODEMAP.md"
            md.write_text(md.read_text(encoding="utf-8").replace("API công khai.", "API khác."), encoding="utf-8")
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 1, text)
            first = text.split("\n")[0]
            self.assertIn("CODEMAP.md", first)
            self.assertNotIn("CODEMAP.json", first)

    def test_unreadable_json_is_drift_with_message(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            (Path(d) / "docs/CODEMAP.json").write_text("{không phải json", encoding="utf-8")
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 1, text)
            self.assertIn("không đọc được JSON", text)

    def test_new_module_without_regeneration_is_drift_and_named(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            make(d, {f"{SRC}/newmod.rs": "//! Mới.\n", f"{SRC}/lib.rs": BASE[f"{SRC}/lib.rs"] + "pub mod newmod;\n"})
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 1, text)
            self.assertIn("newmod", text)
            self.assertIn("mục mới trong mã", text)
            self.assertIn("CODEMAP.md", text.split("\n")[0])
            self.assertIn("CODEMAP.json", text.split("\n")[0])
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

    def test_crlf_checkout_of_committed_files_still_matches(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            for name in ("docs/CODEMAP.md", "docs/CODEMAP.json"):
                out = Path(d) / name
                out.write_bytes(out.read_bytes().replace(b"\n", b"\r\n"))
            self.assertEqual(self.run_cli(d, "--check")[0], 0)

    def test_check_without_committed_files_is_error_2(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 2, text)

    def test_check_without_committed_json_is_error_2_and_named(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            self.run_cli(d)
            (Path(d) / "docs/CODEMAP.json").unlink()
            code, text = self.run_cli(d, "--check")
            self.assertEqual(code, 2, text)
            self.assertIn("CODEMAP.json", text)

    def test_out_pointing_at_the_json_path_is_error_2_and_writes_nothing(self):
        # hồi quy Codex codemap-r1: `--out map.json` từng cho JSON ghi đè Markdown và thoát 0
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            for name in ("map.json", "nested/map.json"):
                out = Path(d) / name
                for extra in ((), ("--check",)):
                    with self.subTest(name=name, extra=extra):
                        code, text = self.run_cli(d, "--out", str(out), *extra)
                        self.assertEqual(code, 2, text)
                        self.assertIn("trùng đường dẫn JSON", text)
                        self.assertFalse(out.exists())
            code, text = self.run_cli(d, "--out", str(Path(d) / "map.md"))
            self.assertEqual(code, 0, text)
            self.assertTrue((Path(d) / "map.md").is_file() and (Path(d) / "map.json").is_file())

    def test_json_target_that_is_a_directory_keeps_the_old_markdown(self):
        # hồi quy Codex codemap-r3: Markdown từng bị ghi trước khi mở đích JSON ném OSError (cặp lệch + traceback)
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            md = Path(d) / "map.md"
            md.write_text("# bản cũ\n", encoding="utf-8")
            (Path(d) / "map.json").mkdir()
            code, text = self.run_cli(d, "--out", str(md))
            self.assertEqual(code, 2, text)
            self.assertIn("là thư mục", text)
            self.assertNotIn("Traceback", text)
            self.assertEqual(md.read_text(encoding="utf-8"), "# bản cũ\n")
            self.assertEqual(sorted(p.name for p in Path(d).iterdir() if p.name.startswith(".map")), [])  # không tệp tạm

    def test_failed_replace_restores_the_files_already_replaced(self):
        with tempfile.TemporaryDirectory() as d:
            md, js = Path(d) / "map.md", Path(d) / "map.json"
            md.write_text("cũ md\n", encoding="utf-8")
            real = os.replace
            calls = []

            def flaky(src, dst):
                calls.append(dst)
                if len(calls) == 2:
                    raise PermissionError("đích bị khoá")
                real(src, dst)

            with mock.patch.object(gc.os, "replace", flaky):
                problem = gc.write_pair([(md, "mới md\n"), (js, "mới json\n")])
            self.assertIn("đã khôi phục", problem)
            self.assertEqual(md.read_text(encoding="utf-8"), "cũ md\n")
            self.assertFalse(js.exists())
            self.assertEqual(sorted(p.name for p in Path(d).iterdir()), ["map.md"])

    def test_failed_restore_is_reported_and_exits_2_without_temp_files(self):
        # Codex codemap-r4: khôi phục bằng `write_bytes` cũng có thể lỗi; báo rõ tệp chưa khôi phục, thoát 2
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            md, js = Path(d) / "map.md", Path(d) / "map.json"
            md.write_text("cũ md\n", encoding="utf-8")
            real = os.replace
            calls = []

            def flaky(src, dst):
                calls.append(dst)
                if len(calls) == 2:
                    raise PermissionError("đích bị khoá")
                real(src, dst)

            out, err = io.StringIO(), io.StringIO()
            with contextlib.ExitStack() as stack:
                stack.enter_context(mock.patch.object(gc.os, "replace", flaky))
                stack.enter_context(mock.patch.object(gc.Path, "write_bytes", side_effect=PermissionError("không ghi được bản sao")))
                stack.enter_context(contextlib.redirect_stdout(out))
                stack.enter_context(contextlib.redirect_stderr(err))
                code = gc.main(["--root", d, "--out", str(md)])
            self.assertEqual(code, 2, err.getvalue())
            self.assertIn("không khôi phục được", err.getvalue())
            self.assertIn("map.md", err.getvalue())
            self.assertIn("chạy lại", err.getvalue())
            self.assertNotIn("Đã ghi", out.getvalue())
            self.assertFalse(js.exists())
            self.assertEqual(sorted(p.name for p in Path(d).iterdir() if p.name.startswith(".map")), [])  # không tệp tạm

    def test_failure_before_replace_changes_nothing_and_removes_temp_files(self):
        with tempfile.TemporaryDirectory() as d:
            md, js = Path(d) / "map.md", Path(d) / "map.json"
            md.write_text("cũ md\n", encoding="utf-8")
            js.write_text("cũ json\n", encoding="utf-8")
            real = Path.read_bytes

            def flaky(self):
                if self.name == "map.json":
                    raise PermissionError("không đọc được bản sao")
                return real(self)

            with mock.patch.object(gc.Path, "read_bytes", flaky):
                problem = gc.write_pair([(md, "mới md\n"), (js, "mới json\n")])
            self.assertIn("không tệp nào bị đổi", problem)
            self.assertEqual(md.read_text(encoding="utf-8"), "cũ md\n")
            self.assertEqual(js.read_text(encoding="utf-8"), "cũ json\n")
            self.assertEqual(sorted(p.name for p in Path(d).iterdir()), ["map.json", "map.md"])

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
            lines = text.split("\n")
            self.assertIn("còn", lines[-4] + lines[-3] + lines[-2])
            # 80 module mới + "Mục lục" + "Mục lục theo nhóm chức năng" = 82 mục lệch, hiện 30
            self.assertIn("còn 52 mục lệch nữa", text)
            per_file = gc.MAX_NAMED_LINES + gc.MAX_DIFF_LINES + 5
            self.assertLess(len(lines), 2 * per_file + 10)


class RealTree(unittest.TestCase):
    def test_committed_codemap_files_match_the_real_tree(self):
        md_path, js_path = REPO / "docs/CODEMAP.md", REPO / "docs/CODEMAP.json"
        self.assertTrue(md_path.is_file(), "thiếu docs/CODEMAP.md: chạy python tools/generate_codemap.py")
        self.assertTrue(js_path.is_file(), "thiếu docs/CODEMAP.json: chạy python tools/generate_codemap.py")
        md, js = gc.render_all(REPO)
        report = gc.drift_report(gc._read(md_path), md) + gc.json_drift_report(gc._read(js_path), js)
        self.assertEqual(report, "", report)
        self.assertEqual(gc.schema_errors(json.loads(gc._read(js_path))), [])

    def test_damage_unit_tests_match_a_hand_count(self):
        # Hồi quy lỗi review 2026-12-14: `damage.rs` + thư mục `damage/` (không có mod.rs) từng ghi 0 test.
        # Đếm tay độc lập: dòng `#[test]` trong damage.rs và mọi *.rs dưới damage/.
        src = REPO / SRC
        files = [src / "damage.rs"] + sorted((src / "damage").rglob("*.rs"))
        expected = sum(len(re.findall(r"(?m)^\s*#\[test\]", f.read_text(encoding="utf-8"))) for f in files)
        self.assertGreater(expected, 0)
        damage = module(gc.build_model(REPO), "damage")
        self.assertEqual(damage["tests"]["unit"], expected)
        self.assertEqual({f["path"] for f in damage["files"]}, {"src/" + f.relative_to(src).as_posix() for f in files})

    def test_src_tests_of_the_real_tree_match_a_hand_count(self):
        # đếm tay độc lập: mọi `*.rs` dưới src/, che comment và chuỗi, mỗi tệp một lần (không cộng theo module)
        expected = sum(
            len(re.findall(r"(?m)^[ \t]*#\[test\]", gc.rs.mask(f.read_text(encoding="utf-8")))) for f in (REPO / SRC).rglob("*.rs")
        )
        self.assertGreater(expected, 0)
        self.assertEqual(gc.build_model(REPO)["src_tests"], expected)

    def test_test_only_modules_of_the_real_tree_are_labelled(self):
        data = gc.build_model(REPO)
        classes = {f["path"]: f["class"] for m in data["modules"] for f in m["files"]}
        for path in ("src/graphics/shadow_ref.rs", "src/graphics/shadow_ref/tests.rs", "src/damage/model.rs", "src/damage/tests.rs"):
            self.assertEqual(classes.get(path), "test-only", path)
        self.assertEqual(classes.get("src/damage/merge.rs"), "production")


class DocSummary(unittest.TestCase):
    """(b) của review CODEMAP: đoạn đầu kết thúc bằng `:` thì danh sách liền sau đi kèm, không bị cắt ở dấu hai chấm."""

    def test_list_after_colon_paragraph_is_kept_with_continuations(self):
        lines = gc.doc_block(
            "//! Chia theo trách nhiệm:\n//!\n//! - `a`: một;\n//!   tiếp nối.\n//! - `b`: hai.\n//!\n//! Đoạn sau không vào.\n"
        )
        self.assertEqual(gc.doc_summary(lines), ("Chia theo trách nhiệm:", ["`a`: một; tiếp nối.", "`b`: hai."]))

    def test_numbered_list_is_kept(self):
        self.assertEqual(gc.doc_summary(["Các phép dò:", "", "1. x", "2. y"]), ("Các phép dò:", ["x", "y"]))

    def test_no_colon_or_no_list_gives_no_items(self):
        self.assertEqual(gc.doc_summary(["Một.", "", "- a"]), ("Một.", []))
        self.assertEqual(gc.doc_summary(["Như sau:", "", "Đoạn văn."]), ("Như sau:", []))
        self.assertEqual(gc.doc_summary(["Chỉ một đoạn:"]), ("Chỉ một đoạn:", []))
        self.assertEqual(gc.doc_summary([]), ("", []))
        self.assertEqual(gc.doc_summary(["Một", "dòng hai."]), ("Một dòng hai.", []))  # như `first_paragraph`

    def test_items_render_under_responsibility_and_file_and_in_json(self):
        files = {
            f"{SRC}/lib.rs": BASE[f"{SRC}/lib.rs"] + "mod big;\n",
            f"{SRC}/big/mod.rs": "//! Module lớn, gồm:\n//!\n//! - `part`: phần con.\n\nmod part;\n",
            f"{SRC}/big/part.rs": "//! Phần con làm:\n//!\n//! 1. việc một\n//! 2. việc hai\n",
        }
        with tempfile.TemporaryDirectory() as d:
            md, js = gc.render_all(make(d, {**BASE, **files}))
        sec = section(md, "big")
        self.assertIn("- Trách nhiệm: Module lớn, gồm:\n  - `part`: phần con.\n", sec)
        self.assertIn("  - `src/big/part.rs`: Phần con làm:\n    - việc một\n    - việc hai\n", sec)
        big = module(json.loads(js), "big")
        self.assertEqual((big["doc"], big["doc_items"]), ("Module lớn, gồm:", ["`part`: phần con."]))
        self.assertEqual({f["path"]: f["doc_items"] for f in big["files"]}["src/big/part.rs"], ["việc một", "việc hai"])

    def test_real_gpu_responsibility_is_no_longer_cut_at_the_colon(self):
        gpu = module(gc.build_model(REPO), "gpu")
        self.assertTrue(gpu["doc"].endswith(":"), gpu["doc"])
        self.assertTrue(gpu["doc_items"], "danh sách của `//!` ở src/gpu/mod.rs phải vào CODEMAP")
        self.assertTrue(any(i.startswith("`context`") for i in gpu["doc_items"]), gpu["doc_items"])


GPU_TREE = {
    f"{SRC}/lib.rs": "//! C.\nmod gpu;\n",
    f"{SRC}/gpu/mod.rs": "//! G.\nmod draw;\nmod plan;\n#[cfg(test)]\n#[path = \"../../tests/common/probe.rs\"]\nmod probe;\n",
    f"{SRC}/gpu/draw.rs": "//! Vẽ.\n",
    f"{SRC}/gpu/plan.rs": "//! Kế hoạch.\n#[cfg(test)]\nmod tests;\n",
    f"{SRC}/gpu/plan/tests.rs": "#[test]\nfn t() {}\n",
    f"{TESTS}/common/probe.rs": "//! Dò.\n",
}
GPU_GROUPS = {"gpu": (("Vẽ", ("draw", "tests/common/probe.rs")), ("Kế hoạch", ("plan",)))}


class FileGroups(unittest.TestCase):
    """Phần `gpu` chia theo nhóm chức năng bằng bảng cố định; bảng lệch cây mã thì bộ sinh dừng."""

    def test_files_are_grouped_by_direct_submodule_or_full_path(self):
        with mock.patch.dict(gc.FILE_GROUPS, GPU_GROUPS, clear=True), tempfile.TemporaryDirectory() as d:
            md, js = gc.render_all(make(d, GPU_TREE))
        gpu = module(json.loads(js), "gpu")
        self.assertEqual(gpu["file_groups"], [
            {"title": "Vẽ", "files": ["src/gpu/draw.rs", "tests/common/probe.rs"]},
            {"title": "Kế hoạch", "files": ["src/gpu/plan.rs", "src/gpu/plan/tests.rs"]},
        ])
        sec = section(md, "gpu")
        self.assertIn("- Tệp theo nhóm chức năng (bảng `FILE_GROUPS` của `tools/generate_codemap.py`):\n  - `src/gpu/mod.rs`: (gốc module, mô tả ở trên)\n  - Vẽ:\n    - `src/gpu/draw.rs`: Vẽ.\n", sec)
        self.assertIn("  - Kế hoạch:\n    - `src/gpu/plan.rs`: Kế hoạch.\n    - `src/gpu/plan/tests.rs` (test-only): (test đơn vị)\n", sec)

    def test_module_without_table_keeps_flat_file_list(self):
        with tempfile.TemporaryDirectory() as d:
            md, js = gc.render_all(make(d, {**BASE, f"{SRC}/lib.rs": BASE[f"{SRC}/lib.rs"] + "mod big;\n", f"{SRC}/big.rs": "//! B.\nmod x;\n", f"{SRC}/big/x.rs": "//! X.\n"}))
        self.assertEqual(module(json.loads(js), "big")["file_groups"], [])
        self.assertIn("- Tệp:\n", section(md, "big"))

    def test_unclassified_file_or_stale_key_raises(self):
        tree = {**GPU_TREE, f"{SRC}/gpu/mod.rs": GPU_TREE[f"{SRC}/gpu/mod.rs"] + "mod fresh;\n", f"{SRC}/gpu/fresh.rs": "//! Mới.\n"}
        with mock.patch.dict(gc.FILE_GROUPS, GPU_GROUPS, clear=True), tempfile.TemporaryDirectory() as d:
            with self.assertRaises(gc.GroupError) as cm:
                gc.build_model(make(d, tree))
        self.assertIn("src/gpu/fresh.rs", str(cm.exception))
        stale = {"gpu": GPU_GROUPS["gpu"] + (("Cũ", ("gone",)),)}
        with mock.patch.dict(gc.FILE_GROUPS, stale, clear=True), tempfile.TemporaryDirectory() as d:
            with self.assertRaises(gc.GroupError) as cm:
                gc.build_model(make(d, GPU_TREE))
        self.assertIn("gone", str(cm.exception))

    def test_key_listed_in_two_groups_raises(self):
        # review docarch r1 (6): khoá trùng từng bị ghi đè im lặng (nhóm đầu rỗng, bộ sinh vẫn thành công)
        dup = {"gpu": (("Vẽ", ("draw", "tests/common/probe.rs")), ("Kế hoạch", ("plan", "draw")))}
        with mock.patch.dict(gc.FILE_GROUPS, dup, clear=True), tempfile.TemporaryDirectory() as d:
            with self.assertRaises(gc.GroupError) as cm:
                gc.build_model(make(d, GPU_TREE))
        msg = str(cm.exception)
        self.assertIn("'draw'", msg)
        self.assertIn("'Vẽ'", msg)
        self.assertIn("'Kế hoạch'", msg)

    def test_cli_exits_1_in_check_and_write_mode_when_the_real_table_does_not_match(self):
        # cây giả có module `gpu` khác cây thật: bảng thật lệch (tệp chưa xếp nhóm và khoá thừa) -> thoát 1, không ghi
        with tempfile.TemporaryDirectory() as d:
            make(d, {**GPU_TREE, f"{SRC}/gpu/mod.rs": "//! G.\nmod unlisted_x;\n", f"{SRC}/gpu/unlisted_x.rs": "//! X.\n"})
            for extra in ((), ("--check",)):
                with self.subTest(extra=extra):
                    r = subprocess.run([sys.executable, str(SCRIPT), "--root", d, *extra], capture_output=True, text=True, encoding="utf-8", timeout=CLI_TIMEOUT)
                    self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
                    self.assertIn("src/gpu/unlisted_x.rs", r.stderr)
                    self.assertIn("FILE_GROUPS", r.stderr)
            self.assertFalse((Path(d) / "docs").exists())

    def test_real_gpu_table_matches_every_file_and_has_no_stale_key(self):
        gpu = module(gc.build_model(REPO), "gpu")  # build_model ném GroupError nếu lệch
        grouped = [p for g in gpu["file_groups"] for p in g["files"]]
        self.assertEqual(len(grouped), len(set(grouped)))
        self.assertEqual(sorted(grouped + [gpu["root"]]), sorted(f["path"] for f in gpu["files"]))
        # đếm độc lập: mọi tệp .rs dưới src/gpu/ đều được xếp (hoặc là tệp gốc)
        on_disk = {"src/" + p.relative_to(REPO / SRC).as_posix() for p in (REPO / SRC / "gpu").rglob("*.rs")}
        self.assertLessEqual(on_disk, set(grouped) | {gpu["root"]})


class ModuleGroups(unittest.TestCase):
    def test_toc_by_group_then_ungrouped_and_alphabetical_lookup_kept(self):
        with tempfile.TemporaryDirectory() as d:
            md, js = gc.render_all(make(d, BASE))
        groups = json.loads(js)["module_groups"]
        self.assertEqual(groups[-1], {"title": gc.UNGROUPED, "modules": ["api", "core"]})
        self.assertIn({"title": "Tài nguyên, bộ nhớ và chẩn đoán", "modules": ["error"]}, groups)
        toc = section(md, "Mục lục theo nhóm chức năng")
        self.assertIn("- Tài nguyên, bộ nhớ và chẩn đoán: [`error`](#error)\n", toc)
        self.assertIn(f"- {gc.UNGROUPED}: [`api`](#api), [`core`](#core)\n", toc)
        self.assertIn("[Shader (WGSL)](#shader-wgsl)", toc)
        self.assertIn("- [`api`](#api): `pub mod`", section(md, "Mục lục"))
        self.assertLess(md.index("## Mục lục theo nhóm chức năng"), md.index("## Mục lục\n"))

    def test_real_tree_has_no_ungrouped_module_and_no_stale_name(self):
        names = {m["name"] for m in gc.build_model(REPO)["modules"]}
        listed = [m for _, mods in gc.MODULE_GROUPS for m in mods]
        self.assertEqual(len(listed), len(set(listed)))
        self.assertEqual(set(listed), names)

    def test_header_points_to_the_handwritten_architecture_overview(self):
        with tempfile.TemporaryDirectory() as d:
            md = gc.render(make(d, BASE))
        self.assertIn("[`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md)", section(md, "(đầu tệp)"))
        self.assertTrue((REPO / "docs/ARCHITECTURE.md").is_file())


SHADER_TREE = {
    f"{SRC}/lib.rs": "//! C.\nmod gfx;\n",
    f"{SRC}/gfx/mod.rs": (
        "//! G.\n"
        "// include_str!(\"b.wgsl\") trong comment không tính\n"   # 2
        "const BOTH: &str = concat!(include_str!(\"a.wgsl\"), include_str!(\"b.wgsl\"));\n"  # 3
        "pub struct P;\n"                                           # 4
        "impl P {\n"                                                # 5
        "    pub fn make(\n"                                        # 6
        "        x: u32,\n"                                         # 7
        "    ) -> u32 {\n"                                          # 8
        "        let d = Desc {\n"                                  # 9
        "            src: include_str!(\"a.wgsl\"),\n"              # 10
        "        };\n"                                              # 11
        "        x\n"                                               # 12
        "    }\n"                                                   # 13
        "}\n"                                                       # 14
        "#[cfg(test)]\n"                                            # 15
        "mod tests {\n"                                             # 16
        "    #[test]\n"                                             # 17
        "    fn reads() {\n"                                        # 18
        "        let _ = include_str!(\"../gfx/b.wgsl\");\n"        # 19
        "    }\n"                                                   # 20
        "}\n"                                                       # 21
    ),
    f"{SRC}/gfx/a.wgsl": (
        "// Shader A: hình.\n//\n// Đoạn hai không vào.\n\n"
        "// @vertex fn fake() {} (comment)\n"                      # 5
        "@vertex\n"                                                 # 6
        "fn vs_a(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return vec4<f32>(); }\n"  # 7
        "@fragment fn fs_a() -> @location(0) vec4<f32> { return vec4<f32>(); }\n"  # 8
        "@compute @workgroup_size(1)\nfn cs_a() {}\n"              # 9, 10
    ),
    f"{SRC}/gfx/b.wgsl": "fn helper() -> f32 { return 1.0; }\n",
    f"{SRC}/gfx/unused.wgsl": "// Không ai dùng.\n",
}


class Shaders(unittest.TestCase):
    """(c) của review CODEMAP: mỗi tệp `.wgsl` có mục riêng: đường dẫn, điểm vào, nơi `include_str!`."""

    def model(self):
        with tempfile.TemporaryDirectory() as d:
            md, js = gc.render_all(make(d, SHADER_TREE))
        return md, {s["path"]: s for s in json.loads(js)["shaders"]}

    def test_entry_points_doc_and_uses(self):
        _, sh = self.model()
        self.assertEqual(sorted(sh), ["src/gfx/a.wgsl", "src/gfx/b.wgsl", "src/gfx/unused.wgsl"])
        a = sh["src/gfx/a.wgsl"]
        self.assertEqual(a["doc"], "Shader A: hình.")
        self.assertEqual(a["entry_points"], [
            {"stage": "vertex", "name": "vs_a", "line": 7}, {"stage": "fragment", "name": "fs_a", "line": 8},
            {"stage": "compute", "name": "cs_a", "line": 10},
        ])
        self.assertEqual([(u["path"], u["line"], u["item"], u["class"], u["module"]) for u in a["used_by"]], [
            ("src/gfx/mod.rs", 3, "BOTH", "production", "gfx"), ("src/gfx/mod.rs", 10, "P::make", "production", "gfx"),
        ])
        b = sh["src/gfx/b.wgsl"]
        self.assertEqual((b["doc"], b["entry_points"]), ("", []))
        self.assertEqual([(u["line"], u["item"], u["class"]) for u in b["used_by"]], [(3, "BOTH", "production"), (19, "reads", "test-only")])
        self.assertEqual(sh["src/gfx/unused.wgsl"]["used_by"], [])

    def test_markdown_section(self):
        md, _ = self.model()
        sec = section(md, "Shader (WGSL)")
        self.assertIn("- [`src/gfx/a.wgsl`](../crates/macon-engine/src/gfx/a.wgsl): Shader A: hình.\n", sec)
        self.assertIn("  - Điểm vào: `vs_a` (vertex, L7), `fs_a` (fragment, L8), `cs_a` (compute, L10)\n", sec)
        self.assertIn("  - Dùng bởi (`include_str!`): `src/gfx/mod.rs:3` `BOTH`; `src/gfx/mod.rs:10` `P::make`\n", sec)
        self.assertIn("`src/gfx/mod.rs:19` `reads` (test-only)", sec)
        self.assertIn("  - Điểm vào: (không có; chỉ được ghép vào module khác)\n", sec)
        self.assertIn("  - Dùng bởi (`include_str!`): (không thấy)\n", sec)

    def test_real_tree_lists_every_wgsl_with_entry_points_and_a_production_use(self):
        shaders = {s["path"]: s for s in gc.build_model(REPO)["shaders"]}
        on_disk = {"src/" + p.relative_to(REPO / SRC).as_posix() for p in (REPO / SRC).rglob("*.wgsl")}
        self.assertEqual(set(shaders), on_disk)
        self.assertTrue(on_disk)
        for path, s in shaders.items():
            stages = {e["stage"] for e in s["entry_points"]}
            # clip.wgsl được ghép sau shader khác (`clipped_source`): vertex là của shader đó. filter.wgsl chỉ có hàm, ghép
            # trước compose.wgsl, effect.wgsl và layer.wgsl.
            want = {"src/gpu/clip.wgsl": {"fragment"}, "src/gpu/filter.wgsl": set()}.get(path, {"vertex", "fragment"})
            self.assertEqual(stages, want, path)
            self.assertTrue(all(e["name"].startswith(("vs_", "fs_")) for e in s["entry_points"]), path)
            # Chỉ biên dịch trong test, bỏ ngoại lệ khi có chỗ dùng: pass 3D tới khi mở API (ADR 0020 bước 8), lượt ghép lớp có
            # hình tới khi có bộ vẽ lớp (WP-LAYER b5).
            in_production = any(u["class"] == "production" for u in s["used_by"])
            self.assertEqual(in_production, path not in ("src/gpu/scene3d.wgsl", "src/gpu/layer.wgsl"), path)

    def test_nested_block_comments_hide_entry_points(self):
        # review docarch r1 (4): WGSL cho phép comment khối lồng nhau; regex `/\*.*?\*/` dừng ở `*/` đầu tiên
        self.assertEqual(gc.wgsl_entry_points("/* outer /* inner */ @vertex fn fake() {} */ @fragment fn real() {}"),
                         [{"stage": "fragment", "name": "real", "line": 1}])
        text = (
            "/* outer\n"                     # 1
            "   /* inner\n"                  # 2
            "   */ @vertex fn fake() {}\n"   # 3
            "*/\n"                           # 4
            "@fragment fn real() {}\n"       # 5
        )
        self.assertEqual(gc.wgsl_entry_points(text), [{"stage": "fragment", "name": "real", "line": 5}])

    def test_line_and_block_comments_do_not_interact(self):
        # `/*` trong comment dòng không mở khối; `//` trong comment khối không nuốt `*/`
        text = "// /* không mở\n@vertex fn vs() {}\n/* // */ @fragment fn fs() {}\n"
        self.assertEqual(gc.wgsl_entry_points(text), [
            {"stage": "vertex", "name": "vs", "line": 2}, {"stage": "fragment", "name": "fs", "line": 3},
        ])
        blanked = gc._blank_wgsl_comments("a /* b\n/* c */ d */ e // f\ng")
        self.assertEqual(blanked, "a     \n             e     \ng")

    def test_unclosed_block_comment_raises_without_hanging(self):
        with self.assertRaises(gc.ShaderError) as cm:
            gc.wgsl_entry_points("@vertex fn vs() {}\n/* mở /* lồng */\n")
        self.assertIn("dòng 2", str(cm.exception))
        with self.assertRaises(gc.ShaderError):
            gc.wgsl_entry_points("/*")
        tree = {**SHADER_TREE, f"{SRC}/gfx/a.wgsl": SHADER_TREE[f"{SRC}/gfx/a.wgsl"] + "/* không đóng\n"}
        with tempfile.TemporaryDirectory() as d:
            make(d, tree)
            with self.assertRaises(gc.ShaderError) as cm:
                gc.build_model(Path(d))
            self.assertIn("src/gfx/a.wgsl", str(cm.exception))
            for extra in ((), ("--check",)):
                with self.subTest(extra=extra):
                    r = subprocess.run([sys.executable, str(SCRIPT), "--root", d, *extra], capture_output=True, text=True, encoding="utf-8", timeout=CLI_TIMEOUT)
                    self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
                    self.assertIn("src/gfx/a.wgsl", r.stderr)
                    self.assertIn("không đóng", r.stderr)
            self.assertFalse((Path(d) / "docs").exists())

    def test_shader_schema_is_enforced(self):
        with tempfile.TemporaryDirectory() as d:
            data = gc.build_model(make(d, SHADER_TREE))
        self.assertEqual(gc.schema_errors(data), [])
        for change, key in [
            (lambda x: x["shaders"][0]["entry_points"][0].__setitem__("stage", "geometry"), "stage"),
            (lambda x: x["shaders"][0]["used_by"][0].__setitem__("class", "planned"), "class"),
            (lambda x: x["shaders"][0]["used_by"][0].pop("item"), "item"),
            (lambda x: x["shaders"][0].pop("entry_points"), "entry_points"),
            (lambda x: x["modules"][0].__setitem__("doc_items", [1]), "doc_items"),
            (lambda x: x["modules"][0].__setitem__("file_groups", [{"title": "t"}]), "files"),
            (lambda x: x["module_groups"][0].__setitem__("modules", [2]), "modules"),
            (lambda x: x["modules"][0]["files"][0].pop("doc_items"), "doc_items"),
        ]:
            with self.subTest(key=key):
                bad = json.loads(json.dumps(data))
                change(bad)
                errs = gc.schema_errors(bad)
                self.assertTrue(any(key in e for e in errs), errs)


API_LINK = re.compile(r"`([^`]+)` \[L(\d+)\]\(\.\./(crates/macon-engine/[^)#]+)#L(\d+)\)")


def api_link_errors(md, root):
    """Lỗi của mọi liên kết API `` `Tên` [Ln](../<tệp>#Ln) `` trong `md` (gốc repo `root`): nhãn và neo lệch nhau,
    dòng ngoài tệp, hoặc dòng đích không chứa tên khai báo như một định danh (khai báo `pub`, hoặc lá `pub use`)."""
    errors = []
    for name, label, path, anchor in API_LINK.findall(md):
        lines = (Path(root) / path).read_text(encoding="utf-8").split("\n")
        n = int(anchor)
        if label != anchor:
            errors.append(f"{name}: nhãn L{label} khác neo #L{anchor} ({path})")
        elif not 1 <= n <= len(lines):
            errors.append(f"{name}: {path}:{n} ngoài tệp ({len(lines)} dòng)")
        elif not re.search(rf"(?<!\w){re.escape(name)}(?!\w)", lines[n - 1]):
            errors.append(f"{name}: {path}:{n} không chứa tên khai báo: {lines[n - 1].strip()!r}")
    return errors


class LineLinks(unittest.TestCase):
    """(e) của review CODEMAP: mục API có liên kết tới dòng, tương đối từ thư mục của tệp Markdown."""

    def test_links_follow_the_output_directory(self):
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            r = subprocess.run([sys.executable, str(SCRIPT), "--root", d, "--out", str(Path(d) / "map.md")], capture_output=True, text=True, encoding="utf-8", timeout=CLI_TIMEOUT)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            md = (Path(d) / "map.md").read_text(encoding="utf-8")
            self.assertIn("`Api` [L8](crates/macon-engine/src/api.rs#L8)", md)
            self.assertIn("[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)", md)
            r = subprocess.run([sys.executable, str(SCRIPT), "--root", d], capture_output=True, text=True, encoding="utf-8", timeout=CLI_TIMEOUT)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn("`Api` [L8](../crates/macon-engine/src/api.rs#L8)", (Path(d) / "docs/CODEMAP.md").read_text(encoding="utf-8"))

    def test_every_api_link_of_the_real_map_points_at_its_declaration(self):
        md = gc.render(REPO)
        self.assertEqual(len(API_LINK.findall(md)), len(re.findall(r"\]\(\.\./crates/macon-engine/[^)#]+#L\d+\)", md)))
        self.assertGreater(len(API_LINK.findall(md)), 100)
        self.assertEqual(api_link_errors(md, REPO), [])

    def test_shifted_api_link_is_reported(self):
        # review docarch r1 (7): liên kết lệch dòng mà vẫn trong tệp phải làm test đỏ
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            md = gc.render(Path(d))
            self.assertIn("`Api` [L8](../crates/macon-engine/src/api.rs#L8)", md)
            self.assertEqual(api_link_errors(md, Path(d)), [])
            shifted = md.replace("`Api` [L8](../crates/macon-engine/src/api.rs#L8)", "`Api` [L9](../crates/macon-engine/src/api.rs#L9)")
            errors = api_link_errors(shifted, Path(d))
        self.assertEqual(len(errors), 1, errors)
        self.assertIn("Api", errors[0])
        self.assertIn("api.rs:9", errors[0])

    def test_no_relative_path_is_a_named_error_not_a_guess(self):
        # review docarch r1 (5): khác ổ đĩa (Windows) `relpath` ném ValueError; trước đây rơi về "..", liên kết sai im lặng
        no_rel = mock.patch.object(gc.os.path, "relpath", side_effect=ValueError("path is on mount 'D:', start on mount 'C:'"))
        with tempfile.TemporaryDirectory() as d:
            make(d, BASE)
            out_dir = Path(d) / "other"
            with no_rel, self.assertRaises(gc.RelativeLinkError) as cm:
                gc.relative_link_prefix(d, out_dir)
            self.assertIn(os.path.abspath(d), str(cm.exception))
            self.assertIn(os.path.abspath(out_dir), str(cm.exception))
            out, err = io.StringIO(), io.StringIO()
            with contextlib.ExitStack() as stack:
                stack.enter_context(no_rel)
                stack.enter_context(contextlib.redirect_stdout(out))
                stack.enter_context(contextlib.redirect_stderr(err))
                code = gc.main(["--root", d, "--out", str(out_dir / "map.md")])
            self.assertEqual(code, 2, err.getvalue())
            self.assertIn("liên kết tương đối", err.getvalue())
            self.assertIn(os.path.abspath(d), err.getvalue())
            self.assertIn(os.path.abspath(out_dir), err.getvalue())
            self.assertFalse(out_dir.exists())
            self.assertFalse((Path(d) / "docs").exists())


class DocBlock(unittest.TestCase):
    def test_doc_block_stops_at_code_and_skips_inner_attributes(self):
        self.assertEqual(gc.doc_block("#![forbid(unsafe_code)]\n//! Một\n//!\n//! Hai\nuse x;\n//! không tính\n"), ["Một", "", "Hai"])
        self.assertEqual(gc.doc_block("use x;\n//! muộn\n"), [])


if __name__ == "__main__":
    unittest.main()
