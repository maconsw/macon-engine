"""Hỏi trạng thái tiến trình/GPU bằng lệnh ngoài (WP-PATH b9, issue #177; tài liệu `changes/WP-PATH-perf-rtx.md` mục 3.3).

Lớp lỗi bị chặn ở đây (yêu cầu của chủ dự án trên PR #203 trước khi nhận bằng chứng bước 6): một truy vấn LỖI bị đọc
thành câu trả lời "không có gì" (0 tiến trình, "đã chết"). `ask` là đường DUY NHẤT của kit để chạy một lệnh hỏi trạng
thái; nó chỉ trả đầu ra khi mọi điều sau đúng, còn lại ném `QueryError`, không bao giờ trả giá trị mặc định:

- lệnh chạy được và thoát trong hạn, mã thoát 0;
- stderr rỗng (bỏ khoảng trắng);
- stdout không rỗng và kết thúc bằng xuống dòng (đầu ra không bị cụt giữa dòng).

Trên đó, mỗi bảng tiến trình phải có DẤU HIỆU DƯƠNG rằng truy vấn thật sự thành công: mọi dòng đúng dạng, và tiến trình
đang hỏi (`os.getpid()`) có trong bảng; PowerShell in thêm dòng cuối `RTX_QUERY_OK n=<số>` khớp số dòng. Vì vậy "không
có tiến trình nào" luôn kèm bằng chứng là bảng đọc được.

Giới hạn: một bảng `ps`/`tasklist` cụt ĐÚNG ở ranh giới dòng, mã 0, vẫn có dòng của tiến trình đang hỏi thì không phân
biệt được với bảng đủ. Truy vấn PowerShell không có giới hạn này (dòng cuối kèm số đếm).

Lệnh tay (mục 7, bước 5 và 6), thay cho lệnh PowerShell mà "không in dòng nào" bị hiểu là đạt:

    python sysquery.py tree|fake

in mỗi tiến trình còn sót một dòng `LEFTOVER pid=... cmd=...` rồi ĐÚNG một dòng `LEFTOVER_ALL none|found|unknown ...`.
Mã thoát: 0 không còn, 1 còn sót, 2 không xác minh được.
"""

import base64
import binascii
import csv
import os
import re
import subprocess
import sys

WINDOWS = sys.platform == "win32"
# Dấu trong dòng lệnh của các tiến trình thử. Lệnh tay chọn theo TÊN nên dòng lệnh của chính nó không chứa dấu.
MARKERS = {"tree": "rtx-tree-", "fake": "fake_frame_report.py"}
QUERY_TIMEOUT = 120.0

# Mọi tiến trình: `<pid> <dòng lệnh, UTF-8, base64>` (dòng lệnh có thể chứa xuống dòng), `-` khi Windows không cho đọc
# dòng lệnh; rồi dòng xác nhận kèm số đếm, chỉ tới được khi `Get-CimInstance` xong. Lỗi bất kỳ ⇒ stderr và mã 3.
CIM_SCRIPT = r"""$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
try {
  $rows = @(Get-CimInstance Win32_Process)
  foreach ($p in $rows) {
    $cmd = '-'
    if ($p.CommandLine) { $cmd = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($p.CommandLine)) }
    [Console]::Out.WriteLine(('{0} {1}' -f $p.ProcessId, $cmd))
  }
  [Console]::Out.WriteLine(('RTX_QUERY_OK n={0}' -f $rows.Count))
} catch {
  [Console]::Error.WriteLine($_.ToString())
  exit 3
}
exit 0
"""


class QueryError(Exception):
    """Truy vấn không chứng minh được là đã thành công: KHÔNG có câu trả lời (không phải "không có tiến trình nào")."""


def ask(argv, timeout, cwd=None):
    """stdout (chữ) của lệnh hỏi `argv`, hay `QueryError` (các điều kiện ở docstring của mô-đun)."""
    name = argv[0]
    try:
        p = subprocess.run(argv, stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout, cwd=cwd)
    except (OSError, subprocess.SubprocessError) as e:
        raise QueryError(f"{name}: {type(e).__name__}: {e}") from e
    err = p.stderr.decode("utf-8", errors="replace").strip()
    if p.returncode != 0:
        raise QueryError(f"{name}: mã thoát {p.returncode}, stderr {err[:300]!r}")
    if err:
        raise QueryError(f"{name}: mã 0 nhưng có stderr {err[:300]!r}")
    if not p.stdout.strip():
        raise QueryError(f"{name}: mã 0 nhưng stdout rỗng")
    if not p.stdout.endswith(b"\n"):
        raise QueryError(f"{name}: stdout cụt (không kết thúc bằng xuống dòng)")
    return p.stdout.decode("utf-8", errors="replace")


