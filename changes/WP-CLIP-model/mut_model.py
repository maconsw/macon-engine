#!/usr/bin/env python3
"""Kiểm rằng model.py biết báo lỗi: mỗi đột biến phải sinh đúng thông báo dự kiến, bản không đột biến phải im lặng.
Chỉ thư viện chuẩn, Python 3.8 trở lên; không sửa tệp nào trong repo. Mỗi ca là một tiến trình riêng có hạn giờ: quá hạn
thì tiến trình bị giết và ca đó tính là LỖI, kể cả khi đột biến làm mô hình lặp vô hạn.

  mut_model.py            thoát 1 nếu có đột biến sống, ca quá hạn, hoặc bản gốc báo lỗi
  mut_model.py --job N    chạy một ca (dùng nội bộ)
"""

import ast
import concurrent.futures
import contextlib
import io
import os
import random
import re
import subprocess
import sys
import tempfile
import time
import types
from pathlib import Path

HERE = Path(__file__).resolve().parent
MODEL = HERE / "model.py"
SEED = 20261222
JOB_SECONDS, INNER_SECONDS = 300, 240  # hạn trong ngắn hơn, để tiến trình cháu không sống sót khi ca bị giết

ROUND_BOX = (
    "(cell(math.floor(shape[0])), cell(math.floor(shape[1])), cell(math.ceil(right)), cell(math.ceil(bottom)))",
    "tuple(round(v) for v in (*shape[:2], right, bottom))",
)
FAR = "return shape[0] + shape[2], shape[1] + shape[3]"
GRID_RULE = "shape[:4])\n\n\ndef in_domain"
DOMAIN_RULE = "(*shape[:4], *far(shape))"
RAISES = "OverflowError"  # đột biến làm mô hình ném lỗi thay vì ghi vào ERRORS
BAND = "if abs(min(inside(s, x + 0.5, y + 0.5) for s in shapes)) >= math.sqrt(0.5):"

CALLS = {
    "f32": lambda m: m.check_f32_leak_cases(),
    "hộp": lambda m: m.check_boxes(random.Random(SEED), 1000),
    "lớn": lambda m: m.check_large(random.Random(SEED), 4000),
    "xa": lambda m: m.check_far_leak(random.Random(SEED), 4000),
    "số học": lambda m: m.check_units(random.Random(SEED), 1000),
    "ngân sách": lambda m: m.check_budget(random.Random(SEED), 200),
    "lưới": lambda m: m.check_grid(random.Random(SEED), 200),
    "lồng": lambda m: m.compare_nesting(random.Random(SEED), 8),
    "lồng rỗng": lambda m: m.compare_nesting(random.Random(SEED), 0),
    "damage": lambda m: m.check_damage(random.Random(SEED), 300, 10),
    "bảng": lambda m: m.check_interner(),
    "neo": lambda m: m.check_anchors(m.PLAN.read_text(encoding="utf-8")),
}

