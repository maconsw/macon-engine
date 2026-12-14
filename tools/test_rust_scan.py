"""Test cho tools/rust_scan.py: bộ quét văn bản Rust dùng chung (cây giả trong thư mục tạm; không cần cargo).

Mỗi dạng đường dẫn có một test riêng: bỏ cách xử lý dạng đó trong `rust_scan` (đột biến) thì test của nó đỏ.
"""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rust_scan as rs  # noqa: E402


def write_tree(root, files):
    root = Path(root)
    for rel, content in files.items():
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(content, encoding="utf-8", newline="")
    return root


class Mask(unittest.TestCase):
    def test_same_length_and_newlines_kept(self):
        text = 'let a = "x\ny"; // c\n/* d\n e */ let b = \'{\';\n'
        m = rs.mask(text)
        self.assertEqual(len(m), len(text))
        self.assertEqual(m.count("\n"), text.count("\n"))

    def test_line_block_and_nested_block_comments_are_blanked(self):
        m = rs.mask("a // crate::x\nb /* crate::y /* crate::z */ crate::w */ c\n")
        self.assertNotIn("crate", m)
        self.assertIn("a", m)
        self.assertIn("c", m)

    def test_doc_comments_are_blanked(self):
        self.assertNotIn("crate", rs.mask("/// [`crate::x`]\n//! crate::y\nfn f() {}\n"))

    def test_string_contents_blanked_but_quotes_kept(self):
        m = rs.mask('let s = "crate::x { // not a comment";\nlet t = 1;\n')
        self.assertNotIn("crate", m)
        self.assertIn('""', m.replace(" ", ""))
        self.assertIn("let t = 1;", m)

    def test_escaped_quote_in_string(self):
        m = rs.mask('let s = "a\\"crate::x"; crate::y::f();\n')
        self.assertNotIn("crate::x", m)
        self.assertIn("crate::y", m)

    def test_raw_and_byte_strings(self):
        m = rs.mask('let a = r#"crate::x "quoted" "#; let b = br"crate::y"; let c = b"crate::z"; crate::k::f();\n')
        self.assertNotIn("crate::x", m)
        self.assertNotIn("crate::y", m)
        self.assertNotIn("crate::z", m)
        self.assertIn("crate::k", m)

    def test_char_literals_with_braces_are_blanked_but_lifetimes_kept(self):
        m = rs.mask("fn f<'a>(x: &'a str) -> char { if x.is_empty() { '{' } else { '\\'' } }\n")
        self.assertEqual(m.count("{"), m.count("}"))
        self.assertIn("'a", m)

    def test_identifier_ending_in_r_is_not_raw_string(self):
        m = rs.mask('let bar = 1; let s = "q"; crate::x::f();\n')
        self.assertIn("crate::x", m)


