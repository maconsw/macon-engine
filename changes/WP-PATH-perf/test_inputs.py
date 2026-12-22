"""Test của `inputs.py` và của các chỗ gọi nó trong prepare.sh, run.sh (b9 fix8).

Danh sách tệp phải kiểm KHÔNG viết tay: mọi test "đổi một byte" lặp trên chính bảng `KIT_INPUT` mà `inputs.py collect`
sinh từ dep-info, nên thêm một phụ thuộc là thêm một ca. Chạy: python -m unittest discover -s changes/WP-PATH-perf
"""
import contextlib
import hashlib
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
try:
    import inputs
except ImportError:
    inputs = None

BASH = shutil.which("bash")
ENGINE = "crates/macon-engine"
FR = f"{ENGINE}/examples/frame_report.rs"
FIXTURES = f"{ENGINE}/examples/frame_report/path_fixtures.rs"
WORKLOAD = f"{ENGINE}/examples/term_grid_bench/workload.rs"
FONT = f"{ENGINE}/tests/fonts/F.ttf"
PATH_RS = f"{ENGINE}/src/graphics/path.rs"
OFFSCREEN = f"{ENGINE}/src/offscreen.rs"
KIT = "changes/WP-PATH-perf"
# Cây giả; dep-info của example gồm mọi tệp trong COMPILED.
FILES = {
    "Cargo.toml": "[workspace]\n", "Cargo.lock": "# lock\n", "rust-toolchain.toml": "[toolchain]\n",
    "README.md": "readme\n", f"{ENGINE}/Cargo.toml": "[package]\n", f"{ENGINE}/src/lib.rs": "// lib\n",
    PATH_RS: "// path\n", OFFSCREEN: "// offscreen\n", f"{ENGINE}/src/offscreen/gpu.rs": "// gpu\n",
    FR: "fn renderer() {\n    let r = R::new()\n        .with_profile_level(level);\n}\n",
    FIXTURES: "// fixtures\n", WORKLOAD: "// workload\n", FONT: "font\n",
}
COMPILED = [n for n in FILES if n.endswith((".rs", ".ttf"))]
CONFIG_FILES = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", f"{ENGINE}/Cargo.toml"]


