"""Test của parse.py với dữ liệu giả (Codex shadowb-r1 ý 1).

Chạy từ gốc repo: python -m unittest discover -s changes/WP-SHADOW-perf -p "test_*.py"
"""

import contextlib
import io
import os
import tempfile
import unittest

import parse

FRAME = "60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên"
OFF_FRAME = "0 primitive, 0 lượt vẽ, 0 pass, 0 byte instance, 0 byte tải lên"


def order(i):
    """Thứ tự sáu lần chạy của vòng `i`, như hàm `order` của run.sh."""
    seq = [["A2", "X", "Y", "Y", "X", "A2"], ["X", "A2", "Y", "Y", "A2", "X"], ["X", "Y", "A2", "A2", "Y", "X"]]
    x, y = ("A", "B") if i % 2 == 0 else ("B", "A")
    return [{"X": x, "Y": y}.get(w, w) for w in seq[(i // 2) % 3]]


def run_block(label, frame=FRAME):
    """Đầu ra `frame_report overhead` rút gọn của một lần chạy (đủ dạng mà parser đọc)."""
    base = {"A": 32.0, "B": 31.0, "A2": 32.5}[label]
    lines = ["## overhead: lưới 60x200 (12000 ô), 60 khung x 2 vòng mỗi mức, adapter giả", "",
             "| mức | render p50 ms | p95 ms | p99 ms | n | p50 so với Off | trung bình ms | trung bình so với Off |",
             "|---|---:|---:|---:|---:|---:|---:|---:|"]
    for k, level in enumerate(parse.LEVELS):
        lines.append(f"| {level} | {base + k:.3f} | 41.0 | 45.0 | 120 | +0.00 % | 35.0 | +0.00 % |")
    lines.append("")
    for level in parse.LEVELS:
        text = OFF_FRAME if level == "Off" else frame
        lines += [f"### FrameReport mức {level} (khung cuối: {text})", "",
                  "| pha | n | p50 ms | p95 ms | p99 ms | max ms |", "|---|---:|---:|---:|---:|---:|"]
        timed = level in ("Timings", "GpuTimings")
        lines.append("| encode | 120 | 3.500 | 3.6 | 3.7 | 3.8 |" if timed else "| encode | 0 | — | — | — | — |")
        lines.append("")
    return lines


def log_lines(rounds=4):
    lines = ["== prebuild (giả)", "LOAD_OK"]
    for i in range(rounds):
        seq = order(i)
        count = {"A": 0, "B": 0, "A2": 0}
        for w in seq:
            count[w] += 1
            lines.append(f"=== round {i} run {w} {count[w]} order {','.join(seq)}")
            lines += run_block(w)
        lines.append(f"== round {i} done, loadavg 0.1 0.1 0.1 1/9 9")
    return lines


class ParseTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = os.path.join(folder.name, "bench.log")

    def run_main(self, lines, rounds=4):
        """(mã thoát, stdout, stderr) của `parse.main` trên log `lines`."""
        with open(self.path, "w", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(lines) + "\n")
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = parse.main(["parse.py", self.path, "--rounds", str(rounds), "--rows"])
        return code, out.getvalue(), err.getvalue()

    def assert_bad(self, lines, line, *words, rounds=4):
        """Mã 2, không in bảng, `PARSE_ERROR <tệp>:<line>:` (dòng tính từ 1) kèm mọi `words`."""
        code, out, err = self.run_main(lines, rounds)
        self.assertEqual(code, 2, out + err)
        self.assertNotIn("FRAME_COUNTERS_SAME", out)
        self.assertNotIn("## A (nhánh)", out)
        self.assertIn(f"PARSE_ERROR {self.path}:{line}: ", err)
        for word in words:
            self.assertIn(word, err)

    @staticmethod
    def at(lines, start, nth=0):
        """Chỉ số (từ 0) dòng thứ `nth` bắt đầu bằng `start`."""
        return [i for i, line in enumerate(lines) if line.startswith(start)][nth]

    def test_a_complete_log_passes_with_the_counters_equal(self):
        code, out, err = self.run_main(log_lines())
        self.assertEqual(code, 0, err)
        self.assertEqual(err, "")
        self.assertIn("4 vòng đủ 6 lần chạy", out)
        self.assertIn("| render:Off | 4 | +3.23 |", out)
        self.assertIn("FRAME_COUNTERS_SAME=1", out)
        self.assertEqual(sum(line.startswith("| 3 | ") for line in out.splitlines()), 6)

    def test_a_missing_measurement_is_an_error(self):
        lines = log_lines()
        head = self.at(lines, "=== round 2 run B 2")
        row = next(i for i in range(head, len(lines)) if lines[i].startswith("| Counters |"))
        del lines[row]
        self.assert_bad(lines, head + 1, "vòng 2 lần B 2", "thiếu số đo render:Counters")

    def test_a_missing_encode_measurement_is_an_error(self):
        lines = log_lines()
        head = self.at(lines, "=== round 1 run A2 1")
        row = next(i for i in range(head, len(lines)) if lines[i].startswith("| encode | 120"))
        lines[row] = "| encode | 0 | — | — | — | — |"
        self.assert_bad(lines, head + 1, "vòng 1 lần A2 1", "thiếu số đo encode:Timings")

    def test_a_level_without_its_last_frame_line_in_every_run_is_an_error(self):
        # Ca của Codex: mọi lần chạy thiếu "khung cuối" của một mức từng cho cùng giá trị "—" và
        # FRAME_COUNTERS_SAME=1. Mức Off và Counters không có số đo encode nên chỉ dòng khung cuối thiếu.
        for level in ("Off", "Counters"):
            lines = [line for line in log_lines() if not line.startswith(f"### FrameReport mức {level} ")]
            self.assert_bad(lines, self.at(lines, "=== round 0 run A 1") + 1, "vòng 0 lần A 1",
                            f"thiếu dòng khung cuối mức {level}")

    def test_a_level_without_its_section_misses_its_encode_measurement(self):
        lines = [line for line in log_lines() if not line.startswith("### FrameReport mức Timings ")]
        self.assert_bad(lines, self.at(lines, "=== round 0 run A 1") + 1, "vòng 0 lần A 1", "thiếu số đo encode:Timings")

    def test_different_frame_counters_fail_with_their_location(self):
        lines = log_lines()
        head = self.at(lines, "=== round 3 run A 2")
        row = next(i for i in range(head, len(lines)) if lines[i].startswith("### FrameReport mức Counters"))
        lines[row] = lines[row].replace("1 lượt vẽ", "2 lượt vẽ")
        code, out, err = self.run_main(lines)
        self.assertEqual(code, 1, out + err)
        self.assertIn("FRAME_COUNTERS_SAME=0", out)
        self.assertIn(f"FRAME_COUNTERS_DIFF mức Counters: `{FRAME.replace('1 lượt vẽ', '2 lượt vẽ')}` ở 1 lần chạy: "
                      f"{self.path}:{row + 1} (vòng 3 lần A 2)", err)

    def test_a_duplicate_label_is_an_error(self):
        lines = log_lines()
        head = self.at(lines, "=== round 1 run B 1")
        end = self.at(lines, "=== round 1 run", order(1).index("B") + 1)
        lines[end:end] = lines[head:end]
        self.assert_bad(lines, end + 1, "vòng 1: nhãn trùng B 1", f"dòng {head + 1}")

    def test_a_missing_run_is_an_error(self):
        lines = log_lines()
        head = self.at(lines, "=== round 2 run A2 2")
        end = self.at(lines, "=== round 2 run A 2")
        self.assertLess(head, end)
        del lines[head:end]
        self.assert_bad(lines, self.at(lines, "=== round 2") + 1, "vòng 2: thiếu lần chạy A2 2")

    def test_fewer_rounds_than_configured_is_an_error(self):
        lines = log_lines(3)
        self.assert_bad(lines, len(lines), "vòng 3: thiếu lần chạy A 1")

    def test_more_rounds_than_configured_is_an_error(self):
        lines = log_lines(5)
        self.assert_bad(lines, self.at(lines, "=== round 4") + 1, "vòng 4 ngoài 4 vòng")

    def test_a_failed_run_is_an_error(self):
        lines = log_lines()
        i = self.at(lines, "== round 1 done")
        lines.insert(i, "RUN_FAILED round 1 run B")
        self.assert_bad(lines, i + 1, "lần chạy lỗi")

    def test_a_repeated_measurement_is_an_error(self):
        lines = log_lines()
        head = self.at(lines, "=== round 0 run B 1")
        row = next(i for i in range(head, len(lines)) if lines[i].startswith("| Off |"))
        lines.insert(row + 1, lines[row])
        self.assert_bad(lines, row + 2, "vòng 0 lần B 1", "số đo render:Off lặp lại")

    def test_rounds_argument_is_required(self):
        with open(self.path, "w", encoding="utf-8") as f:
            f.write("\n".join(log_lines()) + "\n")
        err = io.StringIO()
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
            self.assertEqual(parse.main(["parse.py", self.path]), 2)
        self.assertIn("--rounds", err.getvalue())


if __name__ == "__main__":
    unittest.main()
