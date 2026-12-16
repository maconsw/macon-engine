"""Test của parse.py với dữ liệu giả: kiểm lỗi dữ liệu (thiếu, thừa, sai dạng, kèm vị trí), quy tắc vòng nhiễm
(chênh > 3 % giữa hai lần cùng loại, tải >= 1,0) và kiểm bộ đếm "khung cuối".

Chạy từ gốc repo: python -m unittest discover -s changes/WP-RT1-perf -p "test_*.py"
"""

import contextlib
import io
import os
import tempfile
import unittest

import parse

FRAME = "60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên"
OFF_FRAME = "0 primitive, 0 lượt vẽ, 0 pass, 0 byte instance, 0 byte tải lên"
VP_FRAME = {0: "400 primitive, 1 lượt vẽ, 1 pass, 25600 byte instance",
            4: "524 primitive, 6 lượt vẽ, 5 pass, 33536 byte instance",
            15: "865 primitive, 17 lượt vẽ, 16 pass, 55360 byte instance"}


def order(i):
    """Thứ tự sáu lần chạy của vòng `i`, như hàm `order` của run.sh."""
    seq = [["A2", "X", "Y", "Y", "X", "A2"], ["X", "A2", "Y", "Y", "A2", "X"], ["X", "Y", "A2", "A2", "Y", "X"]]
    x, y = ("A", "B") if i % 2 == 0 else ("B", "A")
    return [{"X": x, "Y": y}.get(w, w) for w in seq[(i // 2) % 3]]


def run_block(label, frame=FRAME, vp_frame=None, scale=1.0):
    """Đầu ra rút gọn của `frame_report overhead` rồi `frame_report viewports` của một lần chạy."""
    vp_frame = vp_frame or VP_FRAME
    base = {"A": 32.0, "B": 31.0, "A2": 32.5}[label] * scale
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
    lines += ["## viewports: cảnh UI 1280x720 (400 hình) cộng M viewport, mức Timings, adapter giả", "",
              "| viewports | render p50 ms | p95 ms | p99 ms | n | encode p50 ms | encode p95 ms | encode p99 ms | n |",
              "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for m in parse.VIEWPORTS:
        lines.append(f"| M={m} | {base / 4 + m:.3f} | {base / 3 + m:.3f} | 20.0 | 120 | 1.{m:03d} | 1.2 | 1.3 | 120 |")
    lines.append("")
    for m in parse.VIEWPORTS:
        lines.append(f"### viewports M={m} (khung cuối: {vp_frame[m]})")
    lines += ["", "## viewports, mức GpuTimings: 200 khung đo sau 5 khung khởi động mỗi cảnh", "",
              "| viewports | pass | GPU p50 ms | GPU p95 ms | GPU p99 ms | n | CPU p50 ms | CPU p95 ms | CPU p99 ms | n |",
              "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for m in parse.VIEWPORTS:
        lines.append(f"| M={m} | {1 + m} | 9.0 | 9.5 | 9.9 | 200 | 1.0 | 1.1 | 1.2 | 200 |")
    return lines


def log_lines(rounds=4, load=0.1, blocks=None):
    """Log giả của run.sh. `blocks(vòng, nhãn, lần)` thay khối của một lần chạy (mặc định `run_block(nhãn)`)."""
    lines = ["== prebuild (giả)", "LOAD_OK"]
    for i in range(rounds):
        seq = order(i)
        count = {"A": 0, "B": 0, "A2": 0}
        lines.append(f"== round {i} start, loadavg {load} 0.1 0.1 1/9 9")
        for w in seq:
            count[w] += 1
            lines.append(f"=== round {i} run {w} {count[w]} order {','.join(seq)}")
            lines += blocks(i, w, count[w]) if blocks else run_block(w)
        lines.append(f"== round {i} done, loadavg {load} 0.1 0.1 1/9 9")
    return lines


def index(lines, prefix, nth=0):
    """Số dòng (từ 1) của dòng thứ `nth` bắt đầu bằng `prefix`."""
    hits = [k for k, line in enumerate(lines, 1) if line.startswith(prefix)]
    return hits[nth]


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

    def test_complete_log_prints_both_tables_and_raw_rows(self):
        code, out, err = self.run_main(log_lines())
        self.assertEqual(code, 0, out + err)
        self.assertIn("4 vòng đủ 6 lần chạy", out)
        self.assertIn("## A (nhánh) / B (main), chưa lọc", out)
        self.assertIn("## A / A' (sàn nhiễu A/A), đã loại vòng nhiễm", out)
        for key in parse.KEYS:
            self.assertIn(f"| {key} | 4 |", out)
        self.assertIn("FRAME_COUNTERS_SAME=1", out)
        self.assertNotIn("FRAME_COUNTERS_AB", out)
        self.assertIn("Vòng tải >= 1.0 (loại mọi số đo): 0/4", out)
        # Bảng số thô: 4 vòng × 6 lần.
        self.assertEqual(out.count("| A1 |") + out.count("| A2 |") + out.count("| B1 |"), 12)
        # Bảng GpuTimings của viewports không vào số đo: một số đo mỗi khoá mỗi lần chạy (không "lặp lại").
        self.assertEqual(err, "")

    def test_values_are_read_from_the_right_columns(self):
        runs, frames, orders, loads, where = parse.parse(self._write(log_lines(rounds=1)))
        a1 = runs[(0, "A", 1)]
        self.assertEqual(a1["render:Off"], 32.0)
        self.assertEqual(a1["render:GpuTimings"], 35.0)
        self.assertEqual(a1["encode:Timings"], 3.5)
        self.assertEqual(a1["vp:render:M4"], 12.0)
        self.assertAlmostEqual(a1["vp:render95:M15"], 32.0 / 3 + 15, places=3)
        self.assertEqual(a1["vp:encode:M15"], 1.015)
        self.assertEqual(frames[(0, "A", 1)]["M4"], VP_FRAME[4])
        self.assertEqual(loads[0]["start"][0], 0.1)

    def _write(self, lines):
        with open(self.path, "w", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(lines) + "\n")
        return self.path

    def test_missing_round_is_an_error_at_the_end_of_the_file(self):
        lines = log_lines(rounds=3)
        self.assert_bad(lines, len(lines), "vòng 3: thiếu lần chạy A 1")

    def test_extra_round_is_an_error(self):
        lines = log_lines(rounds=5)
        self.assert_bad(lines, index(lines, "=== round 4 run"), "vòng 4 ngoài 4 vòng")

    def test_missing_run_is_an_error_at_the_round(self):
        lines = log_lines()
        start = index(lines, "=== round 2 run B 2")
        end = index(lines, "=== round 2 run", 4)
        del lines[start - 1:end - 1]
        self.assert_bad(lines, index(lines, "=== round 2 run"), "vòng 2: thiếu lần chạy B 2")

    def test_duplicate_label_is_an_error(self):
        lines = log_lines()
        at = index(lines, "=== round 1 run A 2")
        lines[at - 1] = lines[at - 1].replace("run A 2", "run A 1")
        self.assert_bad(lines, at, "nhãn trùng A 1")

    def test_changed_order_is_an_error(self):
        lines = log_lines()
        at = index(lines, "=== round 0 run", 3)
        lines[at - 1] = lines[at - 1].replace("order A2,", "order B,")
        self.assert_bad(lines, at, "thứ tự")

    def test_the_same_garbage_order_in_every_header_is_an_error(self):
        # Codex rt1b-r1 E: các header cùng vòng đồng nhất với nhau nhưng không phải lịch ABBA của vòng.
        lines = [line.replace("order A2,A,B,B,A,A2", "order garbage") for line in log_lines()]
        self.assert_bad(lines, index(lines, "=== round 0 run"), "vòng 0", "thứ tự khai báo garbage",
                        "A2,A,B,B,A,A2")

    def test_swapped_complete_runs_are_an_error(self):
        # Codex rt1b-r1 E: đổi chỗ hai khối chạy hoàn chỉnh (giữ header của chúng): mọi header vẫn đúng, nhưng thứ
        # tự chạy thực tế (A2 B A ...) khác lịch (A2 A B ...).
        lines = log_lines()
        first, second, third = (index(lines, "=== round 0 run", k) for k in (1, 2, 3))
        a1, b1 = lines[first - 1:second - 1], lines[second - 1:third - 1]
        self.assertTrue(a1[0].startswith("=== round 0 run A 1") and b1[0].startswith("=== round 0 run B 1"))
        lines[first - 1:third - 1] = b1 + a1
        self.assert_bad(lines, first, "vòng 0", "lần chạy thứ 2 là B 1", "lịch ABBA cần A 1")

    def test_a_run_outside_its_round_is_an_error(self):
        lines = log_lines()
        start = index(lines, "=== round 1 run")
        end = index(lines, "=== round 1 run", 1)
        block = lines[start - 1:end - 1]
        del lines[start - 1:end - 1]
        done = index(lines, "== round 0 done")
        lines[done - 1:done - 1] = block
        self.assert_bad(lines, done, "lần chạy của vòng 1 nằm ngoài khối của vòng 1")

    def test_non_finite_or_non_positive_times_are_errors(self):
        # Codex rt1b-r1 D: `float` nhận `nan`, `inf`; 0 làm phép chia của quy tắc nhiễm lỗi.
        for bad in ("0.000", "nan", "inf", "-1.5"):
            lines = log_lines()
            at = index(lines, "| Timings |", 0)
            lines[at - 1] = f"| Timings | {bad} | 41.0 | 45.0 | 120 | +0.00 % | 35.0 | +0.00 % |"
            with self.subTest(bad=bad):
                self.assert_bad(lines, at, "render:Timings", "hữu hạn và dương")
        lines = log_lines()
        at = index(lines, "| M=4 |")
        lines[at - 1] = "| M=4 | 12.0 | 14.0 | 20.0 | 120 | 0.000 | 1.2 | 1.3 | 120 |"
        self.assert_bad(lines, at, "vp:encode:M4", "hữu hạn và dương")

    def test_non_finite_or_negative_loads_are_errors(self):
        for bad in ("nan", "inf", "-0.5"):
            lines = log_lines()
            at = index(lines, "== round 1 start")
            lines[at - 1] = f"== round 1 start, loadavg {bad} 0.1 0.1 1/9 9"
            with self.subTest(bad=bad):
                self.assert_bad(lines, at, "tải start", "hữu hạn và không âm")
        lines = log_lines()
        at = index(lines, "== round 1 start")
        lines[at - 1] = "== round 1 start, loadavg 0.00 0.1 0.1 1/9 9"
        code, out, err = self.run_main(lines)
        self.assertEqual(code, 0, out + err)

    def test_timed_out_run_is_an_error(self):
        # Codex rt1b-r1 F: run.sh ghi `RUN_TIMEOUT` khi một lần chạy bench quá hạn.
        lines = log_lines()
        at = index(lines, "== round 1 done")
        lines.insert(at - 1, "RUN_TIMEOUT round 1 run A 2 mode viewports after 600s (exit 124)")
        self.assert_bad(lines, at, "lần chạy quá hạn", "round 1 run A 2 mode viewports")

    def test_run_sh_bounds_every_bench_process(self):
        # Mọi lần gọi `frame_report` của vòng ABBA nằm dưới `timeout`, và quá hạn ghi `RUN_TIMEOUT` có vòng, nhãn,
        # lần và chế độ.
        with open(os.path.join(os.path.dirname(parse.__file__), "run.sh"), encoding="utf-8") as f:
            text = f.read()
        bench = [line for line in text.splitlines() if '"${BIN[$w]}"' in line]
        self.assertEqual(len(bench), 1, bench)
        self.assertIn('timeout -k 10 "$RUN_TIMEOUT" taskset', bench[0])
        self.assertIn('RUN_TIMEOUT round $i run $w ${count[$w]} mode $mode', text)

    def test_missing_measure_is_an_error_at_the_run_head(self):
        lines = log_lines()
        at = index(lines, "| M=4 |", 6)  # lần chạy thứ 4 của vòng 0 (mỗi lần có hai hàng M=4)
        head = max(k for k, line in enumerate(lines[:at], 1) if line.startswith("=== round"))
        del lines[at - 1]
        self.assert_bad(lines, head, "thiếu số đo", "vp:render:M4")

    def test_missing_viewport_frame_line_is_an_error(self):
        lines = log_lines()
        at = index(lines, "### viewports M=15", 2)
        head = max(k for k, line in enumerate(lines[:at], 1) if line.startswith("=== round"))
        del lines[at - 1]
        self.assert_bad(lines, head, "thiếu dòng khung cuối M15")

    def test_repeated_measure_is_an_error(self):
        lines = log_lines()
        at = index(lines, "| M=0 |")
        lines.insert(at, lines[at - 1])
        self.assert_bad(lines, at + 1, "vp:render:M0 lặp lại")

    def test_non_number_is_an_error(self):
        lines = log_lines()
        at = index(lines, "| Timings |", 0)
        lines[at - 1] = "| Timings | abc | 41.0 | 45.0 | 120 | +0.00 % | 35.0 | +0.00 % |"
        self.assert_bad(lines, at, "render:Timings", "không phải số")

    def test_unexpected_viewport_row_is_an_error(self):
        lines = log_lines()
        at = index(lines, "| M=4 |")
        lines[at - 1] = "| M=5 | 1.0 | 1.0 | 1.0 | 1 | 1.0 | 1.0 | 1.0 | 1 |"
        self.assert_bad(lines, at, "hàng viewports lạ")

    def test_failed_run_is_an_error(self):
        lines = log_lines()
        at = index(lines, "== round 1 done")
        lines.insert(at - 1, "RUN_FAILED round 1 run A")
        self.assert_bad(lines, at, "lần chạy lỗi")

    def test_missing_or_bad_load_line_is_an_error(self):
        lines = log_lines()
        at = index(lines, "== round 2 done")
        del lines[at - 1]
        self.assert_bad(lines, index(lines, "=== round 2 run"), "vòng 2: thiếu dòng tải done")
        lines = log_lines()
        at = index(lines, "== round 1 start")
        lines[at - 1] = "== round 1 start, loadavg x 0.1 0.1 1/9 9"
        self.assert_bad(lines, at, "tải start không phải số")
        lines = log_lines()
        at = index(lines, "== round 1 start")
        lines.insert(at, lines[at - 1])
        self.assert_bad(lines, at + 1, "dòng tải start lặp lại")

    def test_bad_arguments(self):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            self.assertEqual(parse.main(["parse.py", self.path]), 2)
            self.assertEqual(parse.main(["parse.py", self.path, "--rounds", "0"]), 2)
            self.assertEqual(parse.main(["parse.py", self.path, "--rounds", "x"]), 2)
        self.assertIn("dùng:", err.getvalue())

    def test_a_loaded_round_is_excluded_from_every_measure(self):
        def blocks(r, label, n):
            return run_block(label)
        lines = log_lines(blocks=blocks)
        at = index(lines, "== round 3 done")
        lines[at - 1] = "== round 3 done, loadavg 1.00 0.5 0.4 1/9 9"
        code, out, err = self.run_main(lines)
        self.assertEqual(code, 0, out + err)
        self.assertIn("Vòng tải >= 1.0 (loại mọi số đo): 1/4 (3)", out)
        filtered = out.split("## A (nhánh) / B (main), đã loại vòng nhiễm")[1].split("##")[0]
        for key in parse.KEYS:
            self.assertIn(f"| {key} | 3 |", filtered)
            self.assertRegex(filtered, rf"\| {key} \| 3 \|.*\| 1 \|")
        unfiltered = out.split("## A (nhánh) / B (main), chưa lọc")[1].split("##")[0]
        self.assertIn("| render:Off | 4 |", unfiltered)

    def test_a_noisy_pair_is_excluded_for_that_measure_only(self):
        def blocks(r, label, n):
            # Vòng 1, lần B 2 chậm 5 % (> 3 %): chỉ vòng 1 bị loại ở bảng A/B, không ở bảng A/A'.
            return run_block(label, scale=1.05 if (r, label, n) == (1, "B", 2) else 1.0)
        code, out, err = self.run_main(log_lines(blocks=blocks))
        self.assertEqual(code, 0, out + err)
        ab = out.split("## A (nhánh) / B (main), đã loại vòng nhiễm")[1].split("##")[0]
        aa = out.split("## A / A' (sàn nhiễu A/A), đã loại vòng nhiễm")[1].split("##")[0]
        self.assertIn("| render:Off | 3 |", ab)
        self.assertIn("| render:Off | 4 |", aa)
        # Số đo mà lần chậm không vượt 3 % (encode cố định) giữ đủ vòng.
        self.assertIn("| encode:Timings | 4 |", ab)

    def test_a_noise_of_exactly_three_percent_is_kept(self):
        self.assertFalse(parse.noisy([100.0, 103.0]))
        self.assertTrue(parse.noisy([100.0, 103.01]))
        self.assertTrue(parse.noisy([103.01, 100.0]))

    def test_differing_counters_of_the_same_code_fail(self):
        def blocks(r, label, n):
            frame = FRAME.replace("1 pass", "2 pass") if (r, label, n) == (2, "A2", 1) else FRAME
            return run_block(label, frame=frame)
        lines = log_lines(blocks=blocks)
        code, out, err = self.run_main(lines)
        self.assertEqual(code, 1, out)
        self.assertIn("FRAME_COUNTERS_SAME=0", out)
        self.assertIn("## A (nhánh) / B (main), chưa lọc", out)
        self.assertIn("FRAME_COUNTERS_DIFF A/A2 Counters:", err)
        self.assertIn(f"{self.path}:", err)
        self.assertIn("vòng 2 lần A2 1", err)

    def test_counters_differing_only_between_a_and_b_are_reported_not_failed(self):
        def blocks(r, label, n):
            vp = dict(VP_FRAME)
            if label == "B":
                vp[4] = vp[4].replace("33536", "33600")
            return run_block(label, vp_frame=vp)
        code, out, err = self.run_main(log_lines(blocks=blocks))
        self.assertEqual(code, 0, out + err)
        self.assertIn("FRAME_COUNTERS_SAME=1", out)
        self.assertIn(f"FRAME_COUNTERS_AB M4: A `{VP_FRAME[4]}` / B `{VP_FRAME[4].replace('33536', '33600')}`", out)


if __name__ == "__main__":
    unittest.main()
