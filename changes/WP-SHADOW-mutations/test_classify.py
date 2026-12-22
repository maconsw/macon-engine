"""Self-test của `classify` trong run.py (Codex shadowb-r1 ý 2): không cargo, không GPU.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-SHADOW-mutations -p "test_*.py"

Hai phần: cây giả (tệp Rust nhỏ dựng trong thư mục tạm, đầu ra cargo giả) cho từng nhánh của bộ phân loại; và mã
THẬT của repo cho các điểm mà kit dựa vào (danh sách `COMPARISON_PANICS`, `renderer()` của test ngẫu nhiên), để
đổi tên hàm hay sửa thông báo mà quên kit thì test này đỏ.
"""

import os
import tempfile
import unittest

import run

ENG = run.ENG
NAME = "offscreen::shadow_random_tests::random_shadows_match_the_reference"
REPO = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))

FAKE = {
    f"{ENG}/src/offscreen/shadow_random_tests.rs": """\
fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig::new()) {
        Ok(renderer) => Some(renderer),
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn random_shadows_match_the_reference() {
    let image = r.render(&list).expect("render");
    assert!(
        failed.is_empty(),
        "pixel lệch"
    );
    assert_eq!(stats.effects_skipped, 0);
    panic!("không phải assert"); // assert!(x)
}
""",
    f"{ENG}/src/graphics/shadow_ref.rs": """\
pub(crate) fn assert_matches_reference(actual: &[u8]) -> CompareReport {
    if (width, height) != (reference.width, reference.height) {
        panic!(
            "kích thước ảnh {width}x{height} khác tham chiếu {}x{}",
            reference.width, reference.height
        );
    }
    let expected = encode_srgb8(reference, background)
        .unwrap_or_else(|e| panic!("không mã hoá được tham chiếu: {e:?}"));
    if !report.passed() {
        panic!(
            "lệch {}/255 > dung sai {}/255 tại ({}, {}) kênh {}",
            report.max_diff,
        );
    }
}
""",
    f"{ENG}/src/gpu/shadow/tests.rs": """\
fn check_case(c: &RandomCase) {
    if let Err(why) = agrees(&plan, &expected) {
        panic!("{}: {why}", at());
    }
}

fn other_helper() {
    panic!("{}: {why}", at());
}
""",
    f"{ENG}/src/gpu/draw.rs": """\
fn production() {
    assert!(count > 0, "bất biến của bộ vẽ");
}

#[cfg(test)]
mod tests {
    #[test]
    fn unit() {
        assert!(false);
    }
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

    def test_no_adapter_in_renderer_is_infra_error(self):
        path = f"{ENG}/src/offscreen/shadow_random_tests.rs"
        verdict, reason = self.verdict(path, 'Err(e) => panic!("{e}")', "no suitable GPU adapter: none found")
        self.assertEqual(verdict, "INFRA_ERROR", reason)
        self.assertIn("GPU setup failed", reason)

    def test_device_failure_is_infra_error(self):
        path = f"{ENG}/src/offscreen/shadow_random_tests.rs"
        for message in ("GPU device: lost", "GPU device lost: driver reset"):
            verdict, reason = self.verdict(path, 'Err(e) => panic!("{e}")', message)
            self.assertEqual(verdict, "INFRA_ERROR")
            self.assertIn("GPU setup failed", reason)

    def test_other_panic_of_a_test_file_is_not_a_comparison(self):
        # Trước Codex shadowb-r1: mọi `panic!(` trong tệp test là KILLED, kể cả nhánh `Err(e)` của `renderer()`.
        path = f"{ENG}/src/offscreen/shadow_random_tests.rs"
        verdict, reason = self.verdict(path, 'Err(e) => panic!("{e}")', "some other error: boom")
        self.assertEqual(verdict, "INFRA_ERROR", reason)
        verdict, reason = run.classify(
            failed_output(f"{ENG}/src/gpu/shadow/tests.rs", line_of(FAKE[f"{ENG}/src/gpu/shadow/tests.rs"],
                                                                    "panic!", 1), "x: khác"),
            101, False, NAME, True)
        self.assertEqual(verdict, "INFRA_ERROR", reason)
        self.assertIn("other_helper", reason)

    def test_image_comparison_assertion_is_killed(self):
        path = f"{ENG}/src/offscreen/shadow_random_tests.rs"
        verdict, reason = self.verdict(path, "assert!(", "pixel lệch quá dung sai: scale 1x nền đục: 12 pixel")
        self.assertEqual((verdict, reason), ("KILLED", f"assertion at {path}:{line_of(FAKE[path], 'assert!(')}"))
        verdict, _ = self.verdict(path, "assert_eq!(", "assertion `left == right` failed")
        self.assertEqual(verdict, "KILLED")

    def test_listed_comparison_panics_are_killed(self):
        path = f"{ENG}/src/graphics/shadow_ref.rs"
        verdict, reason = self.verdict(path, "panic!(", "lệch 7/255 > dung sai 3/255 tại (21, 42) kênh 2", nth=2)
        self.assertEqual(verdict, "KILLED", reason)
        verdict, reason = self.verdict(path, "panic!(", "kích thước ảnh 10x10 khác tham chiếu 12x12", nth=0)
        self.assertEqual(verdict, "KILLED", reason)
        tests = f"{ENG}/src/gpu/shadow/tests.rs"
        verdict, reason = run.classify(failed_output(tests, line_of(FAKE[tests], "panic!"), "ca 3: khác"),
                                       101, False, NAME, True)
        self.assertEqual(verdict, "KILLED", reason)

    def test_unlisted_panic_of_a_comparison_helper_is_infra_error(self):
        path = f"{ENG}/src/graphics/shadow_ref.rs"
        verdict, reason = self.verdict(path, "unwrap_or_else(|e| panic!", "không mã hoá được tham chiếu: X")
        self.assertEqual(verdict, "INFRA_ERROR", reason)

    def test_expect_is_infra_error(self):
        path = f"{ENG}/src/offscreen/shadow_random_tests.rs"
        verdict, _ = self.verdict(path, '.expect("render")', "render: resource budget exceeded")
        self.assertEqual(verdict, "INFRA_ERROR")

    def test_assert_in_a_comment_does_not_count(self):
        path = f"{ENG}/src/offscreen/shadow_random_tests.rs"
        verdict, _ = self.verdict(path, 'panic!("không phải assert")', "không phải assert")
        self.assertEqual(verdict, "INFRA_ERROR")

    def test_assertion_outside_test_code_is_infra_error(self):
        path = f"{ENG}/src/gpu/draw.rs"
        verdict, reason = self.verdict(path, "assert!(count", "bất biến của bộ vẽ")
        self.assertEqual(verdict, "INFRA_ERROR", reason)
        self.assertIn("outside test code", reason)
        verdict, reason = self.verdict(path, "assert!(false)", "assertion failed: false")
        self.assertEqual(verdict, "KILLED", reason)

    def test_validation_panic_is_build_error(self):
        path = f"{ENG}/src/offscreen/shadow_random_tests.rs"
        verdict, _ = self.verdict(path, '.expect("render")', "wgpu error: Validation Error")
        self.assertEqual(verdict, "BUILD_ERROR")

    def test_other_outcomes(self):
        ok = f"running 1 test\ntest {NAME} ... ok\n\ntest result: ok. 1 passed; 0 failed; 0 ignored\n"
        self.assertEqual(run.classify(ok, 0, False, NAME, False)[0], "PASS")
        self.assertEqual(run.classify(ok, 0, False, NAME, True)[0], "SURVIVED")
        self.assertEqual(run.classify("running 1 test\nSKIPPED: no adapter\n" + ok, 0, False, NAME, True)[0],
                         "INFRA_ERROR")
        self.assertEqual(run.classify("", -9, True, NAME, True)[0], "TIMEOUT")
        self.assertEqual(run.classify("error[E0308]: mismatched types\n", 101, False, NAME, True)[0], "BUILD_ERROR")
        path = f"{ENG}/src/offscreen/shadow_random_tests.rs"
        verdict, _ = self.verdict(path, "assert!(", "pixel lệch", code=134)
        self.assertEqual(verdict, "INFRA_ERROR")


class RealTreeTest(unittest.TestCase):
    """Các điểm kit dựa vào có trong mã thật của repo."""

    def setUp(self):
        cwd = os.getcwd()
        os.chdir(REPO)
        self.addCleanup(os.chdir, cwd)

    def test_every_listed_comparison_site_exists(self):
        for path, fn_name, marker in run.COMPARISON_PANICS:
            text = run.read(path)
            lines = text.split("\n")
            hits = [i + 1 for i, line in enumerate(lines) if "panic!(" in line
                    and run.enclosing_fn(path, i + 1) == fn_name
                    and marker in "\n".join(lines[i:i + 3])]
            self.assertEqual(len(hits), 1, f"{path} `{fn_name}` {marker!r}: {hits}")
            message = marker.strip('"').split("{")[0] or "x"
            verdict, reason = run.classify(failed_output(path, hits[0], message), 101, False, NAME, True)
            self.assertEqual(verdict, "KILLED", reason)

    def test_the_random_test_renderer_panic_is_not_killed(self):
        path = f"{ENG}/src/offscreen/shadow_random_tests.rs"
        line = line_of(run.read(path), 'Err(e) => panic!("{e}")')
        for message in ("no suitable GPU adapter: none", "event loop: other"):
            verdict, reason = run.classify(failed_output(path, line, message), 101, False, NAME, True)
            self.assertEqual(verdict, "INFRA_ERROR", reason)

    def test_the_random_test_final_assertion_is_killed(self):
        path = f"{ENG}/src/offscreen/shadow_random_tests.rs"
        line = line_of(run.read(path), "failed.is_empty(),") - 1
        verdict, reason = run.classify(failed_output(path, line, "pixel lệch quá dung sai"), 101, False, NAME, True)
        self.assertEqual(verdict, "KILLED", reason)


if __name__ == "__main__":
    unittest.main()
