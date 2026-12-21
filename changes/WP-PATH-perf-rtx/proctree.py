"""Cây tiến trình con của driver đo WP-PATH b9 (issue #177; tài liệu `changes/WP-PATH-perf-rtx.md` mục 3.3).

Mục 1, 2 (CHẶN) của Codex pathb9rtx-r6: cơ chế cũ (chụp bảng tiến trình, liệt kê pid của cây, dừng và kiểm theo TỪNG
pid) sai về cấu trúc: tiến trình trung gian đã thoát làm mất dấu hậu duệ của nó, và pid đã chụp có thể đã bị tiến trình
khác dùng lại, nên dừng theo pid có thể dừng nhầm tiến trình của máy. Nay cây do HỆ ĐIỀU HÀNH giữ; không chụp, không
dừng hay kiểm theo pid của hậu duệ:

- **Windows: Job Object** (`JobBackend`, ctypes ở lớp mỏng `JobApi`). Trước khi tạo tiến trình: `CreateJobObjectW` và
  `SetInformationJobObject` đặt `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` (driver chết thì handle job đóng và Windows dừng cả
  cây). Tiến trình con được tạo TREO (`CREATE_SUSPENDED`): nó chưa chạy lệnh nào, nên chưa thể tạo cháu, trước khi
  `AssignProcessToJobObject` gán nó vào job; xong mới chạy tiếp (`ResumeThread`). Mọi hậu duệ sau đó tự thuộc job (không
  đặt `JOB_OBJECT_LIMIT_BREAKAWAY_OK`, nên cháu xin `CREATE_BREAKAWAY_FROM_JOB` bị từ chối). KHÔNG dùng
  `CREATE_BREAKAWAY_FROM_JOB` cho tiến trình con: cờ đó chỉ để thoát job của chính driver (nếu có) và không đóng được
  cửa sổ "con chạy và tạo cháu trước khi vào job"; Windows 8 trở lên cho job lồng nhau nên gán vẫn được khi driver đã ở
  trong một job. Gán hay chạy tiếp lỗi ⇒ tiến trình (còn treo) bị dừng qua handle, job đóng, `TreeError`: không bao giờ
  chạy tiến trình con ngoài job. Dừng = `TerminateJobObject`; xác minh = `QueryInformationJobObject(
  JobObjectBasicAccountingInformation).ActiveProcesses == 0`, thăm dò tới hạn; đóng handle job sau cùng. `ResumeThread`
  cần luồng chính của tiến trình, mà `subprocess.Popen` đã đóng handle luồng: `JobApi.resume` tìm luồng bằng
  `CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD)` theo pid của gốc. Pid đó không thể bị dùng lại lúc này: `Popen` còn giữ
  handle của tiến trình (pid chỉ được giải phóng khi mọi handle đã đóng).
- **POSIX: nhóm tiến trình riêng** (`GroupBackend`, lớp mỏng `GroupApi`). Mỗi tiến trình con chạy trong phiên và nhóm
  riêng (`start_new_session=True`, pgid = pid của gốc); hậu duệ thừa hưởng nhóm, kể cả khi cha trung gian đã thoát.
  Dừng = `killpg(pgid, SIGKILL)`. BẤT BIẾN: chỉ gửi killpg khi gốc CHƯA được thu hồi (`Popen` chưa `wait()`): gốc còn
  (dù là zombie) thì nhóm còn, và POSIX không dùng lại pgid của một nhóm còn sống, nên killpg không thể trúng tiến trình
  khác. Vì thế `ProcessTree.communicate` chờ gốc thoát bằng `waitid(WNOWAIT)`, KHÔNG thu hồi; gốc chỉ được thu hồi trong
  `stop_and_verify`, SAU killpg. Gốc đã bị thu hồi từ trước ⇒ không gửi killpg (`TreeError`, chỉ còn xác minh). Xác minh
  = nhóm không còn tiến trình nào (`killpg(pgid, 0)` báo ESRCH; còn thì đếm thành viên không zombie của nhóm ở
  `ps -A -o pgid=,stat=`), thăm dò tới hạn. Kiểm bằng tín hiệu 0 không dừng gì nên an toàn cả khi gốc đã được thu hồi.
  GIỚI HẠN: hậu duệ tự ra phiên/nhóm riêng (`setsid`, `setpgid`) không còn thuộc nhóm; killpg không dừng được và phép
  đếm không thấy nó. Job Object trên Windows không có giới hạn này.

Giao diện duy nhất, dùng ở MỌI chỗ tạo tiến trình con của driver (đo, build, kiểm adapter, thước đo, chế độ giả):
`start(argv, **popen_kw)` → `ProcessTree`; `tree.communicate(timeout)`; `tree.stop_and_verify(timeout)` → danh sách mục
còn sót (rỗng = cả cây đã dừng VÀ đã xác minh). Lỗi của công cụ dừng chỉ được ghi kèm khi còn sót: không tin nó.
"""

