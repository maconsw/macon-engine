"""Test của `gpulock.py` (khoá GPU của lượt đo thật WP-PATH b9; mục 1-5 của Codex pathb9rtx-r3).

- Đọc `ps` (POSIX, MSYS `-f`/`-l`), đổi pid Windows → pid MSYS (không gian pid ghi ở docstring của `gpulock`).
- `is_gpu_run`: dòng lệnh của gpu-run.sh với đúng tên lượt.
- BẢNG TRẠNG THÁI: mỗi trạng thái khoá sai × mỗi loại điểm kiểm (đầu lượt, trước/trong/sau kiểm adapter, trước vòng
  đầu, trước/trong/sau một lần chạy, giữa lượt, cuối lượt) chạy `run.main` thật (trong tiến trình, `--fake`) trên một
  "thế giới" giả (tệp khoá và bảng tiến trình) và so với MÔ HÌNH THAM CHIẾU viết độc lập: chuỗi thao tác (kiểm, tạo tiến
  trình dùng GPU, giám sát trong lúc nó chạy), mã thoát, mã lý do, điểm kiểm dừng, dòng `LOCK_CHECK` và `RTX_END`.
- GIÁM SÁT với tiến trình THẬT (mục 2 của Codex pathb9rtx-r4): khoá bị xoá hay đổi chủ khi một tiến trình dùng GPU giả
  đang chạy ⇒ driver dừng nó trong ≤ 3 s, mã 10; đột biến "không giám sát" phải đỏ.
- Kịch bản NGẪU NHIÊN: khoá đổi/mất/trở lại, chủ khoá chết/đổi ở điểm bất kỳ. Seed `RTX_LOCK_SEED`, số ca
  `RTX_LOCK_SCALE` (hệ số, mặc định 1 = 150 ca).
- ĐỘT BIẾN của `gpulock.py` và `run.py` (bỏ kiểm trước tạo tiến trình, bỏ kiểm chủ sống, đổi thứ tự...): mỗi đột biến
  phải bị bảng hay kịch bản ngẫu nhiên bắt.
- Tích hợp (POSIX, có `bash`): driver chạy dưới một `gpu-run.sh` giả (`STUB`, lấy/trả khoá như bản thật) với `ps` thật.

Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import contextlib
import io
import itertools
import os
import random
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import types
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gpulock as G  # noqa: E402
import kitlib as K  # noqa: E402
import run as R  # noqa: E402

REPO = os.path.normpath(os.path.join(HERE, "..", ".."))
BASH = shutil.which("bash")
POSIX_BASH = BASH is not None and sys.platform != "win32"

# --- gpu-run.sh giả ------------------------------------------------------------------------------------------------

# Cùng cách lấy và trả khoá như `pm/tools/gpu-run.sh` (noclobber, thẻ ghi lúc lấy khoá, chỉ xoá khoá còn là thẻ của nó);
# khác bản thật: đối số thứ tư là đường dẫn khoá (bản thật: timeout), không ghi log riêng, không đặt CARGO_*.
STUB = """#!/bin/bash
set -u
wt=$1; name=$2; cmd=$3; lock=$4
cd "$wt" || exit 2
tag="gpu-$name $(date +%H:%M:%S) pid=$$"
( set -o noclobber; echo "$tag" > "$lock" ) 2>/dev/null || exit 75
export MACON_GPU_LOCK="$lock" MACON_GPU_LOCK_TAG="$tag"
release_lock() { [ "$(cat "$lock" 2>/dev/null)" = "$tag" ] && rm -f "$lock"; }
trap release_lock EXIT
trap 'exit 130' INT TERM
timeout 600 bash -c "$cmd"
"""


def stub_path(folder):
    """Ghi `gpu-run.sh` giả vào `folder` (một lần) và trả đường dẫn."""
    path = os.path.join(folder, "gpu-run.sh")
    if not os.path.exists(path):
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(STUB)
    return path


def clean_env(env=None):
    """Môi trường của test không mang biến khoá vào driver: chỉ gpu-run.sh giả (hay `env` của test) đặt khoá."""
    return {**os.environ, G.LOCK_ENV: "", G.TAG_ENV: "", **(env or {})}


def under_stub(folder, name, cmd, lock, env=None, wait=True):
    """Chạy `cmd` (chuỗi shell, hay list ⇒ `shlex.join`) dưới gpu-run.sh giả, tên lượt `name`, khoá `lock`. `wait` ⇒
    `(mã thoát, stdout + stderr)`; không ⇒ `Popen` (nhóm tiến trình riêng, dừng bằng `stop_stub`)."""
    if not isinstance(cmd, str):
        cmd = shlex.join(cmd)
    argv = [BASH, stub_path(folder), REPO, name, cmd, lock]
    if not wait:
        return subprocess.Popen(argv, env=clean_env(env), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                start_new_session=True)
    p = subprocess.run(argv, capture_output=True, text=True, encoding="utf-8", timeout=900, env=clean_env(env))
    return p.returncode, p.stdout + p.stderr


def holder_cmd(stop):
    """Lệnh giữ khoá tới khi tệp `stop` xuất hiện (dừng sạch: gpu-run.sh giả thoát bình thường và trả khoá)."""
    return [sys.executable, "-c", "import os, sys, time\nwhile not os.path.exists(sys.argv[1]):\n    time.sleep(0.05)",
            stop]


def stop_stub(proc, stop):
    with open(stop, "w", encoding="utf-8"):
        pass
    try:
        proc.wait(timeout=60)
    except subprocess.TimeoutExpired:
        with contextlib.suppress(ProcessLookupError):
            os.killpg(proc.pid, signal.SIGKILL)
        proc.wait(timeout=60)


def driver_argv(*args):
    return [sys.executable, os.path.join(HERE, "run.py"), *args]


def dead_ps_pid():
    """pid (không gian của `ps` và `$$`) của một bash đã thoát."""
    out = subprocess.run([BASH, "-c", "echo $$"], capture_output=True, text=True, timeout=60).stdout
    return int(out.strip())


# --- Đọc ps, không gian pid, dòng lệnh -----------------------------------------------------------------------------

POSIX_PS = """    1     0 /sbin/init
  200     1 bash /opt/pm/tools/gpu-run.sh /w/x pathb9-rtx-p1 python run.py measure --run P1 5400
  300   200 timeout 5400 bash -c python run.py measure --run P1
  400   300 python run.py measure --run P1
  500     1