def _lines(text):
    """Các dòng khác rỗng; chỉ tách ở LF (dòng lệnh của `ps` có thể chứa ký tự mà `splitlines` coi là xuống dòng)."""
    return [line.rstrip("\r") for line in text.split("\n") if line.strip()]


def _with_self(name, table):
    """`table` nếu có tiến trình đang hỏi (dấu hiệu dương), không thì `QueryError`."""
    if os.getpid() not in table:
        raise QueryError(f"{name}: bảng {len(table)} dòng không có tiến trình đang hỏi (pid {os.getpid()})")
    return table


_POSIX_ROW = re.compile(r"\s*([0-9]+)\s+([A-Za-z]\S*)(?:\s(.*))?", re.DOTALL)
_CIM_ROW = re.compile(r"([0-9]+) (-|[A-Za-z0-9+/]+=*)")
_CIM_END = re.compile(r"RTX_QUERY_OK n=([0-9]+)")


def _posix_table(text):
    table = {}
    for line in _lines(text):
        m = _POSIX_ROW.fullmatch(line)
        if not m:
            raise QueryError(f"ps: dòng sai dạng {line[:200]!r}")
        table[int(m.group(1))] = (m.group(2), (m.group(3) or "").strip())
    # Zombie đã thoát: bỏ SAU khi đọc đủ bảng.
    return {pid: cmd for pid, (stat, cmd) in table.items() if not stat.startswith("Z")}


def _cim_table(text):
    *rows, last = _lines(text)
    end = _CIM_END.fullmatch(last)
    if not end or int(end.group(1)) != len(rows):
        raise QueryError(f"powershell: dòng cuối {last[:200]!r} không xác nhận đủ {len(rows)} dòng")
    table = {}
    for line in rows:
        m = _CIM_ROW.fullmatch(line)
        try:
            table[int(m.group(1))] = None if m.group(2) == "-" else \
                base64.b64decode(m.group(2), validate=True).decode("utf-8", errors="replace")
        except (AttributeError, binascii.Error) as e:
            raise QueryError(f"powershell: dòng sai dạng {line[:200]!r}") from e
    return table


def processes():
    """`{pid của hệ điều hành: dòng lệnh}` của mọi tiến trình còn sống (POSIX bỏ zombie); dòng lệnh None khi Windows
    không cho đọc. Không chứng minh được bảng là đúng ⇒ `QueryError`."""
    if WINDOWS:
        return _with_self("powershell", _cim_table(ask(
            ["powershell", "-NoProfile", "-NonInteractive", "-Command", CIM_SCRIPT], timeout=QUERY_TIMEOUT)))
    return _with_self("ps", _posix_table(ask(["ps", "-A", "-ww", "-o", "pid=,stat=,args="], timeout=QUERY_TIMEOUT)))


def alive(pid, marker):
    """Tiến trình `pid` còn sống VÀ dòng lệnh có `marker`. Pid còn sống mà không đọc được dòng lệnh ⇒ `QueryError`
    (không biết có phải tiến trình của lần kiểm này không)."""
    table = processes()
    if pid not in table:
        return False
    if table[pid] is None:
        raise QueryError(f"pid {pid} còn sống nhưng không đọc được dòng lệnh")
    return marker in table[pid]


def image_names():
    """Tên ảnh (chữ thường) của mọi tiến trình Windows theo `tasklist`; `QueryError` như `processes`."""
    table = {}
    for line in _lines(ask(["tasklist", "/fo", "csv", "/nh"], timeout=60)):
        row = next(csv.reader([line]))
        if len(row) != 5 or not row[1].isdigit():
            raise QueryError(f"tasklist: dòng sai dạng {line[:200]!r}")
        table[int(row[1])] = row[0].lower()
    return list(_with_self("tasklist", table).values())


def main(argv):
    if len(argv) != 1 or argv[0] not in MARKERS:
        print(f"dùng: sysquery.py {'|'.join(MARKERS)}", file=sys.stderr)
        return 2
    marker = MARKERS[argv[0]]
    try:
        table = processes()
    except QueryError as e:
        print(f"LEFTOVER_ALL unknown mark={marker} platform={sys.platform} error={str(e)!r}", flush=True)
        return 2
    left = {pid: cmd for pid, cmd in table.items() if cmd is not None and marker in cmd}
    for pid, cmd in sorted(left.items()):
        print(f"LEFTOVER pid={pid} cmd={cmd[:300]!r}")
    unreadable = sum(cmd is None for cmd in table.values())
    print(f"LEFTOVER_ALL {'found' if left else 'none'} mark={marker} left={len(left)} total={len(table)} "
          f"unreadable={unreadable} platform={sys.platform}", flush=True)
    return 1 if left else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