class CfgTest(unittest.TestCase):
    def strip(self, text):
        return rs.strip_cfg_test(rs.mask(text))

    def test_inline_test_module_removed_lines_kept(self):
        text = "#[cfg(test)]\nmod tests {\n    use crate::b::X;\n    fn t() { if true {} }\n}\nuse crate::c::Y;\n"
        out = self.strip(text)
        self.assertNotIn("crate::b", out)
        self.assertIn("crate::c", out)
        self.assertEqual(out.count("\n"), text.count("\n"))

    def test_test_only_use_fn_impl_and_statement_removed(self):
        text = (
            "#[cfg(test)]\nuse crate::a::A;\n"
            "#[cfg(test)]\n#[derive(Debug)]\nfn helper() { crate::b::f(); }\n"
            "#[cfg(test)]\nimpl X { fn g() { crate::c::f(); } }\n"
            "fn prod() {\n    #[cfg(test)]\n    crate::d::note();\n    crate::e::run();\n}\n"
        )
        out = self.strip(text)
        for gone in ("crate::a", "crate::b", "crate::c", "crate::d"):
            self.assertNotIn(gone, out)
        self.assertIn("crate::e", out)

    def test_test_only_struct_field_removed(self):
        out = self.strip("struct S {\n    #[cfg(test)]\n    probe: crate::a::P,\n    real: crate::b::R,\n}\n")
        self.assertNotIn("crate::a", out)
        self.assertIn("crate::b", out)

    def test_other_cfg_forms_are_kept(self):
        out = self.strip("#[cfg(not(test))]\nuse crate::a::A;\n#[cfg(any(test, feature = \"x\"))]\nuse crate::b::B;\n")
        self.assertIn("crate::a", out)
        self.assertIn("crate::b", out)

    def test_test_only_const_static_and_let_with_several_blocks_removed_entirely(self):
        # hồi quy Codex codemap-r1: điểm kết thúc theo loại mục; `}` đầu tiên không kết thúc `const`/`static`/`let`
        text = (
            "#[cfg(test)]\nconst N: usize = if true { 1 } else { crate::a::N };\n"
            "#[cfg(test)]\nstatic S: X = X { v: 1 }.with(crate::b::Y);\n"
            "fn f() {\n    #[cfg(test)]\n    let v = match k { 0 => { 1 } _ => { crate::c::g() } };\n    crate::e::run();\n}\n"
            "#[cfg(test)]\npub(crate) type T = [u8; { 2 }];\nconst M: usize = crate::d::M;\n"
        )
        out = self.strip(text)
        for gone in ("crate::a", "crate::b", "crate::c", "else", "with", "match"):
            self.assertNotIn(gone, out)
        self.assertIn("crate::d", out)
        self.assertIn("crate::e", out)
        self.assertEqual(out.count("\n"), text.count("\n"))

    def test_block_items_still_end_at_their_block(self):
        out = self.strip("#[cfg(test)]\nfn t() -> [u8; 2] { [0; 2] }\nuse crate::a::A;\n#[cfg(test)]\nstruct P(u8);\nuse crate::b::B;\n")
        self.assertIn("crate::a", out)
        self.assertIn("crate::b", out)

    def test_semicolon_item_never_strips_past_its_enclosing_block(self):
        out = self.strip("fn f() { #[cfg(test)] let x = 1 }\nuse crate::a::A;\n")  # thiếu `;` (mã sai): dừng ở `}`
        self.assertIn("crate::a", out)

    def test_file_level_cfg_test(self):
        self.assertTrue(rs.file_is_cfg_test(rs.mask("//! Doc.\n#![cfg(test)]\nuse crate::a::A;\n")))
        self.assertTrue(rs.file_is_cfg_test(rs.mask("//! Doc.\n#![allow(dead_code)]\n# ! [cfg(test)]\nuse crate::a::A;\n")))
        self.assertFalse(rs.file_is_cfg_test(rs.mask("//! Doc.\n#![forbid(unsafe_code)]\n")))

    def test_inner_cfg_test_inside_inline_module_covers_only_that_block(self):
        # hồi quy Codex codemap-r2 (chặn): thuộc tính của `fixture` không áp cho cả tệp
        text = "mod fixture {\n    //! Khối thử.\n    #![allow(unused)]\n    #![cfg(test)]\n    use crate::a::A;\n}\nuse crate::b::B;\n"
        self.assertFalse(rs.file_is_cfg_test(rs.mask(text)))
        out = self.strip(text)
        self.assertNotIn("crate::a", out)
        self.assertIn("crate::b", out)
        self.assertEqual(out.count("{"), 1)  # giữ ngoặc của khối

    def test_inner_cfg_test_that_is_not_leading_has_no_scope(self):
        # rustc chỉ nhận thuộc tính trong ở đầu tệp/khối; ở chỗ khác: coi là production (không bỏ sót cạnh)
        text = "use crate::a::A;\n#![cfg(test)]\nmod m {\n    use crate::b::B;\n    #![cfg(test)]\n}\n"
        self.assertFalse(rs.file_is_cfg_test(rs.mask(text)))
        out = self.strip(text)
        self.assertIn("crate::a", out)
        self.assertIn("crate::b", out)

    def test_inner_cfg_test_in_fn_body_keeps_the_signature(self):
        # bảo thủ có ghi rõ (đầu rust_scan.py): chỉ bỏ thân khối, chữ ký vẫn được quét
        out = self.strip("fn f() -> crate::a::R {\n    #![cfg(test)]\n    crate::b::g()\n}\nuse crate::c::C;\n")
        self.assertIn("crate::a", out)
        self.assertNotIn("crate::b", out)
        self.assertIn("crate::c", out)

    def test_test_only_field_with_several_type_parameters(self):
        # hồi quy Codex codemap-r2: `,` giữa hai tham số kiểu không kết thúc trường; trường production kế tiếp giữ
        cases = {
            "struct S {\n    #[cfg(test)]\n    probe: Result<(), crate::a::P>,\n    real: crate::b::R,\n}\n": None,
            "struct S {\n    #[cfg(test)] pub(crate) f: Box<dyn Fn(u8, u16) -> crate::a::P>,\n    g: HashMap<u8, crate::b::R>,\n}\n": None,
            "struct T(#[cfg(test)] Result<u8, crate::a::P>, crate::b::R);\n": None,
            "fn f(#[cfg(test)] p: Result<(), Vec<crate::a::P>>, q: crate::b::R) {}\n": None,
            "enum E {\n    V { #[cfg(test)] a: Result<(), crate::a::P>, b: crate::b::R },\n    W(#[cfg(test)] Option<(u8, crate::a::P)>, crate::b::R),\n}\n": None,
            "union U {\n    #[cfg(test)]\n    a: ManuallyDrop<Result<(), crate::a::P>>,\n    b: crate::b::R,\n}\n": None,
        }
        for text in cases:
            with self.subTest(text=text):
                out = self.strip(text)
                self.assertNotIn("crate::a", out)
                self.assertIn("crate::b", out)

    def test_less_than_outside_type_lists_is_a_comparison(self):
        # nhánh `match`, trường của biểu thức struct, cấp biến thể `enum`: `<` không mở tham số kiểu
        cases = (
            "fn f(x: u8) {\n    match x {\n        #[cfg(test)]\n        0 => x < crate::a::L,\n        _ => crate::b::g(),\n    };\n}\n",
            "fn f() {\n    let s = S { #[cfg(test)] a: x < crate::a::L, b: crate::b::f() };\n}\n",
            "enum E {\n    #[cfg(test)]\n    A = 1 << 2,\n    B(crate::b::R),\n}\n",
        )
        for text in cases:
            with self.subTest(text=text):
                out = self.strip(text)
                self.assertIn("crate::b", out)