"""

# Dạng `ps -e -f` của MSYS (Git Bash): UID, PID, PPID, TTY, STIME (`HH:MM:SS` hay `Mon DD`), dòng lệnh không nháy.
MSYS_FULL = """     UID     PID    PPID  TTY        STIME COMMAND
       u     200       1 ?        17:10:35 bash /x/pm/tools/gpu-run.sh /x/wt pathb9-rtx-p1 python run.py 5400
  John D     300     200 ?          Dec 13 timeout 5400 bash -c python run.py
       u     400     300 ?        17:10:36 C:\\Py\\python.exe run.py measure --run P1
"""
MSYS_LONG = """      PID    PPID    PGID     WINPID   TTY         UID    STIME COMMAND
      200       1     200      58224  ?         197609 17:10:35 /usr/bin/bash
I     300     200     200      20520  ?         197609   Dec 13 /usr/bin/timeout
      400     300     200      51484  ?         197609 17:10:36 /c/Py/python
"""


class PsTest(unittest.TestCase):
    def test_posix(self):
        procs = G.parse_ps_posix(POSIX_PS)
        self.assertEqual(procs[400], (300, "python run.py measure --run P1"))
        self.assertEqual(procs[200][0], 1)
        self.assertEqual(procs[500], (1, ""))

    def test_msys_full(self):
        procs = G.parse_ps_msys_full(MSYS_FULL)
        self.assertEqual(sorted(procs), [200, 300, 400])
        self.assertEqual(procs[300], (200, "timeout 5400 bash -c python run.py"), "UID có khoảng trắng, STIME `Mon DD`")
        self.assertTrue(G.is_gpu_run(procs[200][1], "pathb9-rtx-p1"))

    def test_windows_pid_is_converted_to_the_msys_space(self):
        # Mục 5 của Codex pathb9rtx-r3: `os.getpid()` trên Windows là WINPID; thẻ và chuỗi PPID là pid MSYS.
        self.assertEqual(G.parse_ps_msys_long(MSYS_LONG), {58224: 200, 20520: 300, 51484: 400})
        self.assertEqual(G.msys_pid(MSYS_LONG, 51484), 400)
        self.assertIsNone(G.msys_pid(MSYS_LONG, 400), "pid MSYS không phải WINPID")
        self.assertIsNone(G.msys_pid(MSYS_LONG, 99999))

    def test_windows_table_joins_both_outputs(self):
        outs = {"-f": MSYS_FULL, "-l": MSYS_LONG}
        with mock.patch.object(G, "WINDOWS", True), mock.patch.object(G.os, "getpid", return_value=51484), \
                mock.patch.object(G, "run_ps", lambda *flags: outs[flags[-1]]):
            table = G.process_table()
            self.assertEqual(table.me, 400)
            self.assertEqual(G.ps_pid(51484), 400)
            self.assertEqual([p for p, _ in G.ancestors(table)], [400, 300, 200])
        with mock.patch.object(G, "WINDOWS", True), mock.patch.object(G, "run_ps", lambda *flags: None):
            self.assertIsNone(G.process_table())

    def test_posix_pid_space_is_the_identity(self):
        with mock.patch.object(G, "WINDOWS", False):
            self.assertEqual(G.ps_pid(1234), 1234)

    @unittest.skipUnless(POSIX_BASH, "cần bash POSIX")
    def test_live_table_sees_this_process_and_bash_pid(self):
        table = G.process_table()
        self.assertIsNotNone(table)
        self.assertEqual(table.me, os.getpid())
        self.assertIn(os.getpid(), table.procs)
        self.assertEqual(table.procs[os.getpid()][0], os.getppid())


class GpuRunCmdTest(unittest.TestCase):
    def test_accepted(self):
        for cmd in ["bash /x/pm/tools/gpu-run.sh /x/wt N python run.py", "/usr/bin/bash ./gpu-run.sh wt N",
                    "sh gpu-run.sh wt N x", "/opt/gpu-run.sh wt N", r"bash.exe C:\pm\gpu-run.sh D:\wt N 5400"]:
            with self.subTest(cmd):
                self.assertTrue(G.is_gpu_run(cmd, "N"))

    def test_refused(self):
        for cmd in ["bash /x/gpu-run.sh /x/wt M python", "bash -c gpu-run.sh wt N", "bash /x/other.sh wt N",
                    "python gpu-run.sh wt N", "bash /x/gpu-run.sh.bak wt N", "bash /x/gpu-run.sh wt", "",
                    "bash /x/gpu-run.sh N wt", "bash /x/my gpu-run.sh wt N"]:
            with self.subTest(cmd):
                self.assertFalse(G.is_gpu_run(cmd, "N"))


# --- Thế giới giả và mô hình tham chiếu ------------------------------------------------------------------------------

NAMES = ["pathb9-rtx-p1", "pathb9-rtx-p2", "x", "a.b-c_9"]
GOOD_CMDS = ["bash /opt/pm/tools/gpu-run.sh /w/wt {n} python run.py measure 5400", "/usr/bin/bash ./gpu-run.sh wt {n}",
             "bash.exe C:\\pm\\gpu-run.sh D:\\wt {n} python", "/opt/pm/gpu-run.sh /w {n} cmd"]
BAD_CMDS = ["bash -c gpu-run.sh /w {n}", "bash /opt/pm/tools/gpu-run.sh /w/wt {n}x python", "bash /opt/other.sh /w {n}",
            "python3 gpu-run.sh /w {n}", "pwsh -File run-impl.ps1 {n}", "bash /opt/gpu-run.sh {n} /w"]
# Sự kiện: tên → thay đổi trên trạng thái trừu tượng.
EVENTS = {
    "lose": {"lock": "absent"}, "steal": {"lock": "other"}, "kill_owner": {"owner": "dead"},
    "foreign_owner": {"owner": "not_ancestor"}, "wrong_cmd": {"owner": "not_gpu_run"}, "ps_fails": {"table": "bad"},
    "driver_gone": {"driver": "missing"}, "restore_lock": {"lock": "ok"},
    "restore": {"lock": "ok", "owner": "ok", "table": "ok", "driver": "ok"},
}
BAD_EVENTS = ["lose", "steal", "kill_owner", "foreign_owner", "wrong_cmd", "ps_fails", "driver_gone"]
GOOD_STATE = {"lock": "ok", "owner": "ok", "table": "ok", "driver": "ok"}


def reference_watch(st):
    """MÔ HÌNH THAM CHIẾU của lần giám sát trong lúc một tiến trình dùng GPU chạy: chỉ tệp khoá (có, đúng thẻ)."""
    return {"ok": None, "absent": "absent", "other": "other"}[st["lock"]]


def reference_code(st):
    """MÔ HÌNH THAM CHIẾU (đặc tả ở docstring của `gpulock`, viết lại độc lập trên trạng thái trừu tượng): mã lý do của
    điều đầu tiên sai, hay None nếu khoá đúng."""
    if st["lock"] != "ok":
        return {"absent": "absent", "other": "other"}[st["lock"]]
    if st["table"] != "ok":
        return "no_table"
    if st["owner"] == "dead":
        return "dead"
    if st["driver"] != "ok":
        return "no_driver"
    if st["owner"] != "ok":
        return st["owner"]
    return None


def spec_ops():
    """Chuỗi thao tác của một lượt đủ (tài liệu mục 3.3): điểm kiểm và tiến trình dùng GPU, theo thứ tự."""
    ops = [("check", "begin"), ("check", "pre_adapter"), ("spawn", "adapter"), ("watch", "during_adapter"),
           ("check", "post_adapter"), ("check", "start")]
    for r in range(K.ROUNDS):
        for i in range(len(K.schedule(r))):
            ops += [("check", f"pre_r{r}_{i}"), ("spawn", f"r{r}_{i}"), ("watch", f"during_r{r}_{i}"),
                    ("check", f"post_r{r}_{i}")]
        ops.append(("check", f"round{r}"))
    return ops + [("check", "end")]


OPS = spec_ops()
PRE_LOG = {"begin", "pre_adapter", "during_adapter", "post_adapter"}
RECORDED = re.compile(r"start|round[0-9]+|end")


def model(start, events):
    """Kết quả mong đợi: `(thao tác đã làm, mã thoát, mã lý do, điểm kiểm dừng, trạng thái khoá lúc dừng)`. Sự kiện ở
    chỉ số k xảy ra ngay trước thao tác k (giữa thao tác k − 1 và k)."""
    st, done = dict(start), []
    for k, op in enumerate(OPS):
        for ev in events.get(k, []):
            st.update(EVENTS[ev])
        done.append(op)
        if op[0] == "check":
            code = reference_code(st)
            if code:
                return done, 2 if op[1] in PRE_LOG else 5, code, op[1], st["lock"]
        if op[0] == "watch":
            code = reference_watch(st)
            if code:
                return done, 10, code, op[1], st["lock"]
    return done, 0, None, None, None


class World:
    """Tệp khoá và bảng tiến trình cụ thể dựng từ trạng thái trừu tượng (pid, tên, dòng lệnh ngẫu nhiên)."""

    def __init__(self, rng, start):
        self.rng = rng
        pids = rng.sample(range(2, 70000), 12)
        self.me, self.owner, self.top, self.foreign = pids[:4]
        self.chain = pids[4:4 + rng.randrange(0, 4)]
        self.noise = pids[8:]
        self.name = rng.choice(NAMES)
        h, m, s = rng.randrange(24), rng.randrange(60), rng.randrange(60)
        self.tag = f"gpu-{self.name} {h:02d}:{m:02d}:{s:02d} pid={self.owner}"
        self.other_tag = rng.choice([f"gpu-{self.name}x {h:02d}:{m:02d}:{s:02d} pid={self.owner}",
                                     f"gpu-{self.name} {h:02d}:{m:02d}:{s:02d} pid={self.owner + 1}",
                                     f"gpu-other {(h + 1) % 24:02d}:00:00 pid={self.foreign}", "", "gpu-x"])
        self.good_cmd = rng.choice(GOOD_CMDS).format(n=self.name)
        self.bad_cmd = rng.choice(BAD_CMDS).format(n=self.name)
        self.driver_missing = rng.choice(["none", "absent"])
        self.st = dict(start)

    def apply(self, ev):
        self.st.update(EVENTS[ev])

    def content(self):
        return {"ok": self.tag, "absent": None, "other": self.other_tag}[self.st["lock"]]

    def table(self):
        if self.st["table"] != "ok":
            return None
        procs = {p: (1, f"noise {p} gpu-run.sh") for p in self.noise}
        procs[self.top] = (1, "pwsh -File run-impl.ps1")
        links = [self.me, *self.chain]
        for child, parent in zip(links, links[1:]):
            procs[child] = (parent, f"bash -c python run.py {child}")
        last, owner = links[-1], self.st["owner"]
        if owner in ("ok", "not_gpu_run"):
            procs[last] = (self.owner, procs.get(last, (0, "python run.py"))[1])
            procs[self.owner] = (self.top, self.good_cmd if owner == "ok" else self.bad_cmd)
        elif owner == "dead":
            procs[last] = (1, procs.get(last, (0, "python run.py"))[1])
        else:  # not_ancestor: gpu-run.sh của thẻ còn chạy, chuỗi của driver đi qua tiến trình khác
            procs[last] = (self.foreign, procs.get(last, (0, "python run.py"))[1])
            procs[self.foreign] = (self.top, "bash /opt/pm/tools/gpu-run.sh /w other-run python")
            procs[self.owner] = (self.top, self.good_cmd)
        if self.me not in procs:
            procs[self.me] = (1, "python run.py")
        me = self.me
        if self.st["driver"] != "ok":
            if self.driver_missing == "none":
                me = None
            else:
                del procs[self.me]
        return G.Table(procs, me)


CONFIG = (b"PATHG config mode=path-gpu msaa=Off adapter=" + K.enc("NVIDIA GeForce RTX 5060").encode()
          + b" backend=unverified software_flag=0\nPATHG done\n")
PIN = {"head": "a" * 40, "tree": "b" * 40, "dirty": (), "rustc": "rustc", "cargo": "cargo", "workload": "f" * 64}
RUN_IDS = itertools.count()


def run_real(Rm, world, events, out):
    """`Rm.main measure --fake` trong tiến trình trên thế giới `world`; tiến trình con và lệnh phụ được thay bằng bản
    giả ghi lại thao tác. Trả `(thao tác, mã thoát, stderr)`."""
    Gm = Rm.G
    done = []

    def before(op):
        for ev in events.get(len(done), []):
            world.apply(ev)
        done.append(op)

    real_check, real_watch = Gm.Guard.check, Gm.Guard.watch

    def check(self, phase):
        before(("check", phase))
        return real_check(self, phase)

    def watch(self, phase):
        before(("watch", phase))
        return real_watch(self, phase)

    # Tiến trình giả: một lần giám sát trong lúc "chạy" (tiến trình thật: mỗi ≤ WATCH_PERIOD, `WatchTest`).
    def adapter(argv, env, timeout, watch):
        before(("spawn", "adapter"))
        watch()
        return 0, CONFIG

    def child(log, sampler, argv, env, timeout, r, i, mode, kind, watch):
        before(("spawn", f"r{r}_{i}"))
        watch()
        return 0, 0

    err = io.StringIO()
    argv = ["measure", "--fake", "--fake-counters", "--run", "P1", "--out", out, "--lock-file", "w.lock"]
    with mock.patch.object(Gm.Guard, "check", check), mock.patch.object(Gm.Guard, "watch", watch), \
            mock.patch.object(Rm, "adapter_check", adapter), \
            mock.patch.object(Rm, "run_child", child), mock.patch.object(Rm, "nvsmi", lambda log, phase: None), \
            mock.patch.object(Rm, "others", lambda fake: (0, "-")), mock.patch.object(Rm, "source_pin", lambda repo, exempt: PIN), \
            mock.patch.object(Rm, "power_plan", lambda: "-"), \
            mock.patch.object(Gm, "read_lock", lambda path: world.content()), \
            mock.patch.object(Gm, "process_table", world.table), \
            mock.patch.dict(os.environ, {G.TAG_ENV: world.tag}), \
            contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
        code = Rm.main(argv)
    return done, code, err.getvalue()


def mismatch(Rm, seed, start, events, tmp):
    """Chạy một kịch bản và so với mô hình; trả mô tả chỗ lệch (chữ) hay None."""
    world = World(random.Random(seed), start)
    out = os.path.join(tmp, f"s{seed}-{next(RUN_IDS)}")
    want_ops, want_code, want_reason, want_phase, want_lock = model(start, events)
    got_ops, code, err = run_real(Rm, world, events, out)
    where = f"seed={seed} start={start} events={events}"
    if got_ops != want_ops:
        n = next((k for k, (a, b) in enumerate(zip(got_ops, want_ops)) if a != b), min(len(got_ops), len(want_ops)))
        return f"{where}: thao tác lệch ở #{n}: có {got_ops[n:n + 3]}, cần {want_ops[n:n + 3]}"
    if code != want_code:
        return f"{where}: mã thoát {code}, cần {want_code} ({err.strip()[:300]})"
    log = os.path.join(out, "rtx-P1.log")
    if want_phase in PRE_LOG:
        m = re.search(r"điểm kiểm (\S+) \[lock:(\w+)\]", err)
        if not m or (m.group(1), m.group(2)) != (want_phase, want_reason):
            return f"{where}: lý do {m and m.groups()}, cần {(want_phase, want_reason)} ({err.strip()[:300]})"
        if os.path.exists(log):
            return f"{where}: mã {want_code} trước khi mở log nhưng đã ghi log"
        return None
    with open(log, encoding="utf-8") as f:
        text = f.read()
    checks = re.findall(r"(?m)^LOCK_CHECK phase=(\S+) tag=(\S+)$", text)
    recorded = [p for _, p in want_ops if _ == "check" and RECORDED.fullmatch(p)]
    if want_code == 0:
        if checks != [(p, K.enc(world.tag)) for p in recorded] or not text.endswith("\n") or \
                not re.search(r"\nRTX_END status=ok ended=\S+\n\Z", text):
            return f"{where}: log của lượt đúng sai: {checks}"
        return None
    m = re.search(r"điểm kiểm (\S+) \[lock:(\w+)\]", err)
    if not m or (m.group(1), m.group(2)) != (want_phase, want_reason):
        return f"{where}: lý do {m and m.groups()}, cần {(want_phase, want_reason)} ({err.strip()[:300]})"
    content = {"ok": world.tag, "absent": "", "other": world.other_tag}[want_lock]
    want_checks = [(p, K.enc(world.tag)) for p in recorded if p != want_phase] + [(want_phase, K.enc(content))]
    if checks != want_checks or not re.search(r"\nRTX_END status=failed ended=\S+\n\Z", text):
        return f"{where}: log của lượt dừng sai: {checks[-3:]}, cần {want_checks[-3:]}"
    return None


def table_cases():
    """BẢNG TRẠNG THÁI: lượt đúng, rồi mỗi trạng thái sai × mỗi loại điểm kiểm (sự kiện ngay trước điểm kiểm đó)."""
    points = {"đầu lượt": "begin", "trước kiểm adapter (khoá mất lúc build)": "pre_adapter",
              "trong lúc kiểm adapter (giám sát)": "during_adapter", "khi kiểm adapter vừa thoát": "post_adapter",
              "trước vòng đầu": "start", "trước một lần chạy": "pre_r2_3",
              "trong một lần chạy (giám sát)": "during_r2_3", "khi một lần chạy vừa thoát": "post_r2_3",
              "giữa lượt (sau vòng)": "round2", "cuối lượt": "end"}
    index = {op[1]: k for k, op in enumerate(OPS) if op[0] in ("check", "watch")}
    cases = [("đúng", "-", {})]
    for ev in BAD_EVENTS:
        for label, phase in points.items():
            cases.append((ev, label, {index[phase]: [ev]}))
    # Khoá mất rồi trở lại GIỮA hai lần kiểm: không lần kiểm nào thấy (giới hạn đã ghi trong docstring của gpulock):
    # nay khoảng đó chỉ còn là lúc tạo tiến trình (giữa `pre_` và lần giám sát đầu).
    k = index["during_r1_1"]
    cases.append(("lose+restore_lock", "giữa kiểm trước và lần giám sát đầu", {k - 1: ["lose"], k: ["restore_lock"]}))
    # Khoá mất trong lúc chạy rồi trở lại trước khi tiến trình thoát: trước đây lọt (chỉ kiểm trước/sau), nay giám sát
    # bắt (mã 10).
    cases.append(("lose+restore_lock", "trong lúc chạy, trở lại trước khi thoát", {k: ["lose"], k + 1: ["restore_lock"]}))
    return cases


def random_case(rng, n_ops):
    start = dict(GOOD_STATE)
    if rng.random() < 0.15:
        start.update(EVENTS[rng.choice(BAD_EVENTS)])
    events = {}
    for _ in range(rng.randrange(0, 5)):
        ev = rng.choice(BAD_EVENTS + ["restore", "restore_lock"])
        events.setdefault(rng.randrange(0, n_ops + 1), []).append(ev)
    return start, events


SEED = int(os.environ.get("RTX_LOCK_SEED", "20261221"))
N_RANDOM = 150 * max(1, int(os.environ.get("RTX_LOCK_SCALE", "1")))


def scenarios():
    """Mọi kịch bản: `(seed của thế giới, trạng thái đầu, sự kiện)`; bảng trước, ngẫu nhiên sau."""
    out = [(SEED + i, dict(GOOD_STATE), ev) for i, (_, _, ev) in enumerate(table_cases())]
    rng = random.Random(SEED)
    for i in range(N_RANDOM):
        start, events = random_case(rng, len(OPS))
        out.append((SEED + 1000 + i, start, events))
    return out


class LockModelTest(unittest.TestCase):
    """Bảng trạng thái và kịch bản ngẫu nhiên: `run.py` + `gpulock.py` thật so với mô hình tham chiếu."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rtx-lock-")
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_state_table(self):
        cases = table_cases()
        self.assertEqual(len(cases), 1 + 7 * 10 + 2)
        for i, (ev, label, events) in enumerate(cases):
            with self.subTest(event=ev, point=label):
                self.assertIsNone(mismatch(R, SEED + i, dict(GOOD_STATE), events, self.tmp))

    def test_random_scenarios(self):
        all_cases = scenarios()[len(table_cases()):]
        codes = {}
        for seed, start, events in all_cases:
            problem = mismatch(R, seed, start, events, self.tmp)
            self.assertIsNone(problem)
            _, code, reason, phase, _ = model(start, events)
            codes[(code, reason)] = codes.get((code, reason), 0) + 1
        # Kịch bản ngẫu nhiên phải phủ: lượt đúng, mọi mã lý do, cả hai mã thoát của khoá sai.
        self.assertIn((0, None), codes)
        self.assertEqual({r for _, r in codes if r}, set(G.ORDER))
        self.assertTrue({2, 5, 10} <= {c for c, _ in codes})
        print(f"\nLOCK_MODEL table={len(table_cases())} random={len(all_cases)} seed={SEED} "
              f"outcomes={sorted(codes.items(), key=str)}", file=sys.stderr)

    def test_reference_order_matches_the_module(self):
        # Thứ tự lý do của mô hình (viết tay) và của mô-đun phải là một đặc tả.
        order = []
        st = {"lock": "absent", "table": "bad", "owner": "dead", "driver": "missing"}
        for field, good in [("lock", "ok"), ("table", "ok"), ("owner", "not_ancestor"), ("driver", "ok"),
                            ("owner", "not_gpu_run"), ("owner", "ok")]:
            order.append(reference_code(st))
            st[field] = good
        self.assertEqual(order, ["absent", "no_table", "dead", "no_driver", "not_ancestor", "not_gpu_run"])
        self.assertEqual([c for c in G.ORDER if c != "other"], order)


