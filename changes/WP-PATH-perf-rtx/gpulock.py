"""Khoá GPU của lượt đo thật WP-PATH b9 (issue #177; tài liệu `changes/WP-PATH-perf-rtx.md` mục 3.3 và 7).

Đây là NƠI DUY NHẤT của kit kiểm khoá (mục 1-3 của Codex pathb9rtx-r3). `run.py` không đọc tệp khoá hay bảng tiến
trình ở chỗ nào khác: nó tạo một `Guard` đầu lượt, gọi `Guard.check` ở các điểm kiểm (đầu lượt, trước vòng đầu, sau
mỗi vòng, cuối lượt), và chạy MỌI tiến trình dùng GPU qua `Guard.with_gpu_lock`: kiểm khoá NGAY TRƯỚC khi tạo tiến
trình, GIÁM SÁT khoá trong lúc nó chạy (`Guard.watch`, mỗi ≤ `WATCH_PERIOD` giây) và kiểm lại NGAY SAU khi nó thoát.

GIÁM SÁT (mục 2 của Codex pathb9rtx-r4). Kiểm trước và sau một mình để lọt trường hợp khoá mất khi tiến trình đang
chạy: tiến trình GPU chạy tiếp tới khi thoát, và một gpu-run.sh khác có thể đã lấy khoá và chạy cùng lúc. Vì vậy
`with_gpu_lock` đưa cho `spawn` một hàm `watch`; người chờ tiến trình (`run.wait_watched`) gọi nó giữa các lát chờ
≤ `WATCH_PERIOD` (1 s); khoá mất hay đổi chủ ⇒ `LockLost` ở điểm kiểm `during_<label>`, người gọi dừng cả cây tiến
trình (`run.child_scope`) rồi thoát với mã riêng (10). `watch` chỉ đọc tệp khoá (`absent`/`other`), không đọc bảng tiến
trình: một gpu-run.sh khác chỉ chạy lệnh của nó SAU khi tạo tệp khoá nguyên tử (noclobber), việc chỉ làm được khi tệp
đã mất, nên mọi lượt khác cùng dùng GPU đều làm tệp khoá mất hay đổi nội dung trước, và `watch` thấy trong ≤ 1 s.
Chủ khoá chết mà tệp còn nguyên thì không ai lấy được khoá (không chạy song song được); lần kiểm đủ ngay sau khi tiến
trình thoát (`post_<label>`) bắt nó (`dead`). Đọc bảng tiến trình mỗi giây (hai lần `ps` trên Windows) thì thêm tải
CPU vào chính vòng đo, nên không làm.

`pm/tools/gpu-run.sh` lấy khoá NGUYÊN TỬ (noclobber: tạo tệp độc quyền), ghi thẻ `gpu-<tên> HH:MM:SS pid=<pid>` (`pid`
là `$$` của chính gpu-run.sh) lúc lấy khoá, xuất `MACON_GPU_LOCK` (đường dẫn) và `MACON_GPU_LOCK_TAG` (thẻ), và chỉ xoá
khoá khi nội dung vẫn là thẻ của nó. Driver không tạo, sửa hay xoá khoá.

Mỗi lần kiểm (`verify`) xác minh ĐỦ các điều sau, theo thứ tự này; điều đầu tiên sai là lý do (mã ổn định, test so mã):

| mã | điều kiện sai |
|---|---|
| `absent` | không có tệp khoá (hay không đọc được) |
| `other` | nội dung tệp (bỏ khoảng trắng cuối) khác thẻ của lượt |
| `no_table` | không đọc được bảng tiến trình (`ps`) |
| `dead` | tiến trình `pid=` của thẻ không còn trong bảng |
| `no_driver` | không thấy driver trong bảng (Windows: driver không chạy từ bash của MSYS) |
| `not_ancestor` | tiến trình `pid=` còn sống nhưng không phải tổ tiên (cha, ông...) của driver |
| `not_gpu_run` | dòng lệnh của nó không phải `[bash|sh] .../gpu-run.sh <worktree> <tên>` với `<tên>` của thẻ |

Sau khi đọc bảng, tệp khoá được đọc LẠI và phải vẫn đúng thẻ (`absent`/`other`): khoá đổi trong lúc đọc bảng không lọt.
Lần giám sát (`watch`) chỉ xét hai điều đầu (`absent`, `other`).

Không gian pid (mục 5 của Codex pathb9rtx-r3):
- POSIX (home1): một không gian. `$$`, `os.getpid()`, `Popen.pid` và cột của `ps -A -ww -o pid=,ppid=,args=` là
  cùng số (`-ww`: dòng lệnh không bị cắt).
- Windows (Git Bash, MSYS): `$$` của gpu-run.sh (pid trong thẻ) và cột PID/PPID của `ps -e -f`, `ps -e -l` là pid MSYS;
  `os.getpid()` và `Popen.pid` của Python trên Windows là pid Windows (cột WINPID của `ps -e -l`). Driver đổi pid
  Windows của chính nó sang pid MSYS bằng `msys_pid` (bảng WINPID → PID của `ps -e -l`), rồi đi chuỗi PPID của
  `ps -e -f` (cùng không gian với thẻ). `ps_pid` đổi một pid của Python sang không gian của `ps` (test dùng nó).

Giới hạn đã biết (KHÔNG phải bảo đảm): driver không chứng minh được quyền sở hữu khoá theo nghĩa mật mã. Nó tin khoá
khi thẻ khớp biến môi trường, tiến trình `pid=` còn sống, là tổ tiên của driver và có dòng lệnh của gpu-run.sh với đúng
tên lượt. Ai đó tự ghi một thẻ khớp biến môi trường và chạy driver dưới một script tên `gpu-run.sh` (hay dưới chính
gpu-run.sh với một tệp khoá do tay ghi) thì driver vẫn tin. Cách phát hiện lách: `results/gpu-<tên>.log` của gpu-run.sh
thật phải có cho đúng tên và giờ trong thẻ (`RTX_META lock_tag=`), và tệp khoá chỉ do gpu-run.sh tạo nguyên tử. Khoá
mất rồi trở lại đúng thẻ GIỮA hai lần kiểm thì không thấy được (không có lần kiểm nào rơi vào khoảng đó): khi một tiến
trình dùng GPU đang chạy, khoảng đó là ≤ `WATCH_PERIOD`, cộng thời gian tạo tiến trình (giữa `pre_<label>` và lần giám
sát đầu). Khi khoá mất thật, hai lượt có thể cùng dùng GPU trong tối đa `WATCH_PERIOD` cộng thời gian dừng cây tiến
trình.
"""

