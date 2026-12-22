"""Driver đo GPU thật của WP-PATH b9 trên Windows (issue #177; tài liệu `changes/WP-PATH-perf-rtx.md`).

Chạy MỘT lượt đo trong khoá `gpu.lock` mà PM đã giữ bằng `pm/tools/gpu-run.sh`; driver KHÔNG lấy, tạo hay xoá khoá nào.
Mọi phép kiểm khoá nằm ở `gpulock.py` (bảng điều kiện, không gian pid, giới hạn đã biết): driver kiểm đầu lượt
(`begin`), NGAY TRƯỚC, TRONG LÚC (giám sát mỗi ≤ 1 s) và NGAY SAU mỗi tiến trình dùng GPU (`Guard.with_gpu_lock`: kiểm
adapter và 30 lần chạy `frame_report`), trước vòng đầu (`start`), sau mỗi vòng (`round<r>`) và cuối lượt (`end`); mỗi
lần kiểm (trừ giám sát, chỉ đọc tệp khoá) xác minh ĐỦ: tệp khoá có, nội dung = thẻ `MACON_GPU_LOCK_TAG`, tiến trình
`pid=` của thẻ còn sống, là tổ tiên của driver và có dòng lệnh `gpu-run.sh <worktree> <tên lượt của thẻ>`. Sai trước
khi mở log ⇒ mã 2, chưa ghi log; sau ⇒ dòng `LOCK_CHECK` của lần kiểm đó, `RTX_END status=failed`, mã 5; giám sát thấy
khoá mất ⇒ dừng cây tiến trình, mã 10. Dòng `LOCK_CHECK` của `start`, `round<r>`, `end` luôn được ghi; thẻ ghi ở
`RTX_META lock_tag=` để parser kiểm. Ghi dữ liệu THÔ: đầu ra stdout nguyên văn của mỗi lần chạy `frame_report` (từng
byte, kèm SHA-256 để parser kiểm), metadata của máy và tải nền.
Không dùng `taskset`, `/proc`, `LP_NUM_THREADS`: tải nền đo bằng `GetSystemTimes`/`GetProcessTimes` của Windows.

Dùng (từ gốc worktree; xem tài liệu cho lệnh `gpu-run.sh` đầy đủ):
  python changes/WP-PATH-perf-rtx/run.py gauge --out DIR             thước đo tải nền (CPU, không GPU), ~1,5 phút
  python changes/WP-PATH-perf-rtx/run.py measure --run P1 --out DIR  một lượt đo (build release + 5 vòng)
  Thêm `--fake` vào hai lệnh trên: dữ liệu giả (`fake_frame_report.py` thay `frame_report`, không build, không GPU),
  để thử trọn quy trình; log ghi `fake=1` và parser không kết luận trên nó trừ khi có `--allow-fake` (mã thoát ≠ 0).

Lượt `measure`: ghim (`source_pin`, phép kiểm ở `provenance.py`: HEAD, `HEAD^{tree}`, cây sạch TOÀN BỘ theo `git
status --untracked-files=all` trừ tệp chưa theo dõi trong `--out` và `CARGO_TARGET_DIR`, `rustc -Vv`, `cargo -V`, băm
workload: mọi nguồn định nghĩa workload theo `git ls-files`), build `cargo build --release --locked -p macon-engine
--example frame_report` (thư mục target theo `CARGO_TARGET_DIR` của gpu-run.sh), băm tệp chạy, ghim lại (bẩn ⇒ mã 8;
đổi trong lúc build ⇒ mã 2), kiểm lại băm tệp chạy trước MỖI lần chạy dùng GPU (đổi ⇒ mã 9), kiểm adapter
(`frame_report path-gpu --adapter-only`: tên adapter do CHÍNH bộ vẽ báo; TỪ CHỐI adapter phần mềm (WARP, llvmpipe, lavapipe...), tên không chứa `--expect-adapter`, dòng config tuyên bố điều bộ vẽ không cho
biết, như backend), rồi `ROUNDS` = 5 vòng; vòng r chạy `kitlib.schedule(r)`: ba cấu hình MSAA xoay theo vòng, mỗi cấu
hình `frame_report path --rounds 1 --frames 60 --first-round r --msaa M` rồi `frame_report path-gpu --rounds 1
--first-round r --msaa M`. Ảnh chụp CPU (`== round r start|done`) bao quanh các lần chạy của vòng; `nvidia-smi` và
danh sách tiến trình đọc NGOÀI ảnh chụp. Cuối lượt ghim lại lần nữa (bẩn ⇒ mã 8; đổi ⇒ mã 7).

Mã thoát: 0 xong; 2 đối số/điều kiện chạy sai (chưa ghi log hay log không bắt đầu), gồm khoá sai trước khi mở log
(kể cả trong lúc build hay lúc kiểm adapter) và HEAD/nguồn đổi trong lúc build; 3 adapter bị từ chối (log có
`REFUSED`); 4 một lần chạy lỗi hay quá hạn (log có `RTX_END status=failed`); 5 một lần kiểm khoá sau khi mở log thất
bại (log có `LOCK_CHECK` của lần kiểm đó và `RTX_END status=failed`; thông báo có `[lock:<mã>]` của `gpulock`); 6
không thu hồi được một tiến trình con HAY MỘT HẬU DUỆ của nó sau khi dừng cây, trên MỌI đường thoát, hay không tạo được
tiến trình con trong cây có bảo đảm (`proctree`: Windows Job Object, xác minh `ActiveProcesses` = 0; POSIX nhóm tiến
trình riêng, xác minh nhóm trống; không tin mã thoát của công cụ dừng; `give_up`: thông báo nêu cây còn sót, lỗi của
công cụ dừng và lỗi gốc nếu đang thoát vì lỗi; log có `RTX_END status=failed` nếu đã mở); 7 HEAD hay băm nguồn đổi giữa lượt (log có `RTX_END status=failed`); 8 cây làm việc không
sạch trước build, sau build hay cuối lượt, hay trước thước đo (cuối lượt: log có `RTX_END status=failed`); 9 tệp chạy
đo đổi SHA-256 trước một lần chạy dùng GPU (log có `RTX_END status=failed` nếu đã mở); 10 khoá mất hay đổi chủ TRONG
lúc một tiến trình dùng GPU đang chạy (giám sát mỗi ≤ 1 s): driver dừng cây tiến trình đó (log có `LOCK_CHECK
phase=during_<lần chạy>` và `RTX_END status=failed` nếu đã mở); 11 build quá `BUILD_TIMEOUT` giây (cây tiến trình
của cargo đã được dừng và xác minh; chưa ghi log). Cờ thời gian (`--child-timeout`, `--seconds`, `--fake-sleep`) phải
là số hữu hạn (> 0; `--fake-sleep` ≥ 0) không quá một ngày (`MAX_SECONDS`), sai ⇒ mã 2.

`python run.py lock-status` (chạy qua gpu-run.sh): in kết quả một lần kiểm khoá (`LOCK_STATUS code=ok|<mã>`), pid của
driver ở hai không gian và chuỗi tổ tiên; để PM kiểm tay trên Windows (tài liệu mục 7).
"""

import argparse
import datetime
import hashlib
import json
import math
import os
import platform
import shlex
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gpulock as G  # noqa: E402
import kitlib as K  # noqa: E402
import proctree as T  # noqa: E402
import provenance as P  # noqa: E402
import sysquery as Q  # noqa: E402

