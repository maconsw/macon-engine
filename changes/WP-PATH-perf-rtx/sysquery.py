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

in mỗi tiến trình còn sót một dòng `LEFTOVER pid=... cmd=...` (dòng lệnh đã che, `brief`), mỗi tiến trình KHÔNG RÕ
một dòng `LEFTOVER_UNREADABLE pid=... name=...`, rồi ĐÚNG một dòng `LEFTOVER_ALL none|found|unknown ...`. Mã thoát: 0 không còn, 1 còn sót, 2 không xác
minh được. `started=`/`ended=` của dòng này là giờ UTC ngay trước và ngay sau truy vấn: parser đòi truy vấn bắt đầu sau khi
các kiểm của bước 6 xong, và xong trước khi lượt đo bắt đầu [tree.gate].

Không đọc được dòng lệnh (Windows không cho đọc `CommandLine` của tiến trình hệ thống hay của người dùng khác) thì không
biết tiến trình có dấu của lần kiểm hay không. Nguồn thứ hai để loại trừ là TÊN ẢNH (`Win32_Process.Name`): mọi tiến trình
mang dấu do kit tạo đều là trình thông dịch Python (`sys.executable`), nên tên ảnh của một chương trình khác loại trừ được
nó; tên của Python, hay không có tên ⇒ không rõ ⇒ `unknown`, mã 2 (`search`, `maybe_python`).
"""

import base64
import binascii
import csv
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kitlib as K  # noqa: E402

WINDOWS = sys.platform == "win32"
# Dấu trong dòng lệnh của các tiến trình thử. Lệnh tay chọn theo TÊN nên dòng lệnh của chính nó không chứa dấu.
MARKERS = {"tree": "rtx-tree-", "fake": "fake_frame_report.py"}
QUERY_TIMEOUT = 120.0

# Mọi tiến trình: `<pid> <tên ảnh> <dòng lệnh>`, hai trường sau là base64 của UTF-8 (dòng lệnh có thể chứa xuống dòng),
# `-` khi Windows không cho đọc; rồi dòng xác nhận kèm số đếm, chỉ tới được khi `Get-CimInstance` xong. Lỗi bất kỳ ⇒ stderr và mã 3.
CIM_SCRIPT = r"""$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
try {
  $rows = @(Get-CimInstance Win32_Process)
  foreach ($p in $rows) {
    $name = '-'
    if ($p.Name) { $name = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($p.Name)) }
    $cmd = '-'
    if ($p.CommandLine) { $cmd = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($p.CommandLine)) }
    [Console]::Out.WriteLine(('{0} {1} {2}' -f $p.ProcessId, $name, $cmd))
  }
  [Console]::Out.WriteLine(('RTX_QUERY_OK n={0}' -f $rows.Count))
} catch {
  [Console]::Error.WriteLine($_.ToString())
  exit 3
}
exit 0
"""


# Phần của dòng lệnh được in nguyên (`brief`): shell, trình thông dịch Python, `timeout`, và tên tệp `.py`/`.sh`/`.exe`.
_SHOWN = re.compile(r"(?:ba|da)?sh|python[0-9.]*|timeout|[A-Za-z0-9_.+-]+\.(?:py|sh|exe)", re.IGNORECASE)


def brief(cmd, keep=()):
    """Dòng lệnh rút gọn để in ra log (log được lưu và gửi đi): mỗi phần tách theo khoảng trắng chỉ còn TÊN tệp (không đường
    dẫn) nếu thuộc `_SHOWN`, dấu của lần kiểm (`MARKERS`) nếu có, hay nguyên chữ nếu thuộc `keep` (tên lượt); mọi phần khác
    thành `*`. Danh sách cho phép, không phải danh sách cấm: đối số lạ (mật khẩu, khoá, thư mục cá nhân) không bao giờ lọt.
    Chỉ để in: mọi phép kiểm dùng dòng lệnh gốc."""
    out = []
    for token in cmd.split():
        base = re.split(r"[\\/]", token.strip("\"'"))[-1]
        mark = re.search(r"rtx-tree-[0-9A-Za-z]*|fake_frame_report\.py", token)
        out.append(token if token in keep else mark.group(0) if mark else base if _SHOWN.fullmatch(base) else "*")
    return " ".join(out)[:300]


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
_CIM_ROW = re.compile(r"([0-9]+) (-|[A-Za-z0-9+/]+=*) (-|[A-Za-z0-9+/]+=*)")
_CIM_END = re.compile(r"RTX_QUERY_OK n=([0-9]+)")


def _posix_table(text):
    table = {}
    for line in _lines(text):
        m = _POSIX_ROW.fullmatch(line)
        if not m:
            raise QueryError(f"ps: dòng sai dạng ({len(line)} ký tự): {brief(line)!r}")
        table[int(m.group(1))] = (m.group(2), (m.group(3) or "").strip() or None)
    # Zombie đã thoát: bỏ SAU khi đọc đủ bảng.
    return {pid: (None, cmd) for pid, (stat, cmd) in table.items() if not stat.startswith("Z")}


def _b64(text):
    return None if text == "-" else base64.b64decode(text, validate=True).decode("utf-8", errors="replace")


def _cim_table(text):
    *rows, last = _lines(text)
    end = _CIM_END.fullmatch(last)
    if not end or int(end.group(1)) != len(rows):
        raise QueryError(f"powershell: dòng cuối {brief(last)!r} không xác nhận đủ {len(rows)} dòng")
    table = {}
    for line in rows:
        m = _CIM_ROW.fullmatch(line)
        try:
            table[int(m.group(1))] = (_b64(m.group(2)), _b64(m.group(3)))
        except (AttributeError, binascii.Error) as e:
            raise QueryError(f"powershell: dòng sai dạng ({len(line)} ký tự): {brief(line)!r}") from e
    return table


def processes():
    """`{pid của hệ điều hành: (tên ảnh, dòng lệnh)}` của mọi tiến trình còn sống (POSIX bỏ zombie); phần không đọc được là
    None (POSIX: tên luôn None, `ps` cho dòng lệnh của mọi tiến trình). Không chứng minh được bảng là đúng ⇒ `QueryError`."""
    if WINDOWS:
        return _with_self("powershell", _cim_table(ask(
            ["powershell", "-NoProfile", "-NonInteractive", "-Command", CIM_SCRIPT], timeout=QUERY_TIMEOUT)))
    return _with_self("ps", _posix_table(ask(["ps", "-A", "-ww", "-o", "pid=,stat=,args="], timeout=QUERY_TIMEOUT)))


def maybe_python(name):
    """Tên ảnh `name` (None: không đọc được) có thể là của một tiến trình Python không."""
    return name is None or name.lower().startswith("py") or name.lower() == os.path.basename(sys.executable).lower()


def search(table, marker):
    """`({pid: dòng lệnh} có `marker`, {pid: tên ảnh} KHÔNG RÕ)` của bảng `processes`. Không rõ = không đọc được dòng lệnh
    và tên ảnh không loại trừ được (`maybe_python`): còn mục nào thì "không có tiến trình nào" chưa được chứng minh."""
    found = {pid: cmd for pid, (_, cmd) in table.items() if cmd is not None and marker in cmd}
    unclear = {pid: name for pid, (name, cmd) in table.items() if cmd is None and maybe_python(name)}
    return found, unclear


def alive(pid, marker):
    """Tiến trình `pid` còn sống VÀ dòng lệnh có `marker`. Pid còn sống mà không đọc được dòng lệnh ⇒ `QueryError`
    (không biết có phải tiến trình của lần kiểm này không)."""
    table = processes()
    if pid not in table:
        return False
    cmd = table[pid][1]
    if cmd is None:
        raise QueryError(f"pid {pid} còn sống nhưng không đọc được dòng lệnh")
    return marker in cmd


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
    started = K.utc_now()
    try:
        table = processes()
    except QueryError as e:
        print(f"LEFTOVER_ALL unknown mark={marker} platform={sys.platform} error={str(e)!r}", flush=True)
        return 2
    ended = K.utc_now()
    left, unclear = search(table, marker)
    for pid, cmd in sorted(left.items()):
        print(f"LEFTOVER pid={pid} cmd={brief(cmd)!r}")
    for pid, name in sorted(unclear.items()):
        print(f"LEFTOVER_UNREADABLE pid={pid} name={name!r}")
    unreadable = sum(cmd is None for _, cmd in table.values())
    state, code = ("found", 1) if left else ("unknown", 2) if unclear else ("none", 0)
    print(f"LEFTOVER_ALL {state} mark={marker} left={len(left)} unclear={len(unclear)} total={len(table)} "
          f"unreadable={unreadable} platform={sys.platform} started={started} ended={ended}", flush=True)
    return code


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