class UseTree(unittest.TestCase):
    def paths(self, text):
        return [(p.segments, p.alias) for p in rs.paths_in(rs.mask(text))]

    def test_plain_group_nested_alias_glob_and_self(self):
        got = self.paths("use crate::{a, b::c, d::{e as f, *}, g::{self}};")
        self.assertIn((["crate", "a"], None), got)
        self.assertIn((["crate", "b", "c"], None), got)
        self.assertIn((["crate", "d", "e"], "f"), got)
        self.assertIn((["crate", "d", "*"], None), got)
        self.assertIn((["crate", "g", "self"], None), got)

    def test_super_chain_and_self(self):
        got = self.paths("use super::super::x::Y; fn f() { self::z::g(); }")
        self.assertIn((["super", "super", "x", "Y"], None), got)
        self.assertIn((["self", "z", "g"], None), got)

    def test_whitespace_and_newlines_inside_path(self):
        got = self.paths("use crate ::\n    a :: B;")
        self.assertIn((["crate", "a", "B"], None), got)

    def test_self_receiver_and_capital_self_are_not_paths(self):
        self.assertEqual(self.paths("fn f(&self) { self.x(); Self::new(); }"), [])

    def test_pub_crate_visibility_is_not_a_path(self):
        self.assertEqual(self.paths("pub(crate) fn f() {}\npub(super) struct S;\n"), [])


def crate(files):
    d = tempfile.TemporaryDirectory()
    root = write_tree(d.name, files)
    return d, rs.Crate(root)