REPO = os.path.normpath(os.path.join(K.HERE, "..", ".."))
FAKE_BIN = os.path.join(K.HERE, "fake_frame_report.py")
LINUX_PARSE = os.path.join(REPO, "changes", "WP-PATH-perf", "parse.py")
# Đường dẫn khoá do công cụ PM đặt qua biến môi trường (không ghi đường dẫn máy cục bộ vào kho); thiếu thì lượt thật bị
# từ chối.
DEFAULT_LOCK = os.environ.get(G.LOCK_ENV, "")
HINT = "chạy qua pm/tools/gpu-run.sh (PM giữ khoá; driver không tự lấy khoá)"
# Tiến trình build/bench mà 7.1 "Máy" không cho chạy song song (tên ảnh của Windows, so không phân biệt hoa thường).
OTHERS = ["cargo.exe", "rustc.exe", "clippy-driver.exe", "rustdoc.exe", "frame_report.exe", "link.exe",
          "lld-link.exe", "rust-lld.exe"]
NVSMI_QUERY = "name,driver_version,pstate,temperature.gpu,clocks.sm,clocks.mem,power.draw,utilization.gpu,fan.speed"
# Giây chờ, sau khi dừng cây của một tiến trình con (Windows `TerminateJobObject`, POSIX `killpg`), tới khi gốc thoát
# và cây trống (`ProcessTree.stop_and_verify`); quá ⇒ mã 6, không chờ vô hạn.
REAP_TIMEOUT = 30.0
# Giây tối đa của build release `frame_report` (mục 2 của Codex pathb9rtx-r5: hạn nằm TRONG driver, không phụ thuộc
# script bao ngoài); quá ⇒ dừng và xác minh cây tiến trình của cargo (`reap`), mã 11.
BUILD_TIMEOUT = 3600.0
# Giá trị lớn nhất của mọi cờ thời gian (giây): một ngày, trên mọi hạn thật của kit. Số hữu hạn lớn hơn nhiều làm tràn
# phép đổi sang nano giây (`OverflowError`) hay hạn chờ của hệ điều hành (Windows: `threading.TIMEOUT_MAX` ≈ 49 ngày).
MAX_SECONDS = 86_400.0
# Giá trị duy nhất của trường `backend` mà `frame_report` in: bộ vẽ không cho backend qua API công khai.
UNVERIFIED = "unverified"


class Stop(Exception):
    """Dừng driver với mã thoát `code`."""

    def __init__(self, code, message):
        super().__init__(message)
        self.code = code


def say(text):
    print(text, flush=True)


# --- Đo CPU (thước đo `tải_ngoài`) ---------------------------------------------------------------------------------
#
# tải_ngoài(vòng) = (Δbusy − Δcây) / Δt, đơn vị lõi, như WP-MSAA 7.3, nguồn số của Windows:
# - busy = kernel + user − idle của `GetSystemTimes` (kernel đã gồm idle), đơn vị 100 ns, cộng mọi bộ xử lý;
# - cây = CPU của chính driver (`GetProcessTimes(GetCurrentProcess())`) cộng CPU của mọi lần chạy đã xong
#   (`GetProcessTimes` trên handle của tiến trình con sau khi nó thoát);
# - Δt = hiệu `time.perf_counter_ns()` (QueryPerformanceCounter).


class WinSampler:
    """Bộ đếm thật của Windows (ctypes, kernel32)."""

    fake = False
    children = 0

    def __init__(self):
        import ctypes
        from ctypes import wintypes
        self.ctypes = ctypes

        class FILETIME(ctypes.Structure):
            _fields_ = [("lo", wintypes.DWORD), ("hi", wintypes.DWORD)]

        self.FILETIME = FILETIME
        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.GetSystemTimes.argtypes = [ctypes.POINTER(FILETIME)] * 3
        k32.GetSystemTimes.restype = wintypes.BOOL
        k32.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(FILETIME)] * 4
        k32.GetProcessTimes.restype = wintypes.BOOL
        k32.GetCurrentProcess.argtypes = []
        k32.GetCurrentProcess.restype = wintypes.HANDLE
        self.k32 = k32
        self.ncpu = os.cpu_count() or 0

    @staticmethod
    def _ft(f):
        return (f.hi << 32) | f.lo

    def system(self):
        """`(idle, kernel, user)` cộng dồn, 100 ns."""
        idle, kernel, user = self.FILETIME(), self.FILETIME(), self.FILETIME()
        b = self.ctypes.byref
        if not self.k32.GetSystemTimes(b(idle), b(kernel), b(user)):
            raise OSError(self.ctypes.get_last_error(), "GetSystemTimes lỗi")
        return self._ft(idle), self._ft(kernel), self._ft(user)

    def _process(self, handle):
        t = [self.FILETIME() for _ in range(4)]
        if not self.k32.GetProcessTimes(handle, *[self.ctypes.byref(x) for x in t]):
            raise OSError(self.ctypes.get_last_error(), "GetProcessTimes lỗi")
        return self._ft(t[2]) + self._ft(t[3])

    def self_cpu(self):
        return self._process(self.k32.GetCurrentProcess())

    def start_child(self):
        return None

    def child_cpu(self, proc, token):
        """CPU (kernel + user, 100 ns) của tiến trình con đã thoát, qua handle mà `subprocess` giữ."""
        return self._process(int(proc._handle))  # noqa: SLF001 - handle của Popen trên Windows

    def set_external(self, cores):
        pass


