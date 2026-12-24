"""Test của kit WP-PATH-PERF2-ab: `python -m unittest discover -s changes/WP-PATH-PERF2-ab -p "test_*.py"`."""
import contextlib
import copy
import io
import json
import os
import re
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import compare  # noqa: E402

TREE = os.path.join(HERE, "..", "WP-PATH-PERF2-perf", "tree.sh")
FALLBACK = ("ok", {"effects_skipped": 1})
LOST = ("Budget", {"over_budget": 1, "rects_dropped": 1})
NO_ROOM = ("Budget", {"over_budget": 1, "paths_dropped": 1})
FULL = ("ok", {})


def tree(row, side):
    """Kết quả đúng kỳ vọng của cây `side` ở hàng `row`; `sha` là tên của nội dung ảnh."""
    split = side == "A" and row in ("lone", "store")
    rows = {}
    for key in compare.expected_keys():
        scene, mode, scale, budget, frame = key
        paths, others = compare.BATCHES.get(scene, (None, None))
        result, diag = FULL
        invalid = 1 if scene == "rand-008" else 0
        if invalid:
            diag = {"paths_dropped": 1}
        if budget == "tight":
            if scene == "lone_between":
                result, diag = FULL if split else NO_ROOM
            else:
                result, diag = LOST if split else FALLBACK
        kind = "lùi" if (result, diag) == FALLBACK else "đủ"
        rows[key] = {
            "scene": scene, "mode": mode, "scale": scale, "budget": budget, "frame": frame, "result": result,
            "diagnostics": {"paths_dropped": 0, "rects_dropped": 0, "effects_skipped": 0, "over_budget": 0, **diag},
            "batches": 7 if paths is None else paths + others, "path_batches_expected": paths,
            "non_path_batches": others, "invalid_paths": invalid, "path_draw_calls": paths if split else None,
            "resident_len": compare.RESIDENT.get(scene, (0,) * 5)[frame - 1] if split and row == "store" else None,
            "gpu_bytes_held": 10, "max_gpu_bytes": 100, "sha": f"{scene} {mode} {scale} {kind}" if result == "ok" else None,
        }
    kind = "store" if side == "A" and row == "store" else "none"
    return {"meta": 1, "store_kind": kind, "adapter": "llvmpipe"}, rows


class Images(unittest.TestCase):
    def problems(self, row, key=None, side="A", **change):
        a, b = tree(row, "A"), tree(row, "B")
        if key:
            (a if side == "A" else b)[1][key].update(copy.deepcopy(change))
        return compare.compare(row, a, b)

    def test_every_row_accepts_its_expected_outcome(self):
        for row in compare.ROWS:
            self.assertEqual(self.problems(row), [], row)

    def test_the_wrong_row_is_refused(self):
        a, b = tree("lone", "A"), tree("lone", "B")
        self.assertTrue(compare.compare("f0", a, b))
        with self.assertRaises(compare.DataError):
            compare.compare("store", a, b)

    def test_differences_are_reported(self):
        h4 = ("H4", "X4", 1, "full", 2)
        self.assertEqual(len(self.problems("f0", h4, sha="khác")), 1)
        self.assertEqual(len(self.problems("lone", h4, path_draw_calls=101)), 1)
        self.assertEqual(len(self.problems("store", h4, resident_len=99)), 1)
        self.assertEqual(len(self.problems("lone", h4, batches=198)), 1)
        self.assertTrue(self.problems("f0", h4, diagnostics={"effects_degraded": 1}))
        self.assertTrue(self.problems("f0", ("rand-008", "Off", 1, "full", 1), diagnostics={"paths_dropped": 2}))
        self.assertTrue(self.problems("f0", ("rand-008", "Off", 1, "full", 1), diagnostics={}))

    def test_budget_cases_follow_q_f10(self):
        for scene in ("gradient_then_rect", "shadow_then_rect"):
            for frame in (1, 5):
                key = (scene, "Off", 1, "tight", frame)
                kept = {"result": "ok", "diagnostics": {"effects_skipped": 1}}
                self.assertTrue(self.problems("lone", key, **kept))
                self.assertEqual(bool(self.problems("store", key, **kept)), frame == 1)
                self.assertTrue(self.problems("f0", key, sha="khác"))
        key = ("lone_between", "Off", 1, "tight", 3)
        self.assertTrue(self.problems("lone", key, sha="khác"))
        self.assertTrue(self.problems("f0", key, side="B", result="ok"))
        self.assertTrue(self.problems("lone", key, gpu_bytes_held=101))

    def test_files_are_loaded_and_missing_frames_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            meta, rows = tree("f0", "B")
            with open(os.path.join(folder, "one.png"), "wb") as f:
                f.write(b"png")
            for x in rows.values():
                x["image"] = "one.png" if x.pop("sha") else None
            lines = [json.dumps(x) for x in [meta, *rows.values()]]
            path = os.path.join(folder, "run.jsonl")
            for keep, ok in ((len(lines), True), (-1, False)):
                with open(path, "w", encoding="utf-8") as f:
                    f.write("\n".join(lines[:keep]))
                if ok:
                    loaded = compare.load(folder)
                    self.assertEqual(len(loaded[1]), len(rows))
                    self.assertEqual(compare.compare("f0", loaded, loaded), [])
                else:
                    with self.assertRaises(compare.DataError):
                        compare.load(folder)


