"""Driver đo GPU thật của WP-PATH b9 trên Windows (issue #177; tài liệu `changes/WP-PATH-perf-rtx.md`).

Chạy MỘT lượt đo trong khoá `gpu.lock` mà PM đã giữ bằng `pm/tools/gpu-run.sh`; driver KHÔNG lấy, tạo hay xoá khoá nào.
gpu-run.sh xuất `MACON_GPU_LOCK` (đường dẫn khoá) và `MACON_GPU_LOCK_TAG` (thẻ `gpu-<tên> HH:MM:SS pid=<pid>`, `pid` là
`$$` của chính gpu-run.sh), và ghi đúng thẻ đó làm nội dung tệp khoá. Lượt thật chỉ chạy khi tệp khoá có, nội dung (bỏ
khoảng trắng cuối) = thẻ, VÀ tiến trình `pid` của thẻ còn sống và là tổ tiên của driver (bảng tiến trình của `ps`; trên
Windows là `ps` của MSYS, cùng không gian pid với `$$`): khoá cũ (kể cả khi nội dung trùng biến môi trường mà gpu-run.sh
của nó đã chết), khoá của tiến trình khác, thiếu biến hay tệp tuỳ ý đều bị từ chối (mã 2). Driver đọc lại khoá
trước vòng đầu, sau mỗi vòng và cuối lượt (dòng `LOCK_CHECK`); khoá đổi hay mất giữa lượt (driver khác chạy cùng lúc,
khoá bị xoá) ⇒ dừng, mã 5. Thẻ ghi ở `RTX_META lock_tag=` để parser kiểm. Ghi dữ liệu THÔ: đầu ra stdout
nguyên văn của mỗi lần chạy `frame_report` (từng byte, kèm SHA-256 để parser kiểm), metadata của máy và tải nền.
Không dùng `taskset`, `/proc`, `LP_NUM_THREADS`: tải nền đo bằng `GetSystemTimes`/`GetProcessTimes` của Windows.

Dùng (từ gốc worktree; xem tài liệu cho lệnh `gpu-run.sh` đầy đủ):
  python changes/WP-PATH-perf-rtx/run.py gauge --out DIR             thước đo tải nền (CPU, không GPU), ~1,5 phút
  python changes/WP-PATH-perf-rtx/run.py measure --run P1 --out DIR  một lượt đo (build release + 5 vòng)
  Thêm `--fake` vào hai lệnh trên: dữ liệu giả (`fake_frame_report.py` thay `frame_report`, không build, không GPU),
  để thử trọn quy trình; log ghi `fake=1` và parser không kết luận trên nó trừ khi có `--allow-fake` (mã thoát ≠ 0).

Lượt `measure`: ghim HEAD, cây sạch và băm nguồn (`source_pin`), build `cargo build --release --locked -p macon-engine
--example frame_report` (thư mục target theo `CARGO_TARGET_DIR` của gpu-run.sh), kiểm lại phần ghim (đổi trong lúc
build ⇒ mã 2), kiểm adapter (`frame_report path-gpu --adapter-only`: tên adapter do CHÍNH bộ vẽ báo; TỪ CHỐI adapter
phần mềm (WARP, llvmpipe, lavapipe...), tên không chứa `--expect-adapter`, dòng config tuyên bố điều bộ vẽ không cho
biết, như backend), rồi `ROUNDS` = 5 vòng; vòng r chạy `kitlib.schedule(r)`: ba cấu hình MSAA xoay theo vòng, mỗi cấu
hình `frame_report path --rounds 1 --frames 60 --first-round r --msaa M` rồi `frame_report path-gpu --rounds 1
--first-round r --msaa M`. Ảnh chụp CPU (`== round r start|done`) bao quanh các lần chạy của vòng; `nvidia-smi` và
danh sách tiến trình đọc NGOÀI ảnh chụp. Cuối lượt kiểm lại phần ghim lần nữa.

Mã thoát: 0 xong; 2 đối số/điều kiện chạy sai (chưa ghi log hay log không bắt đầu), gồm khoá sai và HEAD/nguồn đổi
trong lúc build; 3 adapter bị từ chối (log có `REFUSED`); 4 một lần chạy lỗi hay quá hạn (log có `RTX_END
status=failed`); 5 khoá đổi hay mất giữa lượt (log có `LOCK_CHECK` ghi nội dung khác thẻ và `RTX_END status=failed`);
6 không thu hồi được một tiến trình con sau khi dừng nó (quá hạn chờ `REAP_TIMEOUT` sau kill; lỗi của kill nằm trong
thông báo; log có `RTX_END status=failed` nếu đã mở); 7 HEAD hay băm nguồn đổi giữa lượt (log có `RTX_END
status=failed`).
"""