class FakeSampler:
    """Bộ đếm TỔNG HỢP (`--fake-counters`, và mọi `--fake` ngoài Windows): cùng dạng số với `WinSampler`, nhất quán
    theo cấu tạo (Σ thời gian = ncpu · Δt, busy = cây + tải ngoài giả), KHÔNG đọc bộ đếm hệ thống nên tải nền thật của
    máy không vào số: tải ngoài của vòng = đúng số đặt (`--fake-load`, cộng số tiến trình bận của thước đo), chỉ lệch
    phần làm tròn tick. CPU của driver là `time.process_time_ns`; CPU của tiến trình con là số tổng hợp = thời gian
    tường của nó (một lõi bận), chạy được trên mọi hệ điều hành. Log ghi `counters=fake`; parser từ chối nó ở lượt
    thật [meta.real]."""

    fake = True
    ncpu = 64

    def __init__(self, load):
        self.load = load
        self.extra = 0.0
        self.wall0 = time.perf_counter_ns()
        self.last_wall = self.wall0
        self.ext = 0
        self.children = 0

    def system(self):
        wall = time.perf_counter_ns()
        self.ext += int((self.load + self.extra) * (wall - self.last_wall) / 100)
        self.last_wall = wall
        busy = self.self_cpu() + self.children + self.ext
        total = max(self.ncpu * (wall - self.wall0) // 100, busy)
        idle = total - busy
        return idle, idle + busy // 3, busy - busy // 3

    def self_cpu(self):
        return time.process_time_ns() // 100

    def start_child(self):
        return time.perf_counter_ns()

    def child_cpu(self, proc, token):
        return max(time.perf_counter_ns() - token, 0) // 100

    def set_external(self, cores):
        self.system()
        self.extra = cores


class Log:
    """Log thô (nhị phân, LF). Mọi dòng của driver là ASCII/UTF-8; stdout của tiến trình con chép nguyên byte."""

    def __init__(self, path):
        self.path = path
        self.f = open(path, "xb")

    def line(self, text):
        self.f.write(text.encode("utf-8") + b"\n")
        self.f.flush()

    def raw(self, data):
        self.f.write(data)
        if data and not data.endswith(b"\n"):
            self.f.write(b"\n")
        self.f.flush()

    @property
    def closed(self):
        return self.f.closed

    def close(self):
        self.f.close()


def kv(fields):
    return " ".join(f"{k}={v}" for k, v in fields)


def snapshot(log, sampler, r, kind, children):
    """Dòng ảnh chụp `== round r start|done ...` (số nguyên, 100 ns trừ `wall_ns`)."""
    wall = time.perf_counter_ns()
    idle, kernel, user = sampler.system()
    log.line(f"== round {r} {kind} " + kv([("wall_ns", wall), ("idle", idle), ("kernel", kernel), ("user", user),
                                           ("self", sampler.self_cpu()), ("children", children),
                                           ("ncpu", sampler.ncpu)]))


def spawn(argv, trees, **kw):
    """Mọi tiến trình con CHẠY LÂU của driver (lần chạy đo, build, kiểm adapter, tiến trình bận và `busy` của thước đo,
    `fake_frame_report.py`) được tạo ở đây, thành một cây do hệ điều hành giữ (`proctree.start`: Windows Job Object, POSIX
    nhóm tiến trình riêng; mục 1, 2 của Codex pathb9rtx-r6). Lệnh phụ ngắn KHÔNG qua đây: `sysquery.ask` (`powercfg`,
    `tasklist`, `nvidia-smi`, `ps`, `powershell`) và `provenance._run` (`git`, `rustc`, `cargo -V`) gọi `subprocess.run`
    có hạn, chỉ tiến trình trực tiếp được dừng khi quá hạn hay Ctrl+C (danh sách
    `test_proctree.AUX_SITES`, test đếm đúng). Không tạo được cây có bảo đảm (vd. không gán
    được vào Job Object) ⇒ `Stop(6)`; tiến trình con không chạy ngoài cây. Cây tự ghi mình vào `trees` (danh sách của
    `child_scope`) TRƯỚC khi có tiến trình con: Ctrl+C ngay sau khi tạo, trước khi
    người gọi nhận được cây, vẫn tới đường thu hồi (mục 3 của Codex pathb9rtx-r9)."""
    try:
        return T.start(argv, trees=trees, **kw)
    except T.TreeError as e:
        raise Stop(6, f"không tạo được tiến trình con trong cây có bảo đảm thu hồi: {e}: dừng lượt") from e


def stop_all(trees):
    """Dừng và xác minh từng cây (`ProcessTree.stop_and_verify`, tối đa `REAP_TIMEOUT` mỗi cây): lỗi ở một cây, kể cả một
    ngoại lệ thoát khỏi `stop_and_verify`, là một mục còn sót và không bỏ qua các cây còn lại. Trả danh sách mục chưa thu hồi được, gốc hay phần còn lại của cây (rỗng nếu đủ)."""
    left = []
    for tree in trees:
        try:
            left += tree.stop_and_verify(REAP_TIMEOUT)
        except Exception as e:  # noqa: BLE001 - cây này chưa xác minh được; vẫn phải dừng các cây sau
            left.append(f"cây của pid {tree.pid}: dừng và xác minh lỗi ({type(e).__name__}: {e})")
    return left


def give_up(left, context, error=None):
    """Đường thoát DUY NHẤT khi còn tiến trình con chưa thu hồi được (mục 4 của Codex pathb9rtx-r3): `Stop(6)` nêu
    `context`, từng mục của `left` (kèm lỗi của công cụ dừng) và lỗi gốc `error` nếu đang thoát vì lỗi (lỗi gốc thành
    `__cause__`, không bị nuốt)."""
    cause = f"; đang thoát vì lỗi {type(error).__name__}: {error}" if error is not None else ""
    raise Stop(6, f"không thu hồi được tiến trình con ({context}) trong {REAP_TIMEOUT:g} s sau khi dừng nó: "
                  f"{'; '.join(left)}{cause}: dừng lượt, kiểm tiến trình còn sót bằng tay") from error


def reap_all(trees, context, error=None):
    """Dừng và thu hồi `trees` (`stop_all`) trên mọi đường thoát: thường, quá hạn hay vì lỗi `error`. Còn sót ⇒
    `give_up` (`Stop(6)`); đủ ⇒ trả về, người gọi đi tiếp hay ném tiếp lỗi gốc."""
    left = stop_all(trees)
    if left:
        give_up(left, context, error)


# Các phạm vi đang mở, ngoài trước trong sau; lưới cuối của `main` (`close_scopes`).
SCOPES = []


class child_scope:  # noqa: N801 - dùng như một hàm: `with child_scope(...) as trees`
    """Khung vòng đời DUY NHẤT của các cây tiến trình con (mục 1 của Codex pathb9rtx-r10): `with child_scope(context) as
    trees:`, mọi cây tạo bằng `spawn(argv, trees, ...)` trong thân. Ra khỏi thân bằng BẤT KỲ đường nào (xong, lỗi, `Stop`,
    Ctrl+C ở bất kỳ dòng nào) ⇒ `__exit__` dừng, xác minh và thu hồi mọi cây đã ghi, rồi mới đi tiếp hay ném tiếp lỗi gốc;
    còn sót ⇒ `Stop(6)` nêu lỗi gốc (`give_up`). Người gọi không phải tự thu hồi. Ctrl+C trúng chính `__exit__` ⇒ phạm vi
    còn trong `SCOPES` và `close_scopes` thu hồi lại."""

    def __init__(self, context):
        self.context, self.trees = context, []

    def __enter__(self):
        SCOPES.append(self)
        return self.trees

    def __exit__(self, kind, error, traceback):
        self.close(error)

    def close(self, error):
        left, cleanup = self.stop()
        if self in SCOPES:
            SCOPES.remove(self)
        # `Stop` đã nêu đủ các mục còn sót (`reap`, `spawn`) thì đi thẳng, không bọc thêm một lần.
        if left and not (isinstance(error, Stop) and all(item in str(error) for item in left)):
            give_up(left, self.context, error if error is not None else cleanup[0] if cleanup else None)
        if cleanup and error is None:
            raise cleanup[0]

    def stop(self):
        """`(mục còn sót, các Ctrl+C đến trong lúc thu hồi)`: Ctrl+C không bỏ dở việc thu hồi, nó được ghi lại, thu hồi
        chạy lại từ đầu (`stop_and_verify` gọi lại được) và `close` ném nó sau."""
        cleanup = []
        while True:
            try:
                return stop_all(self.trees), cleanup
            except KeyboardInterrupt as e:
                cleanup.append(e)


def close_scopes(error):
    """Lưới cuối của `main`: lệnh thoát vì `error` mà còn phạm vi chưa đóng (Ctrl+C trúng `child_scope.__exit__`) ⇒ thu
    hồi mọi cây của chúng; còn sót ⇒ `Stop(6)`."""
    if SCOPES:
        last = child_scope("phạm vi chưa đóng lúc driver thoát")
        last.trees = [tree for scope in SCOPES for tree in scope.trees]
        try:
            last.close(error)
        finally:
            SCOPES.clear()


def reap(tree, context):
    """Thu hồi cây đã quá hạn: `stop_and_verify`, rồi đọc nốt ống (tối đa `REAP_TIMEOUT`). Trả `(out, err)`; không xong
    ⇒ `give_up`."""
    reap_all([tree], context)
    try:
        return tree.communicate(timeout=REAP_TIMEOUT)
    except subprocess.TimeoutExpired:
        give_up([f"pid {tree.pid}: ống ra vẫn mở sau khi cả cây đã dừng (một tiến trình ngoài cây giữ nó)"], context)


def wait_watched(tree, timeout, watch):
    """Chờ gốc của `tree` thoát và đọc hết ống (`ProcessTree.communicate`) theo từng lát ≤ `gpulock.WATCH_PERIOD` giây; trước mỗi lát gọi
    `watch()` (lần giám sát khoá của `Guard.with_gpu_lock`: khoá mất ⇒ `LockLost`, người gọi dừng cây tiến trình).
    `communicate` bị quá hạn rồi gọi lại không mất đầu ra. Quá `timeout` giây ⇒ `TimeoutExpired`."""
    deadline = time.monotonic() + timeout
    while True:
        watch()
        left = deadline - time.monotonic()
        if left <= 0:
            raise subprocess.TimeoutExpired(tree.proc.args, timeout)
        try:
            return tree.communicate(timeout=min(G.WATCH_PERIOD, left))
        except subprocess.TimeoutExpired:
            continue


def no_watch():
    """`watch` của tiến trình không dùng GPU (thước đo): không kiểm gì."""


def run_child(log, sampler, argv, env, timeout, r, i, mode, kind, watch=no_watch):
    """Chạy một lần, ghi đầu phần, stdout nguyên byte, `RUN_END` và stderr. Trả `(exit, cpu)`; quá hạn ⇒ exit = -1
    (thu hồi ở `reap`: không xong ⇒ `Stop(6)`, không chờ vô hạn). Trong lúc chờ gọi `watch()` mỗi ≤ 1 s
    (`wait_watched`). Thoát bình thường ⇒ vẫn dừng và xác minh cả cây (`child_scope`): hậu duệ còn sót bị dừng, không
    thành tải ngoài của lần sau. Huỷ (Ctrl+C), lỗi khi đọc ống hay khoá mất trong lúc chạy (`LockLost` từ `watch`) ⇒
    dừng và thu hồi cây tiến trình con (`child_scope`: không thu hồi được ⇒ `Stop(6)` nêu cây và lỗi gốc) rồi ném tiếp
    lỗi gốc (log không có `RUN_END`, parser từ chối)."""
    log.line(f"=== round {r} run {i} mode {mode} kind {kind} argv={K.enc(shlex.join(argv))}")
    token = sampler.start_child()
    t0 = time.perf_counter_ns()
    timed_out = False
    context = f"vòng {r} lần {i} {mode} {kind}"
    with child_scope(context) as trees:
        tree = spawn(argv, trees, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, cwd=REPO)
        try:
            out, err = wait_watched(tree, timeout, watch)
        except subprocess.TimeoutExpired:
            timed_out = True
            out, err = reap(tree, context)
        wall = time.perf_counter_ns() - t0
    cpu = sampler.child_cpu(tree.proc, token)
    code = -1 if timed_out else tree.proc.returncode
    log.raw(out)
    lines = out.split(b"\n")
    if lines and lines[-1] == b"":
        lines.pop()
    err_lines = err.decode("utf-8", errors="replace").splitlines()
    log.line("RUN_END " + kv([("round", r), ("run", i), ("mode", mode), ("kind", kind), ("exit", code),
                              ("timeout", int(timed_out)), ("cpu", cpu), ("wall_ns", wall),
                              ("stdout_lines", len(lines)), ("final_newline", int(out.endswith(b"\n") or not out)),
                              ("stdout_sha256", hashlib.sha256(out).hexdigest()), ("stderr_lines", len(err_lines))]))
    for text in err_lines:
        log.line(f"STDERR round={r} run={i} text={K.enc(text)}")
    say(f"vòng {r} lần {i} {mode} {kind}: exit {code}, {wall / 1e9:.1f} s")
    return code, cpu


# --- Metadata --------------------------------------------------------------------------------------------------------


def sha_or_dash(path):
    try:
        with open(path, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()
    except OSError:
        return "-"


def repo_of(args):
    """Gốc repo của lượt: `--repo` (chỉ với `--fake`, cho test) hay repo chứa kit."""
    return os.path.abspath(args.repo) if getattr(args, "repo", None) else REPO


def exempt_of(args, repo):
    """Thư mục miễn trừ của phép kiểm cây sạch (`provenance.exempt_dirs`): `--out` và `CARGO_TARGET_DIR` (gpu-run.sh
    đặt `<worktree>/target-gpu`). Không hợp lệ ⇒ `Stop(2)`."""
    try:
        return P.exempt_dirs(repo, [args.out, os.environ.get("CARGO_TARGET_DIR", "")])
    except P.Invalid as e:
        raise Stop(2, str(e)) from None


def source_pin(repo, exempt):
    """Ghim của lượt (`provenance.snapshot`: HEAD, tree, danh sách bẩn của TOÀN cây, `rustc -Vv`, `cargo -V`, băm
    workload của mọi nguồn định nghĩa workload lấy từ git). Lấy TRƯỚC build, sau build (trước khi đo) và cuối lượt."""
    return P.snapshot(repo, exempt)


def pin_change(pin, now):
    """Chữ mô tả phần của `now` đã đổi so với `pin` (`khoá: cũ → mới`), hay None nếu không đổi."""
    return P.changes(pin, now)


def require_clean(pin, strict, when, log=None, path=None):
    """Lượt thật (và `--fake --repo`): cây phải sạch TOÀN BỘ và mọi phần ghim đọc được (`provenance.unclean`). Bẩn ⇒
    `Stop(8)`; không đọc được (HEAD, tree, toolchain, git) ⇒ `Stop(2)`; log đã mở ⇒ `RTX_END status=failed` trước."""
    reason = P.unclean(pin) if strict else None
    if reason is None:
        return
    if log is not None:
        finish(log, path, "failed")
    code = 8 if pin["dirty"] else 2
    raise Stop(code, f"{when}: {reason}: commit hay bỏ mọi thay đổi (kể cả tệp chưa theo dõi) trước khi đo")


def cpu_name():
    if sys.platform == "win32":
        try:
            import winreg
            key = winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
            return str(winreg.QueryValueEx(key, "ProcessorNameString")[0]).strip()
        except OSError:
            pass
    return platform.processor() or "-"


def ac_power():
    """1 cắm điện, 0 chạy pin, `-` không biết (`GetSystemPowerStatus`, ACLineStatus)."""
    if sys.platform != "win32":
        return "-"
    import ctypes
    from ctypes import wintypes

    class Status(ctypes.Structure):
        _fields_ = [("ac", wintypes.BYTE), ("flag", wintypes.BYTE), ("percent", wintypes.BYTE),
                    ("saver", wintypes.BYTE), ("life", wintypes.DWORD), ("full", wintypes.DWORD)]

    s = Status()
    if not ctypes.windll.kernel32.GetSystemPowerStatus(ctypes.byref(s)):
        return "-"
    return {0: "0", 1: "1"}.get(s.ac & 0xFF, "-")


def power_plan():
    if sys.platform != "win32":
        return "-"
    try:
        return Q.ask(["powercfg", "/getactivescheme"], timeout=60).strip()
    except Q.QueryError:
        return "-"


def others(fake):
    """`(số tiến trình build/bench khác, tên)`; ngoài Windows chỉ có ở `--fake` (số tổng hợp 0). Không chứng minh được
    `tasklist` đã trả đủ bảng ⇒ `Stop(2)`, không bao giờ thành 0."""
    if sys.platform != "win32":
        return 0, "fake"
    try:
        names = [name for name in Q.image_names() if name in OTHERS]
    except Q.QueryError as e:
        raise Stop(2, f"không đọc được danh sách tiến trình: {e}") from e
    return len(names), ",".join(sorted(names)) or "-"


def nvsmi(log, phase):
    """Dòng `NVSMI`: `ok=1` chỉ khi mỗi GPU trả đủ trường của `NVSMI_QUERY`; còn lại `ok=0` (số liệu tham khảo, parser
    không dùng để kết luận)."""
    try:
        out = Q.ask(["nvidia-smi", f"--query-gpu={NVSMI_QUERY}", "--format=csv,noheader,nounits"], timeout=30).strip()
    except Q.QueryError:
        out = ""
    fields = NVSMI_QUERY.count(",") + 1
    if out and all(len(row.split(",")) == fields for row in out.splitlines()):
        log.line(f"NVSMI phase={phase} ok=1 text={K.enc(out)}")
    else:
        log.line(f"NVSMI phase={phase} ok=0 text=-")


def utc_now():
    """Giờ UTC tới micro giây (`2026-12-21T10:00:00.123456Z`), cho `started`/`ended` (mục 6 của Codex pathb9rtx-r3:
    giờ tới giây để hai lượt chồng nhau trong cùng một giây lọt qua [run.overlap])."""
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def meta_line(kind, run, args, sampler, bin_sha, fake, guard=None, seconds=None, pin=None, started=None):
    """Dòng `RTX_META`. `guard`: khoá của lượt (`gpulock.Guard`) hay None (thước đo): lượt giữ khoá ghi `lock` = nội
    dung tệp khoá ở lần kiểm khoá gần nhất, `lock_tag` = thẻ; ngoài khoá ⇒ cả hai `-`. `seconds`: thời lượng mỗi lần
    chạy busy của thước đo (cùng chữ với `--seconds` mà lần chạy busy nhận và in lại), `-` ở lượt measure. `pin`: phần
    ghim trước build của lượt measure (`source_pin`, toàn cây theo git); thước đo truyền ghim của lúc nó bắt đầu.
    `started`: giờ bắt đầu lượt (`utc_now` lúc bắt đầu `measure`, trước build và kiểm adapter); None ⇒ lúc này.
    Bằng chứng binary đo là của HEAD sạch: `head`, `tree` (`HEAD^{tree}`), `tree_clean` (1 = không mục bẩn nào),
    `rustc` (`rustc -Vv`), `cargo` (`cargo -V`), `workload` (`provenance.workload`: frame_report.rs, frame_report/*,
    tệp được nạp qua `#[path]`/`include_*!`) và `bin` (SHA-256 của tệp chạy ngay sau build, kiểm lại trước mỗi lần chạy
    dùng GPU)."""
    head, dirty = pin["head"], pin["dirty"]
    clean = None if dirty is None else int(not dirty)
    tag = guard.tag if guard is not None else None
    lock = (guard.content or "") if tag else ""
    fields = [
        ("meta", 1), ("kind", kind), ("run", run),
        ("rounds", K.ROUNDS if kind == "measure" else len(K.GAUGE_SPINNERS)),
        ("modes", ",".join(K.MODES) if kind == "measure" else "-"),
        ("frames", K.FRAMES if kind == "measure" else "-"), ("seconds", "-" if seconds is None else str(seconds)),
        ("head", head or "-"), ("tree", pin["tree"] or "-"), ("tree_clean", "-" if clean is None else clean),
        ("kit", K.kit_hash()), ("linux_parse", K.file_sha256(LINUX_PARSE)),
        ("workload", pin["workload"] or "-"), ("bin", bin_sha),
        ("fake", int(fake)), ("counters", "fake" if sampler.fake else "windows"),
        ("host", K.enc(platform.node())), ("os", K.enc(platform.platform())),
        ("python", K.enc(platform.python_version())), ("cpu_name", K.enc(cpu_name())), ("ncpu", sampler.ncpu),
        ("rustc", K.enc(pin["rustc"] or "")), ("cargo", K.enc(pin["cargo"] or "")),
        ("power_plan", K.enc(power_plan())),
        ("ac_power", ac_power()), ("expect_adapter", K.enc(args.expect_adapter)),
        ("lock", K.enc(lock)), ("lock_tag", K.enc(tag or "")),
        ("target_dir", K.enc(os.environ.get("CARGO_TARGET_DIR", "-"))),
        ("started", started or utc_now()),
    ]
    return "RTX_META " + kv(fields)


# --- Build, adapter --------------------------------------------------------------------------------------------------


BUILD_CMD = ["cargo", "build", "--release", "--locked", "-p", "macon-engine", "--example", "frame_report",
             "--message-format=json-render-diagnostics"]


def build(cmd=BUILD_CMD):
    """Build release `frame_report`; trả đường dẫn tệp chạy (từ thông điệp JSON của cargo). Hạn `BUILD_TIMEOUT` giây
    nằm trong driver (mục 2 của Codex pathb9rtx-r5): quá hạn ⇒ dừng và xác minh cả cây tiến trình của cargo (`reap`;
    còn sót ⇒ `Stop(6)`) rồi `Stop(11)`; xong ⇒ vẫn dừng và xác minh cây; huỷ hay lỗi khi đọc ống ⇒ thu hồi cây
    (`child_scope`) rồi ném tiếp lỗi gốc. stderr của cargo đi thẳng ra màn hình."""
    say("build: " + shlex.join(cmd))
    with child_scope("build") as trees:
        tree = spawn(cmd, trees, stdout=subprocess.PIPE, cwd=REPO)
        try:
            out, _ = tree.communicate(timeout=BUILD_TIMEOUT)
        except subprocess.TimeoutExpired:
            reap(tree, "build")
            raise Stop(11, f"build quá hạn ({BUILD_TIMEOUT:g} s): đã dừng và thu hồi cây tiến trình của cargo") from None
    exe = None
    for line in out.decode("utf-8", errors="replace").splitlines():
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if msg.get("reason") == "compiler-artifact" and msg.get("target", {}).get("name") == "frame_report":
            exe = msg.get("executable") or exe
    if tree.proc.returncode != 0 or not exe:
        raise Stop(2, f"build lỗi (mã {tree.proc.returncode}) hay không thấy tệp chạy frame_report")
    return exe


def prepare(args):
    """Dòng lệnh của tệp chạy đo: `--fake` ⇒ `fake_frame_report.py` (không build); lượt thật ⇒ `build()`. Tệp chạy
    là phần tử cuối (driver băm nó)."""
    if args.fake:
        return [sys.executable, FAKE_BIN]
    return [build()]


# Trường của dòng `PATHG config` (đúng tập này, không thừa): định danh là TÊN adapter do chính bộ vẽ báo.
CONFIG_FIELDS = ["mode", "msaa", "adapter", "backend", "software_flag"]


def adapter_refusal(stdout, expect):
    """Lý do từ chối (chữ) từ đầu ra `path-gpu --adapter-only --msaa off`, hay None nếu adapter dùng được. Cấu trúc được
    đòi như parser ([run.adapter_check]): đúng một dòng config, mỗi trường đúng một lần, kết thúc bằng `PATHG done`; đầu
    ra mà parser sẽ từ chối thì không đo.

    Định danh của lượt là tên adapter do CHÍNH bộ vẽ báo (`OffscreenRenderer::adapter_name`, API công khai duy nhất
    của bộ vẽ về adapter). Không có truy vấn adapter độc lập: dòng config có trường của một truy vấn như vậy (loại thiết
    bị, `same_name`...) hay ghi backend khác `unverified` là tuyên bố không kiểm được ⇒ từ chối. Loại thiết bị và
    timestamp vì thế không kiểm ở đây: GPU tích hợp hay GPU khác bị từ chối vì tên không chứa `expect`; adapter không có
    timestamp cho `samples=0`, vòng không dùng được [gpu.valid]."""
    lines = stdout.decode("utf-8", errors="replace").splitlines()
    configs = [line for line in lines if line.startswith("PATHG config ")]
    if not configs:
        return "không có dòng PATHG config"
    if len(configs) > 1:
        return f"{len(configs)} dòng PATHG config, cần đúng một"
    if lines[-1] != "PATHG done":
        return "đầu ra không kết thúc bằng `PATHG done` (bị cắt?)"
    items = [item.partition("=")[::2] for item in configs[0].split()[2:]]
    names = sorted(name for name, _ in items)
    if names != sorted(CONFIG_FIELDS):
        return f"dòng PATHG config có trường {names}, cần đúng {CONFIG_FIELDS} (không truy vấn adapter riêng)"
    config = dict(items)
    if (config["mode"], config["msaa"]) != ("path-gpu", "Off"):
        return f"dòng PATHG config mode={config['mode']} msaa={config['msaa']}, cần path-gpu Off"
    try:
        name = K.dec(config["adapter"])
    except ValueError:
        return "dòng PATHG config sai mã hoá"
    if K.software_name(name):
        return f"adapter phần mềm: {name!r}"
    if config["software_flag"] != "0":
        return "frame_report chạy với --software"
    if config["backend"] != UNVERIFIED:
        return f"backend={config['backend']!r}: bộ vẽ không cho backend, cần `{UNVERIFIED}`"
    if expect.lower() not in name.lower():
        return f"tên adapter {name!r} do bộ vẽ báo không chứa {expect!r}"
    return None


# --- Lệnh ------------------------------------------------------------------------------------------------------------


def make_sampler(args):
    """Bộ đếm của lượt: `--fake-counters` (chỉ với `--fake`) ⇒ tổng hợp tất định trên mọi hệ điều hành (unit test);
    Windows ⇒ bộ đếm thật (kể cả `--fake` không có `--fake-counters`: bước 3.1 của tài liệu kiểm ctypes); ngoài
    Windows chỉ có `--fake` (tổng hợp)."""
    if args.fake_counters:
        if not args.fake:
            raise Stop(2, "--fake-counters chỉ dùng với --fake (lượt thật cần bộ đếm Windows)")
        return FakeSampler(args.fake_load)
    if sys.platform == "win32":
        return WinSampler()
    if not args.fake:
        raise Stop(2, "đo thật chỉ chạy trên Windows (bộ đếm GetSystemTimes); ngoài Windows chỉ có --fake")
    return FakeSampler(args.fake_load)


def child_env(args):
    env = dict(os.environ)
    if args.fake:
        env.update({"RTX_FAKE_ADAPTER": args.fake_adapter, "RTX_FAKE_GPU_NS": str(args.fake_gpu_ns),
                    "RTX_FAKE_SEED": str(args.fake_seed), "RTX_FAKE_SLEEP": str(args.fake_sleep)})
    return env


def open_log(args, name):
    os.makedirs(args.out, exist_ok=True)
    path = os.path.join(args.out, name)
    if os.path.exists(path):
        raise Stop(2, f"{path} đã có: không ghi đè dữ liệu thô, chọn --out khác")
    return path


class Lot:
    """Một lượt `measure`: khoá (`gpulock.Guard`), đường dẫn log và log (None tới khi mở: kiểm khoá sai trước đó ⇒ mã
    2, sau ⇒ mã 5), tệp chạy đo và SHA-256 của nó lúc build xong (`exe`, `bin_sha`)."""

    def __init__(self, guard):
        self.guard, self.path, self.log = guard, None, None
        self.exe, self.bin_sha = None, None


def open_guard(args):
    """Khoá của lượt (`gpulock.Guard`) từ biến môi trường của gpu-run.sh; chưa kiểm tệp khoá (đó là việc của
    `Guard.check`). `--fake` không có `MACON_GPU_LOCK_TAG` ⇒ `Guard` ngoài khoá (mọi lần kiểm không làm gì). Lượt thật
    hay `--fake` có thẻ: thiếu `MACON_GPU_LOCK` hay `MACON_GPU_LOCK_TAG`, thẻ sai dạng ⇒ `Stop(2)`."""
    tag = os.environ.get(G.TAG_ENV, "")
    if getattr(args, "fake", False) and not tag:
        return G.Guard(None, None)
    if not args.lock_file:
        raise Stop(2, f"thiếu {G.LOCK_ENV} (đường dẫn khoá): {HINT}")
    if not tag:
        raise Stop(2, f"thiếu {G.TAG_ENV} (thẻ của lượt giữ khoá): {HINT}")
    if not G.TAG.fullmatch(tag):
        raise Stop(2, f"{G.TAG_ENV}={tag!r} sai dạng `gpu-<tên> HH:MM:SS pid=<pid>`: {HINT}")
    return G.Guard(args.lock_file, tag)


def lock_lost(lot, e):
    """Một lần kiểm khoá thất bại (`gpulock.LockLost`). Lần giám sát trong lúc một tiến trình dùng GPU chạy
    (`during_<label>`; tiến trình đã bị dừng ở `run_child`/`adapter_check`) ⇒ mã 10. Lần kiểm khác: log chưa mở ⇒
    `Stop(2)` (chưa ghi log), đã mở ⇒ `Stop(5)`. Log đã mở ⇒ trước đó ghi dòng `LOCK_CHECK phase=<điểm kiểm>
    tag=<nội dung tệp khoá>` của lần kiểm đó và `RTX_END status=failed`."""
    msg = f"khoá {lot.guard.path!r} (thẻ {lot.guard.tag!r}) sai ở điểm kiểm {e.phase} [lock:{e.code}]: {e.text}"
    during = e.phase.startswith("during_")
    if during:
        msg = f"khoá mất hay đổi chủ TRONG lúc một tiến trình dùng GPU đang chạy, đã dừng cây tiến trình đó: {msg}"
    if lot.log is None:
        raise Stop(10 if during else 2, f"{msg}: {HINT}")
    lot.log.line(f"LOCK_CHECK phase={e.phase} tag={K.enc(e.content or '')}")
    finish(lot.log, lot.path, "failed")
    raise Stop(10 if during else 5, f"khoá đổi hay mất giữa lượt: {msg}")


def checkpoint(lot, phase):
    """Điểm kiểm khoá không gắn với một tiến trình (`begin`, `start`, `round<r>`, `end`). Log đã mở và lượt giữ khoá ⇒
    dòng `LOCK_CHECK phase=<phase> tag=<nội dung tệp khoá>` (parser kiểm [lock.held] trên `start`, `round<r>`, `end`)."""
    try:
        content = lot.guard.check(phase)
    except G.LockLost as e:
        lock_lost(lot, e)
    if lot.log is not None and lot.guard.tag is not None:
        lot.log.line(f"LOCK_CHECK phase={phase} tag={K.enc(content or '')}")


def check_binary(lot, label):
    """Tệp chạy đo phải còn đúng SHA-256 lúc build xong (`lot.bin_sha`); đổi ⇒ `RTX_END status=failed` (nếu log đã mở)
    và `Stop(9)`."""
    now = P.binary_sha256(lot.exe)
    if now == lot.bin_sha:
        return
    if lot.log is not None:
        finish(lot.log, lot.path, "failed")
    raise Stop(9, f"tệp chạy {lot.exe!r} đổi trước lần chạy {label}: SHA-256 {lot.bin_sha} → {now}: số đo không "
                  f"gắn được với binary đã build")


def gpu_process(lot, label, spawn):
    """MỌI tiến trình dùng GPU của lượt đi qua đây: kiểm SHA-256 của tệp chạy (`check_binary`), rồi
    `Guard.with_gpu_lock`: kiểm khoá ngay trước khi tạo tiến trình (`pre_<label>`), giám sát trong lúc nó chạy
    (`spawn(watch)`, `during_<label>`) và kiểm ngay sau khi nó thoát (`post_<label>`); sai ⇒ `lock_lost`."""
    check_binary(lot, label)
    try:
        return lot.guard.with_gpu_lock(label, spawn)
    except G.LockLost as e:
        lock_lost(lot, e)


def finish(log, path, status):
    """`RTX_END status=<status> ended=<giờ>` rồi đóng log; log đã đóng (một đường thoát trước đã kết thúc nó) ⇒ không
    làm gì."""
    if log.closed:
        return
    log.line(f"RTX_END status={status} ended={utc_now()}")
    log.close()
    say(f"RTX_LOG path={path} sha256={sha_or_dash(path)} status={status}")


def adapter_check(argv, env, timeout, watch):
    """`frame_report path-gpu --adapter-only`: `(mã thoát, stdout)`. Chờ có giám sát khoá (`wait_watched`) như mọi
    tiến trình dùng GPU; quá hạn ⇒ thu hồi (`reap`) rồi `Stop(2)` (chưa mở log); xong ⇒ dừng và xác minh cây; khoá mất
    trong lúc chạy hay huỷ ⇒ dừng và thu hồi cây tiến trình (`child_scope`) rồi ném tiếp lỗi gốc."""
    context = "kiểm adapter"
    with child_scope(context) as trees:
        tree = spawn(argv, trees, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, cwd=REPO)
        try:
            out, _ = wait_watched(tree, timeout, watch)
        except subprocess.TimeoutExpired:
            reap(tree, context)
            raise Stop(2, f"kiểm adapter quá hạn ({timeout:g} s)") from None
    return tree.proc.returncode, out


def child_argv(exe, kind, r, mode):
    """Dòng lệnh của một lần chạy của vòng `r` (7.1: `path --rounds 1 --frames 60 --first-round r`)."""
    frames = ["--frames", str(K.FRAMES)] if kind == "path" else []
    return [*exe, kind, "--rounds", "1", *frames, "--first-round", str(r), "--msaa", K.MODE_FLAG[mode]]


def cmd_measure(args):
    """Một lượt đo (docstring của mô-đun). Điểm kiểm khoá theo thứ tự: `begin`, `pre_adapter`/`post_adapter` quanh lần
    kiểm adapter (sau build: khoá mất trong lúc build bị bắt ở `pre_adapter`, TRƯỚC khi tạo tiến trình dùng GPU),
    `start`, rồi mỗi vòng r: `pre_r<r>_<i>`/`post_r<r>_<i>` quanh lần chạy thứ i và `round<r>`; cuối là `end`."""
    started = utc_now()
    if args.run not in K.RUNS:
        raise Stop(2, f"--run phải là một trong {K.RUNS}")
    if args.fake_counters and not args.fake:
        raise Stop(2, "--fake-counters chỉ dùng với --fake (lượt thật cần bộ đếm Windows)")
    if args.repo and not args.fake:
        raise Stop(2, "--repo chỉ dùng với --fake (lượt thật build và kiểm đúng repo chứa kit)")
    repo = repo_of(args)
    # Lượt thật, và `--fake --repo` (test): cây phải sạch toàn bộ ở mọi lần ghim; `--fake` khác chỉ ghi phần ghim.
    strict = not args.fake or bool(args.repo)
    lot = Lot(open_guard(args))
    checkpoint(lot, "begin")
    sampler = make_sampler(args)
    lot.path = open_log(args, f"rtx-{args.run}.log")
    env = child_env(args)
    exempt = exempt_of(args, repo)
    # Mục 1 của Codex pathb9rtx-r4 (và mục 5 của r2): ghim TRƯỚC build, cây sạch toàn bộ theo git; metadata ghi đúng
    # phần đã ghim.
    pin = source_pin(repo, exempt)
    require_clean(pin, strict, "trước build")
    exe = prepare(args)
    lot.exe, lot.bin_sha = exe[-1], P.binary_sha256(exe[-1])
    if lot.bin_sha is None:
        raise Stop(2, f"không đọc được tệp chạy {lot.exe!r}")
    now = source_pin(repo, exempt)
    require_clean(now, strict, "sau build")
    changed = pin_change(pin, now)
    if changed:
        raise Stop(2, f"HEAD hay nguồn đổi trong lúc build ({changed}): tệp chạy không chắc là của HEAD đã ghim")
    bin_sha = lot.bin_sha
    check = [*exe, "path-gpu", "--adapter-only", "--msaa", "off"]
    code, stdout = gpu_process(lot, "adapter", lambda watch: adapter_check(check, env, args.child_timeout, watch))
    refusal = adapter_refusal(stdout, args.expect_adapter) if code == 0 else f"mã thoát {code}"
    lot.log = log = Log(lot.path)
    log.line(meta_line("measure", args.run, args, sampler, bin_sha, args.fake, lot.guard, pin=pin, started=started))
    log.line(f"ADAPTER_CHECK begin argv={K.enc(shlex.join(check))}")
    log.raw(stdout)
    log.line(f"ADAPTER_CHECK end exit={code} stdout_sha256={hashlib.sha256(stdout).hexdigest()}")
    if refusal:
        log.line(f"REFUSED reason={K.enc(refusal)}")
        finish(log, lot.path, "refused")
        raise Stop(3, f"TỪ CHỐI đo: {refusal}")
    nvsmi(log, "start")
    n, names = others(args.fake)
    log.line(f"OTHERS_START={n} names={names}")
    if n:
        say(f"CẢNH BÁO: có tiến trình build/bench khác ({names}); lượt này sẽ bị parser loại (7.1 Máy)")
    checkpoint(lot, "start")
    children = 0
    for r in range(K.ROUNDS):
        snapshot(log, sampler, r, "start", children)
        for i, (mode, kind) in enumerate(K.schedule(r)):
            argv = child_argv(exe, kind, r, mode)

            def one(watch):
                return run_child(log, sampler, argv, env, args.child_timeout, r, i, mode, kind, watch)

            try:
                code, cpu = gpu_process(lot, f"r{r}_{i}", one)
            except Stop:
                finish(log, lot.path, "failed")
                raise
            children += cpu
            sampler.children = children
            if code != 0:
                finish(log, lot.path, "failed")
                raise Stop(4, f"vòng {r} lần {i} ({mode} {kind}) lỗi, mã {code}")
        snapshot(log, sampler, r, "done", children)
        nvsmi(log, f"round{r}")
        checkpoint(lot, f"round{r}")
    n, names = others(args.fake)
    log.line(f"OTHERS_END={n} names={names}")
    checkpoint(lot, "end")
    now = source_pin(repo, exempt)
    require_clean(now, strict, "cuối lượt", log, lot.path)
    changed = pin_change(pin, now)
    if changed:
        finish(log, lot.path, "failed")
        raise Stop(7, f"HEAD hay nguồn đổi giữa lượt ({changed}): số đo không gắn được với HEAD đã ghim")
    finish(log, lot.path, "ok")
    return 0


def cmd_gauge(args):
    """Thước đo tải nền: CPU, không tiến trình nào dùng GPU (`busy`, `spin` là Python), nên chạy NGOÀI khoá GPU
    (`lock=- lock_tag=-`, parser đòi [meta.lock])."""
    seconds = args.seconds
    if seconds != K.GAUGE_SECONDS and not args.fake:
        raise Stop(2, f"--seconds chỉ đổi được ở --fake (đăng ký: {K.GAUGE_SECONDS} s)")
    path = open_log(args, "rtx-gauge.log")
    # Mục 5 của Codex pathb9rtx-r5: parser đòi `tree_clean=1` ở MỌI lượt thật, kể cả thước đo ⇒ kiểm cây sạch TRƯỚC khi
    # đo (cùng phép kiểm `require_clean` của `measure`; bẩn ⇒ mã 8, chưa ghi log), không đo xong rồi bị parser từ chối.
    pin = source_pin(REPO, exempt_of(args, REPO))
    require_clean(pin, not args.fake, "trước thước đo")
    sampler = make_sampler(args)
    log = Log(path)
    log.line(meta_line("gauge", "G", args, sampler, "-", args.fake, seconds=seconds, pin=pin))
    n, names = others(args.fake)
    log.line(f"OTHERS_START={n} names={names}")
    children = 0
    me = os.path.abspath(__file__)
    for r, k in enumerate(K.GAUGE_SPINNERS):
        try:
            # Tiến trình bận còn sót sẽ thành tải ngoài của vòng sau: không thu hồi được ⇒ `child_scope` ném `Stop(6)`.
            with child_scope(f"tiến trình bận của vòng {r} thước đo") as spinners:
                for _ in range(k):
                    spawn([sys.executable, me, "spin"], spinners)
                sampler.set_external(k)
                time.sleep(0.5)
                log.line(f"== round {r} spinners {k}")
                snapshot(log, sampler, r, "start", children)
                argv = [sys.executable, me, "busy", "--seconds", str(seconds)]
                code, cpu = run_child(log, sampler, argv, None, max(60, 10 * seconds), r, 0, "-", "busy")
                children += cpu
                sampler.children = children
                snapshot(log, sampler, r, "done", children)
                sampler.set_external(0)
        except Stop:
            finish(log, path, "failed")
            raise
        if code != 0:
            finish(log, path, "failed")
            raise Stop(4, f"vòng {r} của thước đo lỗi, mã {code}")
    n, names = others(args.fake)
    log.line(f"OTHERS_END={n} names={names}")
    finish(log, path, "ok")
    return 0


def cmd_busy(args):
    """Tiến trình 'bench' của thước đo: bận đúng một lõi trong `--seconds` giây; in thời lượng đặt và thời gian thực
    tế của vòng bận (`elapsed_ns`, perf_counter của chính nó) để parser kiểm [gauge.seconds], [gauge.elapsed]."""
    t0 = time.perf_counter_ns()
    end = t0 + int(args.seconds * 1e9)
    loops = 0
    now = t0
    while now < end:
        loops += 1
        now = time.perf_counter_ns()
    print(f"BUSY seconds={args.seconds} loops={loops} elapsed_ns={now - t0}")
    return 0


def cmd_spin(_args):
    """Tiến trình bận của thước đo (tải ngoài): bận một lõi tới khi bị kill."""
    while True:
        pass


def cmd_lock_status(args):
    """Kiểm tay (tài liệu mục 7): một lần kiểm khoá đủ như lượt thật, in `LOCK_STATUS code=ok|<mã>`, pid của driver
    (Python và không gian của `ps`) và chuỗi tổ tiên với dòng lệnh. Không đụng GPU, không ghi gì. Khoá sai ⇒ mã 2."""
    guard = open_guard(args)
    for line in G.describe(guard.path, guard.tag):
        say(f"LOCK_STATUS {line}")
    try:
        guard.check("status")
    except G.LockLost as e:
        say(f"LOCK_STATUS code={e.code} text={e.text}")
        return 2
    say("LOCK_STATUS code=ok")
    return 0


def seconds_arg(minimum_excluded):
    """Kiểu argparse của một cờ thời gian (mục 6 của Codex pathb9rtx-r5): số HỮU HẠN (từ chối `nan`, `inf`: `nan` làm
    mọi phép so `left <= 0` sai, hạn chờ không bao giờ tới), > 0 nếu `minimum_excluded`, ≥ 0 nếu không, và không quá
    `MAX_SECONDS`. Sai ⇒ argparse
    báo lỗi, mã 2."""

    def parse(text):
        try:
            value = float(text)
        except ValueError:
            raise argparse.ArgumentTypeError(f"{text!r} không phải số giây") from None
        if not math.isfinite(value) or value < 0 or (minimum_excluded and value == 0):
            raise argparse.ArgumentTypeError(f"{text!r}: cần số giây hữu hạn {'> 0' if minimum_excluded else '≥ 0'}")
        if value > MAX_SECONDS:
            raise argparse.ArgumentTypeError(f"{text!r}: tối đa {MAX_SECONDS:g} giây")
        return value

    parse.__name__ = "seconds"
    return parse


POSITIVE_SECONDS = seconds_arg(True)
NONNEGATIVE_SECONDS = seconds_arg(False)


def parser():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("lock-status")
    p.add_argument("--lock-file", default=DEFAULT_LOCK)
    for name in ("measure", "gauge"):
        p = sub.add_parser(name)
        p.add_argument("--out", required=True)
        p.add_argument("--fake", action="store_true")
        p.add_argument("--expect-adapter", default="RTX 5060")
        p.add_argument("--lock-file", default=DEFAULT_LOCK)
        p.add_argument("--child-timeout", type=POSITIVE_SECONDS, default=1800.0)
        p.add_argument("--fake-adapter", default="FAKE NVIDIA GeForce RTX 5060 (du lieu gia)")
        p.add_argument("--fake-gpu-ns", type=int, default=120_000)
        p.add_argument("--fake-seed", type=int, default=1)
        p.add_argument("--fake-load", type=float, default=0.05)
        p.add_argument("--fake-counters", action="store_true")
        # Giây mỗi lần chạy `fake_frame_report.py` ngủ trước khi in (kiểm tay giám sát khoá, tài liệu mục 7).
        p.add_argument("--fake-sleep", type=NONNEGATIVE_SECONDS, default=0.0)
        if name == "measure":
            p.add_argument("--run", required=True)
            # Chỉ với --fake (test): gốc repo khác repo của kit; bật kiểm cây sạch như lượt thật.
            p.add_argument("--repo", default=None)
        else:
            p.add_argument("--seconds", type=POSITIVE_SECONDS, default=float(K.GAUGE_SECONDS))
    p = sub.add_parser("busy")
    p.add_argument("--seconds", type=POSITIVE_SECONDS, required=True)
    sub.add_parser("spin")
    return ap


def main(argv=None):
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", newline="\n")
    args = parser().parse_args(argv)
    try:
        try:
            return {"measure": cmd_measure, "gauge": cmd_gauge, "busy": cmd_busy, "spin": cmd_spin,
                    "lock-status": cmd_lock_status}[args.cmd](args)
        except BaseException as e:
            close_scopes(e)
            raise
    except Stop as e:
        say(f"RTX_STOP code={e.code} reason={K.enc(str(e))}")
        print(f"lỗi: {e}", file=sys.stderr)
        return e.code


if __name__ == "__main__":
    sys.exit(main())