class Sweep(unittest.TestCase):
    @staticmethod
    def level(dropped, result="ok"):
        return {"dropped": dropped, "result": result}

    def test_a_level_can_count_both_ways(self):
        head = {"s": {1: self.level([0, 1]), 2: self.level([1, 0]), 3: self.level([0, 0])}}
        main = {"s": {1: self.level([1, 0]), 2: self.level([0, 0]), 3: self.level([0, 0])}}
        # Mức 1: cùng tổng, khác primitive, nên vào cả R lẫn B.
        self.assertEqual(compare.tally(head, main), {"s": (2, 1, 3, 1, 2)})

    def test_thresholds(self):
        self.assertEqual(compare.opens_wp({"s": (1, 10, 100, 0, 0)}), [])
        self.assertEqual(len(compare.opens_wp({"s": (2, 20, 100, 0, 0)})), 1)
        self.assertEqual(len(compare.opens_wp({"s": (1, 9, 128, 0, 0)})), 1)
        self.assertEqual(len(compare.opens_wp({"s": (1, 0, 128, 0, 0)})), 1)
        self.assertEqual(compare.opens_wp({"shadow_then_rect": (10, 18, 128, 5, 5)}), [])

    def test_the_self_check_stops_the_count(self):
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "sweep.jsonl"), "w", encoding="utf-8") as f:
                f.write(json.dumps({"scene": "s", "budget": 1, "dropped": [1, -1], "total": 0, "result": "ok"}))
            with self.assertRaisesRegex(compare.DataError, "báo PM"):
                compare.load_sweep(folder)


    def test_every_level_has_one_difference_per_primitive(self):
        two, one = self.level([0, 0]), self.level([0])
        # Số hiệu lệch giữa hai mức của một cảnh, rồi giữa hai cây: dữ liệu hỏng (mã 2), không phải "chạm ngưỡng".
        for head, main in (({1: two, 2: one}, {1: two, 2: one}), ({1: two}, {1: one})):
            with self.assertRaisesRegex(compare.DataError, "số hiệu"):
                compare.tally({"s": head}, {"s": main})

    def test_the_report_counts_skipped_effects_apart(self):
        names = [*compare.BUDGET_SCENES[1:], *(f"s{i}" for i in range(compare.SWEEP_CASES))]
        with tempfile.TemporaryDirectory() as folder:
            for tree, skipped in (("A", 1), ("B", 3)):
                os.mkdir(os.path.join(folder, tree))
                with open(os.path.join(folder, tree, "sweep.jsonl"), "w", encoding="utf-8") as f:
                    for scene in names:
                        for budget in (1, 2):
                            f.write(json.dumps({"scene": scene, "budget": budget, "dropped": [0], "total": 0,
                                                "result": "ok", "effects_skipped": skipped}) + "\n")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = compare.main(["sweep", os.path.join(folder, "A"), os.path.join(folder, "B")])
        self.assertEqual(code, 0)
        self.assertIn("| s0 | 0 | 0 | 2 | 0 | 0 | 2 | 6 |", out.getvalue())
        self.assertIn("| tổng 53 cảnh | 0 | 0 | 106 | 0 | 0 | 106 | 318 |", out.getvalue())