class ModTree(unittest.TestCase):
    def test_file_with_sibling_dir_without_mod_rs(self):
        d, c = crate({
            "lib.rs": "mod dmg;\n", "dmg.rs": "pub(crate) mod merge;\n#[cfg(test)]\nmod tests;\n",
            "dmg/merge.rs": "#[cfg(test)]\nmod tests;\n", "dmg/merge/tests.rs": "", "dmg/tests.rs": "",
        })
        with d:
            self.assertEqual(c.module_of("dmg/merge/tests.rs"), "dmg")
            self.assertEqual(c.file("dmg/merge.rs").modpath, ["dmg", "merge"])
            self.assertEqual(c.file("dmg/merge/tests.rs").modpath, ["dmg", "merge", "tests"])
            self.assertTrue(c.file("dmg/merge/tests.rs").test_only)
            self.assertTrue(c.file("dmg/tests.rs").test_only)
            self.assertFalse(c.file("dmg/merge.rs").test_only)
            self.assertEqual(sorted(c.modules), ["dmg"])

    def test_mod_rs_layout(self):
        d, c = crate({"lib.rs": "pub mod big;\n", "big/mod.rs": "mod part;\n", "big/part.rs": ""})
        with d:
            self.assertEqual(c.file("big/part.rs").modpath, ["big", "part"])
            self.assertEqual(c.modules["big"].root.name, "mod.rs")

    def test_test_only_propagates_to_children(self):
        d, c = crate({"lib.rs": "mod a;\n", "a.rs": "#[cfg(test)]\nmod t;\n", "a/t.rs": "mod deeper;\n", "a/t/deeper.rs": ""})
        with d:
            self.assertTrue(c.file("a/t/deeper.rs").test_only)

    def test_declaration_inside_inline_mod(self):
        d, c = crate({"lib.rs": "mod a;\n", "a.rs": "mod inner {\n    mod leaf;\n}\n", "a/inner/leaf.rs": ""})
        with d:
            self.assertEqual(c.file("a/inner/leaf.rs").modpath, ["a", "inner", "leaf"])

    def test_path_attribute_assigns_file_to_declaring_module(self):
        d, c = crate({
            "lib.rs": "mod a;\nmod shared;\n", "shared.rs": "",
            "a.rs": '#[allow(dead_code)]\n#[path = "shared/impl_a.rs"]\nmod imp;\n', "shared/impl_a.rs": "use crate::b::X;\n",
        })
        with d:
            self.assertEqual(c.module_of("shared/impl_a.rs"), "a")
            self.assertEqual(c.file("shared/impl_a.rs").modpath, ["a", "imp"])

    def test_path_attribute_outside_src(self):
        d, c = crate({"src/lib.rs": "mod a;\n", "src/a.rs": '#[cfg(test)]\n#[path = "../examples/w.rs"]\nmod w;\n', "examples/w.rs": ""})
        with d:
            src = Path(d.name) / "src"
            c = rs.Crate(src)
            f = c.file("../examples/w.rs")
            self.assertEqual(f.modpath, ["a", "w"])
            self.assertTrue(f.test_only)

    def test_path_attribute_on_lib_declaration(self):
        d, c = crate({"lib.rs": '#[path = "impl/core_impl.rs"]\nmod core;\n', "impl/core_impl.rs": "mod sub;\n", "impl/sub.rs": ""})
        with d:
            self.assertEqual(c.module_of("impl/core_impl.rs"), "core")
            self.assertEqual(c.file("impl/sub.rs").modpath, ["core", "sub"])  # tệp nạp bằng #[path] xử lý như mod.rs

    def test_undeclared_files_fall_back_to_directory(self):
        d, c = crate({"a.rs": "", "a/x.rs": ""})
        with d:
            self.assertEqual(c.module_of("a/x.rs"), "a")
            self.assertFalse(c.file("a/x.rs").declared)

    def test_directory_without_root_file_is_not_a_module(self):
        d, c = crate({"lib.rs": "", "shaders/a.rs": ""})
        with d:
            self.assertNotIn("shaders", c.modules)

    def test_inline_modules_in_lib_rs_are_top_level_modules(self):
        # hồi quy Codex codemap-r1: `mod gpu { .. }` nội tuyến ở lib.rs là module cấp cao; tệp con theo thư mục
        d, c = crate({
            "lib.rs": "pub mod gpu {\n    pub mod inner {\n        pub mod deep;\n    }\n}\nfn f() {\n    mod local {}\n}\n",
            "gpu/inner/deep.rs": "",
        })
        with d:
            self.assertIn("gpu", c.modules)
            self.assertNotIn("local", c.modules)  # `mod` trong thân hàm không phải module cấp cao
            self.assertEqual(c.modules["gpu"].visibility, "pub")
            self.assertIsNotNone(c.modules["gpu"].inline)
            self.assertEqual(c.file("gpu/inner/deep.rs").modpath, ["gpu", "inner", "deep"])
            self.assertEqual(c.module_of("gpu/inner/deep.rs"), "gpu")

    def test_file_loaded_twice_keeps_every_context(self):
        # hồi quy Codex codemap-r1: tệp nạp cả dưới `#[cfg(test)] #[path]` lẫn production, theo cả hai thứ tự
        fixture = '#[cfg(test)]\n#[path = "runtime/worker.rs"]\nmod fixture;\n'
        for lib in (fixture + "mod runtime;\n", "mod runtime;\n" + fixture):
            with self.subTest(lib=lib):
                d, c = crate({"lib.rs": lib, "runtime/mod.rs": "mod worker;\n", "runtime/worker.rs": ""})
                with d:
                    f = c.file("runtime/worker.rs")
                    self.assertEqual(sorted((x.modpath, x.test_only) for x in f.contexts), [(["fixture"], True), (["runtime", "worker"], False)])
                    self.assertFalse(f.test_only)
                    self.assertEqual(f.module, "runtime")

    def test_children_are_resolved_per_context(self):
        # nạp bằng `#[path]` (như mod.rs: con cạnh tệp) và bằng `mod worker;` (con trong `worker/`)
        d, c = crate({
            "lib.rs": '#[path = "runtime/worker.rs"]\nmod fixture;\nmod runtime;\n', "runtime/mod.rs": "mod worker;\n",
            "runtime/worker.rs": "mod part;\n", "runtime/part.rs": "", "runtime/worker/part.rs": "",
        })
        with d:
            self.assertEqual([x.modpath for x in c.file("runtime/part.rs").contexts], [["fixture", "part"]])
            self.assertEqual([x.modpath for x in c.file("runtime/worker/part.rs").contexts], [["runtime", "worker", "part"]])

    def test_two_top_level_modules_sharing_one_root_file_both_list_it(self):
        # hồi quy Codex codemap-r2: `#[path = "shared.rs"] mod a;` và `mod b;` cùng tệp gốc: tệp có ở cả hai module
        d, c = crate({"lib.rs": '#[path = "shared.rs"]\nmod a;\n#[cfg(test)]\n#[path = "shared.rs"]\nmod b;\n', "shared.rs": ""})
        with d:
            f = c.file("shared.rs")
            self.assertEqual([m.name for m in c.modules["a"].files], ["shared.rs"])
            self.assertEqual([m.name for m in c.modules["b"].files], ["shared.rs"])
            self.assertEqual((f.class_in("a"), f.class_in("b")), ("production", "test-only"))
            self.assertEqual((c.modules["a"].test_only, c.modules["b"].test_only), (False, True))

    def test_self_including_path_does_not_loop(self):
        d, c = crate({"lib.rs": "mod a;\n", "a.rs": '#[path = "a.rs"]\nmod again;\n'})
        with d:
            self.assertEqual([x.modpath for x in c.file("a.rs").contexts], [["a"]])

    def test_lib_reexports(self):
        d, c = crate({"lib.rs": "mod rt;\npub use rt::{clock, input::Key as K};\npub use error::Error;\npub mod error;\n", "rt.rs": "", "error.rs": ""})
        with d:
            self.assertEqual(c.lib_reexports, {"clock": "rt", "K": "rt", "Error": "error"})