import ctypes
import os
import signal
import subprocess
import sys
import threading
import time

WINDOWS = sys.platform == "win32"
# Khoảng thăm dò khi chờ cây trống.
POLL = 0.05
# Giây chờ tiến trình còn treo thoát sau khi bị dừng vì không vào được job.
ABORT_TIMEOUT = 30.0

CREATE_SUSPENDED = 0x00000004
JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE = 0x00002000
JOB_OBJECT_BASIC_ACCOUNTING_INFORMATION = 1  # JOBOBJECTINFOCLASS
JOB_OBJECT_EXTENDED_LIMIT_INFORMATION = 9
TH32CS_SNAPTHREAD = 0x00000004
THREAD_SUSPEND_RESUME = 0x0002

DWORD = ctypes.c_uint32


class JOBOBJECT_BASIC_LIMIT_INFORMATION(ctypes.Structure):
    _fields_ = [("PerProcessUserTimeLimit", ctypes.c_int64), ("PerJobUserTimeLimit", ctypes.c_int64),
                ("LimitFlags", DWORD), ("MinimumWorkingSetSize", ctypes.c_size_t),
                ("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", DWORD),
                ("Affinity", ctypes.c_size_t), ("PriorityClass", DWORD), ("SchedulingClass", DWORD)]


class IO_COUNTERS(ctypes.Structure):
    _fields_ = [(name, ctypes.c_uint64) for name in ("ReadOperationCount", "WriteOperationCount",
                                                     "OtherOperationCount", "ReadTransferCount",
                                                     "WriteTransferCount", "OtherTransferCount")]


class JOBOBJECT_EXTENDED_LIMIT_INFORMATION(ctypes.Structure):
    _fields_ = [("BasicLimitInformation", JOBOBJECT_BASIC_LIMIT_INFORMATION), ("IoInfo", IO_COUNTERS),
                ("ProcessMemoryLimit", ctypes.c_size_t), ("JobMemoryLimit", ctypes.c_size_t),
                ("PeakProcessMemoryUsed", ctypes.c_size_t), ("PeakJobMemoryUsed", ctypes.c_size_t)]


class JOBOBJECT_BASIC_ACCOUNTING_INFORMATION(ctypes.Structure):
    _fields_ = [("TotalUserTime", ctypes.c_int64), ("TotalKernelTime", ctypes.c_int64),
                ("ThisPeriodTotalUserTime", ctypes.c_int64), ("ThisPeriodTotalKernelTime", ctypes.c_int64),
                ("TotalPageFaultCount", DWORD), ("TotalProcesses", DWORD), ("ActiveProcesses", DWORD),
                ("TotalTerminatedProcesses", DWORD)]


class THREADENTRY32(ctypes.Structure):
    _fields_ = [("dwSize", DWORD), ("cntUsage", DWORD), ("th32ThreadID", DWORD), ("th32OwnerProcessID", DWORD),
                ("tpBasePri", ctypes.c_int32), ("tpDeltaPri", ctypes.c_int32), ("dwFlags", DWORD)]


class TreeError(OSError):
    """Không tạo hay không dừng được cây có bảo đảm (Job Object, nhóm tiến trình)."""


# --- Lớp mỏng của hệ điều hành ---------------------------------------------------------------------------------------


