"""Phần dùng chung của kit đo GPU thật WP-PATH b9 (`changes/WP-PATH-perf-rtx`, issue #177): lịch chạy, mã hoá giá
trị chữ, băm kit. `run.py` (driver) và `parse.py` (parser) cùng import tệp này, nên lịch mà driver chạy và lịch mà
parser đòi là MỘT hàm (`schedule`), không phải hai bản chép. Chỉ dùng thư viện chuẩn của Python 3.

Tài liệu: `changes/WP-PATH-perf-rtx.md`.
"""

import datetime
import hashlib
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))

# Tệp của kit tính vào băm kit (dòng `kit=` của `RTX_META`), theo thứ tự này: MỌI tệp `.py` của thư mục, kể cả test
# (`test_run.py` so với thư mục thật). Băm = SHA-256 của các dòng
# `<tên> <SHA-256 của tệp>\n`; tệp đọc theo byte, CRLF đổi thành LF trước khi băm để băm không phụ thuộc cách checkout.
KIT_FILES = ["fake_frame_report.py", "gpulock.py", "kitlib.py", "parse.py", "proctree.py", "provenance.py", "run.py",
             "sysquery.py", "test_gpulock.py", "test_parse.py", "test_proctree.py", "test_property.py",
             "test_provenance.py", "test_run.py", "test_session.py", "test_sysquery.py"]

# Đăng ký b9 (`changes/WP-PATH.md` mục 7.1, chế độ `path`): 5 vòng mỗi lượt, 60 khung mỗi cảnh, hai lượt P1, P2.
ROUNDS = 5
FRAMES = 60
RUNS = ["P1", "P2"]
# Ba cấu hình MSAA (issue #177: "hàng path ở Off/X4/Auto"). Thứ tự trong vòng r: MODES[(k + r) % 3], k = 0, 1, 2
# (xoay theo vòng, như thứ tự cảnh của phần `hit` ở 7.1). Trong mỗi cấu hình: `path` rồi `path-gpu`.
MODES = ["Off", "X4", "Auto"]
MODE_FLAG = {"Off": "off", "X4": "x4", "Auto": "auto"}
KINDS = ["path", "path-gpu"]
# Cảnh của `frame_report path-gpu`, thứ tự cảnh thứ k của vòng r: GPU_SCENES[(k + r) % 4].
GPU_SCENES = ["blank", "H1", "H2", "H3"]
# Thước đo tải ngoài (`run.py gauge`): số tiến trình bận mỗi vòng, như `MODE=gauge` của kit Linux (WP-MSAA 7.3).
GAUGE_SPINNERS = [0, 1, 2, 2, 1, 0]
GAUGE_SECONDS = 10
# Mọi kiểm của bước 6 (thu hồi cả cây trên Windows thật, tài liệu mục 7), theo thứ tự chạy của
# `test_proctree.TREE_CHECKS` (test so hai danh sách). Parser đòi đủ các dòng này trước khi báo số của log thật [tree.gate].
TREE_CHECK_NAMES = [
    "check_job_is_ready_before_the_child_runs", "check_job_survivors_are_reported", "check_job_failures_refuse_to_run",
    "check_fault_injection_job", "check_fault_injection_group", "check_count_respects_deadline", "check_close_is_retried",
    "check_one_failing_tree_does_not_hide_the_others", "check_side_threads_end_with_the_tree",
    "check_group_kill_needs_an_unreaped_root", "check_three_level_tree_is_reaped", "check_failed_stop_is_reported",
    "check_partial_stop_is_reported", "check_normal_exit_reaps_leftovers", "check_timed_out_run", "check_build_timeout",
    "check_interrupt_right_after_spawn", "check_breakaway_is_refused", "check_real_start_faults",
    "check_real_communicate_faults", "check_gauge_interrupted_between_steps", "check_interrupt_at_every_gauge_line"]


def schedule(r):
    """Các lần chạy của vòng `r` của một lượt đo: list `(mode, kind)` theo thứ tự chạy."""
    return [(MODES[(k + r) % len(MODES)], kind) for k in range(len(MODES)) for kind in KINDS]


def gpu_scene_order(r):
    """Thứ tự cảnh của `frame_report path-gpu --first-round r --rounds 1`."""
    return [GPU_SCENES[(k + r) % len(GPU_SCENES)] for k in range(len(GPU_SCENES))]


_SAFE = re.compile(rb"[A-Za-z0-9._()+:/]")
_ENC = re.compile(r"(?:[A-Za-z0-9._()+:/]|%[0-9A-F]{2})+")


def enc(text):
    """Giá trị chữ tự do của dòng máy đọc (như `kv_text` của `frame_report.rs`): byte UTF-8 ngoài `[A-Za-z0-9._()+:/]`
    viết `%XX` (hex hoa); chuỗi rỗng viết `-`."""
    if text == "":
        return "-"
    return "".join(chr(b) if _SAFE.fullmatch(bytes([b])) else f"%{b:02X}" for b in text.encode("utf-8"))


def dec(value):
    """Phép ngược của `enc`. Dạng sai (ký tự ngoài bảng, `%` không theo sau bởi hai chữ số hex hoa, byte không phải
    UTF-8, hay dạng không phải dạng chuẩn của `enc`) ⇒ `ValueError`."""
    if value == "-":
        return ""
    if not _ENC.fullmatch(value):
        raise ValueError("không phải giá trị đã mã hoá")
    out = bytearray()
    i = 0
    while i < len(value):
        if value[i] == "%":
            out.append(int(value[i + 1:i + 3], 16))
            i += 3
        else:
            out.append(ord(value[i]))
            i += 1
    text = out.decode("utf-8")
    if enc(text) != value:
        raise ValueError("không phải dạng chuẩn (byte an toàn bị viết %XX)")
    return text


def utc_now():
    """Giờ UTC tới micro giây (`2026-12-21T10:00:00.123456Z`), cho `started`/`ended` (mục 6 của Codex pathb9rtx-r3:
    giờ tới giây để hai lượt chồng nhau trong cùng một giây lọt qua [run.overlap])."""
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def file_sha256(path):
    """SHA-256 (hex) của tệp, CRLF đổi thành LF."""
    with open(path, "rb") as f:
        return hashlib.sha256(f.read().replace(b"\r\n", b"\n")).hexdigest()


def kit_hash(folder=HERE):
    """Băm kit của các tệp `KIT_FILES` trong `folder`; thiếu tệp ⇒ `OSError`."""
    lines = "".join(f"{name} {file_sha256(os.path.join(folder, name))}\n" for name in KIT_FILES)
    return hashlib.sha256(lines.encode()).hexdigest()


# Tên adapter phần mềm (so không phân biệt hoa thường): kit không đo trên chúng (yêu cầu 2 của issue #177).
SOFTWARE_ADAPTERS = ["llvmpipe", "lavapipe", "softpipe", "swiftshader", "microsoft basic render", "warp"]


def software_name(name):
    """Tên adapter có phải của một adapter phần mềm đã biết không."""
    low = name.lower()
    return any(s in low for s in SOFTWARE_ADAPTERS)