class Edges(unittest.TestCase):
    """Mỗi dạng một test. Đột biến bỏ dạng nào thì test của dạng đó đỏ."""

    def edges(self, files):
        files = {"lib.rs": "".join(f"mod {Path(k).parts[0].removesuffix('.rs')};\n" for k in files if "/" not in k), **files}
        d, c = crate(files)
        with d:
            return {k: [(Path(p).name, line) for p, line in v] for k, v in rs.module_edges(c).items()}

    def test_explicit_crate_path(self):
        self.assertIn(("a", "b"), self.edges({"a.rs": "use crate::b::X;\n", "b.rs": ""}))

    def test_group_import(self):
        e = self.edges({"a.rs": "use crate::{b, c::d::E};\n", "b.rs": "", "c.rs": ""})
        self.assertIn(("a", "b"), e)
        self.assertIn(("a", "c"), e)

    def test_absolute_path_in_expression(self):
        self.assertIn(("a", "b"), self.edges({"a.rs": "fn f() { let _ = crate::b::g(); }\n", "b.rs": ""}))

    def test_super_from_top_level_module_reaches_sibling(self):
        self.assertIn(("a", "b"), self.edges({"a.rs": "use super::b::X;\n", "b.rs": ""}))

    def test_super_super_from_submodule(self):
        e = self.edges({"a.rs": "mod inner;\n", "a/inner.rs": "use super::super::b::X;\n", "b.rs": ""})
        self.assertEqual(e.get(("a", "b")), [("inner.rs", 1)])

    def test_super_inside_inline_mod_stays_in_module(self):
        self.assertEqual(self.edges({"a.rs": "mod probe {\n    use super::X;\n}\npub struct X;\n", "b.rs": ""}), {})

    def test_self_path(self):
        # `self::x` trong mod.rs gốc là module con của chính nó: không có cạnh; trong lib thì không xét
        self.assertEqual(self.edges({"a/mod.rs": "mod x;\nuse self::x::Y;\n", "a/x.rs": "pub struct Y;\n"}), {})

    def test_self_path_through_inline_mod_then_super(self):
        self.assertIn(("a", "b"), self.edges({"a.rs": "mod m {\n    pub use self::super::super::b::X;\n}\n", "b.rs": ""}))

    def test_alias_of_crate_root_then_used(self):
        e = self.edges({"a.rs": "use crate as root;\nfn f() { root::b::g(); }\n", "b.rs": ""})
        self.assertEqual(e.get(("a", "b")), [("a.rs", 2)])

    def test_alias_of_super_root_then_used(self):
        e = self.edges({"a.rs": "use super as up;\nfn f() { up::b::g(); }\n", "b.rs": ""})
        self.assertIn(("a", "b"), e)

    def test_alias_of_module_adds_usage_sites(self):
        e = self.edges({"a.rs": "use crate::b as bb;\n\nfn f() { bb::g(); }\n", "b.rs": ""})
        self.assertEqual(e.get(("a", "b")), [("a.rs", 1), ("a.rs", 3)])

    def test_pub_use_reexport_is_an_edge(self):
        self.assertIn(("a", "b"), self.edges({"a.rs": "pub use crate::b::Thing;\n", "b.rs": ""}))

    def test_name_reexported_at_crate_root_resolves_to_its_module(self):
        files = {"lib.rs": "mod a;\npub mod error;\npub use error::Error;\n", "a.rs": "fn f() -> crate::Error { todo!() }\n", "error.rs": ""}
        d, c = crate(files)
        with d:
            self.assertIn(("a", "error"), rs.module_edges(c))

    def test_path_attribute_file_counts_for_declaring_module(self):
        files = {"lib.rs": "mod a;\nmod b;\nmod shared;\n", "a.rs": '#[path = "shared/x.rs"]\nmod x;\n', "shared/x.rs": "use crate::b::Y;\n", "b.rs": "", "shared.rs": ""}
        d, c = crate(files)
        with d:
            e = rs.module_edges(c)
            self.assertIn(("a", "b"), e)
            self.assertNotIn(("shared", "b"), e)

    def test_glob_use_is_an_edge(self):
        self.assertIn(("a", "b"), self.edges({"a.rs": "use crate::b::*;\n", "b.rs": ""}))

    def test_glob_of_crate_root_via_super_is_not_an_edge(self):
        self.assertEqual(self.edges({"a.rs": "use super::*;\n", "b.rs": ""}), {})

    def test_macro_crate_path_counts(self):
        self.assertIn(("a", "b"), self.edges({"a.rs": "macro_rules! m { () => { $crate::b::f() }; }\n", "b.rs": ""}))

    def test_comments_strings_and_cfg_test_are_ignored(self):
        files = {
            "a.rs": '// crate::b::X\n/* crate::b::Y */\nconst S: &str = "crate::b::Z";\n#[cfg(test)]\nmod tests {\n    use crate::b::W;\n}\n#[cfg(test)]\nuse crate::b::V;\n',
            "b.rs": "",
        }
        self.assertEqual(self.edges(files), {})

    def test_out_of_line_cfg_test_module_file_is_ignored(self):
        files = {"lib.rs": "mod a;\nmod b;\n", "a.rs": "#[cfg(test)]\nmod tests;\n", "a/tests.rs": "use crate::b::X;\n", "b.rs": ""}
        d, c = crate(files)
        with d:
            self.assertEqual(rs.module_edges(c), {})
            self.assertIn(("a", "b"), rs.module_edges(c, include_tests=True))

    def test_reference_to_own_module_and_unknown_names_are_not_edges(self):
        self.assertEqual(self.edges({"a.rs": "use crate::a::X;\nuse crate::nothing::Y;\nuse crate::some_macro;\n"}), {})

    def test_file_loaded_in_test_and_production_yields_production_edge_in_either_order(self):
        # hồi quy Codex codemap-r1 (chặn 1): bản nạp test-only khai báo trước không được che bản production
        fixture = '#[cfg(test)]\n#[path = "runtime/worker.rs"]\nmod fixture;\n'
        for lib in (fixture + "mod runtime;\nmod platform;\n", "mod runtime;\nmod platform;\n" + fixture):
            with self.subTest(lib=lib):
                files = {"lib.rs": lib, "runtime/mod.rs": "mod worker;\n", "runtime/worker.rs": "use crate::platform::Window;\n", "platform.rs": ""}
                d, c = crate(files)
                with d:
                    e = rs.module_edges(c)
                    self.assertEqual({k: [(Path(p).name, n) for p, n in v] for k, v in e.items()}, {("runtime", "platform"): [("worker.rs", 1)]})
                    self.assertIn(("fixture", "platform"), rs.module_edges(c, include_tests=True))

    def test_inline_target_module_in_lib_rs(self):
        # hồi quy Codex codemap-r1 (chặn 2): đích là `mod gpu { }` nội tuyến ở lib.rs, kể cả mod nội tuyến lồng
        files = {
            "lib.rs": "mod runtime;\nmod gpu {\n    pub fn draw() {}\n    pub mod inner {\n        pub fn d() {}\n    }\n}\n",
            "runtime.rs": "fn f() { crate::gpu::draw(); }\nfn g() { crate::gpu::inner::d(); }\n",
        }
        d, c = crate(files)
        with d:
            e = rs.module_edges(c)
            self.assertEqual([(Path(p).name, n) for p, n in e[("runtime", "gpu")]], [("runtime.rs", 1), ("runtime.rs", 2)])

    def test_code_inside_inline_module_in_lib_rs_belongs_to_that_module(self):
        files = {
            "lib.rs": "mod platform;\nmod runtime {\n    mod inner {\n        use crate::platform::W;\n        use super::super::platform::V;\n    }\n}\nuse platform::Z;\n",
            "platform.rs": "",
        }
        d, c = crate(files)
        with d:
            e = rs.module_edges(c)
            self.assertEqual({k: [(Path(p).name, n) for p, n in v] for k, v in e.items()}, {("runtime", "platform"): [("lib.rs", 4), ("lib.rs", 5)]})

    def test_conservative_mode_keeps_names_the_old_scanner_saw(self):
        # chế độ của check_boundaries: tên theo chữ sau `crate::` và module theo đường dẫn tệp không bị bỏ
        files = {
            "lib.rs": "mod runtime;\nmod platform;\npub use platform as gpu;\nmacro_rules! m { () => { mod hidden {} } }\n",
            "runtime.rs": "fn f() { crate::gpu::draw(); crate::hidden::x(); }\n",
            "platform.rs": '#[path = "runtime/shim.rs"]\nmod shim;\n',
            "runtime/shim.rs": "use crate::platform::W;\n",
        }
        d, c = crate(files)
        with d:
            plain = rs.module_edges(c)
            safe = rs.module_edges(c, conservative=True)
            self.assertNotIn(("runtime", "hidden"), plain)
            for edge in (("runtime", "gpu"), ("runtime", "hidden"), ("runtime", "platform")):
                self.assertIn(edge, safe)
            self.assertIn(("shim.rs", 1), [(Path(p).name, n) for p, n in safe[("runtime", "platform")]])
            self.assertTrue(set(plain) <= set(safe))

    def test_sites_are_sorted_and_unique(self):
        e = self.edges({"a.rs": "use crate::b::{X, Y};\nfn f() { crate::b::g(); crate::b::h(); }\n", "b.rs": ""})
        self.assertEqual(e[("a", "b")], [("a.rs", 1), ("a.rs", 2)])


