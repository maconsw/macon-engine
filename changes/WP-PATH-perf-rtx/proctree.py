"""Cây tiến trình con của driver đo WP-PATH b9 (issue #177; tài liệu `changes/WP-PATH-perf-rtx.md` mục 3.3).

Mục 1 (CHẶN) của Codex pathb9rtx-r5: thu hồi chỉ được báo xong khi MỌI tiến trình của cây (gốc + hậu duệ) đã được
xác minh là biến mất theo DANH SÁCH PID, không tin mã thoát của công cụ dừng (`taskkill`, `kill`).

- **Liệt kê** (`tree`): TRƯỚC khi dừng, pid của gốc và mọi hậu duệ.
  - Windows: bảng tiến trình của `CreateToolhelp32Snapshot` (kernel32 qua ctypes, không cần công cụ ngoài; `wmic`
    đã bị gỡ khỏi Windows 11 mới, `tasklist` không cho pid cha). Windows KHÔNG đổi cha của tiến trình mồ côi: cháu
    còn giữ pid cha đã chết, nên bao đóng theo pid cha từ gốc vẫn thấy cháu mồ côi (trừ khi pid cha đã chết bị một
    tiến trình khác dùng lại: khi đó tiến trình lạ có thể bị tính vào cây, và bị báo sót; lệch về phía an toàn).
  - POSIX: `ps -A -o pid=,ppid=,pgid=,stat=`. Cháu mồ côi bị đổi cha (thành init hay subreaper) nên bao đóng theo
    pid cha không thấy nó; vì thế driver tạo mỗi tiến trình con trong nhóm tiến trình riêng (`spawn_options`:
    `start_new_session`) và cây gồm thêm mọi tiến trình cùng nhóm với gốc. Tiến trình zombie (`stat` bắt đầu `Z`)
    coi như đã dừng.
- **Dừng** (`stop`): Windows `taskkill /T /F` với `/PID` của gốc và mọi pid đã liệt kê; POSIX `killpg` nhóm của gốc
  và `SIGKILL` từng pid đã liệt kê. Lỗi của công cụ chỉ được ghi lại (nêu khi còn sót), không quyết định kết quả.
- **Xác minh** (`survivors`): thăm dò từng pid đã liệt kê tới hạn chót; còn sống ⇒ người gọi báo sót (driver: mã 6).
  Windows: `OpenProcess` + `GetExitCodeProcess` (pid không mở được vì không tồn tại ⇒ đã dừng; không mở được vì lý do
  khác ⇒ coi là còn sống). POSIX: bảng `ps`.

Không đọc được bảng tiến trình ⇒ `None` (người gọi coi là không xác minh được, báo sót).
"""

import os
import re
import signal
import subprocess
import sys
import time

WINDOWS = sys.platform == "win32"
# Khoảng thăm dò khi chờ các pid đã liệt kê biến mất.
POLL = 0.05


def spawn_options():
    """Đối số thêm cho `subprocess.Popen` của mọi tiến trình con: POSIX ⇒ nhóm tiến trình riêng (`start_new_session`),
    để cháu mồ côi vẫn tìm được theo nhóm; Windows ⇒ không thêm gì (pid cha được giữ)."""
    return {} if WINDOWS else {"start_new_session": True}


_PS_ROW = re.compile(r"\s*([0-9]+)\s+([0-9]+)\s+([0-9]+)\s+(\S+)")


def parse_ps(text):
    """`{pid: (ppid, pgid, zombie)}` từ đầu ra `ps -A -o pid=,ppid=,pgid=,stat=`; dòng sai dạng ⇒ `None`."""
    table = {}
    for line in text.splitlines():
        if not line.strip():
            continue
        m = _PS_ROW.fullmatch(line.rstrip())
        if not m:
            return None
        table[int(m.group(1))] = (int(m.group(2)), int(m.group(3)), m.group(4).startswith("Z"))
    return table


def _posix_table():
    try:
        p = subprocess.run(["ps", "-A", "-o", "pid=,ppid=,pgid=,stat="], capture_output=True, timeout=30)
    except (OSError, subprocess.SubprocessError):
        return None
    if p.returncode != 0:
        return None
    return parse_ps(p.stdout.decode("utf-8", errors="replace"))


def _kernel32():
    import ctypes
    from ctypes import wintypes
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
    k32.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    k32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    k32.OpenProcess.restype = wintypes.HANDLE
    k32.GetExitCodeProcess.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)]
    k32.GetExitCodeProcess.restype = wintypes.BOOL
    k32.CloseHandle.argtypes = [wintypes.HANDLE]
    k32.CloseHandle.restype = wintypes.BOOL
    return ctypes, wintypes, k32