import collections
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sysquery as Q  # noqa: E402

LOCK_ENV = "MACON_GPU_LOCK"
TAG_ENV = "MACON_GPU_LOCK_TAG"
# Dạng thẻ của `gpu-run.sh`: `tag="gpu-$name $(date +%H:%M:%S) pid=$$"`. Nhóm 1: tên lượt; nhóm 2: pid.
TAG = re.compile(r"gpu-(\S+) [0-9]{2}:[0-9]{2}:[0-9]{2} pid=([0-9]+)")

ABSENT, OTHER, NO_TABLE, DEAD, NO_DRIVER, NOT_ANCESTOR, NOT_GPU_RUN = (
    "absent", "other", "no_table", "dead", "no_driver", "not_ancestor", "not_gpu_run")
# Thứ tự kiểm (bảng ở docstring); test mô hình dùng nó để chọn lý do khi nhiều điều cùng sai.
ORDER = [ABSENT, OTHER, NO_TABLE, DEAD, NO_DRIVER, NOT_ANCESTOR, NOT_GPU_RUN]
SHELLS = {"bash", "sh", "bash.exe", "sh.exe"}
WINDOWS = sys.platform == "win32"
# Giây giữa hai lần giám sát khoá khi một tiến trình dùng GPU đang chạy (`Guard.watch`; yêu cầu ≤ 2 s).
WATCH_PERIOD = 1.0