class JobApi:
    """Lớp mỏng ctypes trên kernel32 (chỉ Windows): mỗi phương thức là một lời gọi Win32 (`resume`: vài lời), lỗi ⇒
    `OSError` nêu hàm và mã Win32. Không có logic: thứ tự, bất biến và xác minh nằm ở `JobBackend`, test được với bản
    giả. CHƯA chạy trên Windows thật (tài liệu mục 7, bước 6)."""

    def __init__(self):
        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        handle, ok, ptr = ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p

        def fn(name, restype, *argtypes):
            f = getattr(k32, name)
            f.restype, f.argtypes = restype, list(argtypes)
            return f

        self._create = fn("CreateJobObjectW", handle, ptr, ctypes.c_wchar_p)
        self._set = fn("SetInformationJobObject", ok, handle, ctypes.c_int, ptr, DWORD)
        self._query = fn("QueryInformationJobObject", ok, handle, ctypes.c_int, ptr, DWORD, ctypes.POINTER(DWORD))
        self._assign = fn("AssignProcessToJobObject", ok, handle, handle)
        self._terminate = fn("TerminateJobObject", ok, handle, ctypes.c_uint)
        self._close = fn("CloseHandle", ok, handle)
        self._snapshot = fn("CreateToolhelp32Snapshot", handle, DWORD, DWORD)
        self._first = fn("Thread32First", ok, handle, ctypes.POINTER(THREADENTRY32))
        self._next = fn("Thread32Next", ok, handle, ctypes.POINTER(THREADENTRY32))
        self._open_thread = fn("OpenThread", handle, DWORD, ok, DWORD)
        self._resume = fn("ResumeThread", DWORD, handle)

    @staticmethod
    def _error(what):
        code = ctypes.get_last_error()
        return OSError(code, f"{what} lỗi: {ctypes.FormatError(code).strip()} (Win32 {code})")

    def create(self):
        job = self._create(None, None)
        if not job:
            raise self._error("CreateJobObjectW")
        return job

    def set_limit_flags(self, job, flags):
        info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION()
        info.BasicLimitInformation.LimitFlags = flags
        if not self._set(job, JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, ctypes.byref(info), ctypes.sizeof(info)):
            raise self._error("SetInformationJobObject")

    def assign(self, job, process_handle):
        if not self._assign(job, process_handle):
            raise self._error("AssignProcessToJobObject")

    def resume(self, pid):
        """Chạy tiếp mọi luồng của tiến trình treo `pid` (tiến trình mới tạo treo chỉ có luồng chính). Người gọi giữ
        handle của tiến trình nên `pid` chưa thể bị dùng lại."""
        snap = self._snapshot(TH32CS_SNAPTHREAD, 0)
        if not snap or snap == ctypes.c_void_p(-1).value:
            raise self._error("CreateToolhelp32Snapshot")
        try:
            entry = THREADENTRY32()
            entry.dwSize = ctypes.sizeof(THREADENTRY32)
            resumed = 0
            more = self._first(snap, ctypes.byref(entry))
            while more:
                if entry.th32OwnerProcessID == pid:
                    thread = self._open_thread(THREAD_SUSPEND_RESUME, False, entry.th32ThreadID)
                    if not thread:
                        raise self._error("OpenThread")
                    try:
                        if self._resume(thread) == 0xFFFFFFFF:
                            raise self._error("ResumeThread")
                    finally:
                        self._close(thread)
                    resumed += 1
                more = self._next(snap, ctypes.byref(entry))
            if not resumed:
                raise OSError(0, "ResumeThread: không thấy luồng nào của tiến trình con")
        finally:
            self._close(snap)

    def terminate(self, job, code):
        if not self._terminate(job, code):
            raise self._error("TerminateJobObject")

    def active_processes(self, job):
        info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION()
        if not self._query(job, JOB_OBJECT_BASIC_ACCOUNTING_INFORMATION, ctypes.byref(info), ctypes.sizeof(info),
                           None):
            raise self._error("QueryInformationJobObject")
        return int(info.ActiveProcesses)

    def close(self, job):
        if not self._close(job):
            raise self._error("CloseHandle")


def count_group(text, pgid):
    """Số tiến trình KHÔNG zombie của nhóm `pgid` trong đầu ra `ps -A -o pgid=,stat=`; dòng sai dạng ⇒ None."""
    n = 0
    for line in text.splitlines():
        parts = line.split()
        if not parts:
            continue
        if len(parts) != 2 or not parts[0].isdigit():
            return None
        n += int(parts[0]) == pgid and not parts[1].startswith("Z")
    return n