import argparse
import datetime
import hashlib
import json
import os
import platform
import re
import shlex
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kitlib as K  # noqa: E402

REPO = os.path.normpath(os.path.join(K.HERE, "..", ".."))
FAKE_BIN = os.path.join(K.HERE, "fake_frame_report.py")
LINUX_PARSE = os.path.join(REPO, "changes", "WP-PATH-perf", "parse.py")
FRAME_REPORT_RS = os.path.join(REPO, "crates", "macon-engine", "examples", "frame_report.rs")
FIXTURES_RS = os.path.join(REPO, "crates", "macon-engine", "examples", "frame_report", "path_fixtures.rs")
# Đường dẫn khoá và thẻ của lượt do công cụ PM đặt qua biến môi trường (không ghi đường dẫn máy cục bộ vào kho); thiếu thì
# lượt thật bị từ chối.
DEFAULT_LOCK = os.environ.get("MACON_GPU_LOCK", "")
LOCK_TAG_ENV = "MACON_GPU_LOCK_TAG"
# Dạng thẻ của `gpu-run.sh`: `export MACON_GPU_LOCK_TAG="gpu-$name $(date +%H:%M:%S) pid=$$"`.
LOCK_TAG = re.compile(r"gpu-\S+ [0-9]{2}:[0-9]{2}:[0-9]{2} pid=[0-9]+")
# Tiến trình build/bench mà 7.1 "Máy" không cho chạy song song (tên ảnh của Windows, so không phân biệt hoa thường).
OTHERS = ["cargo.exe", "rustc.exe", "clippy-driver.exe", "rustdoc.exe", "frame_report.exe", "link.exe",
          "lld-link.exe", "rust-lld.exe"]
NVSMI_QUERY = "name,driver_version,pstate,temperature.gpu,clocks.sm,clocks.mem,power.draw,utilization.gpu,fan.speed"
# Các đường dẫn mà cây phải sạch so với HEAD (binary phải đúng là của HEAD).
CLEAN_PATHS = ["Cargo.toml", "Cargo.lock", "crates", "changes/WP-PATH-perf-rtx", "changes/WP-PATH-perf"]
# Giây chờ thu hồi một tiến trình con sau khi đã dừng nó (kill, `taskkill /T /F`); quá ⇒ mã 6, không chờ vô hạn.
REAP_TIMEOUT = 30.0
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


def kill_tree(proc):
    """Dừng tiến trình con `proc` và mọi tiến trình cháu của nó (Windows: `taskkill /T /F` theo cây PID; nơi khác:
    `kill`, đủ cho `frame_report`, `busy`, `spin` vốn không sinh tiến trình). Đã thoát ⇒ không làm gì. Không ném lỗi
    nhưng KHÔNG nuốt nó: trả danh sách lỗi (chữ) của `taskkill` và `kill`, rỗng nếu không có, để người gọi báo khi tiến
    trình không thu hồi được."""
    problems = []
    if proc.poll() is not None:
        return problems
    if sys.platform == "win32":
        try:
            p = subprocess.run(["taskkill", "/T", "/F", "/PID", str(proc.pid)], capture_output=True, timeout=30)
            if p.returncode != 0:
                problems.append(f"taskkill mã {p.returncode}: "
                                f"{p.stderr.decode('utf-8', errors='replace').strip() or '-'}")
        except (OSError, subprocess.SubprocessError) as e:
            problems.append(f"taskkill: {e}")
    try:
        proc.kill()
    except OSError as e:
        problems.append(f"kill: {e}")
    return problems


