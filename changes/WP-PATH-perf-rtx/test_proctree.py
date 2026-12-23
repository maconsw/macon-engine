"""Test của `proctree.py`: cây tiến trình con của driver WP-PATH b9 (mục 1, 2 của Codex pathb9rtx-r6).

- Logic Windows (Job Object) với `JobApi` GIẢ (`FakeJobApi`, `fake_popen`): chạy trên mọi hệ điều hành. Lớp ctypes thật
  (`proctree.JobApi`) CHƯA chạy trên Windows lần nào: kiểm tay của PM (`manual_tree_check`, tài liệu mục 7 bước 6).
- POSIX, tiến trình thật: cây ba cấp (con → trung gian ĐÃ THOÁT → cháu còn sống). Mỗi hậu duệ được kiểm ĐỘC LẬP với cơ chế
  đang test: pid do chính tiến trình ghi ra tệp, kiểm bằng `ps` của test kèm dấu riêng của lần kiểm trong dòng lệnh
  (`pid_alive`), không bằng `proctree`.
- Chèn lỗi VÉT CẠN (mục 1-3 của Codex pathb9rtx-r7): mọi điểm có thể lỗi của vòng đời, tự sinh từ vết của bản giả, từng
  điểm và mọi cặp điểm, kiểm bất biến trên thế giới giả độc lập (`World`); POSIX thêm tiến trình thật cho `Thread.start`
  và `waitid`. Bảng trạng thái của tài liệu (mục 3.3) phải được phủ (`declared_points`).
- Đột biến của cơ chế (`TREE_MUTANTS`): mỗi cái phải làm ít nhất một kiểm của `TREE_CHECKS` sai.

Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import ast
import contextlib
import ctypes
import io
import os
import platform
import re
import signal
import subprocess
import sys
import tempfile
import threading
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
import sysquery as Q  # noqa: E402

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


# --- Chèn lỗi vét cạn (mục 1-3 của Codex pathb9rtx-r7) --------------------------------------------------------------
#
# Mỗi lời gọi có thể lỗi của vòng đời (`start` → `stop_and_verify`) đi qua `Faults.hit(tên)`. Điểm = (tên, lần thứ k của
# tên đó) trên luồng chính, TỰ SINH từ vết của lần chạy không lỗi và của từng lần chạy có lỗi (không viết tay). Lời gọi ở
# luồng nền (chờ gốc) không có thứ tự tất định: không đánh số, chèn lỗi theo tên (`async_fail`). Thế giới giả (`World`)
# giữ trạng thái THẬT của tiến trình và handle, độc lập với `proctree`: bất biến được kiểm trên nó, không trên lời kể
# của `proctree`. Đồng hồ giả (`FakeClock`): thăm dò tất định, không chờ thật.


def fault_text(key):
    return f"giả lập: {key[0]}#{key[1]} lỗi"


class Faults:
    """Điểm lỗi của một lần chạy. `fail`: tập (tên, k) lỗi `OSError`; `async_fail`: tên lỗi ở luồng nền."""

    def __init__(self, fail=(), async_fail=()):
        self.fail, self.async_fail = set(fail), set(async_fail)
        self.trace, self.fired, self.async_seen, self.counts, self.threads = [], [], set(), {}, []

    def hit(self, name):
        if threading.current_thread() is not threading.main_thread():
            self.async_seen.add(name)
            if name in self.async_fail:
                self.fired.append((name, 0))
                raise OSError(5, f"giả lập: {name} (nền) lỗi")
            return
        k = self.counts[name] = self.counts.get(name, 0) + 1
        self.trace.append((name, k))
        if (name, k) in self.fail:
            self.fired.append((name, k))
            raise OSError(5, fault_text((name, k)))

    def main_fired(self):
        return [k for k in self.fired if k[1]]


class WorldProc:
    def __init__(self, world, in_job, group):
        self.alive, self.in_job, self.group, self.dead = True, in_job, group, threading.Event()
        world.procs.append(self)

    def die(self):
        self.alive = False
        self.dead.set()


class World:
    """Thế giới giả: tiến trình (sống, trong job, nhóm), handle job mở/đóng, ống, vi phạm bất biến."""

    PID = 4242

    def __init__(self):
        self.procs, self.violations, self.streams = [], [], []
        self.opened = self.closed = 0
        self.handles = []  # handle luồng và snapshot đang mở (`WorldKernel32`)
        self.root, self.reaped = None, False

    def run(self, root):
        """Gốc bắt đầu chạy: tạo ngay một cháu cùng job/nhóm với gốc lúc đó."""
        WorldProc(self, root.in_job, root.group)

    def alive(self):
        return sum(p.alive for p in self.procs)

    def release(self):
        for p in self.procs:
            p.die()


class WorldStream(io.BytesIO):
    """Ống của thế giới giả: có dữ liệu riêng (`DATA`); mỗi lần đọc là điểm lỗi `read_<tên>` (luồng đọc ống, nền)."""

    DATA = {"stdin": b"", "stdout": b"out", "stderr": b"err"}

    def __init__(self, faults, name):
        super().__init__(self.DATA[name])
        self.faults, self.name = faults, name

    def read(self, *args):
        self.faults.hit(f"read_{self.name}")
        return super().read(*args)


def world_popen(world, faults, job_mode):
    class WorldPopen:
        def __init__(self, args, **kw):
            faults.hit("Popen")
            self.args, self.pid, self._handle, self.returncode = args, World.PID, 0x99, None
            group = World.PID if kw.get("start_new_session") else None
            self._root = world.root = WorldProc(world, False, group)
            for name in ("stdin", "stdout", "stderr"):
                stream = None
                if kw.get(name) == subprocess.PIPE:
                    stream = WorldStream(faults, name)
                    world.streams.append(stream)
                setattr(self, name, stream)
            if not kw.get("creationflags", 0) & CREATE_SUSPENDED:
                if job_mode:
                    world.violations.append("tiến trình con chạy trước khi vào job (không CREATE_SUSPENDED)")
                world.run(self._root)

        def wait(self, timeout=None):
            faults.hit("wait")
            if self._root.alive:
                if timeout is not None:
                    raise subprocess.TimeoutExpired(self.args, timeout)
                self._root.dead.wait()
            if threading.current_thread() is threading.main_thread():
                world.reaped = True
            if self.returncode is None:
                self.returncode = -9
            return self.returncode

        def poll(self):
            return self.returncode

        def kill(self):
            faults.hit("kill_root")
            self._root.die()

    return WorldPopen


class WorldKernel32:
    """`kernel32` trên thế giới giả, dưới lớp ctypes THẬT `proctree.JobApi` (mục 1 của Codex pathb9rtx-r9: lỗi của
    `CloseHandle` ở `JobApi.resume` nằm dưới tầm của một `JobApi` giả): gán, chạy tiếp, dừng job, đếm, mở/đóng handle
    tác động lên `World`. Hàm lỗi trả giá trị lỗi của Win32 (0, NULL, INVALID_HANDLE_VALUE, 0xFFFFFFFF) và đặt mã lỗi
    cuối (`last`), như Win32: chỉ người gọi KIỂM giá trị trả về mới thấy lỗi."""

    JOB, THREAD, SNAPSHOT, TID = 0x5A, 0x71, 0x72, 7
    NO_MORE_FILES = 18  # ERROR_NO_MORE_FILES viết lại ở đây (không lấy từ `proctree`)
    POINTS = {JOB: "close", THREAD: "close_thread", SNAPSHOT: "close_snapshot"}
    FAILED = {"CreateToolhelp32Snapshot": ctypes.c_void_p(-1).value, "ResumeThread": 0xFFFFFFFF}

    def __init__(self, world, faults):
        self.world, self.faults, self.last, self.code = world, faults, "", 0
        # `(pid chủ, tid)` của snapshot luồng: luồng chính của gốc, rồi một luồng của tiến trình khác.
        self.threads, self.walk = [(World.PID, self.TID), (World.PID + 1, self.TID + 1)], iter(())

    def __getattr__(self, name):
        impl = getattr(type(self), "do_" + name)

        def call(*args):
            try:
                return impl(self, *args)
            except OSError as e:
                self.last, self.code = str(e), e.errno
                return self.FAILED.get(name, 0)

        return call

    def do_CreateJobObjectW(self, security, name):
        self.faults.hit("create")
        self.world.opened += 1
        return self.JOB

    def do_SetInformationJobObject(self, job, kind, info, size):
        self.faults.hit("set_limit_flags")
        return 1

    def do_AssignProcessToJobObject(self, job, handle):
        self.faults.hit("assign")
        self.world.root.in_job = True
        return 1

    def do_CreateToolhelp32Snapshot(self, flags, pid):
        self.faults.hit("snapshot")
        self.world.handles.append(self.SNAPSHOT)
        return self.SNAPSHOT

    def _walk(self, entry):
        """Mục kế tiếp của snapshot; hết ⇒ 0 và ERROR_NO_MORE_FILES, như Win32."""
        found = next(self.walk, None)
        if found is None:
            raise OSError(self.NO_MORE_FILES, "hết danh sách")
        entry._obj.th32OwnerProcessID, entry._obj.th32ThreadID = found  # noqa: SLF001 - đích của byref
        return 1

    def do_Thread32First(self, snap, entry):
        self.faults.hit("thread_first")
        self.walk = iter(self.threads)
        return self._walk(entry)

    def do_Thread32Next(self, snap, entry):
        self.faults.hit("thread_next")
        return self._walk(entry)

    def do_OpenThread(self, access, inherit, tid):
        self.faults.hit("open_thread")
        self.world.handles.append(self.THREAD)
        return self.THREAD

    def do_ResumeThread(self, thread):
        self.faults.hit("resume")
        if not self.world.root.in_job:
            self.world.violations.append("tiến trình con được chạy tiếp NGOÀI job")
        self.world.run(self.world.root)
        return 1

    def do_TerminateJobObject(self, job, code):
        self.faults.hit("terminate")
        for p in self.world.procs:
            if p.in_job:
                p.die()
        return 1

    def do_QueryInformationJobObject(self, job, kind, info, size, returned):
        self.faults.hit("active_processes")
        info._obj.ActiveProcesses = sum(p.alive and p.in_job for p in self.world.procs)  # noqa: SLF001 - như trên
        return 1

    def do_CloseHandle(self, handle):
        self.faults.hit(self.POINTS[handle])
        if handle == self.JOB:
            self.world.closed += 1
        else:
            self.world.handles.remove(handle)
        return 1


class CtypesProxy:
    """`ctypes` của `proctree` trên thế giới giả: `WinDLL`, `get_last_error`, `FormatError` là của `WorldKernel32`, còn
    lại (struct, `byref`...) là `ctypes` thật."""

    def __init__(self, k32):
        self.k32 = k32

    def __getattr__(self, name):
        return getattr(ctypes, name)

    def WinDLL(self, name, use_last_error):  # noqa: N802 - tên của ctypes
        return self.k32

    def get_last_error(self):
        return self.k32.code

    def FormatError(self, code):  # noqa: N802 - tên của ctypes
        return self.k32.last


class WorldGroupApi:
    """`GroupApi` trên thế giới giả: killpg dừng cả nhóm (gốc đã thu hồi ⇒ vi phạm), đếm thành viên còn sống."""

    def __init__(self, world, faults):
        self.world, self.faults = world, faults

    def kill(self, pgid):
        self.faults.hit("killpg")
        if self.world.reaped:
            self.world.violations.append(f"killpg({pgid}) sau khi gốc đã được thu hồi")
        for p in self.world.procs:
            if p.group == pgid:
                p.die()

    def group_size(self, pgid, timeout):
        self.faults.hit("group_size")
        return sum(p.alive and p.group == pgid for p in self.world.procs)


class OsProxy:
    """`os` của `proctree` khi chạy trên thế giới giả: `waitid` (luồng chờ gốc, POSIX) chờ gốc giả chết."""

    P_PID, WEXITED, WNOWAIT = getattr(os, "P_PID", 0), getattr(os, "WEXITED", 0), getattr(os, "WNOWAIT", 0)

    def __init__(self, world, faults):
        self.world, self.faults = world, faults

    def __getattr__(self, name):
        return getattr(os, name)

    def waitid(self, *args):
        self.faults.hit("waitid")
        self.world.root.dead.wait()


class RealOs:
    """`os` của `proctree` với tiến trình thật: chỉ `waitid` là điểm lỗi, còn lại là `os` thật."""

    def __init__(self, faults):
        self.faults = faults

    def __getattr__(self, name):
        return getattr(os, name)

    def waitid(self, *args):
        self.faults.hit("waitid")
        return os.waitid(*args)


class FakeClock:
    def __init__(self):
        self.now = 0.0

    def monotonic(self):
        return self.now

    def sleep(self, seconds):
        self.now += seconds


def thread_proxy(faults, before_fail=None):
    """`threading` của `proctree`: mỗi `Thread.start` là một điểm lỗi; `before_fail()` chạy ngay trước lỗi đã định."""

    class FaultThread(threading.Thread):
        def start(self):
            if before_fail is not None and ("Thread.start", faults.counts.get("Thread.start", 0) + 1) in faults.fail:
                before_fail()
            faults.hit("Thread.start")
            faults.threads.append(self)
            super().start()

    return types.SimpleNamespace(Thread=FaultThread)


def async_text(name):
    return f"giả lập: {name} (nền) lỗi"


def lifecycle(Tm, kind, fail=(), async_fail=(), comm=False):
    """Một vòng đời trên thế giới giả (`kind`: "job" hay "group"): `start` (ống ra là PIPE), [`comm`: gốc tự thoát rồi
    `communicate`], `stop_and_verify` rồi gọi lại `stop_and_verify` (đóng lại handle nếu lần đầu đóng lỗi), với các
    điểm `fail` và tên nền `async_fail` lỗi. Trả trạng thái để kiểm bất biến (`fault_problems`)."""
    world, faults = World(), Faults(fail, async_fail)
    out = types.SimpleNamespace(kind=kind, world=world, faults=faults, backend=None, error=None, left=None,
                                start_fired=None, start_len=None, comm=comm, comm_out=None, comm_error=None,
                                left2=None, kept_after_first=False, second_calls=0)
    with contextlib.ExitStack() as stack:
        if kind == "job":
            stack.enter_context(mock.patch.object(Tm, "ctypes", CtypesProxy(WorldKernel32(world, faults))))
            backend = out.backend = Tm.JobBackend(Tm.JobApi())
        else:
            backend = out.backend = Tm.GroupBackend(WorldGroupApi(world, faults))
        stack.enter_context(mock.patch.object(Tm.subprocess, "Popen", world_popen(world, faults, kind == "job")))
        stack.enter_context(mock.patch.object(Tm, "threading", thread_proxy(faults)))
        stack.enter_context(mock.patch.object(Tm, "time", FakeClock()))
        stack.enter_context(mock.patch.object(Tm, "os", OsProxy(world, faults)))
        stack.enter_context(mock.patch.object(Tm, "POLL", 1.0))
        stack.enter_context(mock.patch.object(Tm, "ABORT_TIMEOUT", 3.0))
        try:
            tree = Tm.start(["giả"], backend=backend, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        except BaseException as e:  # noqa: BLE001 - lỗi của start là kết quả cần kiểm
            out.error = e
        else:
            out.start_fired = len(faults.main_fired())
            out.start_len = len(faults.trace)
            if comm:
                world.root.die()
                try:
                    out.comm_out = tree.communicate(5.0)
                except BaseException as e:  # noqa: BLE001 - lỗi của communicate là kết quả cần kiểm
                    out.comm_error = e
            out.left = tree.stop_and_verify(3.0)
            out.kept_after_first = getattr(backend, "job", None) is not None
            calls = len(faults.trace)
            out.left2 = tree.stop_and_verify(3.0)
            out.second_calls = len(faults.trace) - calls
    out.alive = world.alive()
    out.violations = list(world.violations)
    world.release()
    for t in faults.threads:
        t.join(5)
    out.streams_open = sum(not s.closed for s in world.streams)
    return out


def comm_problems(out):
    """Bất biến (7) của `fault_problems`: lỗi của luồng phụ (đọc ống, chờ gốc) đến được người gọi `communicate`."""
    fired = sorted(name for name, k in out.faults.fired if not k)
    err = out.comm_error
    if not fired:
        if err is not None or out.comm_out != (WorldStream.DATA["stdout"], WorldStream.DATA["stderr"]):
            return [f"communicate không lỗi phải trả đúng dữ liệu của ống: {out.comm_out!r}, lỗi {err!r}"]
        return []
    if type(err).__name__ != "TreeError":
        return [f"communicate nuốt lỗi luồng phụ {fired}: trả {out.comm_out!r}, lỗi {type(err).__name__}: {err}"]
    problems = []
    lost = [async_text(name) for name in fired if async_text(name) not in str(err)]
    if lost:
        problems.append(f"communicate nuốt lỗi {lost}: {err}")
    if len(getattr(err, "errors", ())) != len(fired):
        problems.append(f"TreeError.errors có {len(getattr(err, 'errors', ()))} lỗi, đã chèn {len(fired)}: {err}")
    return problems


def fault_problems(out):
    """Bất biến sau một vòng đời có lỗi, kiểm trên thế giới giả: (1) không vi phạm (chạy ngoài job, killpg sau thu
    hồi); (2) `start` lỗi ⇒ còn tiến trình sống thì PHẢI là `TreeError` "hoàn tác KHÔNG xong" (không tuyên bố đã dừng);
    (3) `start` không nuốt lỗi; `stop_and_verify` còn tiến trình sống thì PHẢI báo; (4) đã báo thì MỌI lỗi đã chèn có
    trong thông báo (không nuốt); (5) handle job mở = đóng, hoặc lỗi đóng đã được báo VÀ handle vẫn được giữ; (6) mọi
    ống đã đóng; (7) KHÔNG NUỐT LỖI của luồng phụ (mục 1 của Codex pathb9rtx-r8): lỗi đọc ống hay chờ gốc đã chèn ⇒
    `communicate` ném `TreeError` nêu MỌI lỗi đó (`errors` đủ), không trả kết quả như bình thường; không lỗi ⇒ trả đúng
    dữ liệu của ống; (8) gọi lại `stop_and_verify` (mục 3 của Codex pathb9rtx-r8): handle đã đóng ⇒ đúng kết quả cũ,
    không lời gọi nào; handle còn giữ ⇒ thử đóng lại, đóng được thì kết quả không còn lỗi đóng; (9) handle luồng và
    snapshot của `JobApi.resume` (mục 1 của Codex pathb9rtx-r9) đã đóng, hoặc lỗi đóng đã được báo."""
    problems = list(out.violations)
    fired = out.faults.main_fired()
    if out.error is not None:
        reported = str(out.error)
        if out.alive and (type(out.error).__name__ != "TreeError" or "hoàn tác KHÔNG xong" not in reported):
            problems.append(f"start lỗi, còn {out.alive} tiến trình sống mà không báo hoàn tác KHÔNG xong: "
                            f"{type(out.error).__name__}: {reported}")
        lost = [fault_text(k) for k in fired if fault_text(k) not in reported]
        if lost:
            problems.append(f"start lỗi, thông báo nuốt lỗi {lost}: {reported}")
    else:
        reported = " ".join(out.left + out.left2)
        if out.comm:
            problems += comm_problems(out)
        if not out.kept_after_first and (out.left2 != out.left or out.second_calls):
            problems.append(f"gọi lại stop_and_verify khi handle đã đóng phải trả đúng kết quả cũ, không gọi gì: "
                            f"{out.left} → {out.left2}, {out.second_calls} lời gọi")
        if out.kept_after_first and not out.second_calls:
            problems.append(f"handle còn giữ mà lần gọi lại stop_and_verify không thử đóng lại: {out.left2}")
        if out.kept_after_first and out.world.opened == out.world.closed and \
                any("đóng handle" in item for item in out.left2):
            problems.append(f"đóng lại handle đã xong mà kết quả vẫn báo lỗi đóng: {out.left2}")
        if out.start_fired:
            problems.append(f"start nuốt lỗi {fired[:out.start_fired]}")
        if out.alive and not out.left:
            problems.append(f"còn {out.alive} tiến trình sống mà stop_and_verify báo xong")
        lost = [fault_text(k) for k in fired[out.start_fired:] if fault_text(k) not in reported]
        if out.left and lost:
            problems.append(f"stop_and_verify báo sót nhưng nuốt lỗi {lost}: {out.left}")
    if out.world.opened != out.world.closed:
        close = [k for k in fired if k[0] == "close"]
        kept = getattr(out.backend, "job", None) is not None
        if not (close and kept and any(fault_text(k) in reported for k in close)):
            problems.append(f"rò handle job: mở {out.world.opened}, đóng {out.world.closed}, handle còn giữ={kept}, "
                            f"lỗi đóng đã báo={any(fault_text(k) in reported for k in close)}")
    names = {WorldKernel32.THREAD: "close_thread", WorldKernel32.SNAPSHOT: "close_snapshot"}
    for handle in out.world.handles:
        if not any(k[0] == names[handle] and fault_text(k) in reported for k in fired):
            problems.append(f"rò handle ({names[handle]}) mà không có lỗi đóng đã báo: {reported}")
    if out.streams_open:
        problems.append(f"{out.streams_open} ống chưa đóng")
    return problems


EXPLORED = {}


def explore(Tm, kind):
    """Vét cạn trên thế giới giả: lần chạy không lỗi, mỗi điểm của vết, mỗi cặp (p, q) với q là điểm SAU p trong vết
    của lần chạy chỉ lỗi p, và mỗi tên ở luồng nền. Rồi vòng đời có `communicate` (mục 1 của Codex pathb9rtx-r8): lần
    không lỗi, mỗi điểm nền (đọc ống stdout, stderr, chờ gốc), mỗi cặp điểm nền, mỗi điểm nền kèm mỗi điểm của phần
    dừng. Trả `(chỗ sai, số liệu, tên mọi điểm đã gặp)`; nhớ theo mô-đun."""
    key = (Tm, kind)
    if key in EXPLORED:
        return EXPLORED[key]
    problems, names = [], set()

    def run(fail=(), async_fail=(), comm=False):
        out = lifecycle(Tm, kind, fail, async_fail, comm)
        names.update(k[0] for k in out.faults.trace)
        names.update(out.faults.async_seen)
        label = f"{kind}{' communicate' if comm else ''} lỗi {sorted(fail)}{sorted(async_fail)}"
        problems.extend(f"{label}: {p}" for p in fault_problems(out))
        missing = [k for k in fail if k not in out.faults.fired] + [n for n in async_fail if (n, 0) not in out.faults.fired]
        if missing:
            problems.append(f"{label}: điểm không bắn {missing} (vết {out.faults.trace})")
        return out

    base = run()
    if base.error is not None or base.left or base.alive:
        problems.append(f"{kind} không lỗi: start/stop báo {base.error!r} {base.left}, còn {base.alive} tiến trình")
    points = list(base.faults.trace)
    pairs = 0
    for p in points:
        one = run({p})
        for q in one.faults.trace[one.faults.trace.index(p) + 1:]:
            run({p, q})
            pairs += 1
    background = sorted(base.faults.async_seen)
    for name in background:
        run(async_fail={name})
    comm = run(comm=True)
    if comm.error is not None or comm.left or comm.alive or comm.comm_error is not None:
        problems.append(f"{kind} communicate không lỗi: start/communicate/stop báo {comm.error!r} {comm.comm_error!r} "
                        f"{comm.left}, còn {comm.alive} tiến trình")
    comm_background = sorted(comm.faults.async_seen)
    stop_points = comm.faults.trace[comm.start_len:]
    comm_runs = 1
    for i, name in enumerate(comm_background):
        for other in [None, *comm_background[i + 1:]]:
            run(async_fail={name} if other is None else {name, other}, comm=True)
            comm_runs += 1
        for p in stop_points:
            run({p}, {name}, comm=True)
            comm_runs += 1
    stats = {"points": len(points), "pairs": pairs, "background": background, "comm_background": comm_background,
             "comm_runs": comm_runs}
    EXPLORED[key] = (problems, stats, names)
    return EXPLORED[key]


def explored_problem(Rm, kind):
    problems, stats, _ = explore(Rm.T, kind)
    if not stats["points"]:
        return f"{kind}: vết không có điểm lỗi nào"
    if problems:
        return f"{kind}: {len(problems)} chỗ sai, đầu: " + " | ".join(problems[:6])
    return None


def check_fault_injection_job(Rm, tmp):
    """Job Object (thế giới giả): mọi điểm và mọi cặp điểm lỗi giữ đủ bất biến của `fault_problems`."""
    return explored_problem(Rm, "job")


def check_fault_injection_group(Rm, tmp):
    """Nhóm tiến trình POSIX (thế giới giả): mọi điểm và mọi cặp điểm lỗi giữ đủ bất biến của `fault_problems`."""
    return explored_problem(Rm, "group")


def marked_pids(marker):
    """Pid các tiến trình còn sống (không zombie) có `marker` trong dòng lệnh, độc lập với `proctree`; truy vấn lỗi ⇒
    `sysquery.QueryError`."""
    found, unclear = Q.search(Q.processes(), marker)
    if unclear:
        raise Q.QueryError(f"không đọc được dòng lệnh của {unclear}")
    return list(found)


def real_lifecycle(Tm, tmp, fail=(), async_fail=()):
    """POSIX, tiến trình thật: cây ba cấp (`family_argv`, ống ra là PIPE như `run_child`) với `Thread.start` hay
    `waitid` lỗi. Lỗi `Thread.start` được chèn khi cây ba cấp đã có (gốc đã ghi tệp pid: trung gian đã thoát, cháu sống).
    Tiến trình còn sống đếm bằng `ps` của test theo dấu riêng (`marked_pids`), rồi được dọn."""
    faults = Faults(fail, async_fail)
    marker, pidfile = new_marker(tmp)
    out = types.SimpleNamespace(faults=faults, error=None, left=None)
    with mock.patch.object(Tm, "threading", thread_proxy(faults, lambda: read_pids(pidfile))), \
            mock.patch.object(Tm, "os", RealOs(faults)):
        try:
            tree = Tm.start(family_argv(marker, pidfile, 120), backend=Tm.GroupBackend(), stdin=subprocess.DEVNULL,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        except BaseException as e:  # noqa: BLE001 - lỗi của start là kết quả cần kiểm
            out.error = e
        else:
            read_pids(pidfile)
            out.left = tree.stop_and_verify(10.0)
    out.alive = marked_pids(marker)
    for pid in out.alive:
        kill_marked(pid, marker)
    for t in faults.threads:
        t.join(10)
    return out


def check_real_start_faults(Rm, tmp):
    """POSIX, tiến trình thật: mỗi `Thread.start` (tự sinh từ vết) lỗi khi cây ba cấp đã chạy ⇒ `TreeError` "hoàn tác
    xong" nêu lỗi gốc, không còn tiến trình nào của cây (kiểm bằng `ps` của test); `waitid` của luồng chờ lỗi ⇒ dừng và
    xác minh vẫn xong, không còn tiến trình."""
    if not POSIX:
        return None
    Tm = Rm.T
    base = real_lifecycle(Tm, tmp)
    if base.error is not None or base.left or base.alive:
        return f"không lỗi: start/stop báo {base.error!r} {base.left}, còn sống {base.alive}"
    points = [k for k in base.faults.trace if k[0] == "Thread.start"]
    if len(points) != 3:
        return f"vết cần 3 lần Thread.start (stdout, stderr, chờ gốc): {base.faults.trace}"
    for key in points:
        out = real_lifecycle(Tm, tmp, fail={key})
        text = str(out.error)
        if out.alive:
            return f"{key} lỗi: còn tiến trình sống {out.alive} sau khi start ném {type(out.error).__name__}: {text}"
        if type(out.error).__name__ != "TreeError" or "hoàn tác xong" not in text or fault_text(key) not in text:
            return f"{key} lỗi: cần TreeError 'hoàn tác xong' nêu lỗi gốc: {type(out.error).__name__}: {text}"
    if "waitid" not in base.faults.async_seen:
        return f"luồng chờ gốc không gọi waitid ({base.faults.async_seen})"
    out = real_lifecycle(Tm, tmp, async_fail={"waitid"})
    if out.error is not None or out.left or out.alive or ("waitid", 0) not in out.faults.fired:
        return f"waitid lỗi: start/stop báo {out.error!r} {out.left}, còn sống {out.alive}, {out.faults.fired}"
    return None


class ReadProxy:
    """Ống thật của tiến trình con với điểm lỗi `read_<tên>` trước lần đọc (luồng đọc ống của `proctree`)."""

    def __init__(self, faults, name, inner):
        self.faults, self.name, self.inner = faults, name, inner

    def read(self, *args):
        self.faults.hit(f"read_{self.name}")
        return self.inner.read(*args)

    def close(self):
        self.inner.close()


def fault_popen(faults):
    """`Popen` thật; tiến trình của cây (`start_new_session`, không phải `ps` của phép đếm) có ống ra bọc `ReadProxy`."""
    real = subprocess.Popen

    class FaultPopen(real):
        def __init__(self, *args, **kw):
            super().__init__(*args, **kw)
            if kw.get("start_new_session"):
                for name in ("stdout", "stderr"):
                    if getattr(self, name) is not None:
                        setattr(self, name, ReadProxy(faults, name, getattr(self, name)))

    return FaultPopen


def check_real_communicate_faults(Rm, tmp):
    """POSIX, tiến trình thật (mục 1 của Codex pathb9rtx-r8): lỗi đọc ống stdout, stderr, cả hai, hay lỗi chờ gốc
    (`waitid`) ⇒ `communicate` ném `TreeError` nêu từng lỗi (`errors` đủ), không trả đầu ra giả; không lỗi ⇒ trả đúng
    đầu ra. Mọi trường hợp: dừng và xác minh xong, không còn tiến trình của lần kiểm (`ps` của test)."""
    if not POSIX:
        return None
    Tm = Rm.T
    cases = [(), ("read_stdout",), ("read_stderr",), ("read_stderr", "read_stdout"), ("waitid",),
             ("read_stdout", "waitid")]
    for names in cases:
        faults = Faults((), set(names))
        marker, _ = new_marker(tmp)
        code = "import sys; sys.stdout.write('o'); sys.stderr.write('e')"
        result = error = None
        with mock.patch.object(Tm.subprocess, "Popen", fault_popen(faults)), mock.patch.object(Tm, "os", RealOs(faults)):
            tree = Tm.start([sys.executable, "-c", code, marker], backend=Tm.GroupBackend(), stdin=subprocess.DEVNULL,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                result = tree.communicate(timeout=60)
            except BaseException as e:  # noqa: BLE001 - lỗi của communicate là kết quả cần kiểm
                error = e
            left = tree.stop_and_verify(10.0)
        alive = marked_pids(marker)
        for pid in alive:
            kill_marked(pid, marker)
        fired = sorted(name for name, k in faults.fired if not k)
        if fired != sorted(names):
            return f"{names}: điểm bắn {fired}"
        if left or alive:
            return f"{names}: dừng báo {left}, còn sống {alive}"
        if not names:
            if error is not None or result != (b"o", b"e"):
                return f"không lỗi: communicate trả {result!r}, lỗi {error!r}"
            continue
        text = str(error)
        if type(error).__name__ != "TreeError" or any(async_text(name) not in text for name in names):
            return f"{names}: communicate nuốt lỗi luồng phụ: trả {result!r}, lỗi {type(error).__name__}: {text}"
        if len(getattr(error, "errors", ())) != len(names):
            return f"{names}: TreeError.errors có {len(getattr(error, 'errors', ()))} lỗi: {text}"
    return None


class SlowGroupApi:
    """Phép đếm nhóm treo tới hạn được truyền (`ps` treo) trên đồng hồ giả; dừng nhóm không dừng gì (cây còn)."""

    def __init__(self, world, clock):
        self.world, self.clock, self.timeouts = world, clock, []

    def kill(self, pgid):
        pass

    def group_size(self, pgid, timeout):
        self.timeouts.append(timeout)
        self.clock.sleep(min(timeout, 30.0))
        raise subprocess.TimeoutExpired(["ps"], timeout)


def check_count_respects_deadline(Rm, tmp):
    """Mục 2 của Codex pathb9rtx-r8: `stop_and_verify(t)` cam kết MỘT hạn `t` giây cho cả dừng, chờ gốc và đếm. Phép
    đếm treo (đồng hồ giả) nhận thời gian CÒN LẠI, nên tổng thời gian không vượt `t`; `GroupApi.group_size` đưa
    `min(còn lại, 30)` cho `ps`."""
    Tm = Rm.T
    world, faults, clock = World(), Faults(), FakeClock()
    api = SlowGroupApi(world, clock)
    with contextlib.ExitStack() as stack:
        stack.enter_context(mock.patch.object(Tm.subprocess, "Popen", world_popen(world, faults, False)))
        stack.enter_context(mock.patch.object(Tm, "time", clock))
        stack.enter_context(mock.patch.object(Tm, "os", OsProxy(world, faults)))
        stack.enter_context(mock.patch.object(Tm, "POLL", 0.5))
        tree = Tm.start(["giả"], backend=Tm.GroupBackend(api))
        begin = clock.now
        left = tree.stop_and_verify(2.0)
        spent = clock.now - begin
    world.release()
    if spent > 2.0 or not api.timeouts or max(api.timeouts) > 2.0:
        return f"stop_and_verify(2 s) tốn {spent:g} s (đồng hồ giả), hạn đưa cho phép đếm {api.timeouts}"
    if "không đếm được" not in " ".join(left):
        return f"phép đếm quá hạn mà không báo: {left}"
    seen = []

    def run(argv, **kw):
        seen.append(kw.get("timeout"))
        return subprocess.CompletedProcess(argv, 0, b"5 S\n", b"")

    fake_os = types.SimpleNamespace(killpg=lambda pgid, sig: None, getpgrp=lambda: 5)
    with mock.patch.object(Tm, "os", fake_os), \
            mock.patch.object(Tm.subprocess, "run", run):
        Tm.GroupApi().group_size(77, 0.5)
        Tm.GroupApi().group_size(77, 100.0)
    if seen != [0.5, 30]:
        return f"ps của GroupApi.group_size nhận hạn {seen}, cần [0.5, 30] (min(còn lại, 30))"
    return None


def check_side_threads_end_with_the_tree(Rm, tmp):
    """Cây trống ⇒ các luồng phụ (đọc ống, chờ gốc) cũng phải kết thúc trong hạn của `stop_and_verify`: ống xong muộn ⇒
    được chờ; ống vẫn mở (một tiến trình ngoài cây giữ nó) ⇒ báo, không trả danh sách rỗng."""
    for late, timeout in ((True, 30.0), (False, 0.3)):
        api, gate = FakeJobApi(), threading.Event()

        class Pipe(io.BytesIO):
            def read(self, *args):
                gate.wait(60)
                return super().read(*args)

        class Popen(fake_popen(api)):
            def __init__(self, args, **kw):
                super().__init__(args, **kw)
                self.stdout = Pipe(b"x")

        with mock.patch.object(Rm.T.subprocess, "Popen", Popen):
            tree = Rm.T.start(["frame_report"], backend=Rm.T.JobBackend(api))
        opener = threading.Timer(0.2, gate.set)
        if late:
            opener.start()
        left = tree.stop_and_verify(timeout)
        running = [t.name for t in tree._threads if t.is_alive()]  # noqa: SLF001 - điều cần kiểm
        gate.set()
        for t in tree._threads:  # noqa: SLF001
            t.join(60)
        if late and (left or running):
            return f"ống xong muộn 0,2 s: báo {left}, luồng còn chạy {running}"
        if not late and "luồng đọc ống stdout" not in " ".join(left):
            return f"ống vẫn mở mà stop_and_verify trả {left}, luồng còn chạy {running}"
    return None


def check_close_is_retried(Rm, tmp):
    """Mục 3 của Codex pathb9rtx-r8, qua giao diện `ProcessTree`: CloseHandle lỗi ⇒ lỗi được báo, handle giữ; gọi lại
    `stop_and_verify` ⇒ THỬ ĐÓNG LẠI (không dừng lại cây); lại lỗi ⇒ báo lỗi mới, handle vẫn giữ; thành công ⇒ kết quả
    cập nhật (cây đã trống: rỗng), mở = đóng; gọi tiếp ⇒ kết quả cũ, không lời gọi nào."""
    api = FakeJobApi(fail=("close",))
    tree = job_start(Rm.T, api)
    results = [tree.stop_and_verify(0.2), tree.stop_and_verify(0.2)]
    api.fail.clear()
    results += [tree.stop_and_verify(0.2), tree.stop_and_verify(0.2)]
    names = api.names()
    if any("giả lập: close lỗi" not in " ".join(r) for r in results[:2]):
        return f"đóng handle lỗi mà không báo ở mỗi lần: {results[:2]}"
    if results[2:] != [[], []]:
        return f"đóng lại handle đã xong (cây trống) mà kết quả không cập nhật: {results[2:]}"
    if tree.backend.job is not None or names.count("close") != 3 or names.count("create") != 1:
        return f"đóng lại: handle {tree.backend.job}, lời gọi {names} (cần 1 create, 3 close: lỗi, lỗi, xong)"
    if names.count("terminate") != 1:
        return f"gọi lại chỉ được đóng handle, không dừng lại cây: {names}"
    return None


STATE_TABLE = "Bảng trạng thái của vòng đời cây"


def declared_points():
    """Tên các điểm lỗi khai báo ở cột 2 của bảng trạng thái (tài liệu mục 3.3), theo thứ tự."""
    with open(os.path.join(os.path.dirname(HERE), "WP-PATH-perf-rtx.md"), encoding="utf-8") as f:
        lines = f.read().splitlines()
    at = next(i for i, line in enumerate(lines) if STATE_TABLE in line)
    rows = []
    for line in lines[at + 1:]:
        if line.startswith("|"):
            rows.append(line)
        elif rows:
            break
    names = []
    for row in rows[2:]:
        names += re.findall(r"`([^`]+)`", row.strip("|").split("|")[1])
    return names


# --- Nhóm tiến trình POSIX: bất biến -------------------------------------------------------------------------------


class RecordingGroupApi:
    """`GroupApi` thật có ghi lại mỗi lần `kill` (killpg SIGKILL)."""

    def __init__(self, Tm):
        self.inner, self.killed = Tm.GroupApi(), []

    def kill(self, pgid):
        self.killed.append(pgid)
        self.inner.kill(pgid)

    def group_size(self, pgid, timeout):
        return self.inner.group_size(pgid, timeout)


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
    """`(pid cháu, pid gốc)` từ tệp của gốc; pid cháu None CHỈ khi hệ điều hành từ chối tạo nó (`refused`)."""
    deadline = time.monotonic() + timeout
    while not os.path.exists(pidfile):
        if time.monotonic() > deadline:
            raise AssertionError("tiến trình gốc không ghi tệp pid")
        time.sleep(0.02)
    with open(pidfile, encoding="utf-8") as f:
        g, root = f.read().split()
    if not g.isdigit() and g != "refused":
        raise AssertionError(f"tiến trình trung gian không cho biết pid của cháu: {g!r}")
    return (int(g) if g.isdigit() else None), int(root)


def pid_alive(pid, marker):
    """Tiến trình `pid` còn sống VÀ là của lần kiểm này (dòng lệnh có `marker`), độc lập với `proctree`: POSIX `ps -ww`
    (zombie coi như đã dừng); Windows `Get-CimInstance Win32_Process`. Truy vấn lỗi hay không chắc ⇒
    `sysquery.QueryError`, không bao giờ thành "đã chết"; không có pid để hỏi cũng vậy."""
    if pid is None:
        raise Q.QueryError("không có pid của cháu để hỏi (cháu chưa từng được tạo)")
    return Q.alive(pid, marker)


def kill_marked(pid, marker):
    """Dọn của test (POSIX): dừng `pid` chỉ khi nó còn là tiến trình của lần kiểm này (`pid_alive` kèm `marker`).
    Windows: không làm gì, job đóng (KILL_ON_JOB_CLOSE) dừng phần còn lại."""
    if POSIX and pid is not None and pid_alive(pid, marker):
        try:
            os.kill(pid, signal.SIGKILL)
        except OSError:
            pass


@contextlib.contextmanager
def family(Rm, tmp, linger, escape=False):
    """`(cây, pid cháu, marker)` của cây ba cấp tạo qua `Rm.spawn`; dọn cả cây khi ra khỏi khối."""
    marker, pidfile = new_marker(tmp)
    tree = Rm.spawn(family_argv(marker, pidfile, linger, escape), [], stdin=subprocess.DEVNULL)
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


def check_interrupt_right_after_spawn(Rm, tmp):
    """Mục 3 của Codex pathb9rtx-r9: Ctrl+C đến NGAY SAU khi cây được tạo (`proctree.start` hay `run.spawn` vừa trả về,
    người gọi chưa nhận được cây), ở mọi chỗ driver tạo tiến trình con (lần chạy, build, kiểm adapter, `busy` và tiến
    trình bận của thước đo) ⇒ KeyboardInterrupt được ném tiếp, cây đã dừng (kiểm độc lập) và gốc đã được thu hồi."""

    def run_site(argv):
        with contextlib.closing(Rm.Log(os.path.join(tmp, uuid.uuid4().hex + ".log"))) as log:
            Rm.run_child(log, Rm.FakeSampler(0.0), argv, None, 60, 0, 0, "-", "busy")

    def gauge_site(argv):
        Rm.main(["gauge", "--fake", "--fake-counters", "--seconds", "0.1", "--out", os.path.join(tmp, uuid.uuid4().hex)])

    marker, _ = new_marker(tmp)
    sleeper = [sys.executable, "-c", "import time; time.sleep(120)", marker]
    # (chỗ tạo, lời gọi, dấu trong dòng lệnh, chọn tiến trình bị ngắt)
    sites = [
        ("run_child", run_site, marker, lambda argv: True),
        ("build", Rm.build, marker, lambda argv: True),
        ("adapter_check", lambda argv: Rm.adapter_check(argv, None, 60, Rm.no_watch), marker, lambda argv: True),
        ("gauge busy", gauge_site, "run.py", lambda argv: "busy" in argv),
        ("gauge spin", gauge_site, "run.py", lambda argv: argv[-1] == "spin"),
    ]
    for name, call, mark, chosen in sites:
        for owner, attr in ((Rm.T, "start"), (Rm, "spawn")):
            made, real = [], getattr(owner, attr)

            def interrupted(argv, *args, **kw):
                tree = real(argv, *args, **kw)
                if chosen(argv):
                    made.append(tree)
                    raise KeyboardInterrupt
                return tree

            label = f"{name}, ngay sau {attr}"
            error = None
            with mock.patch.object(owner, attr, interrupted), contextlib.redirect_stdout(io.StringIO()):
                try:
                    call(sleeper)
                except BaseException as e:  # noqa: BLE001 - lỗi của driver là kết quả cần kiểm
                    error = e
            alive = [t.pid for t in made if pid_alive(t.pid, mark)]
            reaped = all(t.proc.returncode is not None for t in made)
            for tree in made:
                tree.stop_and_verify(10.0)
            if len(made) != 1:
                return f"{label}: ca kiểm hỏng, ngắt {len(made)} lần ({error!r})"
            if alive or not reaped:
                return f"{label}: cây còn sống {alive}, gốc đã thu hồi={reaped}, sau {error!r}"
            if not isinstance(error, KeyboardInterrupt):
                return f"{label}: cần ném tiếp KeyboardInterrupt, có {error!r}"
    return None


def check_gauge_interrupted_between_steps(Rm, tmp):
    """Mục 1 của Codex pathb9rtx-r10, tiến trình thật: Ctrl+C ngay sau từng bước của một vòng thước đo (đặt tải ngoài,
    ảnh chụp đầu, lần chạy `busy`, ảnh chụp cuối, bỏ tải ngoài) ⇒ mọi tiến trình đã tạo chết (kiểm độc lập) và được thu
    hồi, KeyboardInterrupt được ném tiếp."""
    steps = [(Rm.FakeSampler, "set_external", 1), (Rm, "snapshot", 1), (Rm, "run_child", 1), (Rm, "snapshot", 2),
             (Rm.FakeSampler, "set_external", 2)]
    for owner, attr, nth in steps:
        made, calls, real, real_start = [], [], getattr(owner, attr), Rm.T.start

        def recorded(argv, *args, **kw):
            tree = real_start(argv, *args, **kw)
            made.append(tree)
            return tree

        def interrupted(*args, **kw):
            result = real(*args, **kw)
            calls.append(attr)
            if len(calls) == nth:
                raise KeyboardInterrupt
            return result

        error = None
        with mock.patch.object(Rm.T, "start", recorded), mock.patch.object(owner, attr, interrupted), \
                mock.patch.object(K, "GAUGE_SPINNERS", [1]), contextlib.redirect_stdout(io.StringIO()):
            try:
                Rm.main(["gauge", "--fake", "--fake-counters", "--seconds", "0.1", "--out",
                         os.path.join(tmp, uuid.uuid4().hex)])
            except BaseException as e:  # noqa: BLE001 - lỗi của driver là kết quả cần kiểm
                error = e
        alive = [t.proc.args[-1] for t in made if pid_alive(t.pid, "run.py")]
        reaped = all(t.proc.returncode is not None for t in made)
        for tree in made:
            tree.stop_and_verify(10.0)
        if not made or alive or not reaped or not isinstance(error, KeyboardInterrupt):
            return f"ngắt sau {attr} lần {nth}: {len(made)} cây, còn sống {alive}, đã thu hồi={reaped}, lỗi {error!r}"
    return None


# Ctrl+C tại MỌI dòng của thước đo (mục 1 của Codex pathb9rtx-r10): driver thật từ `run.main`, tiến trình giả (`StepWorld`,
# nhiều cây cùng lúc). `sys.settrace` ném KeyboardInterrupt ở sự kiện thứ n (vào hàm hay sang dòng) của mã `run.py` và
# `proctree.py` trên luồng chính, n = 1, 2, ... tới khi lượt chạy xong mà không bị ngắt.


class StepWorld:
    """Tiến trình giả: `spin` sống tới khi bị dừng, lần chạy khác tự thoát ngay. `assign_fail`: lần gán vào job thứ n
    lỗi (tiến trình còn treo NGOÀI job)."""

    def __init__(self, assign_fail=None):
        self.procs, self.jobs, self.assigned, self.assign_fail = [], [], 0, assign_fail

    def popen(self):
        world = self

        class StepPopen:
            def __init__(self, args, **kw):
                self.args, self.returncode, self.stdin, self.dead = args, None, None, threading.Event()
                self.pid = self._handle = 5000 + len(world.procs)
                for name in ("stdout", "stderr"):
                    setattr(self, name, io.BytesIO(b"") if kw.get(name) == subprocess.PIPE else None)
                if args[-1] != "spin":
                    self.dead.set()
                world.procs.append(self)

            def wait(self, timeout=None):
                if not self.dead.wait(timeout):
                    raise subprocess.TimeoutExpired(self.args, timeout)
                if self.returncode is None:
                    self.returncode = 0
                return self.returncode

            def poll(self):
                return self.returncode

            def kill(self):
                self.dead.set()

        return StepPopen

    def find(self, pid):
        return next(p for p in self.procs if p.pid == pid)

    def alive(self):
        return [f"{p.args[-1]} pid {p.pid}" for p in self.procs if not p.dead.is_set()]

    def backend(self, Tm, kind):
        return Tm.JobBackend(StepJobApi(self)) if kind == "job" else Tm.GroupBackend(StepGroupApi(self))


class StepGroupApi:
    def __init__(self, world):
        self.world = world

    def kill(self, pgid):
        self.world.find(pgid).kill()

    def group_size(self, pgid, timeout):
        return int(not self.world.find(pgid).dead.is_set())


class StepJobApi:
    def __init__(self, world):
        self.world = world

    def create(self):
        self.world.jobs.append([])
        return len(self.world.jobs)

    def set_limit_flags(self, job, flags):
        pass

    def assign(self, job, handle):
        self.world.assigned += 1
        if self.world.assigned == self.world.assign_fail:
            raise OSError(5, "giả lập: assign lỗi")
        self.world.jobs[job - 1].append(self.world.find(handle))

    def resume(self, pid):
        pass

    def terminate(self, job, code):
        for proc in self.world.jobs[job - 1]:
            proc.kill()

    def active_processes(self, job):
        return sum(not proc.dead.is_set() for proc in self.world.jobs[job - 1])

    def close(self, job):
        pass


class StepOs:
    """`os` của `proctree`: `waitid` chờ tiến trình giả, còn lại là `os` thật."""

    P_PID, WEXITED, WNOWAIT = OsProxy.P_PID, OsProxy.WEXITED, OsProxy.WNOWAIT

    def __init__(self, world):
        self.world = world

    def __getattr__(self, name):
        return getattr(os, name)

    def waitid(self, kind, pid, options):
        self.world.find(pid).dead.wait()


class LineInterrupt:
    """Hàm theo dõi (`sys.settrace`) ném KeyboardInterrupt ở sự kiện thứ `at` của `run.py`/`proctree.py` (None: không
    ném). `where`: chỗ đã ném."""

    def __init__(self, at):
        self.at, self.count, self.where, self.funcs = at, 0, None, set()

    def trace(self, frame, event, arg):
        code = frame.f_code
        if os.path.basename(code.co_filename) not in ("run.py", "proctree.py"):
            return None
        if event in ("call", "line"):
            self.count += 1
            self.funcs.add(code.co_name)
            if self.count == self.at:
                self.where = f"{os.path.basename(code.co_filename)}:{frame.f_lineno} {code.co_name} ({event})"
                raise KeyboardInterrupt
        return self.trace


def step_gauge(Rm, tmp, kind, at=None, assign_fail=None, reap_interrupts=0):
    """Một lượt `gauge --fake` (vòng không tiến trình bận, vòng hai tiến trình bận) trên `StepWorld`, ngắt ở sự kiện
    `at`; `reap_interrupts`: số lần đầu dừng cây của tiến trình bận bị Ctrl+C. Trả (chỗ ngắt, mã, lỗi, còn sống, hàm)."""
    Tm, world, probe = Rm.T, StepWorld(assign_fail), LineInterrupt(at)
    real_stop, stops = Tm.ProcessTree.stop_and_verify, []

    def stop(tree, timeout):
        if tree.proc is not None and tree.proc.args[-1] == "spin" and len(stops) < reap_interrupts:
            stops.append(tree)
            raise KeyboardInterrupt
        return real_stop(tree, timeout)

    code = error = None
    pin = {"head": "h", "tree": "t", "dirty": [], "rustc": "r", "cargo": "c", "workload": "w"}
    clock = types.SimpleNamespace(sleep=lambda s: None, monotonic=time.monotonic, process_time_ns=time.process_time_ns,
                                  perf_counter_ns=time.perf_counter_ns)
    patches = [(Tm, "default_backend", lambda: world.backend(Tm, kind)), (Tm.subprocess, "Popen", world.popen()),
               (Tm, "os", StepOs(world)), (Tm, "ABORT_TIMEOUT", 10.0), (Rm, "REAP_TIMEOUT", 10.0), (Rm, "time", clock),
               (Rm, "exempt_of", lambda args, repo: []), (Rm, "source_pin", lambda repo, exempt: pin),
               (Rm, "meta_line", lambda *a, **kw: "RTX_META"), (Rm, "others", lambda fake: (0, "-")),
               (K, "GAUGE_SPINNERS", [0, 2])]
    if reap_interrupts:
        patches.append((Tm.ProcessTree, "stop_and_verify", stop))
    # Lượt bị ngắt bỏ log còn mở (driver thật thoát ngay sau đó); Windows không xoá được thư mục tạm có tệp đang mở.
    logs, real_log = [], Rm.Log

    def open_log(path):
        logs.append(real_log(path))
        return logs[-1]

    patches.append((Rm, "Log", open_log))
    with contextlib.ExitStack() as stack:
        for owner, name, value in patches:
            stack.enter_context(mock.patch.object(owner, name, value))
        stack.enter_context(contextlib.redirect_stdout(io.StringIO()))
        stack.enter_context(contextlib.redirect_stderr(io.StringIO()))
        argv = ["gauge", "--fake", "--fake-counters", "--seconds", "0.1", "--out", os.path.join(tmp, uuid.uuid4().hex)]
        before = sys.gettrace()
        sys.settrace(probe.trace)
        try:
            code = Rm.main(argv)
        except BaseException as e:  # noqa: BLE001 - lỗi của driver là kết quả cần kiểm
            error = e
        finally:
            sys.settrace(before)
        alive = world.alive()
        for proc in world.procs:
            proc.kill()
        for log in logs:
            log.close()
    return probe.where, code, error, alive, probe.funcs


INTERRUPT_POINTS = {}


def check_interrupt_at_every_gauge_line(Rm, tmp):
    """Ctrl+C tại mọi dòng của thước đo, trên cả hai cơ chế, và khi đang hoàn tác một cây không gán được vào job ⇒ không
    còn tiến trình sống; không có lỗi khác thì đúng KeyboardInterrupt được ném tiếp. Nhiều Ctrl+C liên tiếp trong lúc thu
    hồi cũng vậy."""
    want = {"cmd_gauge", "run_child", "spawn", "stop_all", "stop_and_verify", "_halt", "_close"}
    for kind, assign_fail in (("group", None), ("job", None), ("job", 3)):
        label = f"{kind}{' gán job lỗi' if assign_fail else ''}"
        at = 0
        while True:
            at += 1
            where, code, error, alive, funcs = step_gauge(Rm, tmp, kind, at, assign_fail)
            if alive:
                return f"{label}: Ctrl+C ở {where} (điểm {at}): còn sống {alive}, mã {code}, lỗi {error!r}"
            if where is None:
                break
            if not isinstance(error, KeyboardInterrupt) and (assign_fail is None or not code):
                return f"{label}: Ctrl+C ở {where} (điểm {at}) bị nuốt: mã {code}, lỗi {error!r}"
        if error is not None or code != (6 if assign_fail else 0):
            return f"{label}: lượt không bị ngắt có mã {code}, lỗi {error!r}"
        if not want <= funcs:
            return f"{label}: điểm ngắt không tới {sorted(want - funcs)}"
        INTERRUPT_POINTS[label] = at - 1
        _, code, error, alive, _ = step_gauge(Rm, tmp, kind, reap_interrupts=3)
        if alive or not isinstance(error, KeyboardInterrupt):
            return f"{kind}: ba Ctrl+C liên tiếp trong lúc thu hồi: còn sống {alive}, mã {code}, lỗi {error!r}"
    return None


def check_one_failing_tree_does_not_hide_the_others(Rm, tmp):
    """`stop_and_verify` của cây đầu ném ngoại lệ ⇒ cây sau vẫn được dừng, lỗi là một mục còn sót."""
    stopped = []

    class Tree:
        def __init__(self, pid, error=None):
            self.pid, self.error = pid, error

        def stop_and_verify(self, timeout):
            stopped.append(self.pid)
            if self.error:
                raise self.error
            return []

    try:
        left = Rm.stop_all([Tree(1, RuntimeError("giả lập: hỏng")), Tree(2)])
    except RuntimeError as e:
        return f"ngoại lệ của một cây thoát khỏi stop_all, đã dừng {stopped}: {e}"
    if stopped != [1, 2] or len(left) != 1 or "giả lập: hỏng" not in left[0] or "pid 1" not in left[0]:
        return f"đã dừng {stopped}, báo {left}"
    return None


def check_breakaway_is_refused(Rm, tmp):
    """Windows: cháu xin ra khỏi job (`CREATE_BREAKAWAY_FROM_JOB`) bị từ chối (job không có BREAKAWAY_OK), hay nếu
    tạo được thì vẫn bị dừng cùng cây. POSIX: không áp dụng (giới hạn của killpg, xem `PosixTreeTest`)."""
    if POSIX:
        return None
    with family(Rm, tmp, 120, escape=True) as (tree, g, marker):
        left = Rm.stop_all([tree])
        alive = g is not None and pid_alive(g, marker)  # None: hệ điều hành đã từ chối tạo cháu
        if left or alive:
            return f"cháu xin ra khỏi job: báo {left}, còn sống {alive}"
    return None


LOGIC_CHECKS = [check_job_is_ready_before_the_child_runs, check_job_survivors_are_reported,
                check_job_failures_refuse_to_run, check_fault_injection_job, check_fault_injection_group,
                check_count_respects_deadline, check_close_is_retried, check_one_failing_tree_does_not_hide_the_others,
                check_side_threads_end_with_the_tree]
REAL_CHECKS = [check_group_kill_needs_an_unreaped_root, check_three_level_tree_is_reaped, check_failed_stop_is_reported,
               check_partial_stop_is_reported, check_normal_exit_reaps_leftovers, check_timed_out_run,
               check_build_timeout, check_interrupt_right_after_spawn, check_breakaway_is_refused,
               check_real_start_faults, check_real_communicate_faults, check_gauge_interrupted_between_steps]
# Sau cùng: vét cạn, chậm nhất; đột biến mà kiểm khác bắt được thì không phải chạy tới đây.
STEP_CHECKS = [check_interrupt_at_every_gauge_line]
TREE_CHECKS = LOGIC_CHECKS + REAL_CHECKS + STEP_CHECKS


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
    và tiến trình thật. In `TREE_META` (băm kit, HEAD và tree của worktree, máy, giờ bắt đầu; git lỗi ⇒
    `-`, parser từ chối), `TREE_CHECK <tên> ok|<chỗ sai>` mỗi kiểm và
    `TREE_CHECK_ALL ok|failed`; trả mã thoát. Đầu ra này là bằng chứng mà `parse.py --tree-check` đòi [tree.gate]."""
    print(f"TREE_META kit={K.kit_hash()} head={R.P.head(R.REPO) or '-'} tree={R.P.tree(R.REPO) or '-'} "
          f"platform={sys.platform} host={K.enc(platform.node())} "
          f"os={K.enc(platform.platform())} python={K.enc(platform.python_version())} started={K.utc_now()}", flush=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        results = run_checks(R, TREE_CHECKS, tmp)
    for name, problem in results:
        print(f"TREE_CHECK {name} {'ok' if problem is None else K.enc(problem)}", flush=True)
    bad = sum(problem is not None for _, problem in results)
    print(f"TREE_CHECK_ALL {'ok' if bad == 0 else 'failed'} platform={sys.platform} ended={K.utc_now()}", flush=True)
    return 0 if bad == 0 else 1


class JobLogicTest(unittest.TestCase):
    """Nhánh Windows với `JobApi` giả (chạy trên mọi hệ điều hành)."""

    def test_job_is_ready_before_the_child_runs(self):
        self.assertIsNone(check_job_is_ready_before_the_child_runs(R, None))

    def test_job_survivors_are_reported(self):
        self.assertIsNone(check_job_survivors_are_reported(R, None))

    def test_job_failures_refuse_to_run(self):
        self.assertIsNone(check_job_failures_refuse_to_run(R, None))

    def test_fault_injection_job(self):
        self.assertIsNone(check_fault_injection_job(R, None))

    def test_fault_injection_group(self):
        self.assertIsNone(check_fault_injection_group(R, None))

    def test_declared_points_are_exercised(self):
        # Bảng trạng thái (tài liệu mục 3.3) và vết của bản giả phải khớp: mọi điểm khai báo đều đã được chèn lỗi, và số
        # điểm tự sinh không ít hơn số điểm khai báo.
        declared = declared_points()
        self.assertTrue(declared, "bảng trạng thái không khai báo điểm lỗi nào")
        self.assertEqual(len(set(declared)), len(declared), f"điểm khai báo lặp: {declared}")
        found = set()
        stats = {}
        for kind in ("job", "group"):
            _, stats[kind], names = explore(T, kind)
            found |= names
        self.assertEqual(sorted(set(declared) - found), [], "điểm khai báo mà bản giả không gặp")
        self.assertGreaterEqual(len(found), len(declared))
        print(f"\nFAULT_POINTS khai báo={len(declared)} tự sinh={len(found)} ({' '.join(sorted(found))}); " + "; ".join(
            f"{kind}: điểm={s['points']} đơn={s['points']} cặp={s['pairs']} nền={','.join(s['background'])} "
            f"communicate: nền={','.join(s['comm_background'])} lượt={s['comm_runs']}"
            for kind, s in stats.items()), file=sys.stderr)

    def test_check_names_match_the_parser_gate(self):
        self.assertEqual([check.__name__ for check in TREE_CHECKS], K.TREE_CHECK_NAMES)

    def test_interrupt_at_every_gauge_line(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertIsNone(check_interrupt_at_every_gauge_line(R, tmp))
        print(f"\nINTERRUPT_POINTS {sum(INTERRUPT_POINTS.values())} {INTERRUPT_POINTS}", file=sys.stderr)

    def test_count_respects_deadline(self):
        self.assertIsNone(check_count_respects_deadline(R, None))

    def test_one_failing_tree_does_not_hide_the_others(self):
        self.assertIsNone(check_one_failing_tree_does_not_hide_the_others(R, None))

    def test_side_threads_end_with_the_tree(self):
        self.assertIsNone(check_side_threads_end_with_the_tree(R, None))

    def test_close_is_retried(self):
        self.assertIsNone(check_close_is_retried(R, None))

    def test_close_failure_keeps_the_job_handle(self):
        # Mục 3 của Codex pathb9rtx-r7: CloseHandle lỗi ⇒ handle vẫn được giữ (đóng lại được), lỗi luôn được báo dù cây
        # đã trống; lần đóng sau thành công thì mới bỏ handle.
        api = FakeJobApi(fail=("close",))
        tree = job_start(T, api)
        left = tree.stop_and_verify(0.2)
        self.assertIn("giả lập: close lỗi", " ".join(left))
        self.assertEqual(tree.backend.job, api.JOB)
        api.fail.clear()
        tree.backend.close()
        self.assertIsNone(tree.backend.job)
        self.assertEqual(api.names().count("close"), 2)

    def test_resume_reports_every_close_error(self):
        # Mục 1 của Codex pathb9rtx-r9: `CloseHandle` của handle luồng và snapshot lỗi ⇒ `TreeError` gom MỌI lỗi
        # (`errors`), kể cả khi `ResumeThread` cũng lỗi; không lỗi nào ⇒ không ném, hai handle đã đóng.
        for names in ((), ("close_thread",), ("close_snapshot",), ("close_thread", "close_snapshot"),
                      ("resume", "close_thread", "close_snapshot"), ("open_thread", "close_snapshot")):
            world = World()
            world.root = WorldProc(world, True, None)
            k32 = WorldKernel32(world, Faults({(name, 1) for name in names}))
            with self.subTest(names), mock.patch.object(T, "ctypes", CtypesProxy(k32)):
                api = T.JobApi()
                if not names:
                    api.resume(World.PID)
                    self.assertEqual(world.handles, [])
                    continue
                with self.assertRaises(T.TreeError) as e:
                    api.resume(World.PID)
                self.assertEqual(len(e.exception.errors), len(names), e.exception)
                for name in names:
                    self.assertIn(fault_text((name, 1)), str(e.exception))

    def test_thread_walk_errors_are_not_the_end_of_the_list(self):
        # Mục 2 của Codex pathb9rtx-r10: `Thread32First`/`Thread32Next` trả 0 là HẾT DANH SÁCH chỉ khi mã lỗi cuối là
        # ERROR_NO_MORE_FILES; mã khác ⇒ `TreeError` nêu lỗi, kể cả khi đã chạy tiếp được một luồng. Handle luôn đóng.
        mine, other = (World.PID, WorldKernel32.TID), (World.PID + 1, 9)
        cases = [  # (snapshot, điểm lỗi, chữ phải có trong lỗi hay None = xong, số luồng đã chạy tiếp)
            ([mine], None, None, 1),
            ([other, mine], None, None, 1),
            ([mine, other], ("thread_first", 1), "Thread32First", 0),
            ([mine, other], ("thread_next", 1), "Thread32Next", 1),
            ([mine, other], ("thread_next", 2), "Thread32Next", 1),
            ([other, mine], ("thread_next", 1), "Thread32Next", 0),
            ([], None, "không thấy luồng nào", 0),
            ([other], None, "không thấy luồng nào", 0),
        ]
        for threads, fault, want, resumed in cases:
            world = World()
            world.root = WorldProc(world, True, None)
            faults = Faults({fault} if fault else ())
            k32 = WorldKernel32(world, faults)
            k32.threads = threads
            with self.subTest(threads=threads, fault=fault), mock.patch.object(T, "ctypes", CtypesProxy(k32)):
                error = None
                try:
                    T.JobApi().resume(World.PID)
                except T.TreeError as e:
                    error = e
                self.assertEqual(faults.counts.get("resume", 0), resumed)
                self.assertEqual(world.handles, [])
                if want is None:
                    self.assertIsNone(error)
                    continue
                self.assertIsNotNone(error, "lỗi duyệt snapshot bị coi là hết danh sách")
                self.assertEqual(len(error.errors), 1, error)
                self.assertIn(want, str(error))
                if fault:
                    self.assertIn(fault_text(fault), str(error))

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

    def test_interrupt_right_after_spawn(self):
        self.assertIsNone(check_interrupt_right_after_spawn(R, self.tmp.name))

    def test_gauge_interrupted_between_steps(self):
        self.assertIsNone(check_gauge_interrupted_between_steps(R, self.tmp.name))

    def test_real_start_faults(self):
        self.assertIsNone(check_real_start_faults(R, self.tmp.name))

    def test_real_communicate_faults(self):
        self.assertIsNone(check_real_communicate_faults(R, self.tmp.name))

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


# --- Không nuốt lỗi: quy tắc nguồn (mục 1 của Codex pathb9rtx-r8) ----------------------------------------------------
#
# Lớp lỗi "nuốt lỗi rồi biến thành kết quả bình thường" (r7: `_refuse`; r8: `_drain`, `_wait_exit`) được chặn THEO CẤU
# TRÚC, không theo từng hàm: MỌI khối `except` của `proctree.py`, và của mọi `try` trong `run.py` có thao tác cây tiến
# trình, phải (a) ném (có `raise`, hay gọi hàm luôn ném của `RAISERS`), hoặc (b) ghi lỗi vào một nơi được tổng hợp và
# đưa về người gọi (`RECORDERS`: danh sách lỗi `tool`/`left`/`cleanup`, `self._fail` của luồng phụ), và khi bắt tên
# (`as e`) thì phải dùng tên đó. `pass`, `continue` hay gán giá trị mặc định (`self._out[name] = b""`) mà không ghi lỗi
# là vi phạm. Ngoại lệ chỉ ở `SWALLOW_ALLOWED` (nhỏ, mỗi mục một lý do; test đếm). Phân tích tĩnh: nhánh ném có điều kiện
# cũng được tính là ném.

RECORDER_LISTS = {"tool", "left", "cleanup"}
RECORDER_CALLS = {"_fail"}
RAISERS = {"give_up", "lock_lost"}
PROCESS_CALLS = {"spawn", "start", "communicate", "stop_and_verify", "reap", "reap_all", "stop_all", "wait_watched",
                 "run_child", "adapter_check", "gpu_process"}
SWALLOW_ALLOWED = {
    ("proctree.py", "GroupApi.group_size", "ProcessLookupError"):
        "ESRCH của killpg(pgid, 0) là câu trả lời 'nhóm không còn tiến trình nào' (0), không phải lỗi",
    ("proctree.py", "GroupApi.group_size", "PermissionError"):
        "EPERM của killpg(pgid, 0) nghĩa là nhóm CÒN thành viên (khác quyền): đếm tiếp bằng ps",
    ("run.py", "wait_watched", "subprocess.TimeoutExpired"):
        "hết một lát chờ là điều khiển luồng (lát sau giám sát khoá rồi chờ tiếp); hạn tổng ném TimeoutExpired",
    ("run.py", "run_child", "subprocess.TimeoutExpired"):
        "quá hạn được ghi vào kết quả (exit=-1, timeout=1) và cây được thu hồi qua `reap` (không xong ⇒ Stop(6))",
}


def _call_name(node):
    func = node.func
    return func.id if isinstance(func, ast.Name) else func.attr if isinstance(func, ast.Attribute) else None


def _handler_ok(handler):
    body = [n for stmt in handler.body for n in ast.walk(stmt)]
    if any(isinstance(n, ast.Raise) for n in body):
        return True
    calls = [n for n in body if isinstance(n, ast.Call)]
    if any(_call_name(c) in RAISERS for c in calls):
        return True
    recorded = any(
        (isinstance(c.func, ast.Attribute) and c.func.attr == "append" and isinstance(c.func.value, ast.Name)
         and c.func.value.id in RECORDER_LISTS) or _call_name(c) in RECORDER_CALLS for c in calls)
    used = handler.name is None or any(isinstance(n, ast.Name) and n.id == handler.name for n in body)
    return recorded and used


def except_handlers(src, file):
    """`[(tệp, hàm, kiểu bắt, dòng, đúng quy tắc)]` của mọi `except` trong phạm vi quy tắc: cả `proctree.py`; ở tệp khác
    chỉ `try` có lời gọi thao tác cây tiến trình (`PROCESS_CALLS`) trong thân."""
    found = []

    def visit(node, scope):
        for child in ast.iter_child_nodes(node):
            if isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                visit(child, [*scope, child.name])
                continue
            if isinstance(child, ast.Try):
                in_scope = file == "proctree.py" or any(
                    isinstance(n, ast.Call) and _call_name(n) in PROCESS_CALLS
                    for stmt in child.body for n in ast.walk(stmt))
                if in_scope:
                    for h in child.handlers:
                        kind = ast.unparse(h.type) if h.type is not None else "*"
                        found.append((file, ".".join(scope), kind, h.lineno, _handler_ok(h)))
            visit(child, scope)

    visit(ast.parse(src), [])
    return found


def swallow_report(sources):
    """`(vi phạm, ngoại lệ trắng đã dùng, số khối except đã xét)` cho `{tệp: nguồn}`."""
    handlers = [h for file, src in sources.items() for h in except_handlers(src, file)]
    bad, allowed = [], []
    for file, func, kind, line, ok in handlers:
        if ok:
            continue
        if (file, func, kind) in SWALLOW_ALLOWED:
            allowed.append((file, func, kind))
        else:
            bad.append(f"{file}:{line} {func} except {kind}")
    return bad, allowed, len(handlers)


def kit_sources():
    sources = {}
    for file in ("proctree.py", "run.py"):
        with open(os.path.join(HERE, file), encoding="utf-8") as f:
            sources[file] = f.read()
    return sources


class SwallowRuleTest(unittest.TestCase):
    def test_every_except_raises_or_records(self):
        bad, allowed, total = swallow_report(kit_sources())
        self.assertEqual(bad, [], "khối except nuốt lỗi (không ném, không ghi vào nơi được tổng hợp)")
        self.assertEqual(sorted(allowed), sorted(SWALLOW_ALLOWED), "ngoại lệ trắng phải khớp đúng, không thừa")
        self.assertEqual(len(SWALLOW_ALLOWED), 4, "danh sách trắng chỉ được NHỎ: đổi số này phải có lý do")
        print(f"\nSWALLOW_RULE except={total} vi_phạm=0 ngoại_lệ_trắng={len(allowed)}", file=sys.stderr)

    def test_rule_catches_swallowing(self):
        # Đột biến của quy tắc: mỗi dạng nuốt lỗi chèn vào nguồn ⇒ một vi phạm mới.
        sources = kit_sources()
        base, _, _ = swallow_report(sources)
        swallow = [
            "def _mutant():\n    try:\n        os.close(-1)\n    except OSError:\n        pass\n",
            "def _mutant(self, name, stream):\n    try:\n        self._out[name] = stream.read()\n"
            "    except (OSError, ValueError):\n        self._out[name] = b\"\"\n",
            "def _mutant(tool):\n    try:\n        os.close(-1)\n    except OSError as e:\n        tool.append(\"lỗi\")\n",
            "def _mutant():\n    try:\n        os.close(-1)\n    except BaseException:\n        return None\n",
        ]
        for text in swallow:
            with self.subTest(text):
                bad, _, _ = swallow_report({**sources, "proctree.py": sources["proctree.py"] + "\n\n" + text})
                self.assertEqual(len(bad), len(base) + 1, bad)
        bad, _, _ = swallow_report({**sources, "run.py": sources["run.py"] + "\n\ndef _mutant(tree):\n    try:\n"
                                    "        tree.communicate(timeout=1)\n    except OSError:\n        pass\n"})
        self.assertEqual(len(bad), len(base) + 1, bad)

    def test_raisers_always_raise(self):
        # `give_up`, `lock_lost` được tính là ném: thân không có `return`, câu cuối là `raise`.
        tree = ast.parse(kit_sources()["run.py"])
        funcs = {n.name: n for n in ast.walk(tree) if isinstance(n, ast.FunctionDef)}
        for name in RAISERS:
            with self.subTest(name):
                self.assertIsInstance(funcs[name].body[-1], ast.Raise)
                self.assertFalse([n for n in ast.walk(funcs[name]) if isinstance(n, ast.Return)])


# --- Mọi chỗ tạo tiến trình đi qua một khung vòng đời: quy tắc nguồn (Codex pathb9rtx-r10) ----------------------------
#
# Lớp lỗi "một chỗ tạo tiến trình không đi qua khung thu hồi" (r9: `spawn` trước `try`; r10: `cmd_gauge` thu hồi sau
# `except`) được chặn theo cấu trúc: MỌI chỗ tạo tiến trình của `LIFECYCLE_FILES` là một trong ba loại:
# (i) `spawn(argv, X, ...)` trong thân của `with child_scope(...) as X`, đúng danh sách X của phạm vi đó;
# (ii) `FRAME_SITES`: chính khung (`spawn` → `proctree.start` → `ProcessTree` → `Popen`);
# (iii) `AUX_SITES`: lệnh phụ ngắn qua `subprocess.run` có `timeout=` (tự dừng và thu hồi tiến trình trực tiếp ở mọi ngoại
# lệ), và mỗi lời gọi hàm phụ nêu tên lệnh là hằng trong danh sách của tệp gọi (`AUX_COMMANDS`). Mọi truy vấn trạng thái
# tiến trình/GPU đi qua `sysquery.ask`, nơi mọi kết quả không chắc đều ném lỗi.
# Nhắc tới `subprocess.Popen` mà không gọi (gán bí danh), hay import tên/bí danh từ `subprocess`, cũng là vi phạm.

LIFECYCLE_FILES = ("run.py", "proctree.py", "provenance.py", "gpulock.py", "sysquery.py")
CREATORS = {
    "subprocess": {"Popen", "run", "call", "check_call", "check_output", "getoutput", "getstatusoutput"},
    "os": {"system", "popen", "fork", "forkpty", "posix_spawn", "posix_spawnp", "startfile", "spawnl", "spawnle",
           "spawnlp", "spawnlpe", "spawnv", "spawnve", "spawnvp", "spawnvpe", "execl", "execle", "execlp", "execlpe",
           "execv", "execve", "execvp", "execvpe"},
    "T": {"start", "ProcessTree"},
}
# Tên gọi thẳng, theo tệp (`spawn` ở gpulock.py là hàm gọi lại của người gọi, không tạo tiến trình).
NAME_CREATORS = {"run.py": {"spawn"}, "proctree.py": {"start", "ProcessTree"}}
FRAME_SITES = {
    ("run.py", "spawn", "T.start"): "cửa vào duy nhất của khung, nhận danh sách của `child_scope`",
    ("proctree.py", "start", "ProcessTree"): "dựng cây với cơ chế của hệ điều hành",
    ("proctree.py", "ProcessTree.__init__", "subprocess.Popen"): "cây đã ghi vào danh sách, trong khối bảo vệ hoàn tác",
}
AUX_SITES = {
    ("sysquery.py", "ask", "subprocess.run"): "truy vấn trạng thái tiến trình/GPU, mọi kết quả không chắc ném `QueryError`",
    ("provenance.py", "_run", "subprocess.run"): "git và toolchain; lỗi ⇒ None ⇒ driver từ chối lượt",
}
# Lệnh mà mỗi tệp được gọi qua hàm phụ của nó.
AUX_COMMANDS = {
    "run.py": {"powercfg", "nvidia-smi"},
    "provenance.py": {"git", "rustc", "cargo"},
    "proctree.py": {"ps"},
    "gpulock.py": {"ps"},
    "sysquery.py": {"ps", "powershell", "tasklist"},
}


def _command(call):
    """Tên lệnh (phần tử đầu, hằng chữ) của đối số argv đầu tiên, hay None."""
    argv = call.args[0] if call.args else None
    first = argv.elts[0] if isinstance(argv, ast.List) and argv.elts else None
    return first.value if isinstance(first, ast.Constant) else None


def process_sites(src, file):
    """`[(tệp, hàm, chỗ tạo, dòng, trong child_scope, lời gọi hay None)]` của mọi chỗ tạo tiến trình, và lời gọi các hàm
    phụ của `AUX_SITES` (chỗ tạo = `aux <hàm>`)."""
    found = []
    helpers = {func for f, func, _ in AUX_SITES if f == file}

    def creator(node):
        if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name) and \
                node.attr in CREATORS.get(node.value.id, ()):
            return f"{node.value.id}.{node.attr}"
        return None

    def visit(node, scope, managed):
        where = ".".join(scope)
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef, ast.Lambda)):
            # Thân của hàm lồng nhau chạy lúc khác, có thể ngoài phạm vi.
            scope, managed = [*scope, getattr(node, "name", "<lambda>")], frozenset()
        elif isinstance(node, ast.With):
            for item in node.items:
                visit(item, scope, managed)
            names = {i.optional_vars.id for i in node.items if isinstance(i.context_expr, ast.Call)
                     and _call_name(i.context_expr) == "child_scope" and isinstance(i.optional_vars, ast.Name)}
            for stmt in node.body:
                visit(stmt, scope, managed | names)
            return
        elif isinstance(node, ast.Call):
            name = creator(node.func)
            if ast.unparse(node.func) == "Q.ask":
                name = "aux ask"
            if name is None and isinstance(node.func, ast.Name):
                if node.func.id in NAME_CREATORS.get(file, ()):
                    name = node.func.id
                elif node.func.id in helpers:
                    name = f"aux {node.func.id}"
            if name is not None:
                trees = node.args[1] if len(node.args) > 1 else None
                inside = name == "spawn" and isinstance(trees, ast.Name) and trees.id in managed
                found.append((file, where, name, node.lineno, inside, node))
                for child in [*node.args, *node.keywords]:
                    visit(child, scope, managed)
                return
        elif creator(node) is not None:
            found.append((file, where, f"tham chiếu {creator(node)}", node.lineno, False, None))
        elif isinstance(node, ast.ImportFrom) and node.module in ("subprocess", "os", "proctree", "multiprocessing"):
            found.append((file, where, f"from {node.module} import", node.lineno, False, None))
        elif isinstance(node, ast.Import):
            for a in node.names:
                if a.name in ("multiprocessing", "pty") or a.name in ("subprocess", "os") and a.asname:
                    found.append((file, where, f"import {a.name}", node.lineno, False, None))
        for child in ast.iter_child_nodes(node):
            visit(child, scope, managed)

    visit(ast.parse(src), [], frozenset())
    return found