# (tên, phép kiểm, chuỗi cũ, chuỗi mới, một phần thông báo lỗi phải thấy)
MUTANTS = [
    ("hộp ngoài làm tròn", "hộp", *ROUND_BOX, "mặt nạ khác 0 ngoài hộp ngoài"),
    ("hộp ngoài làm tròn, hình xa", "xa", *ROUND_BOX, "hình xa: mặt nạ khác 0"),
    ("bỏ clip khi góc sâu 0 px", "hộp", ">= 0.5 + SLACK for cx", ">= 0.0 for cx", "bỏ nhầm clip"),
    ("không có phần nới", "lớn", "SLACK = 1.0 / 64.0", "SLACK = 0.0", "vượt phần nới"),
    ("f32 không làm tròn", "f32", 'return struct.unpack("<f", struct.pack("<f", v))[0]', "return v", "f32 không cho"),
    ("chỉ kiểm rò bằng f64", "xa", "got = mask(shape, xs[i], ys[j], f32)", "got = mask(shape, xs[i], ys[j])", "không gặp ca f32"),
    ("xét lưới trên cạnh đã cộng f32", "số học", GRID_RULE, "(*shape[:2], *map(f32, far(shape))))\n\n\ndef in_domain", "x + w tròn thành số nguyên"),
    ("xét lưới có dung sai", "số học", "float(v).is_integer() for v", "abs(v - round(v)) < 1e-3 for v", "x + w tròn thành số nguyên"),
    ("tích dp nhân scale không làm tròn về f32", "số học", "f32(min(max(f32(v) * f32(scale), -limit), limit))", "min(max(f32(v) * f32(scale), -limit), limit)", "tích f32 là số nguyên"),
    ("tràn f32 không kẹp", "số học", "    limit = F32_MAX\n", "    limit = 2.0 * F32_MAX\n", RAISES),
    ("cạnh phải cộng bằng f32", "số học", FAR, "return f32(shape[0] + shape[2]), f32(shape[1] + shape[3])", "f32 giấu mất"),
    ("cạnh phải cộng bằng f32, hộp", "số học", FAR, "return f32(shape[0] + shape[2]), f32(shape[1] + shape[3])", "x + w tròn thành số nguyên"),
    ("quên V8", "số học", "in_domain(group) and ", "", "gốc âm vượt miền"),
    ("V8 loại cả giới hạn", "số học", "abs(v) <= DOMAIN", "abs(v) < DOMAIN", "đúng giới hạn âm và cỡ"),
    ("V8 quên dấu âm", "số học", "abs(v) <= DOMAIN", "v <= DOMAIN", "gốc âm vượt miền"),
    ("V8 quên cỡ", "số học", DOMAIN_RULE, "(*shape[:2], *far(shape))", "chỉ cỡ vượt miền"),
    ("V8 quên cạnh xa", "số học", DOMAIN_RULE, "shape[:4]", "chỉ x + w vượt miền"),
    ("bỏ clip theo sai số của hình chưa dời", "lớn", "moved = (f32(shape[0] - ox)", "moved = (f32(shape[0] - ox + SLACK)", "vượt phần nới"),
    ("ngân sách không vào drop_mark", "ngân sách", "dropped_full=(0, 1)", "dropped_full=()", "ngân sách: "),
    ("quên khung sau khung thiếu", "ngân sách", "dropped_full=(0, 1)", "dropped_full=(0,)", "ngân sách: "),
    ("khung thiếu vẫn vẽ mặt nạ", "ngân sách", "return tuple(map(group_box, groups))", "return groups", "sống"),
    ("quên chuyển hình trên lưới", "lưới", "return shape[4] == 0.0 and all(", "return False and all(", "bản ghi clip"),
    ("chuyển cả hình ngoài lưới", "lưới", "all(float(v).is_integer() for v in shape[:4])", "True", "ngoài lưới"),
    ("chuyển cả hình bo góc", "lưới", "return shape[4] == 0.0 and all(", "return all(", "ngoài lưới"),
    ("nhân thay vì lấy nhỏ nhất", "lồng", '("min", min(ms))', '("min", math.prod(ms))', "min không tốt hơn"),
    ("lọc pixel theo mặt nạ", "lồng", BAND, "if min(mask(s, x + 0.5, y + 0.5) for s in shapes) in (0.0, 1.0):", "không xét pixel"),
    ("damage bỏ qua clip của segment", "damage", "if a is None or a[0] != b[0]:", "if a is None:", "để ảnh cũ"),
    ("damage bỏ qua segment con", "damage", "if a[2] != b[2]:", "if False:", "để ảnh cũ"),
    ("dùng lại nhánh không so clip", "damage", "if a and a[0] == place and", "if a and", "để ảnh cũ"),
    ("thiết kế chỉ so scissor", "damage", 'def stale(frames, identity="tập"', 'def stale(frames, identity="scissor"', "ca lồng cố định để ảnh cũ"),
    ("thiết kế chỉ so hình trong cùng", "damage", 'def stale(frames, identity="tập"', 'def stale(frames, identity="cuối"', "ca lồng cố định để ảnh cũ"),
    ("thiết kế xoá bảng mà không vẽ toàn khung", "damage", "reset_forces_full=True", "reset_forces_full=False", "ca xoá bảng cố định để ảnh cũ"),
    ("đột biến damage bị vô hiệu", "damage", '"cuối": kept[-1:]', '"cuối": kept', "sống"),
    ("xoá bảng giữa khung", "bảng", "return self.ids.setdefault(key,", "len(self.ids) >= self.limit and self.ids.clear()\n        return self.ids.setdefault(key,", "trùng số"),
    ("danh tính tập theo giá trị, không theo bit", "bảng", 'b"".join(struct.pack("<5f", *s) for s in kept)', "kept", "+0 và -0"),
    ("ngưỡng cố định", "bảng", "adaptive=True", "adaptive=False", "cảnh tĩnh"),
    ("ngưỡng lệch một", "bảng", "len(self.ids) >= self.limit or", "len(self.ids) > self.limit + 1 or", "ngưỡng bảng sai"),
]


def load(old=None, new=None):
    source = MODEL.read_text(encoding="utf-8")
    if old is not None:
        if source.count(old) != 1:
            raise ValueError(f"chuỗi cần đột biến xuất hiện {source.count(old)} lần: {old}")
        source = source.replace(old, new)
    module = types.ModuleType("clip_model")
    module.__file__ = str(MODEL)
    exec(compile(source, str(MODEL), "exec"), module.__dict__)
    return module