def put(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def flip(path):
    """Đổi đúng một byte (giữ độ dài)."""
    with open(path, "rb") as f:
        data = bytearray(f.read())
    data[-1] ^= 1
    with open(path, "wb") as f:
        f.write(data)


def write_manifest(top):
    """`.bench/manifest` như prepare.sh ghi."""
    lines = []
    for d, dirs, files in os.walk(top):
        if d == top and "target" in dirs:
            dirs.remove("target")
        for name in files:
            path = os.path.join(d, name)
            rel = os.path.relpath(path, top).replace("\\", "/")
            if rel != ".bench/manifest":
                with open(path, "rb") as f:
                    lines.append(f"{hashlib.sha256(f.read()).hexdigest()}  ./{rel}\n")
    put(os.path.join(top, ".bench", "manifest"), "".join(sorted(lines)))


class Tree:
    """Cây đo giả trong thư mục tạm: gốc A, và B, A2 khi `abba`."""

    def __init__(self, case, kind="abba"):
        folder = tempfile.TemporaryDirectory()
        case.addCleanup(folder.cleanup)
        self.kind = kind
        # Cha riêng, để cấu hình cargo ở thư mục cha là của test.
        self.parent = os.path.realpath(folder.name)
        self.top = os.path.join(self.parent, "tree")
        self.home = os.path.join(self.parent, "cargo-home")
        os.makedirs(self.home)
        self.dirs = {"A": ""} if kind == "path" else {"A": "", "B": ".bench/main/", "A2": ".bench/a2/"}
        for rel in self.dirs.values():
            for name, text in FILES.items():
                put(os.path.join(self.top, rel + name), text)
        if kind == "path":
            put(os.path.join(self.top, ".bench/a-diff"), f"{FR}\n{FIXTURES}\nREADME.md\n")
        self.out = os.path.join(self.parent, "out")
        os.makedirs(self.out)
        for label, rel in self.dirs.items():
            self.rustc(label, "rustc 1.0\n")
            self.dep(label, COMPILED)
        write_manifest(self.top)

    def path(self, rel):
        return os.path.join(self.top, rel)

    def rustc(self, label, text):
        put(os.path.join(self.out, f"rustc-{label}"), text)

    def dep(self, label, names):
        root = self.path(self.dirs[label]).replace("\\", "/").rstrip("/")
        put(os.path.join(self.out, f"{label}.d"),
            "/t/frame_report: " + " ".join(f"{root}/{n}".replace(" ", "\\ ") for n in names) + "\n")

    def call(self, *args):
        out, err = io.StringIO(), io.StringIO()
        old = os.environ.get("CARGO_HOME")
        os.environ["CARGO_HOME"] = self.home
        try:
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                code = inputs.main(list(args))
        finally:
            if old is None:
                del os.environ["CARGO_HOME"]
            else:
                os.environ["CARGO_HOME"] = old
        return code, out.getvalue(), err.getvalue()

    def verify(self):
        return self.call("verify", self.top)

    def collect(self, config=None):
        args = ["collect", self.top, config or ("path" if self.kind == "path" else "Off")]
        for label, rel in self.dirs.items():
            args += ["--tree", label, rel.rstrip("/") or ".", os.path.join(self.out, f"rustc-{label}"),
                     os.path.join(self.out, f"{label}.d")]
        return self.call(*args)


def table(out):
    """Bảng `KIT_INPUT <cây> <sha> <tên>` ⇒ {(cây, tên): sha}."""
    rows = [line.split(" ", 3) for line in out.splitlines() if line.startswith("KIT_INPUT ")]
    return {(r[1], r[3]): r[2] for r in rows}


def total(out):
    return re.search(r"(?m)^INPUTS_SHA256=([0-9a-f]{64})$", out).group(1)


class InputsTest(unittest.TestCase):
    def setUp(self):
        self.assertIsNotNone(inputs, "thiếu inputs.py")

    def ok(self, result):
        self.assertEqual(result[0], 0, result[1] + result[2])
        return result[1]

    def refused(self, result, *needles):
        self.assertEqual(result[0], 1, result[1] + result[2])
        self.assertNotIn("INPUTS_SHA256=", result[1])
        for n in needles:
            self.assertIn(n, result[2])

    def test_table_is_what_was_compiled_plus_the_build_configuration(self):
        t = Tree(self)
        self.ok(t.verify())
        rows = table(self.ok(t.collect()))
        for label in ("A", "B", "A2"):
            names = {n for lab, n in rows if lab == label}
            self.assertEqual(names, set(COMPILED) | set(CONFIG_FILES) | {"[rustc -vV]"})
        # Tệp không được biên dịch không vào bảng.
        self.assertNotIn(("A", "README.md"), rows)

    def test_a_new_dependency_enters_the_table_by_itself(self):
        t = Tree(self, "path")
        before = total(self.ok(t.collect()))
        put(t.path(f"{ENGINE}/examples/frame_report/new.rs"), "// new\n")
        write_manifest(t.top)
        self.assertEqual(total(self.ok(t.collect())), before)
        t.dep("A", COMPILED + [f"{ENGINE}/examples/frame_report/new.rs"])
        out = self.ok(t.collect())
        self.assertIn(("A", f"{ENGINE}/examples/frame_report/new.rs"), table(out))
        self.assertNotEqual(total(out), before)

    def test_one_byte_of_any_input_changes_the_hash(self):
        # Chế độ path: tệp không có đối chứng trong lượt, nên băm (parser so hai lượt) phải đổi.
        t = Tree(self, "path")
        out = self.ok(t.collect())
        seen = {total(out)}
        names = [n for _, n in table(out)]
        self.assertIn(FIXTURES, names)
        for name in names:
            with self.subTest(file=name):
                p = os.path.join(t.out, "rustc-A") if name.startswith("[") else t.path(name)
                flip(p)
                write_manifest(t.top)
                h = total(self.ok(t.collect()))
                self.assertNotIn(h, seen)
                seen.add(h)
                flip(p)
                write_manifest(t.top)

    def test_one_byte_changed_after_prepare_is_refused(self):
        # Mọi tệp của cây, kể cả tệp không biên dịch và tệp của B, A2; `verify` trước khi dựng, `collect` sau khi dựng.
        t = Tree(self)
        rows = table(self.ok(t.collect()))
        for label, name in rows:
            if name.startswith("["):
                continue
            with self.subTest(tree=label, file=name):
                rel = t.dirs[label] + name
                flip(t.path(rel))
                self.refused(t.verify(), rel)
                self.refused(t.collect(), name)
                flip(t.path(rel))
        flip(t.path("README.md"))
        self.refused(t.verify(), "README.md")
        flip(t.path("README.md"))
        self.ok(t.verify())

    def test_added_or_missing_files_are_refused(self):
        t = Tree(self)
        put(t.path(".cargo/config.toml"), "[build]\n")
        self.refused(t.verify(), ".cargo/config.toml")
        os.remove(t.path(".cargo/config.toml"))
        os.remove(t.path("README.md"))
        self.refused(t.verify(), "README.md")
        os.remove(t.path(".bench/manifest"))
        self.refused(t.verify(), "manifest")
        self.refused(t.collect(), "manifest")

    def test_target_is_not_part_of_the_tree(self):
        t = Tree(self)
        put(t.path("target/A/x"), "x")
        self.ok(t.verify())
        # Chỉ `target` ở gốc: một thư mục `target` khác vẫn bị kiểm.
        put(t.path("crates/target/x"), "x")
        self.refused(t.verify(), "crates/target/x")

    def test_bad_manifest_lines_are_refused(self):
        for bad in ("zz  ./x\n", "\n", "0" * 64 + "  x\n"):
            with self.subTest(line=bad):
                t = Tree(self)
                with open(t.path(".bench/manifest"), encoding="utf-8") as f:
                    good = f.read()
                # Mọi dòng khác đúng: chỉ dòng xấu (hay dòng lặp) làm từ chối.
                put(t.path(".bench/manifest"), good + bad)
                self.refused(t.verify(), "manifest sai dạng")
                put(t.path(".bench/manifest"), good + good.splitlines(True)[0])
                self.refused(t.verify(), "lặp")
                put(t.path(".bench/manifest"), "")
                self.refused(t.verify(), "manifest rỗng")

    def test_a_and_a2_must_have_the_same_inputs(self):
        t = Tree(self)
        for _, name in [k for k in table(self.ok(t.collect())) if k[0] == "A2"]:
            with self.subTest(file=name):
                p = os.path.join(t.out, "rustc-A2") if name.startswith("[") else t.path(t.dirs["A2"] + name)
                flip(p)
                write_manifest(t.top)
                self.refused(t.collect(), "A2", name)
                flip(p)
        write_manifest(t.top)
        t.dep("A2", [n for n in COMPILED if n != FIXTURES])
        self.refused(t.collect(), "A2", FIXTURES)

    def test_b_may_differ_only_in_the_product(self):
        # B khác A ở mã sản phẩm (src, Cargo.*): đó là điều được đo. Mọi đầu vào khác (hình, workload, font, toolchain,
        # rustc) phải giống.
        t = Tree(self)
        product = 0
        for _, name in [k for k in table(self.ok(t.collect())) if k[0] == "B"]:
            with self.subTest(file=name):
                p = os.path.join(t.out, "rustc-B") if name.startswith("[") else t.path(t.dirs["B"] + name)
                flip(p)
                write_manifest(t.top)
                if name.startswith(f"{ENGINE}/src/") or os.path.basename(name) in ("Cargo.toml", "Cargo.lock"):
                    self.ok(t.collect())
                    product += 1
                else:
                    self.refused(t.collect(), "B", name)
                flip(p)
        self.assertEqual(product, 7)
        write_manifest(t.top)
        t.dep("B", [n for n in COMPILED if n != FIXTURES])
        self.refused(t.collect(), "B", FIXTURES)

    def test_auto_allows_only_frame_report_to_differ_from_b(self):
        t = Tree(self)
        flip(t.path(t.dirs["B"] + FR))
        write_manifest(t.top)
        self.refused(t.collect("Off"), FR)
        self.ok(t.collect("Auto"))
        flip(t.path(t.dirs["B"] + FIXTURES))
        write_manifest(t.top)
        self.refused(t.collect("Auto"), FIXTURES)

    def test_path_inputs_outside_the_tools_must_be_those_of_a(self):
        # `.bench/a-diff` = tên tệp HEAD khác A. Tệp biên dịch nằm trong đó mà không phải ví dụ ⇒ không đo mã của A.
        for name in (FONT, OFFSCREEN, "rust-toolchain.toml", f"{ENGINE}/Cargo.toml"):
            with self.subTest(file=name):
                t = Tree(self, "path")
                put(t.path(".bench/a-diff"), f"{FIXTURES}\n{name}\n")
                write_manifest(t.top)
                self.refused(t.collect(), name)
        t = Tree(self, "path")
        os.remove(t.path(".bench/a-diff"))
        write_manifest(t.top)
        self.refused(t.collect(), "a-diff")

    def test_dep_info_is_read_strictly(self):
        t = Tree(self, "path")
        dep = os.path.join(t.out, "A.d")
        # Dạng của rustc (đường dẫn tương đối, dòng `tệp:` rỗng, `# env-dep`), `..`, dấu cách thoát.
        put(t.path(f"{ENGINE}/src/a b.rs"), "// s\n")
        write_manifest(t.top)
        # Tệp sinh lúc dựng: có thật nhưng không trong manifest.
        put(t.path("target/gen.rs"), "// gen\n")
        put(dep, f"/t/x.d: {FR} {ENGINE}/src/../tests/fonts/F.ttf {ENGINE}/src/a\\ b.rs\n\n{FR}:\n# env-dep:X=/y\n")
        names = {n for _, n in table(self.ok(t.collect()))}
        self.assertEqual({n for n in names if n.endswith((".rs", ".ttf"))}, {FR, FONT, f"{ENGINE}/src/a b.rs"})
        for text, needle in (("", "dep-info"), ("/t/x:\n", "dep-info"), ("/t/x: /outside/z.rs\n", "/outside/z.rs"),
                             (f"/t/x: {ENGINE}/src/none.rs\n", "none.rs"), ("/t/x: target/gen.rs\n", "target/gen.rs")):
            with self.subTest(dep=text):
                put(dep, text)
                self.refused(t.collect(), needle)
        os.remove(dep)
        self.refused(t.collect(), "A.d")

    def test_cargo_configuration_outside_the_tree_is_hashed(self):
        t = Tree(self)
        before = total(self.ok(t.collect()))
        put(os.path.join(t.parent, ".cargo", "config.toml"), "[build]\n")
        one = total(self.ok(t.collect()))
        put(os.path.join(t.home, "config.toml"), "[build]\n")
        two = self.ok(t.collect())
        self.assertEqual(len({before, one, total(two)}), 3)
        self.assertIn("[$CARGO_HOME]/config.toml", {n for _, n in table(two)})
        # Tên trong bảng không chứa đường dẫn máy.
        self.assertNotIn(t.parent.replace("\\", "/"), two)

    def test_hash_does_not_depend_on_where_the_tree_is(self):
        self.assertEqual(total(self.ok(Tree(self).collect())), total(self.ok(Tree(self).collect())))

    def test_empty_rustc_version_is_refused(self):
        t = Tree(self)
        for label in t.dirs:
            t.rustc(label, "")
        self.refused(t.collect(), "rustc")


GIT = ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false",
       "-c", "core.autocrlf=false"]