# --- Đột biến ------------------------------------------------------------------------------------------------------

MUTANTS = [
    ("gpulock.py", "bỏ kiểm trước khi tạo tiến trình",
     '        self.check(f"pre_{label}")\n        result = spawn(', "        result = spawn("),
    ("gpulock.py", "đổi thứ tự: tạo tiến trình rồi mới kiểm",
     '        self.check(f"pre_{label}")\n        result = spawn(lambda: self.watch(f"during_{label}"))\n',
     '        result = spawn(lambda: self.watch(f"during_{label}"))\n        self.check(f"pre_{label}")\n'),
    ("gpulock.py", "không giám sát khoá trong lúc tiến trình chạy (lỗi r4 mục 2)",
     'spawn(lambda: self.watch(f"during_{label}"))', "spawn(lambda: None)"),
    ("gpulock.py", "giám sát không so nội dung tệp khoá", "        bad = _content_problem(self.path, self.tag, content)\n"
     "        if bad:\n", "        bad = None\n        if bad:\n"),
    ("run.py", "khoá mất trong lúc chạy trả mã 5 như lần kiểm khác", "    during = e.phase.startswith(\"during_\")\n",
     "    during = False\n"),
    ("gpulock.py", "bỏ kiểm sau khi tiến trình thoát", '        self.check(f"post_{label}")\n', ""),
    ("gpulock.py", "bỏ kiểm chủ khoá còn sống", "    if pid not in procs:\n", "    if False:\n"),
    ("gpulock.py", "chỉ kiểm chủ khoá ở lần đầu (giữa lượt chỉ so nội dung, lỗi r3 mục 3)",
     "        verdict = verify(self.path, self.tag)\n",
     "        verdict = verify(self.path, self.tag) if phase == 'begin' else (_content_problem(self.path, self.tag, "
     "read_lock(self.path)) or Verdict(None, '', read_lock(self.path)))\n"),
    ("gpulock.py", "bỏ kiểm tổ tiên", "    while p != pid:\n", "    while False:\n"),
    ("gpulock.py", "bỏ kiểm dòng lệnh gpu-run.sh", "    if not is_gpu_run(procs[pid][1], name):\n", "    if False:\n"),
    ("gpulock.py", "bỏ kiểm nội dung tệp khoá", "    if content != tag:\n", "    if False:\n"),
    ("run.py", "kiểm adapter không qua with_gpu_lock (lỗi r3 mục 2)",
     '    code, stdout = gpu_process(lot, "adapter", lambda watch: adapter_check(check, env, args.child_timeout, watch))\n',
     "    code, stdout = adapter_check(check, env, args.child_timeout, lambda: None)\n"),
    ("run.py", "lần chạy không qua with_gpu_lock", '                code, cpu = gpu_process(lot, f"r{r}_{i}", one)\n',
     "                code, cpu = one(lambda: None)\n"),
    ("run.py", "bỏ điểm kiểm giữa lượt", '        checkpoint(lot, f"round{r}")\n', ""),
    ("run.py", "bỏ điểm kiểm đầu lượt", '    checkpoint(lot, "begin")\n', ""),
    ("run.py", "khoá sai sau khi mở log vẫn trả mã 2", "    if lot.log is None:\n", "    if True:\n"),
]