def _windows_table():
    """`{pid: (ppid, None, False)}` từ `CreateToolhelp32Snapshot` (Windows có nhóm khác POSIX: không dùng `pgid`)."""
    ctypes, wintypes, k32 = _kernel32()

    class Entry(ctypes.Structure):
        _fields_ = [("dwSize", wintypes.DWORD), ("cntUsage", wintypes.DWORD), ("th32ProcessID", wintypes.DWORD),
                    ("th32DefaultHeapID", ctypes.c_size_t), ("th32ModuleID", wintypes.DWORD),
                    ("cntThreads", wintypes.DWORD), ("th32ParentProcessID", wintypes.DWORD),
                    ("pcPriClassBase", wintypes.LONG), ("dwFlags", wintypes.DWORD),
                    ("szExeFile", wintypes.WCHAR * 260)]

    k32.Process32FirstW.argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
    k32.Process32FirstW.restype = wintypes.BOOL
    k32.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
    k32.Process32NextW.restype = wintypes.BOOL
    snap = k32.CreateToolhelp32Snapshot(0x2, 0)  # TH32CS_SNAPPROCESS
    if snap is None or snap == ctypes.c_void_p(-1).value:
        return None
    try:
        e = Entry()
        e.dwSize = ctypes.sizeof(Entry)
        table = {}
        ok = k32.Process32FirstW(snap, ctypes.byref(e))
        while ok:
            table[int(e.th32ProcessID)] = (int(e.th32ParentProcessID), None, False)
            ok = k32.Process32NextW(snap, ctypes.byref(e))
        return table or None
    finally:
        k32.CloseHandle(snap)


def table():
    """Bảng tiến trình `{pid: (ppid, pgid hay None, zombie)}` của máy, hay None nếu không đọc được."""
    return _windows_table() if WINDOWS else _posix_table()


def members(root, rows):
    """Pid của cây gốc `root` trong bảng `rows`: `root`, mọi hậu duệ theo pid cha (bao đóng), và (POSIX) mọi tiến
    trình cùng nhóm với `root` (`pgid == root`, nhóm do `spawn_options` tạo) cùng hậu duệ của chúng. Zombie bị bỏ."""
    found = {root}
    for pid, (_ppid, pgid, zombie) in rows.items():
        if pgid == root and not zombie:
            found.add(pid)
    changed = True
    while changed:
        changed = False
        for pid, (ppid, _pgid, zombie) in rows.items():
            if ppid in found and pid not in found and not zombie and pid != ppid:
                found.add(pid)
                changed = True
    return found


def tree(root):
    """Tập pid của cây gốc `root` (gồm `root`) lúc này; None nếu không đọc được bảng tiến trình."""
    rows = table()
    return None if rows is None else members(root, rows)


def stop(root, pids):
    """Dừng cây: Windows `taskkill /T /F /PID <root> /PID <pid>...`; POSIX `killpg(root)` rồi `SIGKILL` từng pid. Trả
    danh sách lỗi (chữ) của công cụ dừng, chỉ để báo khi còn sót: thành công hay thất bại của công cụ KHÔNG được tin,
    `survivors` quyết định."""
    problems = []
    if WINDOWS:
        argv = ["taskkill", "/T", "/F"]
        for pid in [root, *sorted(set(pids) - {root})]:
            argv += ["/PID", str(pid)]
        try:
            p = subprocess.run(argv, capture_output=True, timeout=30)
            if p.returncode != 0:
                problems.append(f"taskkill mã {p.returncode}: "
                                f"{p.stderr.decode('utf-8', errors='replace').strip() or '-'}")
        except (OSError, subprocess.SubprocessError) as e:
            problems.append(f"taskkill: {e}")
        return problems
    try:
        os.killpg(root, signal.SIGKILL)
    except ProcessLookupError:
        pass
    except OSError as e:
        problems.append(f"killpg {root}: {e}")
    for pid in sorted(pids):
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        except OSError as e:
            problems.append(f"kill {pid}: {e}")
    return problems


def _windows_alive(pids):
    ctypes, wintypes, k32 = _kernel32()
    alive = set()
    for pid in pids:
        h = k32.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
        if not h:
            if ctypes.get_last_error() != 87:  # ERROR_INVALID_PARAMETER: không có pid này
                alive.add(pid)
            continue
        try:
            code = wintypes.DWORD()
            if not k32.GetExitCodeProcess(h, ctypes.byref(code)) or code.value == 259:  # STILL_ACTIVE
                alive.add(pid)
        finally:
            k32.CloseHandle(h)
    return alive


def alive(pids):
    """Tập con của `pids` còn sống lúc này; None nếu không đọc được bảng tiến trình (POSIX)."""
    if WINDOWS:
        return _windows_alive(pids)
    rows = _posix_table()
    if rows is None:
        return None
    return {pid for pid in pids if pid in rows and not rows[pid][2]}


def survivors(pids, timeout):
    """Thăm dò tới `timeout` giây cho tới khi mọi pid của `pids` biến mất. Trả danh sách (đã sắp) pid còn sống khi
    hết hạn, rỗng nếu đủ; None nếu không đọc được bảng tiến trình ở lần thăm dò cuối."""
    deadline = time.monotonic() + timeout
    while True:
        left = alive(pids)
        if left is not None and not left:
            return []
        if time.monotonic() >= deadline:
            return None if left is None else sorted(left)
        time.sleep(POLL)