@unittest.skipUnless(BASH and shutil.which("git") and shutil.which("tar"), "cần bash, git và tar")
class PrepareInputsTest(unittest.TestCase):
    """prepare.sh THẬT trên repo git tạm."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = os.path.realpath(folder.name)
        self.repo = os.path.join(self.root, "repo")
        self.n = 0
        for rel, text in FILES.items():
            put(os.path.join(self.repo, rel), text)
        for name in os.listdir(HERE):
            if name.endswith((".py", ".sh", ".rs")):
                os.makedirs(os.path.join(self.repo, KIT), exist_ok=True)
                shutil.copy(os.path.join(HERE, name), os.path.join(self.repo, KIT))
        self.git("init", "-q")
        self.base = self.commit("base")

    def git(self, *args):
        return subprocess.run(GIT + list(args), cwd=self.repo, check=True, capture_output=True, text=True,
                              timeout=60).stdout

    def commit(self, msg):
        self.git("add", "-A")
        self.git("commit", "-q", "-m", msg)
        return self.git("rev-parse", "HEAD").strip()

    def change(self, rel, text="[changed]\n"):
        put(os.path.join(self.repo, rel), text)
        return self.commit(rel)

    def prepare(self, kind, *commits):
        self.n += 1
        out = os.path.join(self.root, f"out{self.n}")
        script = ('p() { cygpath -u "$1" 2>/dev/null || printf "%s" "$1"; }\n'
                  'k=$1; shift; bash "$(p "$PREPARE")" "$k" "$(p "$OUT")" "$@"\n')
        proc = subprocess.run([BASH, "-c", script, "x", kind, *commits], cwd=self.repo, capture_output=True, text=True,
                              encoding="utf-8", timeout=120,
                              env={**os.environ, "PREPARE": os.path.join(HERE, "prepare.sh"), "OUT": out})
        return proc.returncode, proc.stdout + proc.stderr, out

    def test_path_refuses_a_head_whose_build_configuration_differs_from_a(self):
        # Lỗ hổng 2: `rust-toolchain.toml` của HEAD khác A từng qua.
        for rel in ("rust-toolchain.toml", "rust-toolchain", ".cargo/config.toml", f"{ENGINE}/build.rs", "Cargo.toml",
                    "Cargo.lock", f"{ENGINE}/Cargo.toml", f"{ENGINE}/src/lib.rs"):
            with self.subTest(file=rel):
                self.change(rel)
                code, text, out = self.prepare("path", self.base)
                self.assertEqual(code, 2, text)
                self.assertIn(rel, text)
                self.git("reset", "-q", "--hard", self.base)
        # Đổi công cụ đo hay tài liệu thì được; tên vào `.bench/a-diff`.
        self.change(FIXTURES)
        code, text, out = self.prepare("path", self.base)
        self.assertEqual(code, 0, text)
        with open(os.path.join(out, ".bench", "a-diff"), encoding="utf-8") as f:
            self.assertEqual(f.read(), FIXTURES + "\n")

    def test_abba_and_auto_refuse_two_toolchains(self):
        for rel in ("rust-toolchain.toml", "rust-toolchain", ".cargo/config.toml"):
            a = self.change(rel)
            for kind in ("abba", "auto"):
                with self.subTest(file=rel, kind=kind):
                    code, text, _ = self.prepare(kind, a, self.base)
                    self.assertEqual(code, 2, text)
                    self.assertIn(rel, text)
            self.git("reset", "-q", "--hard", self.base)

    def test_the_prepared_tree_verifies_and_one_byte_does_not(self):
        self.assertIsNotNone(inputs, "thiếu inputs.py")
        for kind, commits in (("abba", ("HEAD", "HEAD")), ("auto", ("HEAD", "HEAD")), ("path", ("HEAD",))):
            with self.subTest(kind=kind):
                code, text, out = self.prepare(kind, *commits)
                self.assertEqual(code, 0, text)
                err = io.StringIO()
                with contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(inputs.main(["verify", out]), 0, err.getvalue())
                    flip(os.path.join(out, FIXTURES))
                    self.assertEqual(inputs.main(["verify", out]), 1)
                self.assertIn(FIXTURES, err.getvalue())


# cargo giả: ghi nhị phân (nội dung = mã sản phẩm và frame_report.rs của cây) và dep-info như cargo thật.
CARGO = r"""#!/bin/bash
[ "$1" = build ] || [ "$1" = test ] || exit 9
echo "   Compiling macon-engine v0 ($PWD/crates/macon-engine)" >&2
d=$CARGO_TARGET_DIR/release; mkdir -p "$d/examples" "$d/deps"
files=$(find "$PWD/crates/macon-engine" -name "*.rs" -o -name "*.ttf" | LC_ALL=C sort | tr "\n" " ")
if [ "$1" = build ]; then b=$d/examples/frame_report; echo "$b: $files" > "$b.d"
else b=$d/deps/macon_engine-1; echo "$b: $files" > "$b.d"; echo "  Executable unittests src/lib.rs ($b)" >&2; fi
cat crates/macon-engine/src/lib.rs crates/macon-engine/examples/frame_report.rs > "$b"
[ -z "$TOUCH" ] || printf x >> "$TOUCH"
"""


@unittest.skipUnless(BASH and os.path.exists("/proc/self/stat") and shutil.which("git") and (os.cpu_count() or 0) >= 8,
                     "cần Linux /proc, bash, git và >= 8 lõi")
class RunInputsTest(PrepareInputsTest):
    """run.sh THẬT trên cây prepare.sh THẬT dựng, cargo và rustc giả, `INPUTS_ONLY=1` (dừng trước khi đo)."""

    test_path_refuses_a_head_whose_build_configuration_differs_from_a = None
    test_abba_and_auto_refuse_two_toolchains = None
    test_the_prepared_tree_verifies_and_one_byte_does_not = None

    def setUp(self):
        super().setUp()
        self.b = self.base
        self.a = self.change(f"{ENGINE}/src/lib.rs", "// lib A\n")
        self.bin = os.path.join(self.root, "bin")
        put(os.path.join(self.bin, "cargo"), CARGO)
        put(os.path.join(self.bin, "rustc"), "#!/bin/sh\necho \"rustc 1.0 ${RUSTC_EXTRA}\"\n")
        for name in ("cargo", "rustc"):
            os.chmod(os.path.join(self.bin, name), 0o755)

    def tree(self, kind):
        code, text, out = self.prepare(kind, *((self.a,) if kind == "path" else (self.a, self.b)))
        self.assertEqual(code, 0, text)
        return out

    def run_sh(self, out, kind, **env):
        proc = subprocess.run([BASH, f"{KIT}/run.sh"], cwd=out, capture_output=True, text=True, encoding="utf-8",
                              timeout=120, env={**os.environ, "PATH": self.bin + os.pathsep + os.environ["PATH"],
                                                "MODE": "path" if kind == "path" else "abba", "INPUTS_ONLY": "1",
                                                "TOUCH": "", **env})
        return proc.returncode, proc.stdout + proc.stderr

    def test_every_kind_prints_the_table_and_the_metadata_line(self):
        for kind in ("abba", "auto", "path"):
            with self.subTest(kind=kind):
                out = self.tree(kind)
                code, text = self.run_sh(out, kind)
                self.assertEqual(code, 0, text)
                self.assertIn(("A", FIXTURES), table(text))
                self.assertIn(f"inputs={total(text)} ", text)
                self.assertRegex(text, r"(?m)^KIT_META meta=2 mode=")
                self.assertIn("INPUTS_ONLY: dừng trước khi đo", text)
                self.assertNotIn("== wait for loadavg", text)

    def test_one_byte_stops_the_run_before_the_build(self):
        for kind in ("abba", "path"):
            with self.subTest(kind=kind):
                out = self.tree(kind)
                flip(os.path.join(out, FIXTURES))
                code, text = self.run_sh(out, kind)
                self.assertEqual(code, 3, text)
                self.assertIn("INPUTS_FAILED", text)
                self.assertNotIn("== build", text)

    def test_a_file_changed_during_the_build_stops_the_run(self):
        for kind in ("abba", "path"):
            with self.subTest(kind=kind):
                out = self.tree(kind)
                code, text = self.run_sh(out, kind, TOUCH=os.path.join(out, FIXTURES))
                self.assertEqual(code, 3, text)
                self.assertIn("INPUTS_FAILED", text)
                self.assertIn("== build", text)
                self.assertNotIn("KIT_META ", text)

    def test_the_compiler_is_part_of_the_hash(self):
        out = self.tree("path")
        hashes = {total(self.run_sh(out, "path", RUSTC_EXTRA=x)[1]) for x in ("a", "b")}
        self.assertEqual(len(hashes), 2)


if __name__ == "__main__":
    unittest.main()