def stop_all(procs):
    """`kill_tree` rồi `wait` (tối đa `REAP_TIMEOUT` mỗi tiến trình) mọi tiến trình đã tạo; lỗi ở một tiến trình không
    bỏ qua các tiến trình còn lại. Trả danh sách `pid: lỗi` của các tiến trình CHƯA thu hồi được (rỗng nếu đủ)."""
    problems = {p.pid: kill_tree(p) for p in procs}
    left = []
    for p in procs:
        try:
            p.wait(timeout=REAP_TIMEOUT)
        except subprocess.TimeoutExpired:
            left.append(f"pid {p.pid}: " + ("; ".join(problems[p.pid]) or "không thoát sau kill"))
    return left


def reap(proc):
    """Thu hồi `proc` đã quá hạn: `kill_tree` rồi chờ tối đa `REAP_TIMEOUT` để đọc nốt ống (một tiến trình cháu còn
    giữ ống cũng làm `communicate` chờ). Trả `(out, err)`; không xong ⇒ `Stop(6)` kèm lỗi của kill."""
    problems = kill_tree(proc)
    try:
        return proc.communicate(timeout=REAP_TIMEOUT)
    except subprocess.TimeoutExpired:
        raise Stop(6, f"không thu hồi được tiến trình con pid {proc.pid} trong {REAP_TIMEOUT:g} s sau khi dừng nó ("
                      + ("; ".join(problems) or "kill không báo lỗi") + "): dừng lượt, kiểm tiến trình còn sót bằng tay"
                   ) from None


def run_child(log, sampler, argv, env, timeout, r, i, mode, kind):
    """Chạy một lần, ghi đầu phần, stdout nguyên byte, `RUN_END` và stderr. Trả `(exit, cpu)`; quá hạn ⇒ exit = -1
    (thu hồi ở `reap`: không xong ⇒ `Stop(6)`, không chờ vô hạn). Huỷ (Ctrl+C) hay lỗi khi đọc ống ⇒ dừng và thu hồi
    cây tiến trình con rồi ném tiếp (log không có `RUN_END`, parser từ chối)."""
    log.line(f"=== round {r} run {i} mode {mode} kind {kind} argv={K.enc(shlex.join(argv))}")
    token = sampler.start_child()
    t0 = time.perf_counter_ns()
    proc = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, cwd=REPO)
    timed_out = False
    try:
        try:
            out, err = proc.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            timed_out = True
            out, err = reap(proc)
    except Stop:
        raise
    except BaseException:
        stop_all([proc])
        raise
    wall = time.perf_counter_ns() - t0
    cpu = sampler.child_cpu(proc, token)
    code = -1 if timed_out else proc.returncode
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


def capture(argv, timeout=60):
    """stdout (đã cắt khoảng trắng hai đầu) của một lệnh phụ; lỗi ⇒ None."""
    try:
        p = subprocess.run(argv, capture_output=True, timeout=timeout, cwd=REPO)
    except (OSError, subprocess.SubprocessError):
        return None
    if p.returncode != 0:
        return None
    return p.stdout.decode("utf-8", errors="replace").strip()


def git_head():
    head = capture(["git", "rev-parse", "HEAD"])
    return head if head and len(head) == 40 else None


def tree_clean():
    """`1` nếu `git status --porcelain` rỗng trên `CLEAN_PATHS`, `0` nếu có thay đổi, None nếu không đọc được."""
    out = capture(["git", "status", "--porcelain", "--untracked-files=all", "--", *CLEAN_PATHS])
    if out is None:
        return None
    return 1 if out == "" else 0