class GroupApi:
    """Lớp mỏng POSIX: SIGKILL cả nhóm, đếm thành viên còn sống của nhóm."""

    def kill(self, pgid):
        os.killpg(pgid, signal.SIGKILL)

    def group_size(self, pgid):
        """Số tiến trình còn sống (không zombie) của nhóm `pgid`; None nếu không đọc được."""
        try:
            os.killpg(pgid, 0)
        except ProcessLookupError:
            return 0
        except PermissionError:
            pass
        try:
            p = subprocess.run(["ps", "-A", "-o", "pgid=,stat="], capture_output=True, timeout=30)
        except (OSError, subprocess.SubprocessError):
            return None
        if p.returncode != 0:
            return None
        return count_group(p.stdout.decode("utf-8", errors="replace"), pgid)


# --- Logic của hai cơ chế (test được với lớp mỏng giả) ---------------------------------------------------------------


class JobBackend:
    """Windows: cây = một Job Object (docstring của mô-đun)."""

    def __init__(self, api=None):
        self.api = api if api is not None else JobApi()
        self.job = None

    def prepare(self):
        """Tạo job có KILL_ON_JOB_CLOSE, TRƯỚC khi tạo tiến trình con."""
        try:
            job = self.api.create()
        except OSError as e:
            raise TreeError(f"không tạo được Job Object: {e}") from e
        try:
            self.api.set_limit_flags(job, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)
        except OSError as e:
            self.api.close(job)
            raise TreeError(f"không đặt được JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: {e}; không tạo tiến trình con") from e
        self.job = job

    def popen_kw(self, kw):
        return {**kw, "creationflags": kw.get("creationflags", 0) | CREATE_SUSPENDED}

    def attach(self, proc):
        """Gán tiến trình còn treo vào job rồi cho chạy tiếp; lỗi ⇒ `_refuse`."""
        try:
            self.api.assign(self.job, int(proc._handle))  # noqa: SLF001 - handle của Popen trên Windows
        except BaseException as e:
            self._refuse(proc, e, "không gán được tiến trình con vào Job Object")
        try:
            self.api.resume(proc.pid)
        except BaseException as e:
            self._refuse(proc, e, "không chạy tiếp được tiến trình con đã treo")

    def _refuse(self, proc, error, what):
        """Tiến trình con chưa chạy ngoài job: dừng cả job và tiến trình (qua handle), chờ nó, đóng job, rồi ném
        `TreeError` (hay lỗi gốc nếu không phải lỗi hệ điều hành, vd. Ctrl+C)."""
        for step in (lambda: self.api.terminate(self.job, 1), proc.kill, lambda: proc.wait(timeout=ABORT_TIMEOUT),
                     self.close):
            try:
                step()
            except Exception:  # noqa: BLE001 - dọn hết sức, lỗi gốc mới là điều cần báo
                pass
        if isinstance(error, OSError):
            raise TreeError(f"{what}: {error}; tiến trình con đã bị dừng khi còn treo, không chạy ngoài Job Object") \
                from error
        raise error

    def wait_exit(self, proc):
        proc.wait()

    def kill(self, proc):
        self.api.terminate(self.job, 1)

    def count(self):
        return self.api.active_processes(self.job)

    def close(self):
        if self.job is not None:
            job, self.job = self.job, None
            self.api.close(job)

    def what(self):
        return "Job Object, ActiveProcesses"


class GroupBackend:
    """POSIX: cây = nhóm tiến trình riêng của gốc (docstring của mô-đun)."""

    def __init__(self, api=None):
        self.api = api if api is not None else GroupApi()
        self.pgid = None

    def prepare(self):
        pass

    def popen_kw(self, kw):
        return {**kw, "start_new_session": True}

    def attach(self, proc):
        self.pgid = proc.pid

    def wait_exit(self, proc):
        """Chờ gốc thoát mà KHÔNG thu hồi nó (bất biến của killpg)."""
        os.waitid(os.P_PID, proc.pid, os.WEXITED | os.WNOWAIT)

    def kill(self, proc):
        if proc.returncode is not None:
            raise TreeError(f"gốc pid {proc.pid} đã được thu hồi trước khi dừng cây: không gửi killpg (nhóm {self.pgid} "
                            "có thể đã bị dùng lại)")
        self.api.kill(self.pgid)

    def count(self):
        return self.api.group_size(self.pgid)

    def close(self):
        pass

    def what(self):
        return f"nhóm tiến trình {self.pgid}"


def default_backend():
    """Cơ chế của hệ điều hành này: Windows Job Object, POSIX nhóm tiến trình."""
    return JobBackend() if WINDOWS else GroupBackend()