def load_mutant(file, old, new):
    path = os.path.join(HERE, file)
    with open(path, encoding="utf-8") as f:
        src = f.read()
    if src.count(old) != 1:
        raise AssertionError(f"{file}: mẫu đột biến xuất hiện {src.count(old)} lần: {old!r}")
    mod = types.ModuleType(f"{file[:-3]}_mutant")
    mod.__file__ = path
    exec(compile(src.replace(old, new), path, "exec"), mod.__dict__)  # noqa: S102 - mã của chính kit
    return mod


class LockMutationTest(unittest.TestCase):
    """Mỗi đột biến phải bị bảng trạng thái hay kịch bản ngẫu nhiên bắt (dừng ở kịch bản đầu tiên lệch)."""

    def test_every_mutant_is_killed(self):
        tmp = tempfile.mkdtemp(prefix="rtx-lockmut-")
        self.addCleanup(shutil.rmtree, tmp, True)
        cases = scenarios()
        seed, start, events = cases[0]
        self.assertIsNone(mismatch(R, seed, start, events, tmp), "bản gốc phải khớp: ca kiểm hỏng không được tính là bắt")
        summary = []
        for file, label, old, new in MUTANTS:
            with self.subTest(label):
                mod = load_mutant(file, old, new)
                if file == "gpulock.py":
                    Rm = R
                    ctx = mock.patch.object(R, "G", mod)
                else:
                    Rm, ctx = mod, contextlib.nullcontext()
                killed = None
                with ctx:
                    for n, (seed, start, events) in enumerate(cases):
                        try:
                            problem = mismatch(Rm, seed, start, events, tmp)
                        except Exception as e:  # noqa: BLE001 - đột biến làm driver lỗi cũng là bị bắt
                            problem = f"ngoại lệ {type(e).__name__}: {e}"
                        if problem:
                            killed = (n, problem)
                            break
                self.assertIsNotNone(killed, f"đột biến sống: {label}")
                summary.append(f"{label}: kịch bản #{killed[0]}")
        print("\nLOCK_MUTANTS " + str(len(summary)) + "/" + str(len(MUTANTS)) + " bị bắt: " + " | ".join(summary),
              file=sys.stderr)