def sha_or_dash(path):
    try:
        with open(path, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()
    except OSError:
        return "-"


def source_pin():
    """Phần ghim của lượt `measure`: HEAD, cây sạch trên `CLEAN_PATHS` và SHA-256 của `frame_report.rs`,
    `path_fixtures.rs`. Ghim TRƯỚC build; `pin_change` so lại sau build (trước khi đo) và cuối lượt."""
    return {"head": git_head(), "tree_clean": tree_clean(), "fr": sha_or_dash(FRAME_REPORT_RS),
            "fixtures": sha_or_dash(FIXTURES_RS)}


def pin_change(pin):
    """Chữ mô tả phần đã đổi so với `pin` (`khoá: cũ → mới`), hay None nếu không đổi."""
    now = source_pin()
    diff = [f"{k}: {pin[k]} → {now.get(k)}" for k in pin if now.get(k) != pin[k]]
    return ", ".join(diff) or None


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
    return capture(["powercfg", "/getactivescheme"]) or "-"


def others(fake):
    """`(số tiến trình build/bench khác, tên)`; ngoài Windows chỉ có ở `--fake` (số tổng hợp 0)."""
    if sys.platform != "win32":
        return 0, "fake"
    out = capture(["tasklist", "/fo", "csv", "/nh"])
    if out is None:
        raise Stop(2, "không đọc được danh sách tiến trình (tasklist)")
    names = []
    for row in out.splitlines():
        name = row.split(",")[0].strip('"').lower()
        if name in OTHERS:
            names.append(name)
    return len(names), ",".join(sorted(names)) or "-"


def nvsmi(log, phase):
    out = capture(["nvidia-smi", f"--query-gpu={NVSMI_QUERY}", "--format=csv,noheader,nounits"], timeout=30)
    if out is None:
        log.line(f"NVSMI phase={phase} ok=0 text=-")
    else:
        log.line(f"NVSMI phase={phase} ok=1 text={K.enc(out)}")


def meta_line(kind, run, args, sampler, bin_sha, fake, tag=None, seconds=None, pin=None):
    """Dòng `RTX_META`. `tag`: thẻ khoá của lượt (đã kiểm ở `check_lock`) hay None (thước đo, `--fake` ngoài khoá):
    `lock` = nội dung tệp khoá đọc lúc này, `lock_tag` = thẻ; None ⇒ cả hai `-`. `seconds`: thời lượng mỗi lần chạy
    busy của thước đo (cùng chữ với `--seconds` mà lần chạy busy nhận và in lại), `-` ở lượt measure. `pin`: phần ghim
    trước build của lượt measure (`source_pin`); None ⇒ đọc lúc này (thước đo)."""
    pin = pin or source_pin()
    head, clean = pin["head"], pin["tree_clean"]
    lock = (read_lock(args.lock_file) or "") if tag else ""
    fields = [
        ("meta", 1), ("kind", kind), ("run", run),
        ("rounds", K.ROUNDS if kind == "measure" else len(K.GAUGE_SPINNERS)),
        ("modes", ",".join(K.MODES) if kind == "measure" else "-"),
        ("frames", K.FRAMES if kind == "measure" else "-"), ("seconds", "-" if seconds is None else str(seconds)),
        ("head", head or "-"), ("tree_clean", "-" if clean is None else clean),
        ("kit", K.kit_hash()), ("linux_parse", K.file_sha256(LINUX_PARSE)),
        ("fr", pin["fr"]), ("fixtures", pin["fixtures"]), ("bin", bin_sha),
        ("fake", int(fake)), ("counters", "fake" if sampler.fake else "windows"),
        ("host", K.enc(platform.node())), ("os", K.enc(platform.platform())),
        ("python", K.enc(platform.python_version())), ("cpu_name", K.enc(cpu_name())), ("ncpu", sampler.ncpu),
        ("rustc", K.enc(capture(["rustc", "-V"]) or "-")), ("power_plan", K.enc(power_plan())),
        ("ac_power", ac_power()), ("expect_adapter", K.enc(args.expect_adapter)),
        ("lock", K.enc(lock)), ("lock_tag", K.enc(tag or "")),
        ("target_dir", K.enc(os.environ.get("CARGO_TARGET_DIR", "-"))),
        ("started", datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")),
    ]
    return "RTX_META " + kv(fields)


# --- Build, adapter --------------------------------------------------------------------------------------------------


def build():
    """Build release `frame_report`; trả đường dẫn tệp chạy (từ thông điệp JSON của cargo)."""
    cmd = ["cargo", "build", "--release", "--locked", "-p", "macon-engine", "--example", "frame_report",
           "--message-format=json-render-diagnostics"]
    say("build: " + shlex.join(cmd))
    p = subprocess.run(cmd, stdout=subprocess.PIPE, cwd=REPO)
    exe = None
    for line in p.stdout.decode("utf-8", errors="replace").splitlines():
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if msg.get("reason") == "compiler-artifact" and msg.get("target", {}).get("name") == "frame_report":
            exe = msg.get("executable") or exe
    if p.returncode != 0 or not exe:
        raise Stop(2, f"build lỗi (mã {p.returncode}) hay không thấy tệp chạy frame_report")
    return exe


# Trường của dòng `PATHG config` (đúng tập này, không thừa): định danh là TÊN adapter do chính bộ vẽ báo.
CONFIG_FIELDS = ["mode", "msaa", "adapter", "backend", "software_flag"]


def adapter_refusal(stdout, expect):
    """Lý do từ chối (chữ) từ đầu ra `path-gpu --adapter-only`, hay None nếu adapter dùng được.

    Định danh của lượt là tên adapter do CHÍNH bộ vẽ báo (`OffscreenRenderer::adapter_name`, API công khai duy nhất
    của bộ vẽ về adapter). Không có truy vấn adapter độc lập: dòng config có trường của một truy vấn như vậy (loại thiết
    bị, `same_name`...) hay ghi backend khác `unverified` là tuyên bố không kiểm được ⇒ từ chối. Loại thiết bị và
    timestamp vì thế không kiểm ở đây: GPU tích hợp hay GPU khác bị từ chối vì tên không chứa `expect`; adapter không có
    timestamp cho `samples=0`, vòng không dùng được [gpu.valid]."""
    config = None
    for line in stdout.decode("utf-8", errors="replace").splitlines():
        if line.startswith("PATHG config "):
            config = dict(item.partition("=")[::2] for item in line.split()[2:])
    if config is None:
        return "không có dòng PATHG config"
    if sorted(config) != sorted(CONFIG_FIELDS):
        return f"dòng PATHG config có trường {sorted(config)}, cần đúng {CONFIG_FIELDS} (không truy vấn adapter riêng)"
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
                    "RTX_FAKE_SEED": str(args.fake_seed)})
    return env


