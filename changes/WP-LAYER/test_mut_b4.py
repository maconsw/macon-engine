"""Self-test của bộ đột biến WP-LAYER b4 (`mut_b4.py`): không cargo, không GPU.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-LAYER -p "test_*.py"

Nạp được script (cú pháp), mã đột biến duy nhất, và với mã THẬT của repo: mỗi đoạn cần thay xuất hiện đúng một lần và
khác đoạn thay vào. Đổi mã mà quên bộ đột biến thì test này đỏ.
"""

import os
import unittest

import mut_b4

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))


class MutationTable(unittest.TestCase):
    def test_ids_unique(self):
        ids = [m[0] for m in mut_b4.MUTATIONS]
        self.assertEqual(len(ids), len(set(ids)))

    def test_each_patch_matches_once(self):
        for mid, _, path, old, new in mut_b4.MUTATIONS:
            with self.subTest(mid):
                self.assertNotEqual(old, new)
                with open(os.path.join(ROOT, path), encoding="utf-8") as f:
                    self.assertEqual(f.read().count(old), 1, path)

    def test_selection(self):
        self.assertEqual(mut_b4.selected([]), mut_b4.MUTATIONS)
        self.assertEqual([m[0] for m in mut_b4.selected(["M18", "M2"])], ["M2", "M18"])
        with self.assertRaises(SystemExit):
            mut_b4.selected(["M99"])


if __name__ == "__main__":
    unittest.main()