# `procs`: {pid: (pid cha, dòng lệnh)} trong không gian pid của thẻ; `me`: pid của driver trong không gian đó (None nếu
# không thấy).
Table = collections.namedtuple("Table", "procs me")


def read_lock(path):
    """Nội dung tệp khoá, bỏ khoảng trắng cuối (`echo` của gpu-run.sh thêm LF); None nếu không có tệp hay không đọc
    được. CHỈ đọc."""
    if not path:
        return None
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            return f.read().rstrip()
    except OSError:
        return None


def run_ps(*flags):
    """stdout của `ps <flags>`, hay None nếu truy vấn không chứng minh được là đã thành công (`sysquery.ask`: không chạy
    được, quá hạn, mã khác 0, có stderr, stdout rỗng hay cụt); người gọi từ chối khoá (`no_table`)."""
    try:
        return Q.ask(["ps", *flags], timeout=60)
    except Q.QueryError:
        return None


_POSIX_ROW = re.compile(r"\s*([0-9]+)\s+([0-9]+)(?:\s(.*))?")
# `ps -f` của MSYS: UID (có thể có khoảng trắng), PID, PPID, TTY, STIME (`HH:MM:SS` hay `Mon DD`), dòng lệnh.
_MSYS_FULL_ROW = re.compile(r"\s*\S.*?\s+([0-9]+)\s+([0-9]+)\s+\S+\s+(?:[0-9]{2}:[0-9]{2}:[0-9]{2}|[A-Za-z]{3}\s+[0-9]{1,2})"
                            r"\s(.*)")
# `ps -l` của MSYS: [trạng thái một chữ] PID, PPID, PGID, WINPID, ...
_MSYS_LONG_ROW = re.compile(r"\s*(?:[A-Z]\s+)?([0-9]+)\s+([0-9]+)\s+([0-9]+)\s+([0-9]+)\s")


def parse_ps_posix(text):
    """`ps -A -ww -o pid=,ppid=,args=` ⇒ {pid: (ppid, dòng lệnh)}. Dòng không đọc được bị bỏ (chỉ có thể làm thiếu tiến
    trình, tức từ chối, không bao giờ làm nhận)."""
    procs = {}
    for line in text.splitlines():
        m = _POSIX_ROW.fullmatch(line)
        if m:
            procs[int(m.group(1))] = (int(m.group(2)), (m.group(3) or "").strip())
    return procs


def parse_ps_msys_full(text):
    """`ps -e -f` của MSYS ⇒ {pid MSYS: (ppid MSYS, dòng lệnh)}; dòng tiêu đề và dòng không đọc được bị bỏ."""
    procs = {}
    for line in text.splitlines():
        m = _MSYS_FULL_ROW.fullmatch(line)
        if m:
            procs[int(m.group(1))] = (int(m.group(2)), m.group(3).strip())
    return procs


def parse_ps_msys_long(text):
    """`ps -e -l` của MSYS ⇒ {pid Windows (WINPID): pid MSYS}."""
    out = {}
    for line in text.splitlines():
        m = _MSYS_LONG_ROW.match(line)
        if m:
            out[int(m.group(4))] = int(m.group(1))
    return out


def msys_pid(long_text, winpid):
    """pid MSYS của tiến trình có pid Windows `winpid` theo đầu ra `ps -e -l`, hay None."""
    return parse_ps_msys_long(long_text).get(winpid)


def ps_pid(os_pid):
    """Đổi một pid của Python (`os.getpid()`, `Popen.pid`) sang không gian pid của `ps` (và của `$$`): POSIX giữ
    nguyên; Windows tra WINPID trong `ps -e -l` (None nếu không thấy hay không đọc được)."""
    if not WINDOWS:
        return os_pid
    text = run_ps("-e", "-l")
    return None if text is None else msys_pid(text, os_pid)


