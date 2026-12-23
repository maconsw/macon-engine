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
  trong một job. Gán lỗi ⇒ không chạy tiếp; gán hay chạy tiếp lỗi ⇒ hoàn tác (dưới): không bao giờ chạy tiến trình con
  ngoài job. Dừng = `TerminateJobObject`; xác minh = `QueryInformationJobObject(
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

Giao diện duy nhất của mọi tiến trình con chạy lâu của driver (đo, build, kiểm adapter, thước đo, chế độ giả; lệnh phụ
ngắn như `git`, `ps` dùng `subprocess.run` có hạn, xem `run.spawn`):
`start(argv, **popen_kw)` → `ProcessTree`; `tree.communicate(timeout)`; `tree.stop_and_verify(timeout)` → danh sách mục
còn sót (rỗng = cả cây đã dừng VÀ đã xác minh). Lỗi của công cụ dừng chỉ được ghi kèm khi còn sót: không tin nó.

An toàn lỗi của khởi tạo (mục 1, 2 của Codex pathb9rtx-r7; bảng trạng thái ở tài liệu mục 3.3): mọi bước từ `Popen`
(tạo, gán vào cây, chạy tiếp, tạo từng luồng đọc ống và luồng chờ gốc) nằm trong MỘT khối bảo vệ; lỗi ở bất kỳ bước nào
⇒ `_undo_all`: dừng cây và gốc qua handle, thu hồi, xác minh cây trống bằng cùng thước của `stop_and_verify`, đóng ống
và handle, rồi ném `TreeError` kèm kết quả hoàn tác ("hoàn tác xong" chỉ khi đã xác minh; "hoàn tác KHÔNG xong" kèm từng
mục còn sót) và mọi lỗi dọn. Không đường dọn nào nuốt lỗi rồi tuyên bố "đã dừng".

Không nuốt lỗi của luồng phụ (mục 1 của Codex pathb9rtx-r8): lỗi đọc ống hay chờ gốc được ghi (`ProcessTree._fail`),
không thay bằng đầu ra giả; `communicate` ném `TreeError` gom MỌI lỗi đó (`errors`). Quy tắc nguồn tự động
(`test_proctree.SwallowRuleTest`, AST): mọi khối `except` của mô-đun này phải ném hoặc ghi lỗi vào nơi được tổng hợp.
Một hạn (mục 2): `stop_and_verify(t)` tính hạn trước khi dừng; phép đếm nhận thời gian còn lại. Đóng lại handle (mục 3):
đóng lỗi thì lần gọi sau của `stop_and_verify` thử đóng lại.
"""

import ctypes
import os
import signal
import subprocess
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sysquery as Q  # noqa: E402

WINDOWS = sys.platform == "win32"
# Khoảng thăm dò khi chờ cây trống.
POLL = 0.05
# Giây chờ tiến trình còn treo thoát sau khi bị dừng vì không vào được job.
ABORT_TIMEOUT = 30.0
# Hạn tối đa của một lần `ps` đếm nhóm; mỗi lần nhận min(thời gian còn lại của hạn dừng, hạn này).
PS_TIMEOUT = 30.0
# Việc của luồng chờ gốc thoát (nhãn lỗi của `ProcessTree._fail`).
WAIT_EXIT = "chờ gốc thoát"

CREATE_SUSPENDED = 0x00000004
JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE = 0x00002000
JOB_OBJECT_BASIC_ACCOUNTING_INFORMATION = 1  # JOBOBJECTINFOCLASS
JOB_OBJECT_EXTENDED_LIMIT_INFORMATION = 9
TH32CS_SNAPTHREAD = 0x00000004
THREAD_SUSPEND_RESUME = 0x0002
ERROR_NO_MORE_FILES = 18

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
    """Không tạo hay không dừng được cây có bảo đảm (Job Object, nhóm tiến trình), hay luồng phụ của cây lỗi. Lỗi của
    khởi tạo (`_undo_all`) mang kết quả hoàn tác: `left` (mục chưa xác minh được, rỗng = hoàn tác xong), `cleanup` (lỗi
    dọn), `tree`. Lỗi của `communicate` (luồng phụ) và của `JobApi.resume` (chạy tiếp, đóng handle) mang `errors`: MỌI
    lỗi, `[(việc, ngoại lệ)]` (nguyên nhân = lỗi đầu)."""

    left = ()
    cleanup = ()
    errors = ()
    tree = None


def attempt(tool, label, fn, *args):
    """Một bước dọn: lỗi được GOM vào `tool` (không nuốt); bước sau vẫn chạy."""
    try:
        fn(*args)
    except Exception as e:  # noqa: BLE001 - gom lại; người gọi báo, không bao giờ coi là đã dừng
        tool.append(f"{label}: {type(e).__name__}: {e}")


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
        handle của tiến trình nên `pid` chưa thể bị dùng lại. Mọi handle được đóng qua `close` (có kiểm); lỗi được gom:
        bất kỳ lỗi nào, kể cả chỉ lỗi đóng ⇒ `TreeError` nêu MỌI lỗi (`errors`; mục 1 của Codex pathb9rtx-r9)."""
        snap = self._snapshot(TH32CS_SNAPTHREAD, 0)
        if not snap or snap == ctypes.c_void_p(-1).value:
            raise self._error("CreateToolhelp32Snapshot")
        cleanup = []
        try:
            self._resume_threads(snap, pid, cleanup)
        except Exception as e:  # noqa: BLE001 - gom lại, ném ở dưới cùng với các lỗi đóng
            cleanup.append(("chạy tiếp tiến trình con", e))
        finally:
            self._close_into(cleanup, "đóng handle snapshot", snap)
        if cleanup:
            failure = TreeError("; ".join(f"{label}: {e}" for label, e in cleanup))
            failure.errors = cleanup
            raise failure from cleanup[0][1]

    def _more(self, what, ok):
        """Kết quả của `Thread32First`/`Thread32Next` (`what`): có mục ⇒ True; hết danh sách (mã lỗi cuối là
        ERROR_NO_MORE_FILES) ⇒ False; mã khác ⇒ ném lỗi (mục 2 của Codex pathb9rtx-r10: 0 không luôn là hết danh sách).
        Gọi NGAY sau hàm Win32, trước mọi lời gọi khác có thể đổi mã lỗi cuối."""
        if ok:
            return True
        if ctypes.get_last_error() == ERROR_NO_MORE_FILES:
            return False
        raise self._error(what)

    def _resume_threads(self, snap, pid, cleanup):
        """Thân của `resume`: lỗi đóng handle luồng được gom vào `cleanup`, lỗi khác (kể cả lỗi duyệt snapshot sau khi đã
        chạy tiếp một luồng) được ném."""
        entry = THREADENTRY32()
        entry.dwSize = ctypes.sizeof(THREADENTRY32)
        resumed = 0
        more = self._more("Thread32First", self._first(snap, ctypes.byref(entry)))
        while more:
            if entry.th32OwnerProcessID == pid:
                thread = self._open_thread(THREAD_SUSPEND_RESUME, False, entry.th32ThreadID)
                if not thread:
                    raise self._error("OpenThread")
                try:
                    if self._resume(thread) == 0xFFFFFFFF:
                        raise self._error("ResumeThread")
                finally:
                    self._close_into(cleanup, "đóng handle luồng", thread)
                resumed += 1
            more = self._more("Thread32Next", self._next(snap, ctypes.byref(entry)))
        if not resumed:
            raise OSError(0, "ResumeThread: không thấy luồng nào của tiến trình con")

    def _close_into(self, cleanup, label, handle):
        """Đóng `handle` bằng `close`; lỗi được gom vào `cleanup` là `(việc, ngoại lệ)`."""
        try:
            self.close(handle)
        except OSError as e:
            cleanup.append((label, e))

    def terminate(self, job, code):
        if not self._terminate(job, code):
            raise self._error("TerminateJobObject")

    def active_processes(self, job):
        info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION()
        if not self._query(job, JOB_OBJECT_BASIC_ACCOUNTING_INFORMATION, ctypes.byref(info), ctypes.sizeof(info),
                           None):
            raise self._error("QueryInformationJobObject")
        return int(info.ActiveProcesses)

    def close(self, handle):
        """Đường DUY NHẤT đóng một handle (job, luồng, snapshot): `CloseHandle` có kiểm giá trị trả về."""
        if not self._close(handle):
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

    def group_size(self, pgid, timeout):
        """Số tiến trình còn sống (không zombie) của nhóm `pgid`. `timeout`: thời gian còn lại của hạn dừng; `ps` nhận
        `min(timeout, PS_TIMEOUT)` (mục 2 của Codex pathb9rtx-r8). Truy vấn lỗi (`sysquery.ask`: mã khác 0, stderr,
        stdout rỗng hay cụt, quá hạn), dòng sai dạng, hay bảng không có nhóm của chính driver ⇒ `TreeError`: không bao
        giờ thành 0 tiến trình."""
        try:
            os.killpg(pgid, 0)
        except ProcessLookupError:
            return 0
        except PermissionError:
            pass
        try:
            text = Q.ask(["ps", "-A", "-o", "pgid=,stat="], timeout=min(timeout, PS_TIMEOUT))
        except Q.QueryError as e:
            raise TreeError(f"đếm nhóm {pgid} bằng ps lỗi: {e}") from e
        if not count_group(text, os.getpgrp()):
            raise TreeError(f"đếm nhóm {pgid} bằng ps lỗi: bảng sai dạng hay thiếu nhóm của driver {os.getpgrp()}")
        return count_group(text, pgid)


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
        except Exception as e:
            raise TreeError(f"không tạo được Job Object: {e}") from e
        self.job = job
        try:
            self.api.set_limit_flags(job, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)
        except Exception as e:
            cleanup = []
            attempt(cleanup, "đóng handle job cũng lỗi", self.close)
            closed = f"{cleanup[0]}: handle vẫn được giữ" if cleanup else "handle job đã đóng"
            raise TreeError(f"không đặt được JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: {e}; {closed}; không tạo tiến trình "
                            "con") from e

    def popen_kw(self, kw):
        return {**kw, "creationflags": kw.get("creationflags", 0) | CREATE_SUSPENDED}

    def attach(self, proc):
        """Gán tiến trình còn treo vào job rồi cho chạy tiếp. Gán lỗi ⇒ KHÔNG chạy tiếp; lỗi được ném ra và
        `ProcessTree._undo_all` hoàn tác (dừng job VÀ tiến trình treo qua handle, chờ, xác minh, đóng job)."""
        self.api.assign(self.job, int(proc._handle))  # noqa: SLF001 - handle của Popen trên Windows
        self.api.resume(proc.pid)

    def wait_exit(self, proc):
        proc.wait()

    def kill(self, proc):
        self.api.terminate(self.job, 1)

    def count(self, timeout):
        return self.api.active_processes(self.job)

    def close(self):
        """Đóng handle job. Handle chỉ được bỏ (`job = None`) SAU khi `CloseHandle` thành công; lỗi ⇒ ném ra, handle vẫn
        được giữ để đóng lại (mục 3 của Codex pathb9rtx-r7)."""
        if self.job is not None:
            self.api.close(self.job)
            self.job = None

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
        if self.pgid is None:  # Ctrl+C giữa `Popen` và `attach`: nhóm đã có từ lúc tạo tiến trình
            self.attach(proc)
        if proc.returncode is not None:
            raise TreeError(f"gốc pid {proc.pid} đã được thu hồi trước khi dừng cây: không gửi killpg (nhóm {self.pgid} "
                            "có thể đã bị dùng lại)")
        self.api.kill(self.pgid)

    def count(self, timeout):
        return self.api.group_size(self.pgid, timeout)

    def close(self):
        pass

    def what(self):
        return f"nhóm tiến trình {self.pgid}"


def default_backend():
    """Cơ chế của hệ điều hành này: Windows Job Object, POSIX nhóm tiến trình."""
    return JobBackend() if WINDOWS else GroupBackend()


class ProcessTree:
    """Một tiến trình con và các hậu duệ của nó mà hệ điều hành giữ được (`backend`). Phạm vi bảo đảm: Windows: mọi tiến
    trình trong job (hậu duệ không tự ra khỏi job được); POSIX: các tiến trình CÒN thuộc nhóm của gốc; hậu duệ tự ra
    phiên hay nhóm riêng (`setsid`, `setpgid`) nằm ngoài: không bị dừng, không bị đếm, không bị báo.

    Ống ra được đọc ở luồng riêng từ lúc tạo; luồng chờ gốc thoát dùng `backend.wait_exit` (POSIX: không thu hồi). Lỗi
    của luồng phụ được ghi (`_fail`) và `communicate` ném lại (mục 1 của Codex pathb9rtx-r8): không lỗi nào thành kết
    quả bình thường."""

    def __init__(self, argv, backend, trees=None, **kw):
        self.backend = backend
        self.proc = self.pid = self._result = self._stopped = self._tool = None
        self._unclosed = self._ready = False
        self._out, self._threads, self._handed, self._errors = {}, [], set(), []
        # Đăng ký TRƯỚC khi có tiến trình con (mục 3 của Codex pathb9rtx-r9): không có khoảng nào giữa lúc cây được tạo và
        # lúc người gọi nhận được nó mà Ctrl+C làm mất dấu cây.
        if trees is not None:
            trees.append(self)
        backend.prepare()
        # Khối bảo vệ DUY NHẤT (mục 1 của Codex pathb9rtx-r7): từ `Popen`, MỌI bước (tạo tiến trình, gán vào cây, tạo
        # luồng đọc ống và luồng chờ gốc) lỗi ⇒ `_undo_all` (dừng, xác minh, đóng) rồi ném lỗi KÈM kết quả hoàn tác.
        # Không bước nào sau `Popen` nằm ngoài khối: constructor không thoát khi tiến trình con còn sống mà không báo.
        try:
            self.proc = subprocess.Popen(argv, **backend.popen_kw(kw))
            self.pid = self.proc.pid
            backend.attach(self.proc)
            self._start_threads()
        except BaseException as error:
            failure = self._undo_all(error)
            if failure is error:
                raise
            raise failure from error
        self._ready = True

    def _start_threads(self):
        for name in ("stdout", "stderr"):
            stream = getattr(self.proc, name)
            if stream is not None:
                self._thread(f"đọc ống {name}", self._drain, name, stream)
                self._handed.add(name)
        self._thread(WAIT_EXIT, self._wait_exit)

    def _undo_all(self, error):
        """Hoàn tác khi `__init__` lỗi ở bất kỳ bước nào từ `Popen`: dừng cây VÀ gốc qua handle (gốc có thể còn treo
        ngoài job), thu hồi gốc, xác minh cây trống (cùng thước của `stop_and_verify`, hạn `ABORT_TIMEOUT`), đóng ống
        chưa giao cho luồng đọc, đóng handle. Trả lỗi để ném: `TreeError` nêu lỗi gốc, kết quả hoàn tác ("hoàn tác xong"
        chỉ khi ĐÃ XÁC MINH; còn lại "hoàn tác KHÔNG xong" kèm từng mục) và MỌI lỗi dọn. Chỉ trả nguyên lỗi gốc khi hoàn
        tác xong không lỗi dọn nào VÀ chưa có tiến trình (`Popen` lỗi) hay lỗi gốc không phải `Exception` (Ctrl+C)."""
        left, tool = self._halt(ABORT_TIMEOUT, undo=True)
        self._stopped, self._tool = list(left), tool
        self._close(left)
        self._result = left
        if not left and not tool and (self.proc is None or not isinstance(error, Exception)):
            return error
        if left:
            state = "hoàn tác KHÔNG xong: " + "; ".join(left)
        elif self.proc is None:
            state = "hoàn tác xong: chưa có tiến trình con, handle đã đóng"
        else:
            state = "hoàn tác xong: cây đã dừng và đã xác minh trống, handle đã đóng"
        where = "tạo tiến trình con" if self.proc is None else f"khởi tạo cây của pid {self.pid}"
        cleanup = f"; lỗi dọn: {'; '.join(tool)}" if tool else ""
        failure = TreeError(f"{where} lỗi ({type(error).__name__}: {error}); {state}{cleanup}")
        failure.left, failure.cleanup, failure.tree = left, tool, self
        return failure

    def _thread(self, name, target, *args):
        t = threading.Thread(target=target, args=args, name=name, daemon=True)
        t.start()
        self._threads.append(t)

    def _fail(self, label, error):
        """Ghi lỗi của một luồng phụ; `communicate` ném lại (`_raise_thread_errors`)."""
        self._errors.append((label, error))

    def _drain(self, name, stream):
        """Đọc hết ống `name`. Lỗi đọc ⇒ ghi lỗi, KHÔNG gán đầu ra giả; ống luôn được đóng (lỗi đóng cũng được ghi)."""
        try:
            data = stream.read()
        except BaseException as e:  # noqa: BLE001 - mọi lỗi của luồng phụ về `communicate`
            self._fail(f"đọc ống {name}", e)
        else:
            self._out[name] = data
        finally:
            try:
                stream.close()
            except BaseException as e:  # noqa: BLE001 - như trên
                self._fail(f"đóng ống {name}", e)

    def _wait_exit(self):
        try:
            self.backend.wait_exit(self.proc)
        except BaseException as e:  # noqa: BLE001 - như trên
            self._fail(WAIT_EXIT, e)

    def _raise_thread_errors(self):
        """Ném `TreeError` gom MỌI lỗi của luồng phụ (nguyên nhân = lỗi đầu). Lỗi chờ gốc chỉ bị bỏ khi gốc ĐÃ được xác
        nhận thoát bằng đường khác (`stop_and_verify` đã thu hồi nó: `returncode` có giá trị)."""
        errors = [(label, e) for label, e in self._errors if label != WAIT_EXIT or self.proc.returncode is None]
        if not errors:
            return
        text = "; ".join(f"{label}: {type(e).__name__}: {e}" for label, e in errors)
        failure = TreeError(f"cây của pid {self.pid}: luồng phụ lỗi, đầu ra hay trạng thái thoát không tin được: {text}")
        failure.errors, failure.tree = list(errors), self
        raise failure from errors[0][1]

    def communicate(self, timeout=None):
        """`(stdout, stderr)` (None nếu không phải ống) khi ống đã hết VÀ gốc đã thoát; gọi lại sau quá hạn không mất
        đầu ra. Luồng phụ lỗi (đọc ống, chờ gốc) ⇒ `TreeError` gom mọi lỗi (`errors`), cả khi quá hạn: không bao giờ
        trả đầu ra thiếu như bình thường. Quá `timeout` giây ⇒ `subprocess.TimeoutExpired`. POSIX: gốc vẫn chưa được
        thu hồi."""
        deadline = None if timeout is None else time.monotonic() + timeout
        for t in self._threads:
            t.join(None if deadline is None else max(0.0, deadline - time.monotonic()))
            if t.is_alive():
                self._raise_thread_errors()
                raise subprocess.TimeoutExpired(self.proc.args, timeout)
        self._raise_thread_errors()
        return self._out.get("stdout"), self._out.get("stderr")

    def _count(self, deadline, tool):
        """Số tiến trình còn lại của cây, thăm dò tới `deadline`; mỗi lần đếm nhận thời gian CÒN LẠI (mục 2 của Codex
        pathb9rtx-r8). 0 ngay khi cây trống; tới hạn ⇒ số của lần đếm được gần nhất (lần cuối có thể hết giờ), None nếu
        chưa lần nào đếm được. Lỗi của mỗi lần đọc được gom vào `tool`."""
        last = None
        while True:
            try:
                n = self.backend.count(max(0.0, deadline - time.monotonic()))
            except Exception as e:  # noqa: BLE001 - không đếm được = không xác minh được; lỗi được gom
                n = None
                error = f"đếm tiến trình còn lại: {type(e).__name__}: {e}"
                if error not in tool:
                    tool.append(error)
            if n is not None:
                last = n
            remaining = deadline - time.monotonic()
            if n == 0 or remaining <= 0:
                return last
            time.sleep(min(POLL, remaining))

    def _halt(self, timeout, undo):
        """Dừng cây (`backend.kill`; hoàn tác: thêm dừng gốc qua handle), xác minh cây TRỐNG theo cơ chế của hệ điều
        hành (`backend.count`), rồi thu hồi gốc, cùng MỘT hạn `timeout` giây tính từ trước khi dừng (mục 2 của Codex
        pathb9rtx-r8: phép đếm nhận thời gian còn lại; đếm trước nên chờ gốc không ăn hết hạn của phép đếm; cây trống thì
        gốc đã thoát, chờ trả ngay); hoàn tác: đóng ống chưa giao cho luồng đọc. Cây đã xác minh trống thì các luồng phụ
        phải kết thúc trong phần còn lại của hạn (còn chạy ⇒ mục còn sót: ống bị một tiến trình NGOÀI cây giữ); cây chưa
        trống thì chúng còn chạy là đương nhiên và cây đã được báo. Handle được đóng sau đó (`_close`).
        Không nuốt lỗi: lỗi của từng bước dừng, đếm, đóng ống vào `tool`; mỗi điều CHƯA XÁC MINH được (gốc chưa thoát hay
        không chờ được, cây còn hay không đếm được) là một mục của `left`. Trả `(left, tool)`."""
        left, tool = [], []
        if self.proc is not None:
            deadline = time.monotonic() + timeout
            attempt(tool, "dừng cây", self.backend.kill, self.proc)
            if undo:
                attempt(tool, f"dừng gốc pid {self.pid} qua handle", self.proc.kill)
            count = self._count(deadline, tool)
            try:
                self.proc.wait(timeout=max(0.0, deadline - time.monotonic()))
            except subprocess.TimeoutExpired:
                left.append(f"pid {self.pid} (gốc): chưa thoát {timeout:g} s sau khi dừng cây")
            except Exception as e:  # noqa: BLE001 - không chờ được = không xác minh được, phải báo
                left.append(f"pid {self.pid} (gốc): không chờ được ({type(e).__name__}: {e}), không xác minh được gốc "
                            "đã thoát")
            if count is None:
                left.append(f"cây của pid {self.pid} ({self.backend.what()}): không đếm được tiến trình còn lại, "
                            "không xác minh được cây đã dừng")
            elif count:
                left.append(f"cây của pid {self.pid} ({self.backend.what()}): còn {count} tiến trình sau khi dừng cây")
            if undo:
                for name in ("stdin", "stdout", "stderr"):
                    stream = getattr(self.proc, name, None)
                    if stream is not None and name not in self._handed:
                        attempt(tool, f"đóng {name}", stream.close)
            if not left:
                for t in self._threads:
                    t.join(max(0.0, deadline - time.monotonic()))
                    if t.is_alive():
                        left.append(f"cây của pid {self.pid}: luồng {t.name} chưa kết thúc sau khi cả cây đã dừng (ống ra "
                                    "vẫn mở: một tiến trình ngoài cây giữ nó?)")
        return left, tool

    def _close(self, left):
        """Đóng handle (`backend.close`). Lỗi ⇒ một mục của `left` (LUÔN báo, kể cả khi cây đã trống: mục 3 của Codex
        pathb9rtx-r7), handle vẫn được giữ và `_unclosed` để lần gọi sau của `stop_and_verify` đóng lại (mục 3 của Codex
        pathb9rtx-r8)."""
        try:
            self.backend.close()
        except Exception as e:  # noqa: BLE001 - như trên
            self._unclosed = True
            left.append(f"đóng handle ({self.backend.what()}) lỗi ({type(e).__name__}: {e}): handle vẫn được giữ")
        else:
            self._unclosed = False

    def stop_and_verify(self, timeout):
        """Dừng cả cây (`backend.kill`), xác minh cây TRỐNG theo cơ chế của hệ điều hành (`backend.count`), rồi thu hồi
        gốc, cùng một hạn `timeout` giây (`_halt`); đóng handle sau cùng (`_close`). Trả danh sách mục còn
        sót (rỗng = đã dừng, đã xác minh VÀ đã đóng handle); lỗi của công cụ dừng/đếm chỉ kèm theo khi còn sót (cây trống
        đã xác minh thì không tin mã của công cụ), lỗi đóng handle luôn là một mục. Gọi lại: handle đã đóng ⇒ đúng kết
        quả lần trước, không làm gì; handle còn giữ vì đóng lỗi ⇒ CHỈ thử đóng lại (không dừng lại cây) và trả kết quả
        cập nhật (mục 3 của Codex pathb9rtx-r8). Lần gọi trước bị Ctrl+C cắt ngang ⇒ làm lại bước chưa xong; cây chưa
        khởi tạo xong (hoàn tác bị cắt ngang) ⇒ dừng cả gốc qua handle, vì gốc có thể còn treo ngoài job (mục 1 của Codex
        pathb9rtx-r10)."""
        if self._result is not None and not self._unclosed:
            return list(self._result)
        if self._stopped is None:
            self._stopped, self._tool = self._halt(timeout, undo=not self._ready)
        left = list(self._stopped)
        self._close(left)
        if left and self._tool:
            left = [f"{item} (công cụ dừng: {'; '.join(self._tool)})" for item in left]
        self._result = left
        return list(left)


def start(argv, backend=None, trees=None, **kw):
    """Tạo tiến trình con `argv` (đối số của `subprocess.Popen` trong `kw`) thành một `ProcessTree` của `backend`
    (mặc định `default_backend()`). Không tạo được cây có bảo đảm ⇒ `TreeError`, tiến trình không chạy.
    `trees`: danh sách của người gọi, cây tự ghi mình vào đó trước khi tạo tiến trình con; `stop_and_verify` gọi được ở
    mọi trạng thái (chưa có tiến trình, đã hoàn tác)."""
    return ProcessTree(argv, backend if backend is not None else default_backend(), trees, **kw)