def open_log(args, name):
    os.makedirs(args.out, exist_ok=True)
    path = os.path.join(args.out, name)
    if os.path.exists(path):
        raise Stop(2, f"{path} đã có: không ghi đè dữ liệu thô, chọn --out khác")
    return path


def read_lock(path):
    """Nội dung tệp khoá, bỏ khoảng trắng cuối (`echo` của gpu-run.sh thêm LF); None nếu không có tệp hay không đọc
    được. CHỈ đọc: driver không tạo, ghi hay xoá khoá."""
    if not path:
        return None
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            return f.read().rstrip()
    except OSError:
        return None


def process_table():
    """`({pid: pid cha}, pid của driver)` trong CÙNG không gian pid với `$$` của gpu-run.sh, hay None nếu không đọc
    được. Windows: `ps -l` của MSYS (cột PID, PPID, PGID, WINPID; tiến trình Windows gốc như python.exe do bash của MSYS
    tạo cũng có dòng, WINPID = pid Windows của nó), driver là dòng có WINPID = `os.getpid()`; không có dòng đó (driver
    không chạy từ bash của MSYS) ⇒ pid của driver là None. Nơi khác: `ps -A -o pid=,ppid=` (POSIX), driver là
    `os.getpid()`. Không dùng `/proc`."""
    win = sys.platform == "win32"
    out = capture(["ps", "-l"] if win else ["ps", "-A", "-o", "pid=,ppid="])
    if out is None:
        return None
    table, me = {}, None if win else os.getpid()
    for line in out.splitlines()[1 if win else 0:]:
        cols = line.split()
        if cols and not cols[0].isdigit():  # cột trạng thái một chữ của `ps -l` (MSYS) ở đầu dòng, nếu có
            cols = cols[1:]
        try:
            pid, ppid = int(cols[0]), int(cols[1])
            winpid = int(cols[3]) if win else None
        except (IndexError, ValueError):
            return None
        table[pid] = ppid
        if win and winpid == os.getpid():
            me = pid
    return table, me


