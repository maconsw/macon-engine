import tempfile
import unittest
from pathlib import Path

import check_user_docs as cud


class CheckText(unittest.TestCase):
    def test_clean(self):
        self.assertEqual(cud.check_text("a.md", "### Clipboard\n\nChỉ văn bản UTF-8.\n"), [])

    def test_adr_reference(self):
        errs = cud.check_text("a.md", "ok\n### Clipboard (ADR 0016)\n")
        self.assertEqual(len(errs), 1)
        self.assertIn("a.md:2:", errs[0])
        self.assertIn("ADR 0016", errs[0])

    def test_decision_number(self):
        errs = cud.check_text("a.md", "xem QĐ-8 và QĐ-14.1\n")
        self.assertEqual(len(errs), 2)

    def test_plain_words_allowed(self):
        self.assertEqual(cud.check_text("a.md", "cần ADR riêng; QĐ không số; ADR 12\n"), [])


class CheckRepo(unittest.TestCase):
    def make_root(self, sdk, notes):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        docs = Path(tmp.name) / "docs"
        docs.mkdir()
        (docs / "SDK.md").write_text(sdk, encoding="utf-8")
        (docs / "RELEASE_NOTES.md").write_text(notes, encoding="utf-8")
        return tmp.name

    def test_clean_repo(self):
        self.assertEqual(cud.check(self.make_root("a\n", "b\n")), [])
        self.assertEqual(cud.main(["--root", self.make_root("a\n", "b\n")]), 0)

    def test_dirty_repo(self):
        root = self.make_root("a\n", "- Clipboard (QĐ-9)\n")
        errs = cud.check(root)
        self.assertEqual(len(errs), 1)
        self.assertIn("docs/RELEASE_NOTES.md:1:", errs[0])
        self.assertEqual(cud.main(["--root", root]), 1)

    def test_missing_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(len(cud.check(tmp)), 2)

    def test_real_repo_is_clean(self):
        root = Path(__file__).resolve().parent.parent
        self.assertEqual(cud.check(root), [])


if __name__ == "__main__":
    unittest.main()