def judge(name, errors, want):
    """Trả lỗi (hoặc None). `want` rỗng: phải không có lỗi nào."""
    if want is None:
        return f"{name}: bản gốc báo lỗi {errors[:2]}" if errors else None
    return None if any(want in e for e in errors) else f"{name}: SỐNG, lỗi thấy được {errors[:2]}"


def run_clean(call):
    module = load()
    CALLS[call](module)
    return judge(f"nền '{call}'", module.ERRORS, "không có pixel mép" if call == "lồng rỗng" else None)


def run_mutant(index):
    name, call, old, new, want = MUTANTS[index]
    module = load(old, new)
    try:
        CALLS[call](module)
    except (OverflowError, ValueError) as error:
        module.ERRORS.append(f"{type(error).__name__}: {error}")
    return judge(name, module.ERRORS, want)


def enter_line(plan):
    """Số dòng của neo `DamageTracker::enter` trong kế hoạch (chuỗi); số này đổi mỗi lần mã dời dòng."""
    found = re.findall(r"`DamageTracker::enter` \(`damage\.rs:(\d+)`\)", plan)
    return found[0] if len(found) == 1 else None


def run_anchors(_):
    """Đột biến phía tài liệu và phép nhận khai báo."""
    problems = []
    plan = load().PLAN.read_text(encoding="utf-8")
    line = enter_line(plan)
    if line is None:
        return "kế hoạch không còn đúng một neo `DamageTracker::enter`"
    good = f"`DamageTracker::enter` (`damage.rs:{line}`)"
    cases = [
        ("neo lệch một dòng", good.replace(line, str(int(line) + 1)), "neo lệch"),
        ("neo quá cuối tệp", good.replace(line, "999999"), "neo lệch"),
        ("neo sai kiểu chứa", good.replace("DamageTracker", "Diff"), "neo lệch"),
        ("neo tới tệp không có", good.replace("damage.rs", "missing.rs"), "neo lệch"),
        ("neo sai dạng", f"(`DamageTracker::enter`, `damage.rs:{line}`)", "không ở dạng"),
        ("neo bị xoá", "", "khác dự kiến"),
    ]
    for name, new, want in cases:
        module = load()
        module.check_anchors(plan.replace(good, new))
        problems.append(judge(name, module.ERRORS, want))
    declares = load().declares
    for source, name, want in (
        ("fn enter(", "enter", True),
        ("    pub(crate) used: u64,", "used", True),
        ("fn reenter(", "enter", False),
        ("fn enter_all(", "enter", False),
        ("// fn enter(", "enter", False),
        ("self.enter(segment);", "enter", False),
        ("/* fn enter() {} */", "enter", False),
        ("/*\n/* lồng */\nfn enter() {}\n*/", "enter", False),
        ('let s = "\nfn enter() {}\n";', "enter", False),
        ("impl A {\n    fn enter() {}", "A::enter", True),
        ("impl<'a> A<'a> {\n    fn f() { g('}') }\n    fn enter() {}", "A::enter", True),
        ("impl T for A {\n    fn enter() {}", "A::enter", True),
        ("impl A for B {\n    fn enter() {}", "A::enter", False),
        ("struct A {\n    used: u64,", "A::used", True),
        ("impl A {\n}\nfn enter() {}", "A::enter", False),
        ("struct A;\nfn enter() {}", "A::enter", False),
        ("impl A {\n}\nimpl B {\n    fn enter() {}", "A::enter", False),
        ("impl A {\n    fn f() {\n        fn enter() {}", "A::enter", False),
    ):
        lines = source.split("\n")
        number = next((i + 1 for i, line in enumerate(lines) if "enter" in line or "used" in line), 0)
        if declares(lines, number, name) != want:
            problems.append(f"nhận khai báo sai: {source!r} {name}")
    return "; ".join(p for p in problems if p) or None


def run_main(_):
    """`--write` chỉ ghi khi mọi thứ đạt; `--check` không bao giờ ghi. `report` được thay để chạy nhanh."""
    problems = []
    original = load().PLAN.read_bytes()
    line = int(enter_line(original.decode("utf-8")) or 0)
    broken = original.replace(b"damage.rs:%d" % line, b"damage.rs:%d" % (line + 1))
    unblocked = original.replace(b"<!-- gen:model -->", b"")
    cases = [
        ("ghi khi mô hình lỗi", original, ["--write"], True, 1, False),
        ("ghi khi neo lệch", broken, ["--write"], False, 1, False),
        ("ghi khi thiếu khối", unblocked, ["--write"], False, 1, False),
        ("so khi khối lệch", original, ["--check"], False, 1, False),
        ("tham số lạ", original, ["--wirte"], False, 2, False),
        ("ghi khi đạt", original, ["--write"], False, 0, True),
    ]
    with tempfile.TemporaryDirectory() as tmp:
        for name, content, argv, fails, want_code, want_write in cases:
            module = load()
            module.PLAN = Path(tmp) / "WP-CLIP.md"
            module.PLAN.write_bytes(content)

            def report(module=module, fails=fails):
                module.need(not fails, "lỗi giả")
                return "nội dung mới"

            module.report = report
            with contextlib.redirect_stdout(io.StringIO()):
                code = module.main(argv)
            written = module.PLAN.read_bytes() != content
            if (code, written) != (want_code, want_write):
                problems.append(f"{name}: thoát {code}, ghi {written}")
    return "; ".join(problems) or None