def lock_owner_problem(tag):
    """Mục 4 của Codex pathb9rtx-r2: thẻ đúng nội dung chưa đủ (một khoá cũ có thể trùng biến môi trường). Tiến trình
    `pid=` của thẻ (`$$` của gpu-run.sh) phải còn sống VÀ là tổ tiên (cha, ông...) của driver. Trả lý do (chữ) hay
    None."""
    pid = int(tag.rsplit("pid=", 1)[1])
    result = process_table()
    if result is None:
        return "không đọc được bảng tiến trình (`ps`): không kiểm được tiến trình giữ khoá"
    table, me = result
    if pid not in table:
        return f"tiến trình giữ khoá pid={pid} không còn chạy (khoá cũ bị bỏ lại)"
    if me is None:
        return "không thấy driver trong bảng tiến trình của `ps` (driver phải chạy từ gpu-run.sh, qua bash của MSYS)"
    seen, p = {me}, table.get(me)
    while p is not None and p not in seen:
        if p == pid:
            return None
        seen.add(p)
        p = table.get(p)
    return f"tiến trình pid={pid} còn chạy nhưng không phải tổ tiên của driver (không phải gpu-run.sh của lượt này)"


def check_lock(args):
    """Khoá GPU của lượt (mục 2 của Codex pathb9rtx-r1, mục 4 của r2). Trả thẻ (chuỗi), hay None khi `--fake` chạy ngoài
    khoá (không có `MACON_GPU_LOCK_TAG`). Lượt thật: thiếu `MACON_GPU_LOCK` hay `MACON_GPU_LOCK_TAG`, thẻ sai dạng, không
    có tệp khoá, nội dung tệp khoá khác thẻ (khoá của tiến trình khác, tệp tuỳ ý), hay tiến trình giữ khoá không còn
    hoặc không phải tổ tiên của driver (`lock_owner_problem`: khoá cũ, kể cả khi trùng thẻ) ⇒ `Stop(2)`. `--fake` có
    thẻ thì kiểm y như lượt thật (để thử đường khoá trong gpu-run.sh mà không cần GPU)."""
    tag = os.environ.get(LOCK_TAG_ENV, "")
    if args.fake and not tag:
        return None
    hint = "chạy qua pm/tools/gpu-run.sh (PM giữ khoá; driver không tự lấy khoá)"
    if not args.lock_file:
        raise Stop(2, f"thiếu MACON_GPU_LOCK (đường dẫn khoá): {hint}")
    if not tag:
        raise Stop(2, f"thiếu {LOCK_TAG_ENV} (thẻ của lượt giữ khoá): {hint}")
    if not LOCK_TAG.fullmatch(tag):
        raise Stop(2, f"{LOCK_TAG_ENV}={tag!r} sai dạng `gpu-<tên> HH:MM:SS pid=<pid>`: {hint}")
    content = read_lock(args.lock_file)
    if content is None:
        raise Stop(2, f"không thấy khoá {args.lock_file!r}: {hint}")
    if content != tag:
        raise Stop(2, f"khoá {args.lock_file!r} ghi {content!r}, khác thẻ của lượt này {tag!r} (khoá cũ, khoá của tiến "
                      f"trình khác hay tệp không phải khoá): {hint}")
    problem = lock_owner_problem(tag)
    if problem:
        raise Stop(2, f"khoá {args.lock_file!r} (thẻ {tag!r}): {problem}: {hint}")
    return tag


def recheck_lock(log, path, args, tag, phase):
    """Dòng `LOCK_CHECK phase=<phase> tag=<nội dung tệp khoá lúc này>`; nội dung khác thẻ (khoá bị xoá, bị ghi đè bởi
    một gpu-run.sh khác, hay hai driver cùng chạy) ⇒ kết thúc lượt `failed`, `Stop(5)`. Không có thẻ ⇒ không làm gì."""
    if tag is None:
        return
    content = read_lock(args.lock_file)
    log.line(f"LOCK_CHECK phase={phase} tag={K.enc(content or '')}")
    if content != tag:
        finish(log, path, "failed")
        raise Stop(5, f"khoá đổi hay mất giữa lượt ({phase}): tệp ghi {content!r}, thẻ của lượt {tag!r}")