class Items(unittest.TestCase):
    def scan(self, text, test_only=False):
        return rs.scan_file_items(text, file_test_only=test_only)

    def test_top_level_items_with_line_and_visibility(self):
        items, _ = self.scan("pub struct A;\n\npub(crate) fn b() {}\nfn private() {}\npub const fn c() {}\npub unsafe extern \"C\" fn d() {}\n")
        got = [(i.kind, i.name, i.line, i.vis) for i in items]
        self.assertEqual(got, [("struct", "A", 1, "pub"), ("fn", "b", 3, "pub(crate)"), ("fn", "c", 5, "pub"), ("fn", "d", 6, "pub")])

    def test_nested_items_are_not_top_level(self):
        items, _ = self.scan("pub mod m {\n    pub struct Inner;\n}\nfn f() {\n    pub struct Local;\n}\n")
        self.assertEqual([(i.kind, i.name) for i in items], [("mod", "m")])

    def test_pub_use_leaves(self):
        items, _ = self.scan("pub use self::x::{A, b::C as D};\npub(crate) use y::E;\n")
        self.assertEqual([(i.kind, i.name, i.line) for i in items], [("use", "A", 1), ("use", "D", 1), ("use", "E", 2)])

    def test_methods_inherent_and_trait_separately(self):
        text = (
            "impl<T: Clone> Foo<T> {\n    pub fn new() -> Self { todo!() }\n    fn private(&self) {}\n    pub(crate) fn inner(&self) {}\n}\n"
            "impl std::fmt::Display for Foo<u8> {\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) }\n}\n"
        )
        _, impls = self.scan(text)
        self.assertEqual(len(impls), 2)
        inh, tr = impls
        self.assertEqual((inh.trait, inh.self_type, inh.line), (None, "Foo", 1))
        self.assertEqual([(m.name, m.line, m.vis) for m in inh.methods], [("new", 2, "pub"), ("private", 3, ""), ("inner", 4, "pub(crate)")])
        self.assertEqual((tr.trait, tr.self_type, tr.line), ("std::fmt::Display", "Foo", 6))
        self.assertEqual([m.name for m in tr.methods], ["fmt"])

    def test_test_only_classes(self):
        text = "pub struct A;\n#[cfg(test)]\npub fn probe() {}\n#[doc(hidden)]\npub fn hidden() {}\nimpl A {\n    #[cfg(test)]\n    pub fn t(&self) {}\n    pub fn p(&self) {}\n}\n"
        items, impls = self.scan(text)
        self.assertEqual({i.name: i.cls for i in items}, {"A": "production", "probe": "test-only", "hidden": "experimental"})
        self.assertEqual({m.name: m.cls for m in impls[0].methods}, {"t": "test-only", "p": "production"})
        items, _ = self.scan("pub struct A;\n", test_only=True)
        self.assertEqual(items[0].cls, "test-only")

    def test_experimental_file_flag(self):
        self.assertTrue(rs.doc_says_experimental(["Gì đó.", "", "Trạng thái: experimental"]))
        self.assertFalse(rs.doc_says_experimental(["# Trạng thái", "Developer Preview"]))

    def test_inner_cfg_test_of_an_impl_body_labels_its_methods(self):
        _, impls = self.scan("impl A {\n    #![cfg(test)]\n    pub fn t(&self) {}\n}\nimpl B {\n    pub fn p(&self) {}\n}\n")
        self.assertEqual([[m.cls for m in im.methods] for im in impls], [["test-only"], ["production"]])


if __name__ == "__main__":
    unittest.main()
