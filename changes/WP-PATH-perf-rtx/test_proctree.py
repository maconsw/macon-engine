"""Test của `proctree.py`: cây tiến trình con của driver WP-PATH b9 (mục 1, 2 của Codex pathb9rtx-r6).

- Logic Windows (Job Object) với `JobApi` GIẢ (`FakeJobApi`, `fake_popen`): chạy trên mọi hệ điều hành. Lớp ctypes thật
  (`proctree.JobApi`) CHƯA chạy trên Windows lần nào: kiểm tay của PM (`manual_tree_check`, tài liệu mục 7 bước 6).
- POSIX, tiến trình thật: cây ba cấp (con → trung gian ĐÃ THOÁT → cháu còn sống). Mỗi hậu duệ được kiểm ĐỘC LẬP với cơ chế
  đang test: pid do chính tiến trình ghi ra tệp, kiểm bằng `ps` của test kèm dấu riêng của lần kiểm trong dòng lệnh
  (`pid_alive`), không bằng `proctree`.
- Đột biến của cơ chế (`TREE_MUTANTS`): mỗi cái phải làm ít nhất một kiểm của `TREE_CHECKS` sai.

Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import contextlib
import ctypes
import io
import os
import signal
import subprocess
import sys
import tempfile
import time
import types
import unittest
import uuid
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kitlib as K  # noqa: E402
import proctree as T  # noqa: E402
import run as R  # noqa: E402

POSIX = not T.WINDOWS
# Giá trị Win32 viết lại ở đây (không lấy từ `proctree`): đột biến đổi hằng của mô-đun vẫn bị bắt.
CREATE_SUSPENDED = 0x00000004
KILL_ON_JOB_CLOSE = 0x00002000


# --- Job Object với JobApi giả ---------------------------------------------------------------------------------------


class FakeJobApi:
    """`JobApi` giả: ghi mọi lời gọi (cùng lời tạo tiến trình của `fake_popen`) theo thứ tự. `active`: các giá trị
    `ActiveProcesses` lần lượt trả (giá trị cuối lặp lại); `fail`: tên các lời gọi lỗi `OSError`."""

    JOB = 0x5A
    HANDLE = 0x99
    PID = 4242

    def __init__(self, active=(0,), fail=()):
        self.calls, self.active, self.fail = [], list(active), set(fail)

    def _call(self, name, *args):
        self.calls.append((name, *args))
        if name in self.fail:
            raise OSError(5, f"giả lập: {name} lỗi")

    def create(self):
        self._call("create")
        return self.JOB

    def set_limit_flags(self, job, flags):
        self._call("set_limit_flags", job, flags)

    def assign(self, job, handle):
        self._call("assign", job, handle)

    def resume(self, pid):
        self._call("resume", pid)

    def terminate(self, job, code):
        self._call("terminate", job)

    def active_processes(self, job):
        self._call("active_processes", job)
        return self.active.pop(0) if len(self.active) > 1 else self.active[0]

    def close(self, job):
        self._call("close", job)

    def names(self):
        return [c[0] for c in self.calls]


def fake_popen(api, fail=False):
    """`Popen` giả cho nhánh Windows (chạy được trên POSIX): ghi `("popen", creationflags)` vào `api.calls`; `kill` (dừng
    gốc qua handle) ghi `kill_root`. `fail` ⇒ tạo tiến trình lỗi `OSError`."""

    class FakePopen:
        def __init__(self, args, **kw):
            api.calls.append(("popen", kw.get("creationflags", 0)))
            if fail:
                raise OSError(2, "giả lập: không tạo được tiến trình")
            self.args, self.kw, self.pid, self._handle = args, kw, api.PID, api.HANDLE
            self.returncode, self.stdout, self.stderr = None, None, None

        def wait(self, timeout=None):
            if self.returncode is None:
                self.returncode = 0
            return self.returncode

        def poll(self):
            return self.returncode

        def kill(self):
            api.calls.append(("kill_root",))
            self.returncode = 1

    return FakePopen


def job_start(Tm, api, popen_fail=False):
    """`Tm.start` với `JobBackend(api)` và `Popen` giả."""
    with mock.patch.object(Tm.subprocess, "Popen", fake_popen(api, popen_fail)):
        return Tm.start(["frame_report"], backend=Tm.JobBackend(api))


def check_job_is_ready_before_the_child_runs(Rm, tmp):
    """Job có KILL_ON_JOB_CLOSE TRƯỚC khi tạo tiến trình; tiến trình tạo ở trạng thái treo, gán vào job rồi mới chạy
    tiếp; dừng = TerminateJobObject, xác minh = ActiveProcesses, đóng job sau cùng."""
    api = FakeJobApi()
    tree = job_start(Rm.T, api)
    left = tree.stop_and_verify(1.0)
    want = ["create", "set_limit_flags", "popen", "assign", "resume", "terminate", "active_processes", "close"]
    if api.names() != want:
        return f"thứ tự lời gọi {api.names()}, cần {want}"
    if api.calls[1] != ("set_limit_flags", api.JOB, KILL_ON_JOB_CLOSE):
        return f"job không có JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: {api.calls[1]}"
    if not api.calls[2][1] & CREATE_SUSPENDED:
        return "tiến trình con không được tạo ở trạng thái treo (CREATE_SUSPENDED): nó có thể tạo cháu trước khi vào job"
    if api.calls[3] != ("assign", api.JOB, api.HANDLE) or api.calls[4] != ("resume", api.PID):
        return f"gán/chạy tiếp sai đối tượng: {api.calls[3:5]}"
    if left:
        return f"job trống mà vẫn báo sót: {left}"
    return None


def check_job_survivors_are_reported(Rm, tmp):
    """ActiveProcesses còn > 0 tới hạn ⇒ báo số tiến trình sót (kể cả khi TerminateJobObject báo xong); Terminate lỗi mà
    job đã trống ⇒ xong (không tin mã của công cụ); không đọc được ActiveProcesses ⇒ không xác minh được. Job luôn được
    đóng sau cùng."""
    with mock.patch.object(Rm.T, "POLL", 0.01):
        for fail in ((), ("terminate",)):
            api = FakeJobApi(active=(3, 2, 2), fail=fail)
            left = job_start(Rm.T, api).stop_and_verify(0.2)
            text = " ".join(left)
            if "còn 2 tiến trình" not in text:
                return f"fail={fail}: job còn 2 tiến trình mà không bị báo: {left}"
            if fail and "giả lập: terminate lỗi" not in text:
                return f"lỗi của TerminateJobObject bị nuốt: {left}"
            if api.names()[-1] != "close" or api.names().count("close") != 1:
                return f"fail={fail}: job phải đóng đúng một lần, sau cùng: {api.names()}"
        api = FakeJobApi(active=(0,), fail=("terminate",))
        left = job_start(Rm.T, api).stop_and_verify(0.2)
        if left:
            return f"TerminateJobObject lỗi nhưng job đã trống: không được báo sót ({left})"
        api = FakeJobApi(fail=("active_processes",))
        left = job_start(Rm.T, api).stop_and_verify(0.2)
        if not left or "không xác minh được" not in " ".join(left):
            return f"không đọc được ActiveProcesses mà không báo: {left}"
    return None


def check_job_failures_refuse_to_run(Rm, tmp):
    """Gán vào job lỗi ⇒ `TreeError` rõ ràng, tiến trình treo bị dừng qua handle, KHÔNG chạy tiếp ngoài job, job đóng.
    Chạy tiếp lỗi ⇒ dừng cả job. Đặt KILL_ON_JOB_CLOSE lỗi ⇒ không tạo tiến trình. Tạo tiến trình lỗi ⇒ đóng job."""
    cases = [
        ("assign", lambda n: "resume" not in n and "kill_root" in n),
        ("resume", lambda n: "terminate" in n and "kill_root" in n),
        ("set_limit_flags", lambda n: "popen" not in n),
    ]
    for step, ok in cases:
        api = FakeJobApi(fail=(step,))
        try:
            job_start(Rm.T, api)
        except Rm.T.TreeError as e:
            text = str(e)
        else:
            return f"{step} lỗi mà tiến trình con vẫn chạy ({api.names()})"
        names = api.names()
        if not ok(names) or names[-1] != "close":
            return f"{step} lỗi: lời gọi {names} (cần dừng tiến trình treo, không chạy tiếp, đóng job sau cùng)"
        if f"giả lập: {step} lỗi" not in text:
            return f"{step} lỗi: thông báo không nêu lỗi gốc: {text}"
    api = FakeJobApi()
    try:
        job_start(Rm.T, api, popen_fail=True)
        return "Popen lỗi mà không ném lỗi"
    except OSError:
        pass
    if api.names() != ["create", "set_limit_flags", "popen", "close"]:
        return f"Popen lỗi: lời gọi {api.names()} (cần đóng job)"
    return None


# --- Nhóm tiến trình POSIX: bất biến -------------------------------------------------------------------------------


class RecordingGroupApi:
    """`GroupApi` thật có ghi lại mỗi lần `kill` (killpg SIGKILL)."""

    def __init__(self, Tm):
        self.inner, self.killed = Tm.GroupApi(), []

    def kill(self, pgid):
        self.killed.append(pgid)
        self.inner.kill(pgid)

    def group_size(self, pgid):
        return self.inner.group_size(pgid)


def check_group_kill_needs_an_unreaped_root(Rm, tmp):
    """POSIX: `killpg` chỉ khi gốc CHƯA được thu hồi (pgid = pid của gốc còn bị giữ, không thể bị dùng lại). Gốc đã bị
    `wait()` ⇒ không gửi SIGKILL tới nhóm."""
    if not POSIX:
        return None
    api = RecordingGroupApi(Rm.T)
    tree = Rm.T.start([sys.executable, "-c", "pass"], backend=Rm.T.GroupBackend(api))
    tree.proc.wait(timeout=60)
    tree.stop_and_verify(1.0)
    if api.killed:
        return f"killpg({api.killed}) sau khi gốc đã được thu hồi: pgid có thể đã thuộc một tiến trình khác"
    return None


# --- Cây ba cấp thật -------------------------------------------------------------------------------------------------
#
# Gốc (tạo qua `run.spawn` như mọi tiến trình con của driver) chạy tiến trình trung gian; trung gian tạo cháu ngủ 120 s,
# in pid của cháu rồi THOÁT (gốc chờ và thu hồi nó). Gốc ghi `<pid cháu> <pid gốc>` vào tệp rồi ngủ `linger` giây. Mọi
# tiến trình của cây có dấu riêng `marker` trong dòng lệnh. `escape`: cháu ra phiên riêng (POSIX `start_new_session`,
# Windows `CREATE_BREAKAWAY_FROM_JOB`); không tạo được ⇒ tệp ghi `refused`.

ROOT = r'''
import os, subprocess, sys, time
marker, pidfile, linger, escape = sys.argv[1], sys.argv[2], float(sys.argv[3]), sys.argv[4]
MIDDLE = """
import subprocess, sys
esc = sys.argv[2] == "1"
kw = {"creationflags": 0x01000000} if sys.platform == "win32" and esc else {"start_new_session": esc}
try:
    g = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(120)", sys.argv[1]], stdin=subprocess.DEVNULL,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, **kw)
    print(g.pid)