# --- Giám sát với tiến trình thật ----------------------------------------------------------------------------------

# Tiến trình "dùng GPU" giả của lần chạy vòng 1, lần 2: đổi tệp khoá (xoá hay ghi thẻ khác), ghi giờ lúc đó, rồi ngủ
# 120 s. Driver phải thấy khoá mất ở lần giám sát kế (≤ WATCH_PERIOD) và dừng nó.
SLEEPER = """import os, sys, time
lock, action, stamp = sys.argv[1:4]
if action == "remove":
    os.remove(lock)
else:
    with open(lock, "w", encoding="utf-8") as f:
        f.write("gpu-intruder 12:40:00 pid=77\\n")
with open(stamp, "w", encoding="utf-8") as f:
    f.write(repr(time.time()))
time.sleep(120)
"""
WATCH_TARGET = (1, 2)  # (vòng, lần chạy) của tiến trình giả
WATCH_BUDGET = 3.0  # giây từ lúc khoá đổi tới khi driver đã dừng tiến trình và thoát


def watch_problem(Rm, Gm, tmp, action, child_timeout=60):
    """`Rm.main measure --fake` với khoá đúng (bảng tiến trình giả), lần chạy `WATCH_TARGET` là `SLEEPER`. Trả mô tả
    chỗ sai hay None: cần mã 10, dừng trong `WATCH_BUDGET`, tiến trình giả đã chết, log có `LOCK_CHECK` của
    `during_r1_2` và `RTX_END status=failed`, không có `RUN_END` của lần chạy đó."""
    tag = "gpu-pathb9-rtx-p1 12:34:56 pid=4000"
    table = G.Table({4000: (1, "bash /pm/gpu-run.sh /wt pathb9-rtx-p1 python run.py"), 4001: (4000, "python")}, 4001)
    lock = os.path.join(tmp, f"{action}.lock")
    with open(lock, "w", encoding="utf-8") as f:
        f.write(tag + "\n")
    stamp, out = os.path.join(tmp, f"{action}.stamp"), os.path.join(tmp, f"{action}-out")
    real_argv, real_popen, created = Rm.child_argv, subprocess.Popen, []

    def child_argv(exe, kind, r, mode):
        if (r, Rm.K.schedule(r).index((mode, kind))) == WATCH_TARGET:
            return [sys.executable, "-c", SLEEPER, lock, action, stamp]
        return real_argv(exe, kind, r, mode)

    class Recording(real_popen):
        def __init__(self, args, *a, **kw):
            super().__init__(args, *a, **kw)
            created.append(self)

    argv = ["measure", "--fake", "--fake-counters", "--run", "P1", "--out", out, "--lock-file", lock,
            "--child-timeout", str(child_timeout)]
    err = io.StringIO()
    try:
        with mock.patch.dict(os.environ, {G.TAG_ENV: tag}), mock.patch.object(Rm, "child_argv", child_argv), \
                mock.patch.object(Rm.subprocess, "Popen", Recording), \
                mock.patch.object(Gm, "process_table", lambda: table), \
                mock.patch.object(Rm, "nvsmi", lambda log, phase: None), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
            code = Rm.main(argv)
        done = time.time()
        # Ghi NGAY khi driver trả về, trước phần dọn của test: `poll`/`kill`/`wait` ở dưới tự thu hồi tiến trình mà driver
        # bỏ sót. Đọc thuộc tính `returncode`, không gọi `poll` (nó cũng thu hồi).
        unreaped = [p.pid for p in created if p.returncode is None]
    finally:
        for p in created:
            if p.poll() is None:
                p.kill()
                p.wait(timeout=60)
    sleepers = [p for p in created if SLEEPER in p.args]
    if code != 10:
        return f"{action}: mã {code}, cần 10 ({err.getvalue().strip()[-300:]})"
    with open(stamp, encoding="utf-8") as f:
        elapsed = done - float(f.read())
    if elapsed > WATCH_BUDGET:
        return f"{action}: dừng sau {elapsed:.2f} s, cần ≤ {WATCH_BUDGET} s"
    if len(sleepers) != 1 or unreaped:
        return f"{action}: driver trả về khi {unreaped} chưa bị dừng và thu hồi ({len(sleepers)} tiến trình giả)"
    with open(os.path.join(out, "rtx-P1.log"), encoding="utf-8") as f:
        text = f.read()
    r, i = WATCH_TARGET
    if f"\nLOCK_CHECK phase=during_r{r}_{i} tag=" not in text or f"RUN_END round={r} run={i} " in text or \
            not re.search(r"\nRTX_END status=failed ended=\S+\n\Z", text) or "[lock:" not in err.getvalue():
        return f"{action}: log hay thông báo của lượt dừng sai"
    return None