def lifecycle_report(sources):
    """`(vi phạm, mục khung/lệnh phụ đã gặp, số chỗ trong child_scope, số chỗ tạo, số lời gọi hàm phụ)`."""
    bad, listed, inside_n, total, helper_calls = [], [], 0, 0, 0
    for file, src in sources.items():
        for file_, func, name, line, inside, call in process_sites(src, file):
            key = (file_, func, name)
            if name.startswith("aux "):
                helper_calls += 1
                ok = _command(call) in AUX_COMMANDS[file_]
            else:
                total += 1
                inside_n += inside
                ok = inside or key in FRAME_SITES or key in AUX_SITES
                if ok and not inside:
                    listed.append(key)
                if key in AUX_SITES:
                    ok = any(k.arg == "timeout" for k in call.keywords)
            if not ok:
                bad.append(f"{file_}:{line} {func} {name}")
    return bad, listed, inside_n, total, helper_calls


def lifecycle_sources():
    sources = {}
    for file in LIFECYCLE_FILES:
        with open(os.path.join(HERE, file), encoding="utf-8") as f:
            sources[file] = f.read()
    return sources


class LifecycleRuleTest(unittest.TestCase):
    def test_every_process_is_created_in_a_child_scope(self):
        bad, listed, inside, total, helper_calls = lifecycle_report(lifecycle_sources())
        self.assertEqual(bad, [], "chỗ tạo tiến trình ngoài `with child_scope(...) as X` + `spawn(argv, X)`")
        self.assertEqual(sorted(listed), sorted([*FRAME_SITES, *AUX_SITES]), "danh sách trắng phải khớp đúng, không thừa")
        self.assertEqual((len(FRAME_SITES), len(AUX_SITES)), (3, 2), "danh sách trắng chỉ được NHỎ: đổi số phải có lý do")
        self.assertEqual(inside, 4, "lần chạy, build, kiểm adapter, tiến trình bận")
        print(f"\nLIFECYCLE_RULE chỗ_tạo={total} trong_child_scope={inside} khung={len(FRAME_SITES)} "
              f"lệnh_phụ={len(AUX_SITES)} lời_gọi_hàm_phụ={helper_calls} vi_phạm=0", file=sys.stderr)

    def test_rule_catches_unmanaged_creation(self):
        sources = lifecycle_sources()
        cases = [
            ("run.py", "def _m(trees):\n    spawn(['x'], trees)\n"),
            ("run.py", "def _m():\n    with child_scope('x') as trees:\n        spawn(['x'], [])\n"),
            ("run.py", "def _m():\n    with child_scope('x') as trees:\n        pass\n    spawn(['x'], trees)\n"),
            ("run.py", "def _m():\n    with child_scope('x') as trees:\n        return lambda: spawn(['x'], trees)\n"),
            ("run.py", "def _m():\n    with open('x') as trees:\n        spawn(['x'], trees)\n"),
            ("run.py", "def _m():\n    T.start(['x'])\n"),
            ("run.py", "def _m():\n    return subprocess.Popen(['x'])\n"),
            ("run.py", "def _m():\n    make = subprocess.Popen\n    return make(['x'])\n"),
            ("run.py", "from subprocess import Popen\n"),
            ("run.py", "def _m():\n    return Q.ask([sys.executable, 'run.py', 'spin'], timeout=1)\n"),
            ("run.py", "def _m():\n    return Q.ask(['tasklist'], timeout=1)\n"),
            ("sysquery.py", "def _m():\n    subprocess.run(['ps'], timeout=1)\n"),
            ("provenance.py", "def _m():\n    return subprocess.check_output(['git'], timeout=1)\n"),
            ("proctree.py", "def _m():\n    os.system('x')\n"),
            ("gpulock.py", "def _m():\n    subprocess.run(['ps'], timeout=1)\n"),
        ]
        for file, text in cases:
            with self.subTest(text):
                bad, _, _, _, _ = lifecycle_report({**sources, file: sources[file] + "\n\n" + text})
                self.assertEqual(len(bad), 1, bad)
        for file, old, new in (
                ("run.py", "], spinners)", "], [])"),
                ("sysquery.py", "capture_output=True, timeout=timeout, cwd=cwd)", "capture_output=True, cwd=cwd)")):
            with self.subTest(new):
                self.assertEqual(sources[file].count(old), 1)
                bad, _, _, _, _ = lifecycle_report({**sources, file: sources[file].replace(old, new)})
                self.assertEqual(len(bad), 1, bad)
        # Lời gọi thứ hai trong một hàm đã có tên ở danh sách trắng không được che: số mục phải khớp đúng.
        twice = sources["run.py"].replace("        return T.start(argv, trees=trees, **kw)\n",
                                          "        T.start(argv)\n        return T.start(argv, trees=trees, **kw)\n")
        _, listed, _, _, _ = lifecycle_report({**sources, "run.py": twice})
        self.assertNotEqual(sorted(listed), sorted([*FRAME_SITES, *AUX_SITES]))