def finish(log, path, status):
    ended = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    log.line(f"RTX_END status={status} ended={ended}")
    log.close()
    say(f"RTX_LOG path={path} sha256={sha_or_dash(path)} status={status}")


def child_argv(exe, kind, r, mode):
    """Dòng lệnh của một lần chạy của vòng `r` (7.1: `path --rounds 1 --frames 60 --first-round r`)."""
    frames = ["--frames", str(K.FRAMES)] if kind == "path" else []
    return [*exe, kind, "--rounds", "1", *frames, "--first-round", str(r), "--msaa", K.MODE_FLAG[mode]]


def cmd_measure(args):
    if args.run not in K.RUNS:
        raise Stop(2, f"--run phải là một trong {K.RUNS}")
    if args.fake_counters and not args.fake:
        raise Stop(2, "--fake-counters chỉ dùng với --fake (lượt thật cần bộ đếm Windows)")
    tag = check_lock(args)
    sampler = make_sampler(args)
    path = open_log(args, f"rtx-{args.run}.log")
    env = child_env(args)
    # Mục 5 của Codex pathb9rtx-r2: ghim HEAD và băm nguồn TRƯỚC build; metadata ghi đúng phần đã ghim.
    pin = source_pin()
    if args.fake:
        exe = [sys.executable, FAKE_BIN]
        bin_sha = sha_or_dash(FAKE_BIN)
    else:
        if pin["tree_clean"] != 1 or pin["head"] is None:
            raise Stop(2, f"cây có thay đổi so với HEAD ở {CLEAN_PATHS} (hay không đọc được HEAD): commit hay bỏ trước "
                          f"khi đo")
        exe = [build()]
        bin_sha = sha_or_dash(exe[0])
    changed = pin_change(pin)
    if changed:
        raise Stop(2, f"HEAD hay nguồn đổi trong lúc build ({changed}): tệp chạy không chắc là của HEAD đã ghim")
    check = [*exe, "path-gpu", "--adapter-only", "--msaa", "off"]
    try:
        p = subprocess.run(check, capture_output=True, env=env, cwd=REPO, timeout=args.child_timeout)
    except subprocess.TimeoutExpired as e:
        raise Stop(2, f"kiểm adapter quá hạn: {e}") from e
    refusal = adapter_refusal(p.stdout, args.expect_adapter) if p.returncode == 0 else f"mã thoát {p.returncode}"
    log = Log(path)
    log.line(meta_line("measure", args.run, args, sampler, bin_sha, args.fake, tag, pin=pin))
    log.line(f"ADAPTER_CHECK begin argv={K.enc(shlex.join(check))}")
    log.raw(p.stdout)
    log.line(f"ADAPTER_CHECK end exit={p.returncode} stdout_sha256={hashlib.sha256(p.stdout).hexdigest()}")
    if refusal:
        log.line(f"REFUSED reason={K.enc(refusal)}")
        finish(log, path, "refused")
        raise Stop(3, f"TỪ CHỐI đo: {refusal}")
    nvsmi(log, "start")
    n, names = others(args.fake)
    log.line(f"OTHERS_START={n} names={names}")
    if n:
        say(f"CẢNH BÁO: có tiến trình build/bench khác ({names}); lượt này sẽ bị parser loại (7.1 Máy)")
    recheck_lock(log, path, args, tag, "start")
    children = 0
    for r in range(K.ROUNDS):
        snapshot(log, sampler, r, "start", children)
        for i, (mode, kind) in enumerate(K.schedule(r)):
            try:
                code, cpu = run_child(log, sampler, child_argv(exe, kind, r, mode), env, args.child_timeout, r, i,
                                      mode, kind)
            except Stop:
                finish(log, path, "failed")
                raise
            children += cpu
            sampler.children = children
            if code != 0:
                finish(log, path, "failed")
                raise Stop(4, f"vòng {r} lần {i} ({mode} {kind}) lỗi, mã {code}")
        snapshot(log, sampler, r, "done", children)
        nvsmi(log, f"round{r}")
        recheck_lock(log, path, args, tag, f"round{r}")
    n, names = others(args.fake)
    log.line(f"OTHERS_END={n} names={names}")
    recheck_lock(log, path, args, tag, "end")
    changed = pin_change(pin)
    if changed:
        finish(log, path, "failed")
        raise Stop(7, f"HEAD hay nguồn đổi giữa lượt ({changed}): số đo không gắn được với HEAD đã ghim")
    finish(log, path, "ok")
    return 0