except OSError:
    print("refused")
"""
m = subprocess.run([sys.executable, "-c", MIDDLE, marker, escape], stdin=subprocess.DEVNULL, capture_output=True,
                   text=True)
with open(pidfile + ".tmp", "w") as f:
    f.write((m.stdout.strip() or "none") + " " + str(os.getpid()))
os.replace(pidfile + ".tmp", pidfile)
time.sleep(linger)
'''


def family_argv(marker, pidfile, linger, escape=False):
    return [sys.executable, "-c", ROOT, marker, pidfile, repr(float(linger)), "1" if escape else "0"]


def new_marker(tmp):
    marker = f"rtx-tree-{uuid.uuid4().hex}"
    return marker, os.path.join(tmp, marker + ".pid")


def read_pids(pidfile, timeout=60):
    """`(pid cháu hay None, pid gốc)` từ tệp của gốc."""
    deadline = time.monotonic() + timeout
    while not os.path.exists(pidfile):
        if time.monotonic() > deadline:
            raise AssertionError("tiến trình gốc không ghi tệp pid")
        time.sleep(0.02)
    with open(pidfile, encoding="utf-8") as f:
        g, root = f.read().split()
    return (int(g) if g.isdigit() else None), int(root)


def pid_alive(pid, marker):
    """Tiến trình `pid` còn sống VÀ là của lần kiểm này (dòng lệnh có `marker`), độc lập với `proctree`: POSIX `ps -ww`
    (zombie coi như đã dừng); Windows `Get-CimInstance Win32_Process`."""
    if pid is None:
        return False
    if T.WINDOWS:
        p = subprocess.run(["powershell", "-NoProfile", "-Command",
                            f"(Get-CimInstance Win32_Process -Filter 'ProcessId={pid}').CommandLine"],
                           capture_output=True, text=True, timeout=120)
        return marker in p.stdout
    p = subprocess.run(["ps", "-ww", "-o", "stat=,args=", "-p", str(pid)], capture_output=True, text=True, timeout=30)
    out = p.stdout.strip()
    return p.returncode == 0 and bool(out) and not out.startswith("Z") and marker in out


def kill_marked(pid, marker):
    """Dọn của test (POSIX): dừng `pid` chỉ khi nó còn là tiến trình của lần kiểm này (`pid_alive` kèm `marker`).
    Windows: không làm gì, job đóng (KILL_ON_JOB_CLOSE) dừng phần còn lại."""
    if POSIX and pid_alive(pid, marker):
        try:
            os.kill(pid, signal.SIGKILL)
        except OSError:
            pass


@contextlib.contextmanager
def family(Rm, tmp, linger, escape=False):
    """`(cây, pid cháu, marker)` của cây ba cấp tạo qua `Rm.spawn`; dọn cả cây khi ra khỏi khối."""
    marker, pidfile = new_marker(tmp)
    tree = Rm.spawn(family_argv(marker, pidfile, linger, escape), stdin=subprocess.DEVNULL)
    g = root = None
    try:
        g, root = read_pids(pidfile)
        yield tree, g, marker
    finally:
        tree.stop_and_verify(5.0)
        for pid in (g, root):
            kill_marked(pid, marker)
        tree.proc.wait(timeout=60)


def failing(Rm, partial=False, when=lambda proc: True):
    """Thay `default_backend` bằng bản bọc backend thật mà `kill` (dừng cây) không dừng gì và báo lỗi, như công cụ dừng
    hỏng; `partial`: chỉ dừng gốc (qua handle) và báo xong, như một công cụ chỉ dừng được cha. `when(proc)` chọn tiến
    trình bị ảnh hưởng."""
    real = Rm.T.default_backend

    def make():
        inner = real()

        class Failing:
            def __getattr__(self, name):
                return getattr(inner, name)

            def kill(self, proc):
                if not when(proc):
                    return inner.kill(proc)
                if partial:
                    proc.kill()
                    return None
                raise OSError("giả lập: dừng cây lỗi, không dừng gì")

        return Failing()

    return mock.patch.object(Rm.T, "default_backend", make)


def check_three_level_tree_is_reaped(Rm, tmp):
    """Cơ chế thật: trung gian đã thoát, cháu còn sống; gốc còn chạy hay đã thoát (chưa thu hồi) ⇒ `stop_all` không báo
    sót, cháu đã chết (kiểm độc lập), gốc đã được thu hồi."""
    for linger in (120, 0):
        with family(Rm, tmp, linger) as (tree, g, marker):
            if g is None:
                return "ca kiểm hỏng: trung gian không tạo được cháu"
            if not pid_alive(g, marker):
                return "ca kiểm hỏng: cháu chết trước khi dừng cây"
            if linger == 0:
                tree.communicate(timeout=60)
            left = Rm.stop_all([tree])
            if left:
                return f"linger={linger}: báo sót {left} dù cơ chế dừng thật"
            if pid_alive(g, marker):
                return f"linger={linger}: cháu {g} (trung gian đã thoát) còn sống sau khi dừng cây"
            if tree.proc.returncode is None:
                return f"linger={linger}: gốc chưa được thu hồi"
    return None


def check_failed_stop_is_reported(Rm, tmp):
    """Dừng cây lỗi, không dừng gì: cả cây còn sống ⇒ PHẢI báo (số tiến trình còn lại, kèm lỗi của công cụ)."""
    with failing(Rm), mock.patch.object(Rm, "REAP_TIMEOUT", 1.0), family(Rm, tmp, 120) as (tree, g, marker):
        left = Rm.stop_all([tree])
        if not pid_alive(g, marker):
            return "ca kiểm hỏng: cháu đã chết dù công cụ dừng không làm gì"
        text = " ".join(left)
        if "còn 2 tiến trình" not in text or "giả lập" not in text:
            return f"cây còn sống mà không bị báo (kèm lỗi công cụ): {left}"
    return None


def check_partial_stop_is_reported(Rm, tmp):
    """Công cụ dừng chỉ dừng được gốc và báo xong: cháu (trung gian đã thoát) còn sống ⇒ PHẢI báo 1 tiến trình sót."""
    with failing(Rm, partial=True), mock.patch.object(Rm, "REAP_TIMEOUT", 1.0), \
            family(Rm, tmp, 120) as (tree, g, marker):
        left = Rm.stop_all([tree])
        if not pid_alive(g, marker) or tree.proc.returncode is None:
            return "ca kiểm hỏng: gốc phải đã dừng, cháu còn sống"
        if "còn 1 tiến trình" not in " ".join(left):
            return f"chỉ gốc dừng, cháu còn sống mà không bị báo: {left}"
    return None


def check_normal_exit_reaps_leftovers(Rm, tmp):
    """Lần chạy thoát bình thường để lại cháu (trung gian đã thoát): driver dừng và xác minh cả cây trên đường thường,
    cháu không sống tiếp thành tải ngoài của lần chạy sau."""
    marker, pidfile = new_marker(tmp)
    log = Rm.Log(os.path.join(tmp, marker + ".log"))
    g = root = None
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            try:
                code, _ = Rm.run_child(log, Rm.FakeSampler(0.0), family_argv(marker, pidfile, 0), None, 60, 0, 0, "-",
                                       "busy")
            except Rm.Stop as e:
                return f"đường thường: Stop({e.code}) {e}"
        g, root = read_pids(pidfile)
        if code != 0:
            return f"đường thường: exit {code}"
        if pid_alive(g, marker):
            return f"cháu {g} còn sống sau khi lần chạy thoát bình thường"
    finally:
        log.close()
        if os.path.exists(pidfile):
            g, root = read_pids(pidfile)
        for pid in (g, root):
            kill_marked(pid, marker)
    return None


def check_timed_out_run(Rm, tmp):
    """Lần chạy quá hạn (`run_child` → `reap`): cơ chế thật ⇒ exit -1 và cả cây đã chết; dừng cây lỗi ⇒ `Stop(6)` nêu
    số tiến trình còn lại."""
    for fail in (False, True):
        marker, pidfile = new_marker(tmp)
        log = Rm.Log(os.path.join(tmp, marker + ".log"))
        try:
            with contextlib.ExitStack() as stack:
                if fail:
                    stack.enter_context(failing(Rm))
                stack.enter_context(mock.patch.object(Rm, "REAP_TIMEOUT", 1.0))
                stack.enter_context(contextlib.redirect_stdout(io.StringIO()))
                try:
                    code, _ = Rm.run_child(log, Rm.FakeSampler(0.0), family_argv(marker, pidfile, 120), None, 5.0, 0,
                                           0, "-", "busy")
                except Rm.Stop as e:
                    if not fail:
                        return f"cơ chế thật: Stop({e.code}) {e}"
                    if e.code != 6 or "còn 2 tiến trình" not in str(e):
                        return f"dừng cây lỗi: Stop({e.code}) không nêu cây còn sống: {e}"
                else:
                    if fail:
                        return "lần chạy quá hạn với cây còn sống không dừng lượt"
                    if code != -1:
                        return f"quá hạn mà exit {code}"
                    g, _root = read_pids(pidfile)
                    if pid_alive(g, marker):
                        return "cháu còn sống sau khi thu hồi lần chạy quá hạn"
        finally:
            log.close()
            if os.path.exists(pidfile):
                for pid in read_pids(pidfile):
                    kill_marked(pid, marker)
    return None


def check_build_timeout(Rm, tmp):
    """Build quá hạn: cơ chế thật ⇒ `Stop(11)`, cả cây của build đã dừng; dừng cây lỗi ⇒ `Stop(6)`. Gốc ngủ 20 s: một
    driver không có hạn build chờ hết rồi báo lỗi khác."""
    for fail in (False, True):
        marker, pidfile = new_marker(tmp)
        try:
            with contextlib.ExitStack() as stack:
                if fail:
                    stack.enter_context(failing(Rm))
                stack.enter_context(mock.patch.object(Rm, "BUILD_TIMEOUT", 5.0))
                stack.enter_context(mock.patch.object(Rm, "REAP_TIMEOUT", 1.0))
                stack.enter_context(contextlib.redirect_stdout(io.StringIO()))
                try:
                    Rm.build(family_argv(marker, pidfile, 20))
                    return f"fail={fail}: build quá hạn không dừng lượt"
                except Rm.Stop as e:
                    want = 6 if fail else 11
                    if e.code != want:
                        return f"fail={fail}: Stop({e.code}) (cần {want}): {e}"
                    g, _root = read_pids(pidfile)
                    if not fail and pid_alive(g, marker):
                        return "build quá hạn: cháu của build còn sống sau Stop(11)"
        finally:
            if os.path.exists(pidfile):
                for pid in read_pids(pidfile):
                    kill_marked(pid, marker)
    return None


def check_breakaway_is_refused(Rm, tmp):
    """Windows: cháu xin ra khỏi job (`CREATE_BREAKAWAY_FROM_JOB`) bị từ chối (job không có BREAKAWAY_OK), hay nếu
    tạo được thì vẫn bị dừng cùng cây. POSIX: không áp dụng (giới hạn của killpg, xem `PosixTreeTest`)."""
    if POSIX:
        return None
    with family(Rm, tmp, 120, escape=True) as (tree, g, marker):
        left = Rm.stop_all([tree])
        if left or pid_alive(g, marker):
            return f"cháu xin ra khỏi job: báo {left}, còn sống {pid_alive(g, marker)}"
    return None


LOGIC_CHECKS = [check_job_is_ready_before_the_child_runs, check_job_survivors_are_reported,
                check_job_failures_refuse_to_run]
REAL_CHECKS = [check_group_kill_needs_an_unreaped_root, check_three_level_tree_is_reaped, check_failed_stop_is_reported,
               check_partial_stop_is_reported, check_normal_exit_reaps_leftovers, check_timed_out_run,
               check_build_timeout, check_breakaway_is_refused]
TREE_CHECKS = LOGIC_CHECKS + REAL_CHECKS


def run_checks(Rm, checks, tmp):
    """`[(tên, chỗ sai hay None)]`; ngoại lệ của một kiểm là chỗ sai."""
    results = []
    for check in checks:
        try:
            problem = check(Rm, tmp)
        except Exception as e:  # noqa: BLE001 - lỗi của kiểm là kết quả sai
            problem = f"ngoại lệ {type(e).__name__}: {e}"
        results.append((check.__name__, problem))
    return results


def manual_tree_check():
    """Kiểm tay của PM trên Windows (tài liệu mục 7, bước 6): mọi kiểm của `TREE_CHECKS` với Job Object THẬT (ctypes)
    và tiến trình thật. In `TREE_CHECK <tên> ok|<chỗ sai>` mỗi kiểm và `TREE_CHECK_ALL ok|failed`; trả mã thoát."""
    with tempfile.TemporaryDirectory() as tmp:
        results = run_checks(R, TREE_CHECKS, tmp)
    for name, problem in results:
        print(f"TREE_CHECK {name} {'ok' if problem is None else K.enc(problem)}", flush=True)
    bad = sum(problem is not None for _, problem in results)
    print(f"TREE_CHECK_ALL {'ok' if bad == 0 else 'failed'} platform={sys.platform}", flush=True)
    return 0 if bad == 0 else 1


class JobLogicTest(unittest.TestCase):
    """Nhánh Windows với `JobApi` giả (chạy trên mọi hệ điều hành)."""

    def test_job_is_ready_before_the_child_runs(self):
        self.assertIsNone(check_job_is_ready_before_the_child_runs(R, None))

    def test_job_survivors_are_reported(self):
        self.assertIsNone(check_job_survivors_are_reported(R, None))

    def test_job_failures_refuse_to_run(self):
        self.assertIsNone(check_job_failures_refuse_to_run(R, None))

    def test_stop_is_idempotent(self):
        api = FakeJobApi(active=(1,))
        tree = job_start(T, api)
        with mock.patch.object(T, "POLL", 0.01):
            first = tree.stop_and_verify(0.1)
            second = tree.stop_and_verify(0.1)
        self.assertEqual(first, second)
        self.assertEqual(api.names().count("terminate"), 1)
        self.assertEqual(api.names().count("close"), 1)

    @unittest.skipUnless(ctypes.sizeof(ctypes.c_void_p) == 8, "bố cục x64")
    def test_win32_struct_layout(self):
        # Kích thước và vị trí trường theo winnt.h/tlhelp32.h trên x64.
        self.assertEqual(ctypes.sizeof(T.JOBOBJECT_EXTENDED_LIMIT_INFORMATION), 144)
        self.assertEqual(T.JOBOBJECT_BASIC_LIMIT_INFORMATION.LimitFlags.offset, 16)
        self.assertEqual(ctypes.sizeof(T.JOBOBJECT_BASIC_ACCOUNTING_INFORMATION), 48)
        self.assertEqual(T.JOBOBJECT_BASIC_ACCOUNTING_INFORMATION.ActiveProcesses.offset, 40)
        self.assertEqual(ctypes.sizeof(T.THREADENTRY32), 28)
        self.assertEqual(T.THREADENTRY32.th32OwnerProcessID.offset, 12)

    def test_no_pid_based_stop(self):
        # Cơ chế cũ (bảng tiến trình theo pid, `taskkill`, dừng/kiểm từng pid) đã bị bỏ hẳn, không song song.
        with open(os.path.join(HERE, "proctree.py"), encoding="utf-8") as f:
            src = f.read()
        for word in ("taskkill", "Process32", "OpenProcess", "os.kill(", "def members(", "def survivors("):
            self.assertNotIn(word, src)
        with open(os.path.join(HERE, "run.py"), encoding="utf-8") as f:
            run_src = f.read()
        for word in ("T.tree(", "T.stop(", "T.survivors(", "spawn_options"):
            self.assertNotIn(word, run_src)


@unittest.skipUnless(POSIX, "nhóm tiến trình POSIX; Windows: kiểm tay (tài liệu mục 7, bước 6)")
class PosixTreeTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def test_kill_needs_an_unreaped_root(self):
        self.assertIsNone(check_group_kill_needs_an_unreaped_root(R, self.tmp.name))

    def test_three_level_tree_is_reaped(self):
        self.assertIsNone(check_three_level_tree_is_reaped(R, self.tmp.name))

    def test_failed_stop_is_reported(self):
        self.assertIsNone(check_failed_stop_is_reported(R, self.tmp.name))

    def test_partial_stop_is_reported(self):
        self.assertIsNone(check_partial_stop_is_reported(R, self.tmp.name))

    def test_normal_exit_reaps_leftovers(self):
        self.assertIsNone(check_normal_exit_reaps_leftovers(R, self.tmp.name))

    def test_timed_out_run(self):
        self.assertIsNone(check_timed_out_run(R, self.tmp.name))

    def test_build_timeout(self):
        self.assertIsNone(check_build_timeout(R, self.tmp.name))

    def test_communicate_keeps_the_root_unreaped(self):
        # Bất biến của killpg: đọc hết ống và chờ gốc thoát KHÔNG thu hồi gốc (waitid WNOWAIT), nên pgid còn bị giữ tới
        # khi `stop_and_verify` đã dừng nhóm.
        tree = T.start([sys.executable, "-c", "print('x')"], stdout=subprocess.PIPE)
        out, err = tree.communicate(timeout=60)
        self.assertEqual((out, err), (b"x\n", None))
        self.assertIsNone(tree.proc.returncode)
        self.assertIsNotNone(os.waitid(os.P_PID, tree.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT))
        self.assertEqual(tree.stop_and_verify(5.0), [])
        self.assertEqual(tree.proc.returncode, 0)

    def test_grandchild_that_left_the_group_is_outside_killpg(self):
        # GIỚI HẠN đã ghi (tài liệu mục 3.3): cháu tự ra phiên riêng (`setsid`) không còn thuộc nhóm, killpg không với
        # tới và phép đếm nhóm không thấy nó. Job Object trên Windows không có giới hạn này (`check_breakaway_is_refused`).
        with family(R, self.tmp.name, 120, escape=True) as (tree, g, marker):
            self.assertEqual(R.stop_all([tree]), [])
            self.assertTrue(pid_alive(g, marker), "nếu killpg dừng được cháu ra phiên riêng thì sửa tài liệu")
            kill_marked(g, marker)

    def test_group_count_parser(self):
        text = "  10 Ss\n  10 S\n  10 Z\n  11 R+\n"
        self.assertEqual(T.count_group(text, 10), 2)
        self.assertEqual(T.count_group(text, 12), 0)
        self.assertIsNone(T.count_group("x y\n", 10))


# Đột biến của cơ chế thu hồi: mỗi cái phải làm ít nhất một kiểm của `TREE_CHECKS` sai.
TREE_MUTANTS = [
    ("proctree.py", "bỏ KILL_ON_JOB_CLOSE",
     [("            self.api.set_limit_flags(job, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)\n", "            pass\n")]),
    ("proctree.py", "bỏ CREATE_SUSPENDED",
     [("kw.get(\"creationflags\", 0) | CREATE_SUSPENDED", "kw.get(\"creationflags\", 0)")]),
    ("proctree.py", "gán vào job lỗi vẫn chạy tiếp",
     [("            self._refuse(proc, e, \"không gán được tiến trình con vào Job Object\")\n", "            pass\n")]),
    ("proctree.py", "bỏ kiểm ActiveProcesses",
     [("        return self.api.active_processes(self.job)\n", "        return 0\n")]),
    ("proctree.py", "kiểm chỉ cha", [("        count = self._count(deadline)\n", "        count = 0\n")]),
    ("proctree.py", "đổi killpg thành kill(pid)",
     [("        os.killpg(pgid, signal.SIGKILL)\n", "        os.kill(pgid, signal.SIGKILL)\n")]),
    ("proctree.py", "bỏ start_new_session",
     [("        return {**kw, \"start_new_session\": True}\n", "        return dict(kw)\n")]),
    ("proctree.py", "chờ gốc bằng wait() (thu hồi trước khi dừng nhóm)",
     [("        os.waitid(os.P_PID, proc.pid, os.WEXITED | os.WNOWAIT)\n", "        proc.wait()\n")]),
    ("proctree.py", "killpg cả khi gốc đã được thu hồi",
     [("        if proc.returncode is not None:\n            raise TreeError(",
       "        if False:\n            raise TreeError(")]),
    ("run.py", "bỏ kết quả xác minh", [("        left += tree.stop_and_verify(REAP_TIMEOUT)\n",
                                       "        tree.stop_and_verify(REAP_TIMEOUT)\n")]),
    ("run.py", "đường thường không dừng cây", [("        if not timed_out:\n            reap_all([tree], context)\n",
                                                "")]),
    ("run.py", "build không hạn", [("tree.communicate(timeout=BUILD_TIMEOUT)", "tree.communicate()")]),
]


def load_mutant(file, pairs, name):
    path = os.path.join(HERE, file)
    with open(path, encoding="utf-8") as f:
        src = f.read()
    for old, new in pairs:
        if src.count(old) != 1:
            raise AssertionError(f"{file}: mẫu đột biến xuất hiện {src.count(old)} lần: {old!r}")
        src = src.replace(old, new)
    mod = types.ModuleType(name)
    mod.__file__ = path
    exec(compile(src, path, "exec"), mod.__dict__)  # noqa: S102 - mã của chính kit
    return mod


@unittest.skipUnless(POSIX, "kiểm thật dùng nhóm tiến trình POSIX và `ps`")
class TreeMutationTest(unittest.TestCase):
    def test_every_mutant_is_killed(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual([p for _, p in run_checks(R, TREE_CHECKS, tmp) if p], [], "bản gốc phải qua mọi kiểm")
        summary = []
        for file, label, pairs in TREE_MUTANTS:
            with self.subTest(label), tempfile.TemporaryDirectory() as tmp:
                mod = load_mutant(file, pairs, f"{file[:-3]}_mutant")
                Rm, ctx = (R, mock.patch.object(R, "T", mod)) if file == "proctree.py" else (mod, contextlib.nullcontext())
                killed = None
                with ctx:
                    for check in TREE_CHECKS:
                        try:
                            problem = check(Rm, tmp)
                        except Exception as e:  # noqa: BLE001 - đột biến làm driver lỗi cũng là bị bắt
                            problem = f"ngoại lệ {type(e).__name__}: {e}"
                        if problem:
                            killed = check.__name__
                            break
                self.assertIsNotNone(killed, f"đột biến sống: {label}")
                summary.append(f"{label}: {killed}")
        print(f"\nTREE_MUTANTS {len(summary)}/{len(TREE_MUTANTS)} bị bắt: " + " | ".join(summary), file=sys.stderr)


if __name__ == "__main__":
    unittest.main()