# Đột biến của cơ chế thu hồi: mỗi cái phải làm ít nhất một kiểm của `TREE_CHECKS` sai.
TREE_MUTANTS = [
    ("proctree.py", "bỏ KILL_ON_JOB_CLOSE",
     [("            self.api.set_limit_flags(job, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)\n", "            pass\n")]),
    ("proctree.py", "bỏ CREATE_SUSPENDED",
     [("kw.get(\"creationflags\", 0) | CREATE_SUSPENDED", "kw.get(\"creationflags\", 0)")]),
    ("proctree.py", "gán vào job lỗi vẫn chạy tiếp",
     [("        self.api.assign(self.job, int(proc._handle))  # noqa: SLF001 - handle của Popen trên Windows\n",
       "        try:\n            self.api.assign(self.job, int(proc._handle))\n        except OSError:\n            pass\n")]),
    ("proctree.py", "bỏ kiểm ActiveProcesses",
     [("        return self.api.active_processes(self.job)\n", "        return 0\n")]),
    ("proctree.py", "kiểm chỉ cha", [("            count = self._count(deadline, tool)\n", "            count = 0\n")]),
    # Mục 1-3 của Codex pathb9rtx-r7 (an toàn lỗi của khởi tạo và đường dọn):
    ("proctree.py", "bỏ khối bảo vệ quanh t.start()",
     [("            self._start_threads()\n        except BaseException as error:\n",
       "            pass\n        except BaseException as error:\n"),
      ("            raise failure from error\n", "            raise failure from error\n        self._start_threads()\n")]),
    ("proctree.py", "hoàn tác nuốt lỗi, vẫn báo đã dừng",
     [("        left, tool = self._halt(ABORT_TIMEOUT, undo=True)\n",
       "        self._halt(ABORT_TIMEOUT, undo=True)\n        left, tool = [], []\n")]),
    ("proctree.py", "đặt job=None trước khi đóng",
     [("            self.api.close(self.job)\n            self.job = None\n",
       "            job, self.job = self.job, None\n            self.api.close(job)\n")]),
    ("proctree.py", "bỏ gom lỗi dọn",
     [("        tool.append(f\"{label}: {type(e).__name__}: {e}\")\n", "        pass\n")]),
    ("proctree.py", "lỗi đóng handle chỉ báo khi còn sót",
     [("            left.append(f\"đóng handle (", "            tool.append(f\"đóng handle (")]),
    ("proctree.py", "không chờ được gốc bị nuốt",
     [("                left.append(f\"pid {self.pid} (gốc): không chờ được", "                (f\"pid {self.pid} (gốc): không chờ được")]),
    ("proctree.py", "hoàn tác không dừng gốc qua handle",
     [("                attempt(tool, f\"dừng gốc pid {self.pid} qua handle\", self.proc.kill)\n",
       "                pass\n")]),
    # Mục 1 của Codex pathb9rtx-r8 (lỗi của luồng phụ phải đến được `communicate`):
    ("proctree.py", "nuốt lại lỗi đọc ống (đầu ra giả b\"\")",
     [("            self._fail(f\"đọc ống {name}\", e)\n", "            self._out[name] = b\"\"\n")]),
    ("proctree.py", "nuốt lỗi chờ gốc", [("            self._fail(WAIT_EXIT, e)\n", "            pass\n")]),
    ("proctree.py", "communicate không ném lỗi luồng phụ",
     [("        self._raise_thread_errors()\n        return self._out.get", "        return self._out.get")]),
    # Mục 2 của Codex pathb9rtx-r8 (một hạn cho cả dừng, chờ và đếm):
    ("proctree.py", "phép đếm không nhận thời gian còn lại",
     [("n = self.backend.count(max(0.0, deadline - time.monotonic()))", "n = self.backend.count(PS_TIMEOUT)")]),
    ("proctree.py", "ps không nhận hạn còn lại", [("timeout=min(timeout, PS_TIMEOUT))", "timeout=PS_TIMEOUT)")]),
    # Mục 3 của Codex pathb9rtx-r8 (gọi lại khi handle còn giữ phải đóng lại):
    ("proctree.py", "gọi lại trả kết quả cũ, không đóng lại handle",
     [("        if self._result is not None and not self._unclosed:\n", "        if self._result is not None:\n")]),
    # Mục 1 của Codex pathb9rtx-r9 (một đường đóng handle có kiểm):
    ("proctree.py", "bỏ kiểm giá trị trả về của CloseHandle",
     [("        if not self._close(handle):\n            raise self._error(\"CloseHandle\")\n",
       "        self._close(handle)\n")]),
    ("proctree.py", "đóng handle luồng không kiểm",
     [("self._close_into(cleanup, \"đóng handle luồng\", thread)", "self._close(thread)")]),
    ("proctree.py", "đóng handle snapshot không kiểm",
     [("self._close_into(cleanup, \"đóng handle snapshot\", snap)", "self._close(snap)")]),
    # Mục 2 của Codex pathb9rtx-r10 (hết danh sách luồng khác lỗi duyệt):
    ("proctree.py", "coi mọi 0 của Thread32First/Next là hết danh sách",
     [("        if ctypes.get_last_error() == ERROR_NO_MORE_FILES:\n", "        if True:\n")]),
    ("proctree.py", "coi hết danh sách luồng là lỗi",
     [("        if ctypes.get_last_error() == ERROR_NO_MORE_FILES:\n", "        if False:\n")]),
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
    ("run.py", "ngoại lệ của một cây bỏ qua các cây sau",
     [("            left.append(f\"cây của pid {tree.pid}: dừng và xác minh lỗi (", "            raise\n            (f\"(")]),
    ("proctree.py", "không chờ luồng phụ kết thúc", [("            if not left:\n", "            if False:\n")]),
    ("run.py", "đường thường không dừng cây",
     [("        self.close(error)\n", "        if error is not None:\n            self.close(error)\n")]),
    ("run.py", "build không hạn", [("tree.communicate(timeout=BUILD_TIMEOUT)", "tree.communicate()")]),
    # Mục 3 của Codex pathb9rtx-r9 (tạo và dùng cây trong cùng một phạm vi vòng đời):
    ("run.py", "run_child: spawn ngoài phạm vi quản lý",
     [("    context = f\"vòng {r} lần {i} {mode} {kind}\"\n    with child_scope(context) as trees:\n"
       "        tree = spawn(argv, trees, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, cwd=REPO)\n",
       "    context = f\"vòng {r} lần {i} {mode} {kind}\"\n"
       "    tree = spawn(argv, [], stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, cwd=REPO)\n"
       "    with child_scope(context) as trees:\n        trees.append(tree)\n")]),
    ("run.py", "adapter_check: spawn ngoài phạm vi quản lý",
     [("    context = \"kiểm adapter\"\n    with child_scope(context) as trees:\n"
       "        tree = spawn(argv, trees, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, cwd=REPO)\n",
       "    context = \"kiểm adapter\"\n"
       "    tree = spawn(argv, [], stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, cwd=REPO)\n"
       "    with child_scope(context) as trees:\n        trees.append(tree)\n")]),
    ("run.py", "build: spawn ngoài phạm vi quản lý",
     [("    with child_scope(\"build\") as trees:\n        tree = spawn(cmd, trees, stdout=subprocess.PIPE, cwd=REPO)\n",
       "    tree = spawn(cmd, [], stdout=subprocess.PIPE, cwd=REPO)\n"
       "    with child_scope(\"build\") as trees:\n        trees.append(tree)\n")]),
    ("run.py", "tiến trình bận chỉ được ghi sau khi spawn trả về",
     [("                spawn([sys.executable, me, \"spin\"], spinners)\n",
       "                spinners.append(spawn([sys.executable, me, \"spin\"], []))\n")]),
    ("run.py", "cây chỉ được ghi sau khi start trả về",
     [("        return T.start(argv, trees=trees, **kw)\n",
       "        tree = T.start(argv, **kw)\n        trees.append(tree)\n        return tree\n")]),
    ("run.py", "child_scope không thu hồi",
     [("        left, cleanup = self.stop()\n", "        left, cleanup = [], []\n")]),
    # Mục 1 của Codex pathb9rtx-r10 (mọi đường thoát thu hồi trong `__exit__`, Ctrl+C ở bất kỳ dòng nào):
    ("run.py", "thước đo thu hồi ngoài finally",
     [("            with child_scope(f\"tiến trình bận của vòng {r} thước đo\") as spinners:\n",
       "            spinners = []\n            if True:\n"),
      ("        if code != 0:\n            finish(log, path, \"failed\")\n            raise Stop(4, f\"vòng {r} của thước đo",
       "        reap_all(spinners, \"thước đo\")\n        if code != 0:\n            finish(log, path, \"failed\")\n"
       "            raise Stop(4, f\"vòng {r} của thước đo")]),
    ("run.py", "không có lưới cuối ở main", [("            close_scopes(e)\n", "")]),
    ("run.py", "Ctrl+C bỏ dở việc thu hồi", [("                cleanup.append(e)\n", "                raise\n")]),
    ("proctree.py", "hoàn tác bị cắt ngang không dừng gốc qua handle",
     [("undo=not self._ready)", "undo=False)")]),
    ("proctree.py", "ngắt giữa Popen và attach không biết nhóm",
     [("        if self.pgid is None:", "        if False:")]),
    ("proctree.py", "cây không tự ghi mình", [("            trees.append(self)\n", "            pass\n")]),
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