class Levels(unittest.TestCase):
    B, OLD = "b" * 40, "a" * 40

    def code(self, *lines):
        with tempfile.TemporaryDirectory() as folder:
            levels, ab = os.path.join(folder, "sq10_levels.txt"), os.path.join(folder, "ab")
            with open(levels, "w", encoding="utf-8") as f:
                f.write("".join(f"{line}\n" for line in lines))
            with open(ab, "w", encoding="utf-8") as f:
                f.write(f"row=f2\na={self.OLD}\nb={self.B}\ntools={self.OLD}\n")
            with contextlib.redirect_stderr(io.StringIO()):
                return compare.main(["levels", levels, ab])

    def test_levels_are_tied_to_the_sha_of_tree_b(self):
        level, done = "SQ10_LEVEL scene=s h=1 d=2", "SQ10_LEVELS done"
        self.assertEqual(self.code("# chú thích", f"SQ10_B {self.B}", level, done), 0)
        self.assertEqual(self.code(f"SQ10_B {self.OLD}", level, done), 2)
        self.assertEqual(self.code(level, done), 2)
        self.assertEqual(self.code(f"SQ10_B {self.B}", f"SQ10_B {self.OLD}", level, done), 2)
        self.assertEqual(self.code(f"SQ10_B {self.B}", level), 2)


class Registered(unittest.TestCase):
    def read(self, *parts):
        with open(os.path.join(HERE, *parts), encoding="utf-8") as f:
            return f.read()

    def test_the_plan_and_the_driver_agree_with_this_table(self):
        plan, driver = self.read("..", "WP-PATH-PERF2.md"), self.read("path_ab.rs")
        self.assertIn("H1 1, H2 1, H3 1, H4 100, S1 1, mỗi biến thể H5 1", plan)
        self.assertIn("(H1 0, 0, 0, 0, 0; H2, H3 0, 1, 1, 0, 0; H4 0, 100, 100, 0, 0; A.8)", plan)
        self.assertIn("có cảnh mà `R > 1 %` của `N` cảnh đó; (2) tổng `R` > 10 % tổng `B`", plan)
        self.assertIn("tập S-Q10 đăng ký 53 cảnh", plan)
        for scene in [*compare.BUDGET_SCENES, "H4", "S1", "H5-culled", "H5-text", "H5-clip"]:
            self.assertIn(f'"{scene}"', driver)

    def test_the_runner_writes_and_checks_the_sha_of_the_levels(self):
        runner = self.read("run_ab.sh")
        register = re.search(r"^  register\) (.*)$", runner, re.M).group(1)
        self.assertIn('echo "SQ10_B $(sed -n "s/^b=//p" .bench/ab)"', register)
        sweep = runner[runner.index("\n  sweep)"):]
        self.assertLess(sweep.index('compare.py" levels "$kit/sq10_levels.txt" .bench/ab'), sweep.index("run A"))

    def test_hooks_have_the_four_functions(self):
        for name in os.listdir(HERE):
            if name.startswith("ab_hooks_"):
                names = re.findall(r"pub\(super\) fn (\w+)", self.read(name))
                self.assertEqual(names, ["resident_len", "evict_resident", "path_draw_calls", "store_kind"], name)

    def test_pins_are_shas_or_open(self):
        with open(os.path.join(os.path.dirname(TREE), "pins.txt"), encoding="utf-8") as f:
            pins = dict(line.split() for line in f if not line.startswith("#"))
        self.assertEqual(list(pins), ["B0", "LAYER_B4", "B1"])
        self.assertRegex(pins["B0"], r"^[0-9a-f]{40}$")
        for name in ("LAYER_B4", "B1"):
            self.assertRegex(pins[name], r"^([0-9a-f]{40}|-)$")


if __name__ == "__main__":
    unittest.main()