def process_table():
    """Bảng tiến trình trong không gian pid của thẻ, hay None nếu không đọc được (kể cả khi không dòng nào đúng dạng).
    Không dùng `/proc`."""
    if WINDOWS:
        full, long_text = run_ps("-e", "-f"), run_ps("-e", "-l")
        if full is None or long_text is None:
            return None
        table = Table(parse_ps_msys_full(full), msys_pid(long_text, os.getpid()))
    else:
        out = run_ps("-A", "-ww", "-o", "pid=,ppid=,args=")
        if out is None:
            return None
        table = Table(parse_ps_posix(out), os.getpid())
    return table if table.procs else None


def ancestors(table, limit=32):
    """`[(pid, dòng lệnh)]` của driver rồi cha, ông... theo `table` (chỉ để in khi kiểm tay); bảng None ⇒ rỗng."""
    out = []
    if table is None:
        return out
    p = table.me
    while p in table.procs and len(out) < limit and p not in [q for q, _ in out]:
        out.append((p, table.procs[p][1]))
        p = table.procs[p][0]
    return out


def describe(path, tag):
    """Dòng chữ cho kiểm tay (`run.py lock-status`): pid của driver ở hai không gian, khoá, chuỗi tổ tiên kèm dòng
    lệnh đã che (`sysquery.brief`: tên chương trình, script và tên lượt, còn lại là `*`). Chỉ in, không phải
    một lần kiểm (lần kiểm là `Guard.check`)."""
    table = process_table()
    m = TAG.fullmatch(tag or "")
    keep = m.groups()[:1] if m else ()
    lines = [f"os_pid={os.getpid()} ps_pid={ps_pid(os.getpid())} me={table.me if table else None} lock={path!r} "
             f"tag={tag!r}"]
    return lines + [f"chain pid={pid} cmd={Q.brief(cmd, keep)!r}" for pid, cmd in ancestors(table)]


def _base(token):
    return re.split(r"[\\/]", token)[-1]


def is_gpu_run(cmd, name):
    """Dòng lệnh `cmd` có phải của `gpu-run.sh <worktree> <name> ...` không: script là đối số 0, hay đối số 1 sau một
    shell (`bash`, `sh`); `<name>` là đối số thứ hai của script. `bash -c "... gpu-run.sh ..."` không tính. Dòng lệnh
    của `ps` (MSYS) mất dấu nháy, nên worktree có khoảng trắng làm lệch đối số ⇒ không nhận (từ chối)."""
    tokens = cmd.split()
    for i in (0, 1):
        if i < len(tokens) and _base(tokens[i]) == "gpu-run.sh":
            if i == 1 and _base(tokens[0]) not in SHELLS:
                return False
            return len(tokens) > i + 2 and tokens[i + 2] == name
    return False


Verdict = collections.namedtuple("Verdict", "code text content")