def cmd_gauge(args):
    seconds = args.seconds
    if seconds != K.GAUGE_SECONDS and not args.fake:
        raise Stop(2, f"--seconds chỉ đổi được ở --fake (đăng ký: {K.GAUGE_SECONDS} s)")
    sampler = make_sampler(args)
    path = open_log(args, "rtx-gauge.log")
    log = Log(path)
    log.line(meta_line("gauge", "G", args, sampler, "-", args.fake, seconds=seconds))
    n, names = others(args.fake)
    log.line(f"OTHERS_START={n} names={names}")
    children = 0
    me = os.path.abspath(__file__)
    for r, k in enumerate(K.GAUGE_SPINNERS):
        spinners = []
        try:
            # Tạo từng tiến trình bận TRONG khối bảo vệ: tạo cái sau lỗi thì cái đã tạo vẫn bị dừng ở `except`.
            for _ in range(k):
                spinners.append(subprocess.Popen([sys.executable, me, "spin"]))
            sampler.set_external(k)
            time.sleep(0.5)
            log.line(f"== round {r} spinners {k}")
            snapshot(log, sampler, r, "start", children)
            argv = [sys.executable, me, "busy", "--seconds", str(seconds)]
            code, cpu = run_child(log, sampler, argv, None, max(60, 10 * seconds), r, 0, "-", "busy")
            children += cpu
            sampler.children = children
            snapshot(log, sampler, r, "done", children)
        except BaseException as e:
            stop_all(spinners)
            sampler.set_external(0)
            if isinstance(e, Stop):
                finish(log, path, "failed")
            raise
        # Tiến trình bận còn sót sẽ thành tải ngoài của vòng sau: không thu hồi được ⇒ dừng (mã 6), không đo tiếp.
        left = stop_all(spinners)
        sampler.set_external(0)
        if left:
            finish(log, path, "failed")
            raise Stop(6, f"không thu hồi được tiến trình bận của vòng {r} thước đo: {'; '.join(left)}")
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


def parser():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("measure", "gauge"):
        p = sub.add_parser(name)
        p.add_argument("--out", required=True)
        p.add_argument("--fake", action="store_true")
        p.add_argument("--expect-adapter", default="RTX 5060")
        p.add_argument("--lock-file", default=DEFAULT_LOCK)
        p.add_argument("--child-timeout", type=float, default=1800.0)
        p.add_argument("--fake-adapter", default="FAKE NVIDIA GeForce RTX 5060 (du lieu gia)")
        p.add_argument("--fake-gpu-ns", type=int, default=120_000)
        p.add_argument("--fake-seed", type=int, default=1)
        p.add_argument("--fake-load", type=float, default=0.05)
        p.add_argument("--fake-counters", action="store_true")
        if name == "measure":
            p.add_argument("--run", required=True)
        else:
            p.add_argument("--seconds", type=float, default=float(K.GAUGE_SECONDS))
    p = sub.add_parser("busy")
    p.add_argument("--seconds", type=float, required=True)
    sub.add_parser("spin")
    return ap


def main(argv=None):
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", newline="\n")
    args = parser().parse_args(argv)
    try:
        return {"measure": cmd_measure, "gauge": cmd_gauge, "busy": cmd_busy, "spin": cmd_spin}[args.cmd](args)
    except Stop as e:
        say(f"RTX_STOP code={e.code} reason={K.enc(str(e))}")
        print(f"lỗi: {e}", file=sys.stderr)
        return e.code


if __name__ == "__main__":
    sys.exit(main())