class ProcessTree:
    """Một tiến trình con và MỌI hậu duệ của nó, do hệ điều hành giữ (`backend`). Ống ra được đọc ở luồng riêng từ lúc
    tạo; luồng chờ gốc thoát dùng `backend.wait_exit` (POSIX: không thu hồi)."""

    def __init__(self, argv, backend, **kw):
        self.backend = backend
        backend.prepare()
        try:
            self.proc = subprocess.Popen(argv, **backend.popen_kw(kw))
        except BaseException:
            backend.close()
            raise
        backend.attach(self.proc)
        self.pid = self.proc.pid
        self._result = None
        self._out = {}
        self._threads = []
        for name in ("stdout", "stderr"):
            stream = getattr(self.proc, name)
            if stream is not None:
                self._thread(self._drain, name, stream)
        self._thread(self._wait_exit)

    def _thread(self, target, *args):
        t = threading.Thread(target=target, args=args, daemon=True)
        t.start()
        self._threads.append(t)

    def _drain(self, name, stream):
        try:
            self._out[name] = stream.read()
        except (OSError, ValueError):
            self._out[name] = b""
        finally:
            try:
                stream.close()
            except OSError:
                pass

    def _wait_exit(self):
        try:
            self.backend.wait_exit(self.proc)
        except OSError:
            pass

    def communicate(self, timeout=None):
        """`(stdout, stderr)` (None nếu không phải ống) khi ống đã hết VÀ gốc đã thoát; gọi lại sau quá hạn không mất
        đầu ra. Quá `timeout` giây ⇒ `subprocess.TimeoutExpired`. POSIX: gốc vẫn chưa được thu hồi."""
        deadline = None if timeout is None else time.monotonic() + timeout
        for t in self._threads:
            t.join(None if deadline is None else max(0.0, deadline - time.monotonic()))
            if t.is_alive():
                raise subprocess.TimeoutExpired(self.proc.args, timeout)
        return self._out.get("stdout"), self._out.get("stderr")

    def _count(self, deadline):
        """Số tiến trình còn lại của cây, thăm dò tới `deadline`: 0 ngay khi cây trống; None nếu lần đọc cuối lỗi."""
        while True:
            try:
                n = self.backend.count()
            except OSError:
                n = None
            if n == 0 or time.monotonic() >= deadline:
                return n
            time.sleep(POLL)

    def stop_and_verify(self, timeout):
        """Dừng cả cây (`backend.kill`), thu hồi gốc, rồi xác minh cây TRỐNG theo cơ chế của hệ điều hành
        (`backend.count`), cùng một hạn `timeout` giây; đóng job sau cùng. Trả danh sách mục còn sót (rỗng = đã dừng và
        đã xác minh); lỗi của công cụ dừng chỉ kèm theo khi còn sót. Gọi lại trả đúng kết quả lần đầu."""
        if self._result is not None:
            return list(self._result)
        tool = []
        try:
            self.backend.kill(self.proc)
        except OSError as e:
            tool.append(f"dừng cây: {e}")
        deadline = time.monotonic() + timeout
        left = []
        try:
            self.proc.wait(timeout=max(0.0, deadline - time.monotonic()))
        except subprocess.TimeoutExpired:
            left.append(f"pid {self.pid} (gốc): chưa thoát {timeout:g} s sau khi dừng cây")
        count = self._count(deadline)
        if count is None:
            left.append(f"cây của pid {self.pid} ({self.backend.what()}): không đếm được tiến trình còn lại, không "
                        "xác minh được cây đã dừng")
        elif count:
            left.append(f"cây của pid {self.pid} ({self.backend.what()}): còn {count} tiến trình sau khi dừng cây")
        try:
            self.backend.close()
        except OSError as e:
            tool.append(f"đóng: {e}")
        if left and tool:
            left = [f"{item} (công cụ dừng: {'; '.join(tool)})" for item in left]
        self._result = left
        return list(left)


def start(argv, backend=None, **kw):
    """Tạo tiến trình con `argv` (đối số của `subprocess.Popen` trong `kw`) thành một `ProcessTree` của `backend`
    (mặc định `default_backend()`). Không tạo được cây có bảo đảm ⇒ `TreeError`, tiến trình không chạy."""
    return ProcessTree(argv, backend if backend is not None else default_backend(), **kw)