def verify(path, tag):
    """Một lần kiểm đủ (bảng ở docstring của mô-đun). Trả `Verdict(code, text, content)`; `code` None ⇒ khoá đúng.
    `content` là nội dung tệp khoá ở lần đọc cuối (để ghi `LOCK_CHECK`)."""
    content = read_lock(path)
    bad = _content_problem(path, tag, content)
    if bad:
        return bad
    m = TAG.fullmatch(tag)
    name, pid = m.group(1), int(m.group(2))
    table = process_table()
    if table is None:
        return Verdict(NO_TABLE, "không đọc được bảng tiến trình (`ps`): không kiểm được tiến trình giữ khoá", content)
    procs, me = table
    if pid not in procs:
        return Verdict(DEAD, f"tiến trình giữ khoá pid={pid} không còn chạy (khoá cũ bị bỏ lại)", content)
    if me is None or me not in procs:
        return Verdict(NO_DRIVER, "không thấy driver trong bảng tiến trình của `ps` (driver phải chạy từ gpu-run.sh, "
                                  "qua bash của MSYS trên Windows)", content)
    seen, p = {me}, procs[me][0]
    while p != pid:
        if p in seen or p not in procs:
            return Verdict(NOT_ANCESTOR, f"tiến trình pid={pid} còn chạy nhưng không phải tổ tiên của driver (không "
                                         f"phải gpu-run.sh của lượt này)", content)
        seen.add(p)
        p = procs[p][0]
    if not is_gpu_run(procs[pid][1], name):
        return Verdict(NOT_GPU_RUN, f"tổ tiên pid={pid} không phải `gpu-run.sh <worktree> {name}` (dòng lệnh "
                                    f"{Q.brief(procs[pid][1], (name,))!r})", content)
    content = read_lock(path)
    return _content_problem(path, tag, content) or Verdict(None, "", content)


def _content_problem(path, tag, content):
    if content is None:
        return Verdict(ABSENT, f"không thấy khoá {path!r}", None)
    if content != tag:
        return Verdict(OTHER, f"khoá {path!r} ghi {content!r}, khác thẻ của lượt {tag!r} (khoá cũ, khoá của tiến trình "
                              f"khác hay tệp không phải khoá)", content)
    return None


class LockLost(Exception):
    """Một lần kiểm khoá thất bại ở điểm kiểm `phase`; `code` là mã lý do (bảng ở docstring của mô-đun)."""

    def __init__(self, phase, verdict):
        super().__init__(f"{phase}: [{verdict.code}] {verdict.text}")
        self.phase, self.code, self.text, self.content = phase, verdict.code, verdict.text, verdict.content


class Guard:
    """Khoá của một lượt. `tag` None (lượt `--fake` ngoài khoá) ⇒ mọi lần kiểm không làm gì."""

    def __init__(self, path, tag):
        self.path, self.tag = path, tag
        self.content = None

    def check(self, phase):
        """Kiểm đủ (`verify`) ở điểm kiểm `phase`; sai ⇒ `LockLost`. Trả nội dung tệp khoá (None nếu ngoài khoá) và
        nhớ nó ở `self.content`."""
        if self.tag is None:
            return None
        verdict = verify(self.path, self.tag)
        self.content = verdict.content
        if verdict.code is not None:
            raise LockLost(phase, verdict)
        return verdict.content

    def watch(self, phase):
        """Lần giám sát trong lúc một tiến trình dùng GPU chạy (docstring của mô-đun): tệp khoá còn và đúng thẻ; sai ⇒
        `LockLost` (`absent`/`other`). Chỉ đọc tệp khoá. Trả nội dung (None nếu ngoài khoá)."""
        if self.tag is None:
            return None
        content = read_lock(self.path)
        self.content = content
        bad = _content_problem(self.path, self.tag, content)
        if bad:
            raise LockLost(phase, bad)
        return content

    def with_gpu_lock(self, label, spawn):
        """Đường DUY NHẤT để chạy một tiến trình dùng GPU: kiểm khoá (`pre_<label>`), gọi `spawn(watch)` (tạo tiến
        trình, chờ nó thoát và gọi `watch()` mỗi ≤ `WATCH_PERIOD` giây trong lúc chờ, trả kết quả), kiểm lại
        (`post_<label>`) rồi mới trả kết quả. Khoá sai trước ⇒ không tạo tiến trình; khoá mất hay đổi chủ trong lúc
        chạy ⇒ `LockLost` ở `during_<label>` từ `watch` (người chờ dừng cây tiến trình); sai lúc tiến trình đã thoát ⇒
        `LockLost` ở `post_<label>`, kết quả không được dùng."""
        self.check(f"pre_{label}")
        result = spawn(lambda: self.watch(f"during_{label}"))
        self.check(f"post_{label}")
        return result