# Đột biến chỉ thấy được với tiến trình thật (tiến trình giả của mô hình tự gọi `watch` một lần).
WATCH_MUTANTS = [
    ("gpulock.py", "không giám sát khoá trong lúc tiến trình chạy (lỗi r4 mục 2)",
     'spawn(lambda: self.watch(f"during_{label}"))', "spawn(lambda: None)"),
    ("run.py", "chờ tiến trình không gọi watch", "        watch()\n        left = deadline", "        left = deadline"),
    ("run.py", "chờ cả hạn một lần, không chia lát", "tree.communicate(timeout=min(G.WATCH_PERIOD, left))",
     "tree.communicate(timeout=left)"),
    ("run.py", "khoá mất nhưng không thu hồi tiến trình", "        left, cleanup = self.stop()\n",
     "        left, cleanup = [], []\n"),
]


class WatchTest(unittest.TestCase):
    """Mục 2 của Codex pathb9rtx-r4: khoá bị xoá hay đổi chủ khi một tiến trình dùng GPU (giả) đang chạy ⇒ driver dừng
    cây tiến trình trong ≤ 3 s, mã 10."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rtx-watch-")
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_watch_period_is_at_most_two_seconds(self):
        self.assertLessEqual(G.WATCH_PERIOD, 2.0)

    def test_lock_lost_while_a_gpu_process_runs_stops_it(self):
        for action in ("remove", "steal"):
            with self.subTest(action):
                self.assertIsNone(watch_problem(R, G, self.tmp, action))

    def test_mutants_without_monitoring_are_red(self):
        for file, label, old, new in WATCH_MUTANTS:
            with self.subTest(label):
                mod = load_mutant(file, old, new)
                tmp = tempfile.mkdtemp(dir=self.tmp)
                with mock.patch.object(R, "G", mod) if file == "gpulock.py" else contextlib.nullcontext():
                    Rm, Gm = (R, mod) if file == "gpulock.py" else (mod, G)
                    # Hạn ngắn: đột biến chỉ dừng tiến trình giả khi hết hạn (mã 4).
                    problem = watch_problem(Rm, Gm, tmp, "steal", child_timeout=6)
                self.assertIsNotNone(problem, f"đột biến sống: {label}")
                print(f"\nWATCH_MUTANT {label}: {problem}", file=sys.stderr)


# --- Tích hợp: gpu-run.sh giả, `ps` thật ----------------------------------------------------------------------------


@unittest.skipUnless(POSIX_BASH, "cần bash POSIX (home1); Windows: kịch bản kiểm tay ở tài liệu mục 7")
class StubIntegrationTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rtx-stub-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.lock = os.path.join(self.tmp, "gpu.lock")
        self.out = os.path.join(self.tmp, "out")

    def test_fake_run_under_gpu_run_passes_and_lock_is_released(self):
        code, text = under_stub(self.tmp, "pathb9-rtx-p1", driver_argv(
            "measure", "--fake", "--fake-counters", "--run", "P1", "--out", self.out), self.lock)
        self.assertEqual(code, 0, text)
        with open(os.path.join(self.out, "rtx-P1.log"), encoding="utf-8") as f:
            log = f.read()
        tag = K.dec(re.search(r" lock_tag=(\S+) ", log).group(1))
        self.assertRegex(tag, r"^gpu-pathb9-rtx-p1 [0-9:]{8} pid=[0-9]+$")
        phases = re.findall(r"(?m)^LOCK_CHECK phase=(\S+) tag=(\S+)$", log)
        self.assertEqual(phases, [(p, K.enc(tag)) for p in ["start", *(f"round{r}" for r in range(5)), "end"]])
        self.assertFalse(os.path.exists(self.lock), "gpu-run.sh giả trả khoá; driver không giữ hay xoá khoá")

    def test_lock_status_under_gpu_run(self):
        code, text = under_stub(self.tmp, "lockcheck", driver_argv("lock-status"), self.lock)
        self.assertEqual(code, 0, text)
        self.assertIn("LOCK_STATUS code=ok", text)
        self.assertRegex(text, r"chain pid=[0-9]+ cmd='[^']*gpu-run\.sh [^']* lockcheck ")

    def test_live_gpu_run_that_is_not_an_ancestor_is_refused(self):
        stop = os.path.join(self.tmp, "stop")
        holder = under_stub(self.tmp, "holder", holder_cmd(stop), self.lock, wait=False)
        self.addCleanup(stop_stub, holder, stop)
        for _ in range(200):
            tag = G.read_lock(self.lock)
            if tag:
                break
            time.sleep(0.05)
        self.assertRegex(tag or "", r"^gpu-holder ")
        p = subprocess.run(driver_argv("measure", "--fake", "--fake-counters", "--run", "P1", "--out", self.out,
                                       "--lock-file", self.lock), capture_output=True, text=True, encoding="utf-8",
                           timeout=300, env=clean_env({G.TAG_ENV: tag}))
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
        self.assertIn("[lock:not_ancestor]", p.stderr)
        self.assertEqual(G.read_lock(self.lock), tag, "driver không đụng khoá của lượt khác")

    def test_ancestor_that_is_not_gpu_run_is_refused(self):
        # Một bash cha tự ghi thẻ đúng dạng với `$$` của nó và xuất biến (giả gpu-run.sh): tổ tiên còn sống, nhưng
        # dòng lệnh không phải gpu-run.sh ⇒ từ chối (mục 1 của Codex pathb9rtx-r3).
        drv = shlex.join(driver_argv("measure", "--fake", "--fake-counters", "--run", "P1", "--out", self.out,
                                     "--lock-file", self.lock))
        script = (f'tag="gpu-pathb9-rtx-p1 12:00:00 pid=$$"; echo "$tag" > {shlex.quote(self.lock)}; '
                  f'export MACON_GPU_LOCK_TAG="$tag"; {drv}; exit $?')
        p = subprocess.run([BASH, "-c", script], capture_output=True, text=True, encoding="utf-8", timeout=300,
                           env=clean_env())
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
        self.assertIn("[lock:not_gpu_run]", p.stderr)

    def test_stale_lock_with_a_dead_holder_is_refused(self):
        tag = f"gpu-pathb9-rtx-p1 12:34:56 pid={dead_ps_pid()}"
        with open(self.lock, "w", encoding="utf-8") as f:
            f.write(tag + "\n")
        p = subprocess.run(driver_argv("measure", "--fake", "--fake-counters", "--run", "P1", "--out", self.out,
                                       "--lock-file", self.lock), capture_output=True, text=True, encoding="utf-8",
                           timeout=300, env=clean_env({G.TAG_ENV: tag}))
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
        self.assertIn("[lock:dead]", p.stderr)

    def test_second_gpu_run_waits_for_the_lock(self):
        # Khoá nguyên tử của gpu-run.sh (noclobber): khoá đang giữ ⇒ lượt thứ hai không lấy được (giả: thoát 75).
        stop = os.path.join(self.tmp, "stop")
        holder = under_stub(self.tmp, "holder", holder_cmd(stop), self.lock, wait=False)
        self.addCleanup(stop_stub, holder, stop)
        for _ in range(200):
            if G.read_lock(self.lock):
                break
            time.sleep(0.05)
        code, text = under_stub(self.tmp, "second", driver_argv("lock-status"), self.lock)
        self.assertEqual(code, 75, text)
        self.assertRegex(G.read_lock(self.lock), r"^gpu-holder ")


if __name__ == "__main__":
    unittest.main()
