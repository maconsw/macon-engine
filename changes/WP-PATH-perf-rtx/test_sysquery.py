"""Test của `sysquery.py` và của mọi chỗ trong kit hỏi trạng thái tiến trình/GPU bằng lệnh ngoài (yêu cầu của chủ dự án
trên PR #203: truy vấn lỗi không được thành "0 tiến trình" hay "đã chết").

- `FAULTS` × `SITES`: tiêm từng dạng lỗi (không chạy được, quá hạn, mã khác 0, stderr, stdout rỗng, đầu ra cụt) vào từng
  chỗ hỏi, ở lớp `subprocess.run`; mỗi chỗ phải trả đúng kết quả "không chắc" của nó. Bản không lỗi của cùng chỗ phải
  trả lời được (ca kiểm không xanh giả vì đầu ra mẫu sai).
- Các dạng lỗi của `ask` với tiến trình con THẬT; tiến trình thật còn sống rồi đã chết (POSIX và Windows).
- `MUTANTS`: bỏ từng điều kiện ⇒ ít nhất một kiểm của `CHECKS` sai.

Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import base64
import contextlib
import io
import os
import subprocess
import sys
import tempfile
import types
import unittest
import uuid
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gpulock as G  # noqa: E402
import proctree as T  # noqa: E402
import run as R  # noqa: E402
import sysquery as Q  # noqa: E402
import test_proctree as TP  # noqa: E402

ME, CHILD, GONE = os.getpid(), 900001, 900002
PGRP = 77
MARK = "rtx-tree-abc"


def b64(text):
    return base64.b64encode(text.encode("utf-8")).decode("ascii")


POSIX_OUT = f"    1 Ss   /sbin/init\n{ME} S+ python test\n{CHILD} S python -c x {MARK}\n900003 Z [python] {MARK}\n"
PY = b64("python.exe")
CIM_ROWS = [f"0 {b64('System Idle Process')} -\r\n", f"{ME} {PY} {b64('python test')}\r\n",
            f"{CHILD} {PY} {b64('python -c a' + chr(10) + 'b ' + MARK)}\r\n"]
CIM_OUT = "".join(CIM_ROWS) + f"RTX_QUERY_OK n={len(CIM_ROWS)}\r\n"
TASKLIST_OUT = (f'"System","4","Services","0","28,460 K"\r\n"python.exe","{ME}","Console","1","9 K"\r\n'
                '"Cargo.exe","900001","Console","1","1,234 K"\r\n')
GROUP_OUT = f"  1 Ss\n {PGRP} S+\n 88 S\n 88 Z\n"
LOCK_OUT = f"  1 0 /sbin/init\n {ME} 1 python run.py\n"
MSYS_OUT = {"-f": "  u  400  300 ?  17:10:36 python run.py\n", "-l": f"  400  300  200  {ME}  ? 197609 17:10:36 python\n"}
NVSMI_OUT = "NVIDIA GeForce RTX 5060, 1, P8, 40, 210, 405, 10.00, 0, 30\n"


# --- Tiêm lỗi --------------------------------------------------------------------------------------------------------


def done(argv, out, code=0, err=b""):
    return subprocess.CompletedProcess(argv, code, out, err)


def raising(error):
    def fault(argv, out):
        raise error
    return fault


# Mỗi lỗi nhận argv và đầu ra ĐÚNG (bytes). Mọi lỗi trừ hai lỗi đầu giữ đầu ra đúng nhiều nhất có thể, để chỉ điều kiện
# tương ứng của `ask` bắt được nó.
FAULTS = {
    "không chạy được": raising(FileNotFoundError(2, "giả lập")),
    "quá hạn": raising(subprocess.TimeoutExpired(["x"], 1)),
    "mã khác 0": lambda argv, out: done(argv, out, 1),
    "mã khác 0, stdout rỗng": lambda argv, out: done(argv, b"", 1, b"loi"),
    "stderr": lambda argv, out: done(argv, out, 0, b"Get-CimInstance : Access denied\n"),
    "stdout rỗng": lambda argv, out: done(argv, b""),
    "stdout chỉ khoảng trắng": lambda argv, out: done(argv, b" \r\n\r\n"),
    "đầu ra cụt": lambda argv, out: done(argv, out[:-2]),
}


@contextlib.contextmanager
def answering(respond):
    """`subprocess.run` của cả kit trả `respond(argv)`."""
    with mock.patch.object(subprocess, "run", lambda argv, **kw: respond(argv)):
        yield


class LogStub:
    def __init__(self):
        self.lines = []

    def line(self, text):
        self.lines.append(text)


UNCERTAIN = "không chắc"


def outcome(fn, *errors):
    """Kết quả của `fn`, hay `UNCERTAIN` nếu ném một trong `errors`."""
    try:
        return fn()
    except errors:
        return UNCERTAIN


def on(module, windows, fn):
    def call():
        with mock.patch.object(module, "WINDOWS", windows):
            return fn()
    return call


def ask_others():
    with mock.patch.object(R, "sys", types.SimpleNamespace(platform="win32")):
        return outcome(lambda: R.others(False), R.Stop)


def ask_power():
    with mock.patch.object(R, "sys", types.SimpleNamespace(platform="win32")):
        return R.power_plan()


def ask_nvsmi():
    log = LogStub()
    R.nvsmi(log, "x")
    return log.lines[0].split(" text=")[0]


def ask_group(pgid):
    fake = types.SimpleNamespace(killpg=lambda pgid, sig: None, getpgrp=lambda: PGRP)
    with mock.patch.object(T, "os", fake):
        return outcome(lambda: T.GroupApi().group_size(pgid, 5.0), T.TreeError)


def table_pids():
    table = G.process_table()
    return UNCERTAIN if table is None else sorted(table.procs)


def ask_leftover():
    with contextlib.redirect_stdout(io.StringIO()) as out:
        code = Q.main(["tree"])
    lines = out.getvalue().splitlines()
    return code, lines[-1].split()[1]


def msys(argv):
    return MSYS_OUT[argv[-1]]


# (chỗ hỏi, lời gọi, đầu ra đúng theo argv, câu trả lời khi không lỗi, kết quả "không chắc")
SITES = [
    ("pid_alive Windows, còn sống", on(Q, True, lambda: outcome(lambda: TP.pid_alive(CHILD, MARK), Q.QueryError)),
     lambda argv: CIM_OUT, True, UNCERTAIN),
    ("pid_alive Windows, đã chết", on(Q, True, lambda: outcome(lambda: TP.pid_alive(GONE, MARK), Q.QueryError)),
     lambda argv: CIM_OUT, False, UNCERTAIN),
    ("pid_alive POSIX, còn sống", on(Q, False, lambda: outcome(lambda: TP.pid_alive(CHILD, MARK), Q.QueryError)),
     lambda argv: POSIX_OUT, True, UNCERTAIN),
    ("pid_alive POSIX, zombie", on(Q, False, lambda: outcome(lambda: TP.pid_alive(900003, MARK), Q.QueryError)),
     lambda argv: POSIX_OUT, False, UNCERTAIN),
    ("marked_pids", on(Q, False, lambda: outcome(lambda: TP.marked_pids(MARK), Q.QueryError)),
     lambda argv: POSIX_OUT, [CHILD], UNCERTAIN),
    ("sysquery.py tree", on(Q, True, ask_leftover), lambda argv: CIM_OUT, (1, "found"), (2, "unknown")),
    ("GroupApi.group_size", lambda: ask_group(88), lambda argv: GROUP_OUT, 1, UNCERTAIN),
    ("GroupApi.group_size, chỉ còn zombie", lambda: ask_group(99), lambda argv: GROUP_OUT + " 99 Z\n", 0, UNCERTAIN),
    ("gpulock.process_table POSIX", on(G, False, table_pids), lambda argv: LOCK_OUT, sorted([1, ME]), UNCERTAIN),
    ("gpulock.process_table Windows", on(G, True, table_pids), msys, [400], UNCERTAIN),
    ("gpulock.ps_pid Windows", on(G, True, lambda: G.ps_pid(ME)), msys, 400, None),
    ("run.others", ask_others, lambda argv: TASKLIST_OUT, (1, "cargo.exe"), UNCERTAIN),
    ("run.nvsmi", ask_nvsmi, lambda argv: NVSMI_OUT, "NVSMI phase=x ok=1", "NVSMI phase=x ok=0"),
    ("run.power_plan", ask_power, lambda argv: "Power Scheme GUID: x\r\n", "Power Scheme GUID: x", "-"),
]


def check_every_site_and_fault():
    """Mọi chỗ hỏi × mọi dạng lỗi."""
    for name, call, good, answer, uncertain in SITES:
        with answering(lambda argv: done(argv, good(argv).encode("utf-8"))):
            got = call()
        if got != answer:
            return f"{name}: không lỗi mà trả {got!r}, cần {answer!r}"
        for fault, apply in FAULTS.items():
            with answering(lambda argv: apply(argv, good(argv).encode("utf-8"))):
                got = call()
            if got != uncertain:
                return f"{name}, {fault}: trả {got!r}, cần {uncertain!r}"
    return None


# Lệnh thoát 0, không stderr, có xuống dòng cuối, nhưng bảng không chứng minh được là đủ. (nhãn, chỗ hỏi, đầu ra)
BAD_TABLES = [
    ("PowerShell thiếu dòng xác nhận", "pid_alive Windows, đã chết", "".join(CIM_ROWS)),
    ("PowerShell mất một dòng", "pid_alive Windows, đã chết", CIM_OUT.replace(CIM_ROWS[0], "")),
    ("PowerShell báo 0 dòng", "pid_alive Windows, đã chết", "RTX_QUERY_OK n=0\r\n"),
    ("PowerShell không có tiến trình đang hỏi", "pid_alive Windows, đã chết", "0 - -\r\nRTX_QUERY_OK n=1\r\n"),
    ("PowerShell dòng sai dạng", "pid_alive Windows, đã chết", CIM_OUT.replace(CIM_ROWS[0], "lạ\r\n")),
    ("PowerShell base64 hỏng", "pid_alive Windows, đã chết", CIM_OUT.replace(CIM_ROWS[0], "0 - abcde\r\n")),
    ("PowerShell không đọc được dòng lệnh của pid đang xét", "pid_alive Windows, còn sống",
     CIM_OUT.replace(CIM_ROWS[2], f"{CHILD} {PY} -\r\n")),
    ("PowerShell thiếu cột tên ảnh", "pid_alive Windows, đã chết", CIM_OUT.replace(CIM_ROWS[0], "0 -\r\n")),
    ("ps không có tiến trình đang hỏi", "marked_pids", "1 Ss /sbin/init\n"),
    ("ps dòng sai dạng", "marked_pids", POSIX_OUT + "error: cannot read\n"),
    ("ps nhóm thiếu nhóm của driver", "GroupApi.group_size", " 1 Ss\n 88 S\n"),
    ("ps nhóm dòng sai dạng", "GroupApi.group_size", GROUP_OUT + "x y z\n"),
    ("ps khoá không dòng nào đúng dạng", "gpulock.process_table POSIX", "lỗi\n"),
    ("tasklist không có tiến trình đang hỏi", "run.others", '"System","4","Services","0","28,460 K"\r\n'),
    ("tasklist in thông báo", "run.others", TASKLIST_OUT + "INFO: No tasks are running.\r\n"),
    ("nvidia-smi thiếu trường", "run.nvsmi", "No devices were found\n"),
]


def check_tables_need_a_positive_sign():
    """Truy vấn "xong" mà bảng thiếu dấu hiệu dương hay sai dạng ⇒ "không chắc"."""
    sites = {name: (call, uncertain) for name, call, _, _, uncertain in SITES}
    for label, site, out in BAD_TABLES:
        call, uncertain = sites[site]
        with answering(lambda argv: done(argv, out.encode("utf-8"))):
            try:
                got = call()
            except Exception as e:  # noqa: BLE001 - lỗi khác loại đã hứa cũng là sai
                got = f"{type(e).__name__}: {e}"
        if got != uncertain:
            return f"{label}: trả {got!r}, cần {uncertain!r}"
    return None


def check_real_child_faults():
    """`ask` với tiến trình con thật: từng dạng lỗi ⇒ `QueryError`; đầu ra đúng ⇒ trả nguyên."""
    def py(code):
        return [sys.executable, "-c", "import sys, time\n" + code]

    if outcome(lambda: Q.ask(py("print('x')"), timeout=60).strip(), Q.QueryError) != "x":
        return "đầu ra đúng mà bị từ chối"
    for name, argv, timeout in [
            ("mã khác 0", py("print('x'); sys.exit(3)"), 60),
            ("stderr", py("print('x'); print('lỗi'.encode(), file=sys.stderr)"), 60),
            ("stdout rỗng", py("pass"), 60),
            ("cụt", py("sys.stdout.write('x')"), 60),
            ("quá hạn", py("print('x', flush=True); time.sleep(60)"), 1),
            ("không chạy được", [os.path.join(HERE, "không-có")], 60)]:
        got = outcome(lambda: Q.ask(argv, timeout=timeout), Q.QueryError)
        if got != UNCERTAIN:
            return f"tiến trình thật, {name}: trả {got!r}"
    return None


def check_cim_script():
    """Kịch bản PowerShell: lỗi của `Get-CimInstance` là lỗi dừng, có mã thoát, và dòng xác nhận đứng sau truy vấn."""
    s = Q.CIM_SCRIPT
    if not s.startswith("$ErrorActionPreference='Stop'\n"):
        return "thiếu $ErrorActionPreference='Stop' ở đầu"
    order = [s.find(x) for x in ("try {", "Get-CimInstance Win32_Process", "RTX_QUERY_OK", "} catch {", "exit 3", "exit 0")]
    if -1 in order or order != sorted(order):
        return f"thứ tự truy vấn, xác nhận, bắt lỗi, mã thoát sai: {order}"
    return None


# Dòng của CHILD khi dòng lệnh không đọc được, theo tên ảnh ⇒ (mã, trạng thái) của `sysquery.py tree` (mục CHẶN 1 của Codex
# pathb9rtx-r6b: `none` không được che một tiến trình chưa rõ danh tính).
UNREADABLE = [
    ("python.exe", b64("python.exe"), (2, "unknown")),
    ("Python3.13.EXE", b64("Python3.13.EXE"), (2, "unknown")),
    ("trình thông dịch đang chạy", b64(os.path.basename(sys.executable)), (2, "unknown")),
    ("không có tên", "-", (2, "unknown")),
    ("svchost.exe", b64("svchost.exe"), (0, "none")),
]


def check_unreadable_needs_identity():
    """Tiến trình không đọc được dòng lệnh: chỉ tên ảnh khác Python mới loại trừ được nó."""
    for label, name, want in UNREADABLE:
        hidden = f"{CHILD} {name} -\r\n"
        for out, expect in ((CIM_OUT.replace(CIM_ROWS[2], hidden), want),
                            (CIM_OUT.replace(CIM_ROWS[0], hidden.replace(str(CHILD), "7")), (1, "found"))):
            with answering(lambda argv: done(argv, out.encode("utf-8"))), mock.patch.object(Q, "WINDOWS", True):
                got = ask_leftover()
            if got != expect:
                return f"không đọc được dòng lệnh, {label}: trả {got}, cần {expect}"
    return None


CHECKS = [check_every_site_and_fault, check_tables_need_a_positive_sign, check_real_child_faults, check_cim_script,
          check_unreadable_needs_identity]


class QueryTest(unittest.TestCase):
    def test_every_site_and_fault(self):
        self.assertIsNone(check_every_site_and_fault())
        print(f"\nQUERY_FAULTS chỗ={len(SITES)} lỗi={len(FAULTS)} ca={len(SITES) * len(FAULTS)} "
              f"bảng_hỏng={len(BAD_TABLES)}", file=sys.stderr)

    def test_tables_need_a_positive_sign(self):
        self.assertIsNone(check_tables_need_a_positive_sign())

    def test_real_child_faults(self):
        self.assertIsNone(check_real_child_faults())

    def test_cim_script(self):
        self.assertIsNone(check_cim_script())

    def test_unreadable_needs_identity(self):
        self.assertIsNone(check_unreadable_needs_identity())

    def test_real_process_is_alive_then_dead(self):
        # Truy vấn thật của máy này (POSIX `ps`, Windows PowerShell).
        marker = f"rtx-query-{uuid.uuid4().hex}"
        proc = subprocess.Popen([sys.executable, "-c", "import time\ntime.sleep(120)", marker])
        try:
            self.assertTrue(Q.alive(proc.pid, marker))
            self.assertFalse(Q.alive(proc.pid, marker + "x"))
        finally:
            proc.kill()
            proc.wait(timeout=60)
        self.assertFalse(Q.alive(proc.pid, marker))

    def test_no_pid_is_not_dead(self):
        with self.assertRaises(Q.QueryError):
            TP.pid_alive(None, MARK)
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "pid")
            for text, want in (("12 34", (12, 34)), ("refused 34", (None, 34)), ("none 34", None)):
                with open(path, "w", encoding="utf-8") as f:
                    f.write(text)
                with self.subTest(text):
                    self.assertEqual(outcome(lambda: TP.read_pids(path), AssertionError), want or UNCERTAIN)

    def test_printed_command_lines_are_masked(self):
        secret = ["hunter2", "Nguyen", "/home/ai", "C:\\Users", "D:/du-an", "token"]
        for cmd, keep, want in [
                ("bash /home/ai/pm/gpu-run.sh /home/ai/wt p1 token=hunter2", ("p1",), "bash gpu-run.sh * p1 *"),
                ('"C:\\Users\\Nguyen Van\\Python\\python.exe" D:/du-an/x.py --token hunter2', (), "* python.exe x.py * *"),
                (f"python3.10 -c import time {MARK} /home/ai/pid", (), f"python3.10 * * * {MARK} *"),
                (f"/home/ai/{MARK}/hunter2", (), MARK),
                ("https://ai:hunter2@may.sh", (), "*"),
                ("--file=hunter2.sh", (), "*"),
                ("", (), "")]:
            with self.subTest(cmd):
                got = Q.brief(cmd, keep)
                self.assertEqual(got, want)
                self.assertFalse([s for s in secret if s in got])
        # Mọi đường in của kit: tiến trình còn sót, dòng sai dạng, chuỗi tổ tiên và lý do từ chối của khoá.
        left = f"0 {PY} {b64('python /home/ai/x.py hunter2 ' + MARK)}\r\n"
        with answering(lambda argv: done(argv, CIM_OUT.replace(CIM_ROWS[0], left).encode("utf-8"))), \
                mock.patch.object(Q, "WINDOWS", True), contextlib.redirect_stdout(io.StringIO()) as out:
            Q.main(["tree"])
        self.assertIn(f"LEFTOVER pid=0 cmd='python x.py * {MARK}'\n", out.getvalue())
        with self.assertRaises(Q.QueryError) as bad:
            Q._posix_table("x /home/ai/hunter2\n")
        table = G.Table({5: (1, "bash /home/ai/gpu-run.sh.bak hunter2"), ME: (5, "python /home/ai/run.py hunter2")}, ME)
        tag = "gpu-p1 10:00:00 pid=5"
        with mock.patch.object(G, "process_table", lambda: table), mock.patch.object(G, "read_lock", lambda path: tag), \
                mock.patch.object(G, "ps_pid", lambda pid: pid):
            verdict = G.verify("gpu.lock", tag)
            chain = "\n".join(G.describe("gpu.lock", tag))
        self.assertEqual(verdict.code, G.NOT_GPU_RUN)
        self.assertIn("cmd='python run.py *'", chain)
        for text in (out.getvalue(), str(bad.exception), verdict.text, chain):
            self.assertNotRegex(text, "hunter2|/home/ai")

    def test_leftover_command(self):
        clean = CIM_OUT.replace(CIM_ROWS[2], f"{CHILD} {b64('svchost.exe')} -\r\n")
        with answering(lambda argv: done(argv, clean.encode("utf-8"))), mock.patch.object(Q, "WINDOWS", True):
            self.assertEqual(ask_leftover(), (0, "none"))
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(Q.main([]), 2)
            self.assertEqual(Q.main(["lạ"]), 2)

    @unittest.skipUnless(Q.WINDOWS, "Get-CimInstance thật chỉ có trên Windows")
    def test_real_cim_error_is_not_an_empty_answer(self):
        with mock.patch.object(Q, "CIM_SCRIPT", Q.CIM_SCRIPT.replace("Win32_Process", "Win32_KhongCo")):
            with self.assertRaises(Q.QueryError):
                Q.processes()


# --- Đột biến --------------------------------------------------------------------------------------------------------

MUTANTS = [
    ("sysquery.py", "bỏ kiểm mã thoát", "    if p.returncode != 0:\n", "    if False:\n"),
    ("sysquery.py", "bỏ kiểm stderr", "    if err:\n", "    if False:\n"),
    ("sysquery.py", "bỏ kiểm stdout rỗng", "    if not p.stdout.strip():\n", "    if False:\n"),
    ("sysquery.py", "bỏ kiểm đầu ra cụt", '    if not p.stdout.endswith(b"\\n"):\n', "    if False:\n"),
    ("sysquery.py", "quá hạn thành đầu ra rỗng",
     '        raise QueryError(f"{name}: {type(e).__name__}: {e}") from e\n', '        return "\\n"\n'),
    ("sysquery.py", "bỏ dấu hiệu dương (tiến trình đang hỏi)", "    if os.getpid() not in table:\n", "    if False:\n"),
    ("sysquery.py", "bỏ so số đếm của PowerShell", " or int(end.group(1)) != len(rows):\n", ":\n"),
    ("sysquery.py", "bỏ dòng sai dạng của ps", '            raise QueryError(f"ps: dòng sai dạng ({len(line)} ký tự): {brief(line)!r}")\n',
     "            continue\n"),
    ("sysquery.py", "không đọc được dòng lệnh thành đã chết", "    if cmd is None:\n        raise",
     "    if cmd is None:\n        return False\n        raise"),
    ("sysquery.py", "lệnh tay bỏ qua tiến trình không rõ", '("unknown", 2) if unclear else ', ""),
    ("sysquery.py", "không có tên ảnh coi là không liên quan", "    return name is None or ", "    return name is not None and "),
    ("sysquery.py", "chỉ nhận đúng tên trình thông dịch đang chạy", 'name.lower().startswith("py") or ', ""),
    ("sysquery.py", "bỏ dòng sai dạng của tasklist", "        if len(row) != 5 or not row[1].isdigit():\n            raise",
     "        if len(row) != 5 or not row[1].isdigit():\n            continue\n            raise"),
    ("sysquery.py", "lệnh tay coi truy vấn lỗi là không còn", "error={str(e)!r}\", flush=True)\n        return 2\n",
     "error={str(e)!r}\", flush=True)\n        return 0\n"),
    ("sysquery.py", "bỏ ErrorActionPreference=Stop", "$ErrorActionPreference='Stop'\n", "\n"),
    ("proctree.py", "bỏ kiểm nhóm của driver trong bảng", "        if not count_group(text, os.getpgrp()):\n",
     "        if False:\n"),
    ("proctree.py", "truy vấn lỗi thành 0 tiến trình",
     '            raise TreeError(f"đếm nhóm {pgid} bằng ps lỗi: {e}") from e\n', "            return 0\n"),
    ("gpulock.py", "bảng khoá không dòng nào vẫn được nhận", "    return table if table.procs else None\n",
     "    return table\n"),
    ("run.py", "tasklist lỗi thành 0 tiến trình",
     '        raise Stop(2, f"không đọc được danh sách tiến trình: {e}") from e\n', '        return 0, "-"\n'),
    ("run.py", "nvidia-smi không đủ trường vẫn ok=1", "    if out and all(", "    if out or all("),
]


@contextlib.contextmanager
def mutated(file, old, new):
    """Trong khối: mô-đun thật mang mã của bản đột biến (chạy đè lên không gian tên của nó, nên mọi nơi đang giữ mô-đun
    đều thấy); ra khỏi khối: như cũ."""
    names = vars(sys.modules[file[:-3]])
    path = os.path.join(HERE, file)
    with open(path, encoding="utf-8") as f:
        src = f.read()
    if src.count(old) != 1:
        raise AssertionError(f"{file}: mẫu đột biến xuất hiện {src.count(old)} lần: {old!r}")
    saved = dict(names)
    try:
        exec(compile(src.replace(old, new), path, "exec"), names)  # noqa: S102 - mã của chính kit
        yield
    finally:
        names.clear()
        names.update(saved)


class QueryMutationTest(unittest.TestCase):
    def test_every_mutant_is_killed(self):
        self.assertEqual([p for p in (check() for check in CHECKS) if p], [], "bản gốc phải qua mọi kiểm")
        summary = []
        for file, label, old, new in MUTANTS:
            with self.subTest(label):
                killed = None
                with mutated(file, old, new):
                    for check in CHECKS:
                        try:
                            problem = check()
                        except Exception as e:  # noqa: BLE001 - đột biến làm lỗi cũng là bị bắt
                            problem = f"ngoại lệ {type(e).__name__}: {e}"
                        if problem:
                            killed = f"{check.__name__} ({problem})"
                            break
                self.assertIsNotNone(killed, f"đột biến sống: {label}")
                summary.append(f"{label}: {killed}")
        print(f"\nQUERY_MUTANTS {len(summary)}/{len(MUTANTS)} bị bắt: " + " | ".join(summary), file=sys.stderr)


if __name__ == "__main__":
    unittest.main()