def run_args(_):
    """`--job` với tham số không hợp lệ: thoát 2, không chạy ca nào."""
    problems = []
    for bad in ("-1", "abc", "1.5", "", "²", str(len(JOBS))):
        with contextlib.redirect_stdout(io.StringIO()):
            try:
                code = main(["--job", bad])
            except (ValueError, IndexError) as error:
                code = type(error).__name__
        if code != 2:
            problems.append(f"--job {bad!r}: {code}")
    return "; ".join(problems) or None


def run_optimized(_):
    """Chạy thật cả chương trình đã đột biến bằng `python -O ... --write`: phải thoát 1 và không ghi."""
    source = MODEL.read_text(encoding="utf-8").replace(*ROUND_BOX)
    clean = load()
    source = source.replace(
        'SRC = HERE.parent.parent / "crates" / "macon-engine" / "src"', f"SRC = Path({str(clean.SRC)!r})"
    ).replace('TOOLS = HERE.parent.parent / "tools"', f"TOOLS = Path({str(clean.TOOLS)!r})")
    with tempfile.TemporaryDirectory() as tmp:
        model, plan = Path(tmp) / "m" / "model.py", Path(tmp) / "WP-CLIP.md"
        model.parent.mkdir()
        model.write_bytes(source.encode("utf-8"))
        before = clean.PLAN.read_bytes()
        plan.write_bytes(before)
        command = [sys.executable, "-O", str(model), "--write"]
        done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=INNER_SECONDS)
        out = done.stdout.decode("utf-8")
        if done.returncode != 1 or plan.read_bytes() != before or "mặt nạ khác 0 ngoài hộp ngoài" not in out:
            return f"python -O: thoát {done.returncode}, ghi {plan.read_bytes() != before}: {out[-300:]}"
    return None


def run_hang(_):
    """Ca giả lặp quá lâu, để kiểm chính cơ chế hạn giờ."""
    time.sleep(60)


# Ca dài nhất vào trước để các tiến trình kết thúc gần nhau.
JOBS = [(run_optimized, 0), (run_anchors, 0), (run_main, 0), (run_args, 0)]
JOBS += [(run_mutant, i) for i in sorted(range(len(MUTANTS)), key=lambda i: MUTANTS[i][1] != "damage")]
JOBS += [(run_clean, call) for call in CALLS]
REAL = len(JOBS)
JOBS.append((run_hang, 0))


def launch(index, seconds=JOB_SECONDS):
    """Chạy một ca trong tiến trình riêng. `subprocess.run` giết tiến trình khi quá hạn."""
    job, argument = JOBS[index]
    name = f"{job.__name__}({MUTANTS[argument][0] if job is run_mutant else argument})"
    command = [sys.executable, "-B", str(Path(__file__).resolve()), "--job", str(index)]
    try:
        done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=seconds)
    except subprocess.TimeoutExpired:
        return f"{name}: quá hạn {seconds} s, đã giết"
    if done.returncode == 0:
        return None
    return f"{name}: " + (done.stdout or done.stderr[-600:]).decode("utf-8", "replace").strip()


def main(argv):
    if len(argv) == 2 and argv[0] == "--job" and re.fullmatch(r"[0-9]+", argv[1]) and int(argv[1]) < len(JOBS):
        job, argument = JOBS[int(argv[1])]
        problem = job(argument)
        if problem:
            print(problem)
        return 1 if problem else 0
    if argv:
        print("dùng: mut_model.py [--job N]")
        return 2
    problems = []
    for path in (MODEL, Path(__file__)):
        if any(isinstance(node, ast.Assert) for node in ast.walk(ast.parse(path.read_text(encoding="utf-8")))):
            problems.append(f"{path.name} dùng assert")
    hung = launch(REAL, 2)
    if not hung or "quá hạn" not in hung:
        problems.append(f"ca treo không bị giết đúng hạn: {hung}")
    with concurrent.futures.ThreadPoolExecutor(max_workers=min(4, os.cpu_count() or 1)) as pool:
        problems += pool.map(launch, range(REAL))
    problems = [p for p in problems if p]
    for problem in problems:
        print(f"LỖI: {problem}")
    print(f"mut_model: {len(MUTANTS)} đột biến mô hình, {REAL - len(MUTANTS)} ca khác, 1 ca treo: " + ("LỖI" if problems else "OK"))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
