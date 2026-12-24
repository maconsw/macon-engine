"""Test của parse.py (đường đo GPU thật WP-PATH b9, issue #177): bảng khoá và ràng buộc chéo.

Log gốc là log THẬT của `run.py measure --fake` (driver chạy `fake_frame_report.py`, không GPU), sinh một lần cho mỗi
kịch bản. `realify` đổi metadata thành của một lượt thật (fake=0, head, tree_clean=1, lock) để parser kết luận như với
số đo. Đột biến đụng stdout của một lần chạy thì "niêm lại" (`reseal`: tính lại stdout_lines, stdout_sha256 của RUN_END
và của ADAPTER_CHECK) như một kẻ sửa log cẩn thận, để chứng minh ô ràng buộc bắt được nó chứ không chỉ băm; riêng ô
[run.hash] đột biến KHÔNG niêm lại.

`MUTATIONS`: mỗi ô của `parse.CROSS_RULES` có ít nhất một đột biến, và `test_every_rule_has_a_mutation` khoá điều đó;
mỗi đột biến phải cho đúng kết quả của loại ô (E: PARSE_ERROR mã 2 mang đúng mã ô; D: mã 1 và dòng
PATH_DETERMINISTIC_DIFF mang mã ô; I: khoá mất vòng, hàng THIẾU_VÒNG; V: PARSE_ERROR của `--verdict`).
`FieldSweepTest`: mọi trường của mọi loại dòng máy đọc (meta, ảnh chụp, RUN_END, PATHG, PATHM) bị xoá, nhân đôi hay
đổi thành giá trị sai kiểu ⇒ mã 2.

Chạy từ gốc repo (home1: `python3`): python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import contextlib
import hashlib
import io
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import types
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kitlib as K  # noqa: E402
import parse as P  # noqa: E402
import test_gpulock as TG  # noqa: E402
import test_proctree as TT  # noqa: E402
import test_property as TP  # noqa: E402

TMP = None
LOGS = {}


def run_driver(*args, env=None):
    # Biến khoá của môi trường chạy test không lọt vào driver: chỉ `env` của test đặt khoá.
    full = {**os.environ, "MACON_GPU_LOCK": "", "MACON_GPU_LOCK_TAG": "", **(env or {})}
    p = subprocess.run([sys.executable, os.path.join(HERE, "run.py"), *args], capture_output=True, text=True,
                       encoding="utf-8", timeout=600, env=full)
    return p.returncode, p.stdout + p.stderr


def fake_log(name, cmd, *extra, env=None, lock=True):
    """Log của `run.py <cmd> --fake ...`, sinh một lần cho mỗi tên. `measure` mặc định chạy trong khoá dưới
    gpu-run.sh giả (`test_gpulock.under_stub`, tên lượt = `name`): lượt giả đi qua đúng đường khoá của lượt thật
    (`RTX_META lock_tag=`, dòng `LOCK_CHECK`, kiểm chủ khoá bằng `ps` thật)."""
    if name not in LOGS:
        out = os.path.join(TMP, name)
        # `--fake-counters`: bộ đếm tổng hợp tất định, tải nền thật của máy chạy test không vào số (mục 6 của Codex
        # pathb9rtx-r1: trên Windows driver từng luôn dùng bộ đếm thật).
        args = [cmd, "--fake", "--fake-counters", "--out", out, *extra]
        if cmd == "gauge":
            args += ["--seconds", "0.2"]
        if cmd == "measure" and lock:
            code, text = TG.under_stub(TMP, name, TG.driver_argv(*args), os.path.join(TMP, f"{name}.lock"), env=env)
        else:
            code, text = run_driver(*args, env=env)
        files = os.listdir(out) if os.path.isdir(out) else []
        assert len(files) == 1, (code, text)
        with open(os.path.join(out, files[0]), "rb") as f:
            LOGS[name] = (code, f.read(), text)
    return LOGS[name]


def setUpModule():
    global TMP
    TMP = tempfile.mkdtemp(prefix="rtx-kit-")


def tearDownModule():
    shutil.rmtree(TMP, ignore_errors=True)


def lines_of(data):
    out = data.decode("utf-8").split("\n")
    if out and out[-1] == "":
        out.pop()
    return out


def join(lines):
    return ("\n".join(lines) + "\n").encode("utf-8")


def reseal(lines):
    """Tính lại stdout_lines, final_newline, stdout_sha256 của mọi RUN_END và stdout_sha256 của ADAPTER_CHECK end."""
    out = list(lines)
    i = 0
    while i < len(out):
        if out[i].startswith("=== round ") or out[i].startswith("ADAPTER_CHECK begin"):
            end_prefix = "RUN_END " if out[i].startswith("===") else "ADAPTER_CHECK end "
            j = i + 1
            while not out[j].startswith(end_prefix):
                j += 1
            body = out[i + 1:j]
            digest = hashlib.sha256("".join(x + "\n" for x in body).encode("utf-8")).hexdigest()
            line = re.sub(r"stdout_sha256=[0-9a-f]+", f"stdout_sha256={digest}", out[j])
            line = re.sub(r"stdout_lines=[0-9]+", f"stdout_lines={len(body)}", line)
            out[j] = re.sub(r"final_newline=[01]", "final_newline=1", line)
            i = j
        i += 1
    return out


def set_field(line, key, value):
    new, count = re.subn(rf"(^| ){re.escape(key)}=\S*", lambda m: f"{m.group(1)}{key}={value}", line, count=1)
    assert count == 1, (key, line)
    return new


def get_field(line, key):
    return re.search(rf"(?:^| ){re.escape(key)}=(\S*)", line).group(1)


RUSTC, CARGO = "rustc 1.0.0 (test)\nhost: x86_64-pc-windows-msvc", "cargo 1.0.0 (test)"
# Đuôi dòng VERDICT của lượt đã `realify`: bằng chứng binary đo là của HEAD sạch (HEAD, tree, workload, tệp chạy,
# toolchain).
PROVENANCE = (rf" head=a{{40}} tree=c{{40}} workload=d{{64}} bin=[0-9a-f]{{64}} "
              rf"toolchain={P.PV.toolchain_sha256(RUSTC, CARGO)} tree_check=[0-9a-f]{{64}}")


def realify(data, **meta):
    """Metadata của một lượt thật (số đo giữ nguyên)."""
    lines = lines_of(data)
    fixed = {"fake": "0", "counters": "windows", "head": "a" * 40, "tree": "c" * 40, "tree_clean": "1",
             "rustc": K.enc(RUSTC), "cargo": K.enc(CARGO), "workload": "d" * 64, "wgpu_backend": "-", **meta}
    for k, v in fixed.items():
        lines[0] = set_field(lines[0], k, v)
    return join(lines)


def real_gauge(measure):
    """Log thước đo THẬT (10 s mỗi lần chạy busy như đăng ký) của `test_property.gauge_text`, cùng máy với lượt
    `measure` [gauge.pair]. Thước đo giả của driver chạy 0,2 s (`--seconds` chỉ đổi được ở `--fake`), nên không thật
    hoá được: parser đòi đúng 10 s ở thước đo thật [gauge.seconds]."""
    meta = lines_of(measure)[0]
    return TP.gauge_text(get_field(meta, "host"), get_field(meta, "cpu_name"), int(get_field(meta, "ncpu")),
                         get_field(meta, "os"), get_field(meta, "python"), get_field(meta, "head"), get_field(meta, "tree"))


def find(lines, pred, nth=0):
    hits = [i for i, x in enumerate(lines) if pred(x)]
    return hits[nth]


def block(lines, r, mode, kind):
    """(đầu, RUN_END) của lần chạy (vòng r, cấu hình, loại)."""
    i = find(lines, lambda x: x.startswith(f"=== round {r} run ") and f" mode {mode} kind {kind} " in x)
    j = i + 1
    while not lines[j].startswith("RUN_END "):
        j += 1
    return i, j


def in_block(lines, r, mode, kind, pred, nth=0):
    i, j = block(lines, r, mode, kind)
    return i + 1 + find(lines[i + 1:j], pred, nth)


def parse_main(*args, tree=True):
    """`parse.main`; `tree`: kèm bằng chứng bước 6 đạt của đúng máy ghi trong log (`test_property.tree_args`)."""
    if tree and args[0] in ("--run", "--gauge", "--verdict"):
        args = (*args, *TP.tree_args(args[1]))
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
        code = P.main(["parse.py", *args])
    return code, buf.getvalue()


def write(name, data):
    path = os.path.join(TMP, name)
    with open(path, "wb") as f:
        f.write(data)
    return path


class Base(unittest.TestCase):
    def base(self, name="base", gpu_ns=None):
        extra = [] if gpu_ns is None else ["--fake-gpu-ns", str(gpu_ns)]
        p1 = realify(fake_log(f"{name}-P1", "measure", "--run", "P1", *extra)[1])
        p2 = realify(fake_log(f"{name}-P2", "measure", "--run", "P2", "--fake-seed", "2", *extra)[1])
        return p1, p2, real_gauge(p1)

    def verdict(self, p1, p2, gauge, tag="v"):
        return parse_main("--verdict", write(f"{tag}-p1.log", p1), write(f"{tag}-p2.log", p2), "--gauge",
                          write(f"{tag}-g.log", gauge))

    def expect_error(self, code, out, rule):
        self.assertEqual(code, 2, out)
        self.assertIn(f"[{rule}]", out)
        self.assertNotIn("VERDICT=", out)


# --- Đột biến của từng ô --------------------------------------------------------------------------------------------
#
# Mỗi mục: mã ô → (đối tượng, hàm). Đối tượng "P1": hàm nhận list dòng của P1 (thật hoá) và trả list mới, kiểm bằng
# `--run`; "pair": hàm nhận (p1, p2, gauge) dạng list và trả bộ ba mới, kiểm bằng `--verdict`; "gauge": list dòng của log
# thước đo, kiểm bằng `--gauge`; "special": test riêng.


def m_gpu(lines, r, mode, scene, **kv):
    i = in_block(lines, r, mode, "path-gpu", lambda x: x.startswith(f"PATHG gpu scene={scene} "))
    for k, v in kv.items():
        lines[i] = set_field(lines[i], k, v)
    return reseal(lines)


def m_pathm(xs, r, mode, prefix, nth=0, **kv):
    # Tham số đầu không tên `lines`: `lines` là một trường của dòng `PATHM miss` (đổi qua **kv).
    i = in_block(xs, r, mode, "path", lambda x: x.startswith(prefix), nth)
    for k, v in kv.items():
        xs[i] = set_field(xs[i], k, v)
    return reseal(xs)


def m_configs(lines, **kv):
    for i, x in enumerate(lines):
        if x.startswith("PATHG config "):
            for k, v in kv.items():
                lines[i] = set_field(lines[i], k, v)
    return reseal(lines)


def m_meta(lines, **kv):
    for k, v in kv.items():
        lines[0] = set_field(lines[0], k, v)
    return lines


def m_snap(lines, idx, key, delta, onward=False):
    snaps = [i for i, x in enumerate(lines) if x.startswith("== round ") and (" start " in x or " done " in x)]
    for i in (snaps[idx:] if onward else [snaps[idx]]):
        lines[i] = set_field(lines[i], key, int(get_field(lines[i], key)) + delta)
    return lines


def snap_indices(lines):
    return [i for i, x in enumerate(lines) if x.startswith("== round ") and (" start " in x or " done " in x)]


def m_snap_kernel_below_idle(lines):
    i = snap_indices(lines)[1]
    lines[i] = set_field(lines[i], "kernel", int(get_field(lines[i], "idle")) - 1)
    return lines


def m_snap_wall_back(lines):
    s = snap_indices(lines)
    lines[s[2]] = set_field(lines[s[2]], "wall_ns", get_field(lines[s[1]], "wall_ns"))
    return lines


def m_swap(lines, a, b):
    lines[a], lines[b] = lines[b], lines[a]
    return reseal(lines)


def m_delete(lines, i):
    del lines[i]
    return reseal(lines)


def m_insert(lines, i, text):
    lines.insert(i, text)
    return reseal(lines)


def m_stdout_text(lines):
    i = in_block(lines, 0, "Off", "path", lambda x: x.startswith("PATHM hit "))
    lines[i] = lines[i].replace("encode_p50_ns=", "encode_p50_ns=1")
    return lines


def m_title(lines):
    i = in_block(lines, 1, "X4", "path", lambda x: x.startswith("## path "))
    lines[i] = lines[i].rsplit(", adapter ", 1)[0] + ", adapter khác"
    return reseal(lines)


def m_argv(lines):
    i = find(lines, lambda x: x.startswith("=== round 2 run "))
    argv = K.dec(get_field(lines[i], "argv")).replace("--first-round 2", "--first-round 3")
    lines[i] = set_field(lines[i], "argv", K.enc(argv))
    return lines


def m_bframe_delete(lines):
    return m_delete(lines, in_block(lines, 0, "Off", "path", lambda x: x.startswith("PATHM bframe scenario=B2 ") and
                                    " burst=1 frame=2 " in x))


def m_bframe_det(lines):
    i = in_block(lines, 3, "Auto", "path", lambda x: x.startswith("PATHM bframe scenario=B1 ") and
                 " burst=1 frame=2 " in x)
    lines[i] = set_field(lines[i], "deferred", int(get_field(lines[i], "deferred")) + 1)
    return reseal(lines)


def m_untimed(lines):
    for r in (0, 1, 2):
        lines = m_gpu(lines, r, "Off", "H3", untimed_passes=1)
    return lines


def m_gauge_busy(lines):
    i = find(lines, lambda x: x.startswith("BUSY "))
    lines[i] = "BUSY x"
    return reseal(lines)


def m_busy(lines, r, **kv):
    """Đổi trường của dòng BUSY ở vòng `r` của thước đo (niêm lại stdout)."""
    i = find(lines, lambda x: x.startswith("BUSY "), r)
    for k, v in kv.items():
        lines[i] = set_field(lines[i], k, v)
    return reseal(lines)


def m_busy_end(lines, r, **kv):
    """Đổi trường của RUN_END của lần chạy busy ở vòng `r` (không phải stdout: không niêm lại)."""
    i = find(lines, lambda x: x.startswith(f"RUN_END round={r} run=0 "))
    for k, v in kv.items():
        lines[i] = set_field(lines[i], k, v)
    return lines


def m_pair_same_started(p1, p2, g):
    lines = list(p1)
    lines[0] = set_field(lines[0], "run", "P2")
    return p1, lines, g


def m_lock_changed(lines):
    i = find(lines, lambda x: x.startswith("LOCK_CHECK phase=round2 "))
    lines[i] = set_field(lines[i], "tag", K.enc("gpu-other 11:11:11 pid=4242"))
    return lines


def m_pair_overlap(p1, p2, g):
    # P1 kết thúc sau khi P2 bắt đầu: hai driver chạy cùng lúc.
    a = list(p1)
    a[-1] = set_field(a[-1], "ended", "2099-01-01T00:00:00Z")
    return a, p2, g


def set_span(lines, started, ended):
    """Đổi `started` (RTX_META) và `ended` (RTX_END) của một log."""
    lines = list(lines)
    lines[0] = set_field(lines[0], "started", started)
    lines[-1] = set_field(lines[-1], "ended", ended)
    return lines


def m_gauge_during_run(p1, p2, g):
    # Thước đo bắt đầu trước P1 nhưng kết thúc sau khi P1 đã bắt đầu: tải của nó nằm trong lượt đo.
    return p1, p2, set_span(g, "2026-12-21T00:00:00Z", get_field(p1[-1], "ended"))


def m_rename(lines, name, adapter_check=True):
    """Mọi bộ vẽ có tên báo `name`: trường `adapter` của mọi dòng `PATHG config` (kể cả khối ADAPTER_CHECK nếu
    `adapter_check`) và tên trong tiêu đề `## path ...`; niêm lại."""
    inside = False
    for i, x in enumerate(lines):
        inside = (inside or x.startswith("ADAPTER_CHECK begin ")) and not x.startswith("ADAPTER_CHECK end ")
        if x.startswith("PATHG config ") and (adapter_check or not inside):
            lines[i] = set_field(x, "adapter", K.enc(name))
        elif x.startswith("## path (WP-PATH b9): "):
            lines[i] = x.rsplit(", adapter ", 1)[0] + ", adapter " + name
    return reseal(lines)


def m_bursts(lines, **kv):
    for i, x in enumerate(lines):
        if x.startswith("PATHG burst "):
            for k, v in kv.items():
                lines[i] = set_field(lines[i], k, v)
    return reseal(lines)


def m_gpu_config(lines, r, mode, **kv):
    """Đổi dòng `PATHG config` của lần chạy path-gpu (vòng r, cấu hình): bộ vẽ đó, và chỉ nó."""
    i = in_block(lines, r, mode, "path-gpu", lambda x: x.startswith("PATHG config "))
    for k, v in kv.items():
        lines[i] = set_field(lines[i], k, v)
    return reseal(lines)


RENAMED = "FAKE NVIDIA GeForce RTX 5060 Ti (du lieu gia)"


def m_pair_adapter(p1, p2, g):
    # P2 nhất quán trong lượt (mọi bộ vẽ cùng một tên, vẫn chứa "RTX 5060") nhưng khác tên của P1.
    return p1, m_rename(list(p2), RENAMED), g


def m_pair_gauge_failed(p1, p2, g):
    lines = list(g)
    # Vòng 0 (k = 0): thêm 0,5 lõi tải ngoài (busy, tức user, tăng; idle giảm cùng lượng; tổng không đổi).
    snaps = [i for i, x in enumerate(lines) if x.startswith("== round 0 ")]
    start, done = snaps[1], snaps[2]
    dwall = int(get_field(lines[done], "wall_ns")) - int(get_field(lines[start], "wall_ns"))
    extra = dwall // 200
    after = [i for i, x in enumerate(lines) if x.startswith("== round ") and (" start " in x or " done " in x)]
    for i in after[after.index(done):]:
        lines[i] = set_field(lines[i], "user", int(get_field(lines[i], "user")) + extra)
        lines[i] = set_field(lines[i], "idle", int(get_field(lines[i], "idle")) - extra)
        lines[i] = set_field(lines[i], "kernel", int(get_field(lines[i], "kernel")) - extra)
    return p1, p2, lines


MUTATIONS = {
    "kit.linux": ("special", None),
    "meta.line": ("P1", lambda x: x[1:]),
    "meta.kind": ("P1", lambda x: m_meta(x, kind="gauge")),
    "meta.kit": ("P1", lambda x: m_meta(x, kit="0" * 64)),
    "meta.linux": ("P1", lambda x: m_meta(x, linux_parse="0" * 64)),
    "meta.real": ("P1", lambda x: m_meta(x, counters="fake")),
    "meta.head": ("P1", lambda x: m_meta(x, tree_clean="0")),
    "meta.registered": ("P1", lambda x: m_meta(x, rounds="4")),
    "meta.power": ("P1", lambda x: m_meta(x, ac_power="0")),
    "meta.lock": ("P1", lambda x: m_meta(x, lock=K.enc("gpu-other 09:00:00 pid=9"))),
    "lock.held": ("P1", m_lock_changed),
    "meta.pair": ("pair", lambda a, b, g: (a, m_meta(list(b), rustc="rustc%201.0"), g)),
    "run.distinct": ("pair", m_pair_same_started),
    "run.overlap": ("pair", m_pair_overlap),
    "adapter.pair": ("pair", m_pair_adapter),
    "gauge.pair": ("pair", lambda a, b, g: (a, b, m_meta(list(g), host="khac"))),
    "gauge.order": ("pair", m_gauge_during_run),
    "gauge.pass": ("pair", m_pair_gauge_failed),
    "tree.gate": ("tree", lambda x: [y.replace("TREE_CHECK_ALL ok", "TREE_CHECK_ALL failed") for y in x]),
    # Chèn NGOÀI mọi khối stdout (ngay trước OTHERS_START): trong khối, dòng chữ tự do là đầu ra hợp lệ.
    "log.stray": ("P1", lambda x: m_insert(x, find(x, lambda y: y.startswith("OTHERS_START=")), "dòng lạ")),
    "log.schema": ("P1", lambda x: m_gpu(x, 0, "Off", "H1", paths="1 x=1")),
    "log.missing": ("P1", lambda x: m_delete(x, in_block(x, 1, "Off", "path", lambda y: y.startswith("PATHM reject ")))),
    "run.order": ("P1", m_argv),
    "run.exit": ("P1", lambda x: [set_field(y, "exit", "1") if y.startswith("RUN_END round=1 run=2 ") else y
                                  for y in x]),
    "run.hash": ("P1", m_stdout_text),
    "run.skipped": ("P1", lambda x: m_insert(x, in_block(x, 0, "X4", "path-gpu", lambda y: y.startswith("PATHG gpu ")),
                                             "SKIPPED: không có adapter")),
    "run.done": ("P1", lambda x: m_delete(x, in_block(x, 2, "Auto", "path", lambda y: y == "PATHM done"))),
    "run.others": ("P1", lambda x: [re.sub(r"^OTHERS_START=0", "OTHERS_START=1", y) for y in x]),
    "run.end": ("P1", lambda x: x[:-1] + [x[-1].replace("RTX_END status=ok ", "RTX_END status=failed ")]),
    "run.adapter_check": ("P1", lambda x: [set_field(y, "exit", "1") if y.startswith("ADAPTER_CHECK end ") else y
                                           for y in x]),
    "adapter.software": ("P1", lambda x: m_rename(x, "llvmpipe (LLVM 15.0.7, 256 bits)")),
    "adapter.expect": ("P1", lambda x: m_meta(x, expect_adapter=K.enc("RTX 4090"))),
    "adapter.backend": ("P1", lambda x: m_configs(x, backend="Vulkan")),
    "adapter.stable": ("P1", lambda x: m_gpu_config(x, 4, "X4", adapter=K.enc(RENAMED))),
    "adapter.burst": ("P1", lambda x: m_bursts(x, adapter=K.enc("FAKE NVIDIA GeForce RTX 5060 (du lieu gia)"))),
    "adapter.header": ("P1", m_title),
    "config.mode": ("P1", lambda x: m_pathm(x, 3, "Off", "PATHG config ", msaa="X4")),
    "fr.round": ("P1", lambda x: m_pathm(x, 1, "Off", "PATHM reject ", round="7")),
    "fr.order": ("P1", lambda x: m_swap(x, in_block(x, 0, "X4", "path", lambda y: y.startswith("PATHM hit ")),
                                        in_block(x, 0, "X4", "path", lambda y: y.startswith("PATHM hit "), 1))),
    "fr.frames": ("P1", lambda x: m_pathm(x, 2, "X4", "PATHM miss case=stroke1k ", frames="59")),
    "hit.paths": ("P1", lambda x: m_pathm(x, 0, "Off", "PATHM hit scene=H2 ", paths="3")),
    "hit.verts": ("P1", lambda x: m_pathm(x, 0, "Off", "PATHM hit scene=H1 ", verts="6401")),
    "miss.lines": ("P1", lambda x: m_pathm(x, 0, "Off", "PATHM miss case=stroke1k ", lines="1001", segments="1002")),
    "miss.segments": ("P1", lambda x: m_pathm(x, 0, "Off", "PATHM miss case=stroke10k ", segments="10000")),
    "miss.errors": ("P1", lambda x: m_pathm(x, 0, "Off", "PATHM miss case=stroke100k ", budget_errors="61")),
    "miss.dropped": ("P1", lambda x: m_pathm(x, 0, "Off", "PATHM miss case=stroke1k ", dropped="61")),
    "reject.paths": ("P1", lambda x: m_pathm(x, 0, "Auto", "PATHM reject ", paths="9")),
    "reject.errors": ("P1", lambda x: m_pathm(x, 0, "Auto", "PATHM reject ", errors="61")),
    "reject.dropped": ("P1", lambda x: m_pathm(x, 0, "Auto", "PATHM reject ", dropped="601")),
    "bframe.scale": ("P1", lambda x: m_pathm(x, 0, "Off", "PATHM bframe scenario=B3 ", scale="1")),
    "bframe.burst": ("P1", lambda x: m_pathm(x, 0, "Off", "PATHM bframe scenario=B2 ", burst="2")),
    "bframe.frames": ("P1", m_bframe_delete),
    "bframe.counts": ("P1", lambda x: m_pathm(x, 0, "Off", "PATHM bframe scenario=B1 ", deferred="101")),
    "bsum.paths": ("P1", lambda x: m_pathm(x, 0, "Off", "PATHM bsum scenario=B2 ", paths="99")),
    "hit.det": ("P1", lambda x: m_pathm(x, 2, "Off", "PATHM hit scene=H1 ", instance_bytes="1")),
    "miss.det": ("P1", lambda x: m_pathm(x, 1, "X4", "PATHM miss case=stroke1k kind=miss ", errors="1")),
    "reject.det": ("P1", lambda x: m_pathm(x, 4, "Auto", "PATHM reject ", dropped="599")),
    "bframe.det": ("P1", m_bframe_det),
    "bsum.det": ("P1", lambda x: m_pathm(x, 3, "Off", "PATHM bsum scenario=B3 burst=1 ", app_requested="1")),
    "gpu.round": ("P1", lambda x: m_gpu(x, 0, "Off", "H2", round="9")),
    "gpu.order": ("P1", lambda x: m_swap(x, in_block(x, 1, "X4", "path-gpu", lambda y: y.startswith("PATHG gpu ")),
                                         in_block(x, 1, "X4", "path-gpu", lambda y: y.startswith("PATHG gpu "), 1))),
    "gpu.size": ("P1", lambda x: m_gpu(x, 0, "Off", "H3", width="1280")),
    "gpu.frames": ("P1", lambda x: m_gpu(x, 0, "Off", "H3", drained="9")),
    "gpu.list": ("P1", lambda x: m_gpu(x, 0, "Off", "H3", samples="199")),
    "gpu.stats": ("P1", lambda x: m_gpu(x, 0, "Off", "blank", gpu_min_ns="0")),
    "gpu.paths": ("P1", lambda x: m_gpu(x, 0, "Off", "H2", paths="2")),
    "gpu.passes": ("P1", lambda x: m_gpu(x, 0, "Off", "H1", passes="0")),
    "gpu.counts": ("P1", lambda x: m_gpu(x, 0, "Off", "H1", skipped_frames="201")),
    "gpu.valid": ("P1", m_untimed),
    "gpu.det": ("P1", lambda x: m_gpu(x, 4, "X4", "H3", instance_bytes="7")),
    "snap.line": ("P1", m_snap_kernel_below_idle),
    "snap.order": ("P1", m_snap_wall_back),
    "snap.ncpu": ("P1", lambda x: m_snap(x, 0, "ncpu", 1)),
    "snap.cpus": ("P1", lambda x: m_snap(x, 1, "user", 10**12, onward=True)),
    "snap.tree": ("P1", lambda x: m_snap(x, 1, "self", 10**10, onward=True)),
    "snap.children": ("P1", lambda x: m_snap(x, 1, "children", 1, onward=True)),
    "snap.gap": ("P1", lambda x: m_snap(x, 2, "wall_ns", 200 * 10**9, onward=True)),
    "gauge.k": ("gauge", lambda x: [re.sub(r"^== round 1 spinners 1$", "== round 1 spinners 2", y) for y in x]),
    "gauge.busy": ("gauge", m_gauge_busy),
    "gauge.seconds": ("gauge", lambda x: m_busy(x, 2, seconds="9.0")),
    "gauge.timeout": ("gauge", lambda x: m_busy_end(x, 3, timeout="1")),
    "gauge.elapsed": ("gauge", lambda x: m_busy(x, 1, elapsed_ns=str(9 * 10**9))),
}


def tree_file(log, change=lambda lines: lines, name="tree-m.txt"):
    """Tệp bằng chứng bước 6 của máy ghi trong `log`, các dòng qua `change`."""
    with open(TP.tree_args(log)[1], encoding="utf-8") as f:
        return write(name, join(change(f.read().splitlines())))


class TreeGateTest(Base):
    """Cổng chấp nhận [tree.gate] (mục CHẶN 3 của Codex pathb9rtx-r6b): không số nào của log thật được báo khi bước 6 chưa
    đạt trên chính máy Windows đó, với đúng kit, TRƯỚC khi log bắt đầu."""

    def setUp(self):
        p1, p2, gauge = self.base()
        self.p1, self.p2, self.g = write("tg-1.log", p1), write("tg-2.log", p2), write("tg-g.log", gauge)
        self.modes = [("--run", self.p1), ("--gauge", self.g), ("--verdict", self.p1, self.p2, "--gauge", self.g)]

    def refused(self, args, *evidence):
        code, out = parse_main(*args, *evidence, tree=False)
        self.expect_error(code, out, "tree.gate")
        for word in ("GAUGE=", "RTX_DATA", "RTX_ROW", "| vòng |"):
            self.assertNotIn(word, out)

    def test_every_report_of_a_real_log_needs_the_evidence(self):
        for args in self.modes:
            with self.subTest(args[0]):
                self.refused(args)
                self.refused(args, "--tree-check", os.path.join(TMP, "khong-co.txt"))
                code, out = parse_main(*args)
                self.assertEqual(code, 0, out)

    def test_bad_evidence_is_refused(self):
        def edit(old, new):
            def change(lines):
                self.assertTrue(any(old in x for x in lines), old)
                return [x.replace(old, new) for x in lines]
            return change

        name = K.TREE_CHECK_NAMES[10]
        started = get_field(lines_of(self.base()[0])[0], "started")
        cases = {
            "platform": edit("platform=win32", "platform=linux"),
            "kit khác": edit(f"kit={K.kit_hash()}", "kit=" + "0" * 64),
            "một kiểm lỗi": edit(f"{name} ok", f"{name} con%20song"),
            "thiếu một kiểm": lambda x: [y for y in x if name not in y],
            "kiểm lặp": lambda x: [z for y in x for z in ([y, y] if name in y else [y])],
            "tổng lỗi": edit("TREE_CHECK_ALL ok", "TREE_CHECK_ALL failed"),
            "thiếu META": lambda x: x[1:],
            "bị cắt": lambda x: x[:-3],
            "thiếu LEFTOVER_ALL": lambda x: x[:-1],
            "còn sót": edit("none mark=rtx-tree- left=0", "found mark=rtx-tree- left=1"),
            "không rõ": edit("none mark=rtx-tree- left=0 unclear=0", "unknown mark=rtx-tree- left=0 unclear=2"),
            "none nhưng còn mục không rõ": edit("unclear=0", "unclear=2"),
            "dấu của bước 5": edit("mark=rtx-tree-", "mark=fake_frame_report.py"),
            "dòng LEFTOVER thừa": lambda x: [*x, "LEFTOVER pid=1 cmd='x'"],
            "hai lần chạy một tệp": lambda x: x + x,
            "máy khác": lambda x: [re.sub(r" host=\S+", " host=khac", y) for y in x],
            "HEAD khác": lambda x: [re.sub(r" head=\S+", " head=" + "9" * 40, y) for y in x],
            "tree khác": lambda x: [re.sub(r" tree=\S+", " tree=" + "9" * 40, y) for y in x],
            "không đọc được HEAD": lambda x: [re.sub(r" head=\S+", " head=-", y) for y in x],
            "thiếu HEAD": lambda x: [re.sub(r" head=\S+", "", y) for y in x],
            "Python khác": lambda x: [re.sub(r" python=\S+", " python=2.7", y) for y in x],
            "bản Windows khác": lambda x: [re.sub(r" os=\S+", " os=khac", y) for y in x],
            "giờ hỏng": lambda x: [re.sub(r" ended=\S+", " ended=x", y) for y in x],
            "xong sau khi lượt bắt đầu": lambda x: x[:-1] + [set_field(x[-1], "ended", "2099-01-01T00:00:00Z")],
            "tìm còn sót khi kiểm chưa xong": lambda x: x[:-1] + [set_field(x[-1], "started", "2026-12-20T00:01:59.999999Z")],
            "tìm còn sót từ lần trước": lambda x: x[:-1] + [set_field(set_field(
                x[-1], "started", "2026-12-19T00:00:00Z"), "ended", "2026-12-19T00:00:02Z")],
            "LEFTOVER_ALL xong trước khi bắt đầu": lambda x: x[:-1] + [set_field(x[-1], "ended", "2026-12-20T00:02:00.500000Z")],
            "LEFTOVER_ALL không có giờ": lambda x: x[:-1] + [re.sub(r" (started|ended)=\S+", "", x[-1])],
            "kiểm xong trước khi bắt đầu": lambda x: [set_field(x[0], "started", "2026-12-20T00:02:00.500000Z"), *x[1:]],
            "rỗng": lambda x: [],
        }
        for label, change in cases.items():
            with self.subTest(label):
                self.refused(self.modes[0], "--tree-check", tree_file(self.p1, change))
        with self.subTest("chạm lúc bắt đầu"):
            touch = tree_file(self.p1, lambda x: x[:-1] + [set_field(x[-1], "ended", started)])
            code, out = parse_main(*self.modes[0], "--tree-check", touch, tree=False)
            self.assertEqual(code, 0, out)

    def test_order_applies_to_the_gauge_of_a_pair(self):
        # Bước 6 xong giữa thước đo và hai lượt đo: thước đo đã chạy khi cơ chế chưa được kiểm.
        started = get_field(lines_of(self.base()[0])[0], "started")
        late = tree_file(self.p1, lambda x: x[:-1] + [set_field(x[-1], "ended", started)])
        self.refused(self.modes[2], "--tree-check", late)

    def test_every_log_of_a_pair_needs_the_same_commit(self):
        # Thước đo ở commit khác hai lượt: `gauge.pair` không so HEAD, cổng này so từng log với bước 6.
        for key in ("head", "tree"):
            with self.subTest(key), open(self.g, encoding="utf-8") as f:
                lines = f.read().splitlines()
                lines[0] = set_field(lines[0], key, "9" * 40)
                self.refused(("--verdict", self.p1, self.p2, "--gauge", write(f"tg-g-{key}.log", join(lines))),
                             *TP.tree_args(self.p1))

    def test_windows_redirection_formats(self):
        # `>` của Git Bash: UTF-8, CRLF của Python được nhận; `>` của PowerShell 5 (UTF-16) không phải UTF-8 ⇒ từ chối.
        with open(tree_file(self.p1), encoding="utf-8") as f:
            text = f.read()
        crlf = write("tree-crlf.txt", text.replace("\n", "\r\n").encode("utf-8"))
        code, out = parse_main(*self.modes[0], "--tree-check", crlf, tree=False)
        self.assertEqual(code, 0, out)
        code, out = parse_main(*self.modes[0], "--tree-check", write("tree-16.txt", text.encode("utf-16")), tree=False)
        self.assertEqual(code, 2, out)
        self.assertNotIn("RTX_DATA", out)

    def test_real_output_of_step_6_is_understood(self):
        # Đúng dạng mà mã thật in ra (`manual_tree_check`, `sysquery.main`); chỉ các kiểm và nền tảng là giả.
        def named(name):
            def check(Rm, tmp):
                return None
            check.__name__ = name
            return check

        buf = io.StringIO()
        with contextlib.redirect_stdout(buf), mock.patch.object(TT, "TREE_CHECKS", [named(n) for n in K.TREE_CHECK_NAMES]), \
                mock.patch.object(TT.R.P, "head", lambda repo: "a" * 40), \
                mock.patch.object(TT.R.P, "tree", lambda repo: "c" * 40), \
                mock.patch.object(TT.Q, "processes", lambda: {1: ("a.exe", "a"), 2: ("svchost.exe", None)}):
            self.assertEqual(TT.manual_tree_check(), 0)
            self.assertEqual(TT.Q.main(["tree"]), 0)
        text = buf.getvalue().replace(f"platform={sys.platform}", "platform=win32")
        p1 = lines_of(self.base()[0])
        host = re.search(r" host=(\S+) os=(\S+) python=(\S+)", text)
        p1[0] = set_field(set_field(set_field(p1[0], "host", host[1]), "os", host[2]), "python", host[3])
        p1 = set_span(p1, "2098-01-01T00:00:00.000000Z", "2098-01-01T01:00:00.000000Z")
        code, out = parse_main("--run", write("tg-real.log", join(p1)), "--tree-check",
                               write("tree-real.txt", text.encode("utf-8")), tree=False)
        self.assertEqual(code, 0, out)

    def test_fake_logs_do_not_need_it(self):
        code, out = parse_main("--run", write("tg-fake.log", fake_log("base-P1", "measure", "--run", "P1")[1]),
                               "--allow-fake", tree=False)
        self.assertEqual(code, 7, out)


class LockTableTest(Base):
    def test_every_rule_has_a_mutation(self):
        self.assertEqual(sorted(MUTATIONS), sorted(P.CROSS_RULES))
        for code, (kind, text) in P.CROSS_RULES.items():
            self.assertIn(kind, "EDIV", code)
            self.assertTrue(text, code)

    def test_every_rule_code_is_used_in_the_parser(self):
        # Mã ô phải xuất hiện trong mã kiểm (ngoài bảng): dạng "mã", 'mã' hay [mã]; hai ô `.errors` dựng bằng
        # f"{kind}.errors" như kit Linux. Ô V dùng ở `verdict_report`, ô I/D ở `analyse`/`det_diffs`; [kit.linux] ở
        # `load_linux`, trước bảng.
        with open(os.path.join(HERE, "parse.py"), encoding="utf-8") as f:
            src = f.read()
        before, rest = src.split("CROSS_RULES = {", 1)
        body = before + rest.split("\n}\n", 1)[1]
        dynamic = {"miss.errors", "reject.errors"}
        self.assertIn('f"{kind}.errors"', body)
        for code in sorted(set(P.CROSS_RULES) - dynamic - {"gpu.valid"}):
            self.assertTrue(re.search(rf"[\"'\[]{re.escape(code)}[\"'\]]", body), code)
        self.assertIn("def gpu_valid(", body)

    def test_base_logs_are_accepted(self):
        p1, p2, gauge = self.base()
        code, out = self.verdict(p1, p2, gauge)
        self.assertEqual(code, 0, out)
        label = re.search(r"(?m)^VERDICT=(\S+)", out)[1]
        self.assertIn(label, ["ĐẠT", "KHÔNG_ĐẠT", "CHƯA_ĐỦ_DỮ_LIỆU"])
        self.assertRegex(out, "(?m)^" + re.escape(
            f"VERDICT={label} concluded=gpu_chart_10k data_only={','.join(P.ROWS[1:])} "
            f"adapter={K.enc('FAKE NVIDIA GeForce RTX 5060 (du lieu gia)')} identity=renderer_name "
            f"backend=unverified wgpu_backend=- burst_identity=none") + PROVENANCE + "$")
        self.assertIn(f"RTX_VERDICT row=gpu_chart_10k label={label} p1={label} p2={label}\n", out)
        for row in P.ROWS[1:]:
            self.assertIn(f"RTX_VERDICT row={row} label=CHƯA_ĐĂNG_KÝ p1=ĐỦ_3_VÒNG p2=ĐỦ_3_VÒNG\n", out)

    def test_mutations(self):
        p1, p2, gauge = (lines_of(x) for x in self.base())
        for code, (target, fn) in MUTATIONS.items():
            kind = P.CROSS_RULES[code][0]
            with self.subTest(code=code):
                if target == "special":
                    continue
                if target == "P1":
                    out_code, out = parse_main("--run", write(f"m-{code}.log", join(fn(list(p1)))))
                elif target == "tree":
                    path = write("m-tree.log", join(p1))
                    out_code, out = parse_main("--run", path, "--tree-check", tree_file(path, fn), tree=False)
                elif target == "gauge":
                    out_code, out = parse_main("--gauge", write(f"m-{code}.log", join(fn(list(gauge)))))
                else:
                    a, b, g = fn(list(p1), list(p2), list(gauge))
                    out_code, out = self.verdict(join(a), join(b), join(g), tag=f"m-{code}")
                if kind in "EV":
                    self.expect_error(out_code, out, code)
                elif kind == "D":
                    self.assertEqual(out_code, 1, out)
                    self.assertRegex(out, rf"PATH_DETERMINISTIC_DIFF .*\[{re.escape(code)}\]")
                else:
                    self.assertEqual(out_code, 0, out)
                    self.assertIn("RTX_DATA run=P1 row=gpu_chart_10k key=Off:H3 label=CHƯA_ĐỦ_DỮ_LIỆU used=2/5 n=400 ", out)
                    self.assertIn("RTX_ROW run=P1 row=gpu_chart_10k label=CHƯA_ĐỦ_DỮ_LIỆU data=THIẾU_VÒNG", out)

    def test_same_file_twice_is_not_two_runs(self):
        p1, _, gauge = self.base()
        path = write("same.log", p1)
        code, out = parse_main("--verdict", path, path, "--gauge", write("same-g.log", gauge))
        self.expect_error(code, out, "run.distinct")

    def test_runs_are_reported_by_label_not_by_argument_order(self):
        # P1 thiếu vòng, P2 đủ: đảo hai đối số không được đổi `p1=` với `p2=` (và báo cáo giống hệt từng byte).
        p1, p2, gauge = (lines_of(x) for x in self.base())
        a = write("order-a.log", join(m_gpu(list(p1), 2, "Off", "H3", instance_bytes="7")))
        b, g = write("order-b.log", join(p2)), write("order-g.log", join(gauge))
        code, out = parse_main("--verdict", a, b, "--gauge", g)
        swapped_code, swapped = parse_main("--verdict", b, a, "--gauge", g)
        self.assertEqual((code, swapped_code), (1, 1), swapped)
        self.assertRegex(swapped, r"RTX_VERDICT row=gpu_chart_10k label=CHƯA_ĐỦ_DỮ_LIỆU p1=CHƯA_ĐỦ_DỮ_LIỆU p2=\S+")
        self.assertEqual(out, swapped)

    def test_det_diff_makes_the_registered_row_insufficient(self):
        p1, p2, gauge = (lines_of(x) for x in self.base())
        a = m_gpu(list(p1), 2, "Off", "H3", instance_bytes="7")
        code, out = self.verdict(join(a), join(p2), join(gauge), tag="det")
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"RTX_DATA run=P1 row=gpu_chart_10k key=Off:H3 .* det=1\n")
        self.assertIn("RTX_ROW run=P1 row=gpu_chart_10k label=CHƯA_ĐỦ_DỮ_LIỆU data=THIẾU_VÒNG", out)
        self.assertRegex(out, r"RTX_VERDICT row=gpu_chart_10k label=CHƯA_ĐỦ_DỮ_LIỆU p1=CHƯA_ĐỦ_DỮ_LIỆU p2=\S+")
        self.assertIn("VERDICT=CHƯA_ĐỦ_DỮ_LIỆU ", out)

    def test_wgpu_backend_is_recorded_and_must_match_between_runs(self):
        p1, p2, gauge = (lines_of(x) for x in self.base())
        a, b = m_meta(list(p1), wgpu_backend="vulkan"), m_meta(list(p2), wgpu_backend="vulkan")
        code, out = self.verdict(join(a), join(b), join(gauge), tag="be")
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"(?m)^VERDICT=.* backend=unverified wgpu_backend=vulkan burst_identity=none ")
        code, out = self.verdict(join(a), join(m_meta(list(p2), wgpu_backend="dx12")), join(gauge), tag="be2")
        self.expect_error(code, out, "meta.pair")

    def test_driver_records_the_requested_wgpu_backend(self):
        _, data, _ = fake_log("backend-P1", "measure", "--run", "P1", env={"WGPU_BACKEND": "vulkan"})
        self.assertEqual(get_field(lines_of(data)[0], "wgpu_backend"), "vulkan")


class SpecialRuleTest(Base):
    def test_fake_logs_need_the_flag_and_never_exit_zero(self):
        _, data, _ = fake_log("base-P1", "measure", "--run", "P1")
        path = write("fake.log", data)
        code, out = parse_main("--run", path)
        self.expect_error(code, out, "meta.real")
        code, out = parse_main("--run", path, "--allow-fake")
        self.assertEqual(code, 7, out)
        self.assertNotIn("VERDICT=", out)
        self.assertNotRegex(out, r"(?m)^RTX_")
        self.assertRegex(out, r"FAKE RTX_ROW run: P1 row: gpu_chart_10k label: \S+ data: ĐỦ_3_VÒNG")
        self.assertIn("EVIDENCE: fake", out)

    def test_fake_two_run_verdict(self):
        p1 = fake_log("base-P1", "measure", "--run", "P1")[1]
        p2 = fake_log("base-P2", "measure", "--run", "P2", "--fake-seed", "2")[1]
        # Log thước đo giả được sinh một lần, có thể SAU hai lượt (tuỳ thứ tự test): đặt giờ trước chúng [gauge.order].
        g = join(set_span(lines_of(fake_log("gauge", "gauge")[1]), "2026-12-21T00:00:00Z", "2026-12-21T00:01:00Z"))
        code, out = parse_main("--verdict", write("f1.log", p1), write("f2.log", p2), "--gauge", write("fg.log", g),
                               "--allow-fake")
        self.assertEqual(code, 7, out)
        self.assertRegex(out, r"FAKE VERDICT: \S+ concluded: gpu_chart_10k data_only: gpu_chart_10k_msaa,")
        self.assertNotIn("VERDICT=", out)

    def test_linux_parser_pin(self):
        self.assertEqual(K.file_sha256(P.LINUX_PARSE_PATH), P.LINUX_PARSE_SHA256)
        old = P.LINUX_PARSE_SHA256
        try:
            P.LINUX_PARSE_SHA256 = "0" * 64
            with self.assertRaises(P.KitError) as e:
                P.load_linux()
            self.assertIn("[kit.linux]", str(e.exception))
        finally:
            P.LINUX_PARSE_SHA256 = old
        old_err = P.LINUX_ERROR
        try:
            P.LINUX_ERROR = "giả lập [kit.linux]"
            code, out = parse_main("--run", "x.log")
            self.expect_error(code, out, "kit.linux")
        finally:
            P.LINUX_ERROR = old_err


class ProvenanceMetaTest(Base):
    """Mục 1 của Codex pathb9rtx-r4, phía parser: lượt thật mang bằng chứng binary đo là của HEAD sạch (head, tree,
    tree_clean, rustc -Vv, cargo -V, bin) [meta.head]; hai lượt cùng các phần đó [meta.pair]; dòng VERDICT ghi chúng."""

    def test_real_run_needs_every_part_of_the_pin(self):
        p1 = lines_of(self.base()[0])
        for key, value in [("tree", "-"), ("tree_clean", "0"), ("tree_clean", "-"), ("rustc", "-"), ("cargo", "-"),
                           ("head", "-"), ("bin", "-"), ("workload", "-")]:
            with self.subTest(key=key, value=value):
                code, out = parse_main("--run", write(f"pv-{key}-{value}.log", join(m_meta(list(p1), **{key: value}))))
                self.expect_error(code, out, "meta.head")

    def test_pair_must_share_tree_and_toolchain(self):
        p1, p2, gauge = (lines_of(x) for x in self.base())
        for key, value in [("tree", "d" * 40), ("cargo", K.enc("cargo 2.0.0")), ("rustc", K.enc("rustc 2.0.0")),
                           ("workload", "e" * 64)]:
            with self.subTest(key=key):
                code, out = self.verdict(join(p1), join(m_meta(list(p2), **{key: value})), join(gauge), tag=f"pv-{key}")
                self.expect_error(code, out, "meta.pair")

    def test_report_header_shows_the_pin(self):
        code, out = parse_main("--run", write("pv-head.log", self.base()[0]))
        self.assertEqual(code, 0, out)
        self.assertIn(f"tree {'c' * 40}, cây sạch 1", out)
        # Mục 4 của Codex pathb9rtx-r8: báo cáo nêu phạm vi của `tree_clean` (không gồm cấu hình Cargo ngoài cây,
        # biến môi trường).
        self.assertIn("cây sạch 1 (chỉ nguồn git theo dõi khớp HEAD; không gồm cấu hình Cargo bị Git bỏ qua hay ngoài "
                      "cây, biến môi trường CARGO_*/RUSTFLAGS)", out)
        self.assertIn(f"toolchain {P.PV.toolchain_sha256(RUSTC, CARGO)}", out)


class LockMetaTest(Base):
    """Mục 2 của Codex pathb9rtx-r1, phía parser: lượt thật phải mang thẻ khoá của gpu-run.sh, tệp khoá ghi đúng thẻ ở
    đầu lượt và ở mọi `LOCK_CHECK`; hai driver chạy cùng lúc bị bắt bằng khoảng thời gian."""

    def test_fake_run_in_the_right_lock_is_accepted(self):
        p1 = lines_of(self.base()[0])
        tag = K.dec(get_field(p1[0], "lock_tag"))
        self.assertRegex(tag, r"^gpu-base-P1 [0-9]{2}:[0-9]{2}:[0-9]{2} pid=[0-9]+$")
        self.assertEqual(K.dec(get_field(p1[0], "lock")), tag)
        checks = [x for x in p1 if x.startswith("LOCK_CHECK ")]
        self.assertEqual([get_field(x, "phase") for x in checks], ["start"] + [f"round{r}" for r in range(5)] + ["end"])
        self.assertTrue(all(K.dec(get_field(x, "tag")) == tag for x in checks))

    def test_lock_rejections(self):
        p1 = lines_of(self.base()[0])
        other = K.enc("gpu-other 09:00:00 pid=9")
        cases = {
            "no tag": lambda x: m_meta(x, lock_tag="-"),
            "malformed tag": lambda x: m_meta(x, lock_tag=K.enc("gpu-test 10:00"), lock=K.enc("gpu-test 10:00")),
            "arbitrary lock file": lambda x: m_meta(x, lock=K.enc("không phải khoá")),
            "stale lock": lambda x: m_meta(x, lock=other),
        }
        for label, fn in cases.items():
            with self.subTest(label):
                code, out = parse_main("--run", write(f"lock-{len(label)}.log", join(fn(list(p1)))))
                self.expect_error(code, out, "meta.lock")
        for label, fn in {"deleted": lambda x: [y for y in x if not y.startswith("LOCK_CHECK phase=end ")],
                          "lost": lambda x: [set_field(y, "tag", "-") if y.startswith("LOCK_CHECK phase=start ")
                                             else y for y in x],
                          "without tag": lambda x: m_meta(m_meta(x, lock="-", lock_tag="-"), fake="1")}.items():
            with self.subTest(label):
                code, out = parse_main("--run", write(f"held-{len(label)}.log", join(fn(list(p1)))), "--allow-fake")
                self.assertEqual(code, 2, out)
                self.assertIn("[lock.held]", out)

    def test_two_drivers_at_once_are_caught(self):
        # Hai driver trong CÙNG một khoá (cùng thẻ: một lần gpu-run.sh chạy hai lượt song song): khoá còn nguyên, nhưng
        # khoảng thời gian chồng nhau ⇒ [run.overlap]. Hai driver khởi động cùng giây thì [run.distinct] (cùng giờ bắt
        # đầu) bắt trước; cả hai luật đều từ chối cặp. Ca tất định của [run.overlap] là đột biến `run.overlap`.
        outs = [os.path.join(TMP, f"both-{r}") for r in K.RUNS]
        drivers = [shlex.join(TG.driver_argv("measure", "--fake", "--fake-counters", "--run", r, "--out", o))
                   for r, o in zip(K.RUNS, outs)]
        cmd = (f"{drivers[0]} & a=$!; {drivers[1]} & b=$!; wait $a; ea=$?; wait $b; eb=$?; "
               f'echo "DRIVERS=$ea,$eb"')
        code, text = TG.under_stub(TMP, "both", cmd, os.path.join(TMP, "both.lock"))
        self.assertIn("DRIVERS=0,0", text)
        logs = [os.path.join(o, f"rtx-{r}.log") for r, o in zip(K.RUNS, outs)]
        code, out = parse_main("--verdict", *logs, "--gauge", logs[0], "--allow-fake")
        self.assertEqual(code, 2, out)
        self.assertRegex(out, r"\[run\.(overlap|distinct)\]")
        spans = []
        for path in logs:
            with open(path, encoding="utf-8") as f:
                text = f.read()
            spans.append((re.search(r" started=(\S+)", text).group(1),
                          re.search(r"RTX_END status=ok ended=(\S+)", text).group(1)))
        self.assertTrue(P.may_overlap(*spans), spans)


class OverlapTest(Base):
    """Mục 6 của Codex pathb9rtx-r3: giờ `started`/`ended` tới micro giây; chồng dưới một giây bị bắt, chạm nhau thì
    không; log cũ ghi tới giây được so thận trọng (chồng nếu CÓ THỂ chồng)."""

    def test_bounds(self):
        self.assertEqual(P.iso_bounds("2026-12-21T10:00:05.250000Z")[0], P.iso_bounds("2026-12-21T10:00:05.250000Z")[1])
        lo, hi = P.iso_bounds("2026-12-21T10:00:05Z")
        self.assertEqual((hi - lo).total_seconds(), 0.999999)
        for bad in ["2026-12-21T10:00:05.25Z", "2026-12-21T10:00:05.1234567Z", "2026-02-30T10:00:05Z",
                    "2026-12-21 10:00:05Z"]:
            with self.subTest(bad), self.assertRaises(ValueError):
                P._iso(bad)

    def test_may_overlap(self):
        t = "2026-12-21T10:00:{}Z"
        cases = [
            ((t.format("00.000000"), t.format("05.000000")), (t.format("05.000000"), t.format("09.000000")), False),
            ((t.format("00.000000"), t.format("05.000001")), (t.format("05.000000"), t.format("09.000000")), True),
            ((t.format("00.000000"), t.format("05.400000")), (t.format("05.000000"), t.format("09.000000")), True),
            ((t.format("00.000000"), t.format("04.999999")), (t.format("05.000000"), t.format("09.000000")), False),
            ((t.format("00"), t.format("05")), (t.format("05"), t.format("09")), True),
            ((t.format("00"), t.format("05")), (t.format("06"), t.format("09")), False),
            ((t.format("00"), t.format("05")), (t.format("05.500000"), t.format("09.000000")), True),
            ((t.format("00"), t.format("05")), (t.format("05.999999"), t.format("09.000000")), False),
            ((t.format("00"), t.format("05")), (t.format("06.000000"), t.format("09.000000")), False),
        ]
        for a, b, want in cases:
            with self.subTest(a=a, b=b):
                self.assertEqual(P.may_overlap(a, b), want)
                self.assertEqual(P.may_overlap(b, a), want)

    def test_driver_writes_microseconds(self):
        text = self.base()[0].decode("utf-8")
        self.assertRegex(text, r" started=[0-9-]{10}T[0-9:]{8}\.[0-9]{6}Z")
        self.assertRegex(text, r"RTX_END status=ok ended=[0-9-]{10}T[0-9:]{8}\.[0-9]{6}Z\n\Z")

    def verdict_with(self, ended_a, started_b):
        p1, p2, g = self.base()
        a, b = lines_of(p1), lines_of(p2)
        a[0] = set_field(a[0], "started", "2026-12-21T09:00:00.000000Z")
        a[-1] = set_field(a[-1], "ended", ended_a)
        b[0] = set_field(b[0], "started", started_b)
        b[-1] = set_field(b[-1], "ended", "2026-12-21T11:00:00.000000Z")
        return self.verdict(join(a), join(b), g, tag=f"ov{len(ended_a)}{ended_a[-9:]}{started_b[-9:]}")

    def test_touching_runs_pass_and_sub_second_overlap_is_caught(self):
        code, out = self.verdict_with("2026-12-21T10:00:05.000000Z", "2026-12-21T10:00:05.000000Z")
        self.assertNotIn("[run.overlap]", out)
        self.assertIn("VERDICT", out)
        code, out = self.verdict_with("2026-12-21T10:00:05.400000Z", "2026-12-21T10:00:05.000000Z")
        self.expect_error(code, out, "run.overlap")
        # Log cũ (giờ tới giây): kết thúc và bắt đầu cùng giây có thể chồng ⇒ từ chối.
        code, out = self.verdict_with("2026-12-21T10:00:05Z", "2026-12-21T10:00:05.500000Z")
        self.expect_error(code, out, "run.overlap")


# Đột biến của phép kiểm trình tự thước đo [gauge.order]: mỗi cái phải làm `GaugeOrderTest.problems` khác rỗng.
GAUGE_ORDER_MUTANTS = [
    ("bỏ kiểm trình tự thước đo", "        if not ended_before(glog[\"end\"][2], run[\"meta\"][\"started\"]):\n",
     "        if False:\n"),
    ("chỉ kiểm lượt đầu", "    for run in runs:\n        if not ended_before(",
     "    for run in runs[:1]:\n        if not ended_before("),
    ("so giờ tới giây không thận trọng", "    return iso_bounds(ended)[1] <= iso_bounds(started)[0]\n",
     "    return iso_bounds(ended)[0] <= iso_bounds(started)[0]\n"),
    ("chạm nhau bị từ chối", "    return iso_bounds(ended)[1] <= iso_bounds(started)[0]\n",
     "    return iso_bounds(ended)[1] < iso_bounds(started)[0]\n"),
]


class GaugeOrderTest(Base):
    """Mục 2 của Codex pathb9rtx-r9: trình tự của tài liệu mục 3.2-3.4 là thước đo XONG rồi mới tới hai lượt đo; thước đo
    kết thúc sau khi P1 hay P2 đã bắt đầu ⇒ [gauge.order]. P1 09:00–10:00, P2 11:00–12:00."""

    CASES = [
        ("trước cả hai", "08:00:00.000000", "08:05:00.000000", True),
        ("chạm P1", "08:55:00.000000", "09:00:00.000000", True),
        ("chồng P1 một micro giây", "08:55:00.000000", "09:00:00.000001", False),
        ("nằm trong P1", "09:10:00.000000", "09:12:00.000000", False),
        ("trùm cả hai lượt", "08:00:00.000000", "13:00:00.000000", False),
        ("giữa hai lượt", "10:10:00.000000", "10:12:00.000000", False),
        ("nằm trong P2", "11:10:00.000000", "11:12:00.000000", False),
        ("sau cả hai", "13:00:00.000000", "13:02:00.000000", False),
        # Giờ tới giây (log cũ) là khoảng [t, t + 1 s): có thể chồng ⇒ từ chối.
        ("tới giây, cùng giây với P1", "08:55:00", "09:00:00", False),
        ("tới giây, giây trước P1", "08:55:00", "08:59:59", True),
    ]

    def problems(self, Pm):
        """Các ca `Pm` (parse.py hay một đột biến) xử lý sai; mỗi ca chạy với cả hai thứ tự đối số của hai
        lượt, và khi P2 chạy trước P1 (parser xét các lượt theo nhãn, không theo giờ hay thứ tự đối số)."""
        p1, p2, g = (lines_of(x) for x in self.base())
        a = write("go-a.log", join(set_span(p1, "2026-12-21T09:00:00.000000Z", "2026-12-21T10:00:00.000000Z")))
        b = write("go-b.log", join(set_span(p2, "2026-12-21T11:00:00.000000Z", "2026-12-21T12:00:00.000000Z")))
        late = write("go-a2.log", join(set_span(p1, "2026-12-21T11:00:00.000000Z", "2026-12-21T12:00:00.000000Z")))
        early = write("go-b2.log", join(set_span(p2, "2026-12-21T09:00:00.000000Z", "2026-12-21T10:00:00.000000Z")))
        bad = []
        for label, started, ended, ok in self.CASES:
            path = write("go-g.log", join(set_span(g, f"2026-12-21T{started}Z", f"2026-12-21T{ended}Z")))
            for pair in ((a, b), (b, a), (late, early)):
                buf = io.StringIO()
                with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
                    code = Pm.main(["parse.py", "--verdict", *pair, "--gauge", path, *TP.tree_args(a)])
                out = buf.getvalue()
                right = (code == 0 and "VERDICT=" in out) if ok else (
                    code == 2 and "[gauge.order]" in out and "VERDICT=" not in out)
                if not right:
                    bad.append(f"{label}: mã {code}, {out[:200]!r}")
        return bad

    def test_gauge_must_end_before_both_runs(self):
        self.assertEqual(self.problems(P), [])

    def test_every_order_mutant_is_killed(self):
        with open(os.path.join(HERE, "parse.py"), encoding="utf-8") as f:
            src = f.read()
        for label, old, new in GAUGE_ORDER_MUTANTS:
            with self.subTest(label):
                self.assertEqual(src.count(old), 1, f"mẫu đột biến: {old!r}")
                mod = types.ModuleType("parse_mutant")
                mod.__file__ = os.path.join(HERE, "parse.py")
                exec(compile(src.replace(old, new), mod.__file__, "exec"), mod.__dict__)  # noqa: S102 - mã của kit
                self.assertTrue(self.problems(mod), f"đột biến sống: {label}")
        print(f"\nGAUGE_ORDER_MUTANTS {len(GAUGE_ORDER_MUTANTS)} đột biến đã chạy", file=sys.stderr)


class IdentityTest(Base):
    """Mục 1, 2, 7 của Codex pathb9rtx-r2 (thiết kế của PM): định danh GPU của lượt = TÊN adapter do chính các bộ vẽ
    đang đo báo (`adapter_name`), không có truy vấn adapter độc lập. Backend không xác minh (`unverified`). Phần burst
    tạo bộ vẽ riêng trong `headless::run`, không có đường lấy tên qua API công khai: `adapter=unverified`, không phải
    bằng chứng định danh. Test hành vi trên log, không so chuỗi mã nguồn."""

    def check(self, lines, rule, label):
        code, out = parse_main("--run", write(f"id-{label}.log", join(lines)))
        self.expect_error(code, out, rule)

    def p1(self):
        return lines_of(self.base()[0])

    def test_two_renderers_reporting_different_names_are_refused(self):
        p1 = self.p1()
        # Bộ vẽ của một lần chạy path-gpu báo tên khác các bộ vẽ còn lại (cả hai tên đều chứa "RTX 5060").
        self.check(m_gpu_config(list(p1), 2, "Auto", adapter=K.enc(RENAMED)), "adapter.stable", "one-gpu-run")
        # Bộ vẽ của một lần chạy path (tiêu đề khớp dòng config của nó) khác bộ vẽ của ADAPTER_CHECK.
        i, j = block(p1, 1, "Off", "path")
        lines = list(p1)
        lines[i + 1:j] = m_rename(lines[i + 1:j], RENAMED)
        self.check(reseal(lines), "adapter.stable", "one-path-run")
        # Mọi lần chạy cùng một tên, chỉ bộ vẽ của ADAPTER_CHECK khác.
        self.check(m_rename(list(p1), RENAMED, adapter_check=False), "adapter.stable", "adapter-check")

    def test_name_without_the_expected_text_is_refused(self):
        # Mọi bộ vẽ nhất quán với nhau nhưng tên không chứa chuỗi cấu hình kỳ vọng (`expect_adapter` = "RTX 5060").
        self.check(m_rename(self.p1(), "NVIDIA GeForce RTX 4090"), "adapter.expect", "4090")
        self.check(m_rename(self.p1(), "Intel(R) UHD Graphics 770"), "adapter.expect", "igpu")

    def test_burst_without_evidence_cannot_claim_an_identity(self):
        p1 = self.p1()
        name = K.enc("FAKE NVIDIA GeForce RTX 5060 (du lieu gia)")
        self.check(m_bursts(list(p1), adapter=name), "adapter.burst", "burst-name")
        self.check(m_bursts(list(p1), backend="Vulkan"), "adapter.backend", "burst-backend")
        i = in_block(p1, 3, "X4", "path", lambda x: x.startswith("PATHG burst scenario=B2 "))
        self.check(m_delete(list(p1), i), "adapter.burst", "burst-missing")
        i = in_block(p1, 0, "Off", "path-gpu", lambda x: x.startswith("PATHG gpu "))
        self.check(m_insert(list(p1), i, "PATHG burst scenario=B1 adapter=unverified backend=unverified"),
                   "adapter.burst", "burst-in-path-gpu")

    def test_a_claimed_backend_is_refused(self):
        for label, lines in (("all", m_configs(self.p1(), backend="Dx12")),
                             ("one", m_gpu_config(self.p1(), 1, "Off", backend="Vulkan"))):
            with self.subTest(label):
                self.check(lines, "adapter.backend", f"backend-{label}")

    def test_same_name_on_two_backends_is_not_distinguishable(self):
        # GIỚI HẠN đã nêu (tài liệu mục 7): hai adapter cùng tên khác backend (vd. Vulkan và DX12 của cùng một card, hay
        # hai card giống nhau) cho log GIỐNG HỆT nhau, vì bộ vẽ chỉ báo tên. Parser không giả vờ phân biệt: nó nhận cặp
        # lượt và GHI RÕ trong báo cáo và dòng VERDICT rằng backend không xác minh và phần burst không có định danh.
        p1, p2, gauge = self.base()
        code, out = self.verdict(p1, p2, gauge, tag="same-name")
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"(?m)^VERDICT=\S+ concluded=gpu_chart_10k .* identity=renderer_name backend=unverified "
                              r"wgpu_backend=- burst_identity=none" + PROVENANCE + "$")
        self.assertIn("backend không xác minh", out)
        self.assertIn("phần burst không có bằng chứng định danh", out)
        self.assertNotRegex(out, r"(?i)\b(vulkan|dx12|metal)\b")


class GaugeDurationTest(Base):
    """Mục 3 của Codex pathb9rtx-r1: thước đo sai thời lượng, quá hạn hay chạy sai thời gian thực tế không được PASS."""

    def gauge(self):
        return lines_of(self.base()[2])

    def check(self, lines, rule, label):
        code, out = parse_main("--gauge", write(f"gd-{rule}-{label}.log", join(lines)))
        self.expect_error(code, out, rule)
        self.assertNotIn("GAUGE=", out)

    def test_registered_gauge_passes(self):
        code, out = parse_main("--gauge", write("gd-ok.log", join(self.gauge())))
        self.assertEqual(code, 0, out)
        self.assertIn("GAUGE=PASS", out)

    def test_wrong_registered_duration(self):
        g = self.gauge()
        # 9 s ở MỌI chỗ (RTX_META và mọi dòng BUSY nhất quán): vẫn không phải 10 s đăng ký.
        short = m_meta(list(g), seconds="9.0")
        for r in range(len(K.GAUGE_SPINNERS)):
            short = m_busy(short, r, seconds="9.0", elapsed_ns=str(9 * 10**9 + 5))
        self.check(short, "gauge.seconds", "all9")
        self.check(m_meta(list(g), seconds="10.5"), "gauge.seconds", "meta")
        self.check(m_busy(list(g), 0, seconds="10.000001"), "gauge.seconds", "busy")
        self.check(m_meta(list(g), seconds="-"), "meta.registered", "dash")

    def test_timeout(self):
        for r in (0, 5):
            self.check(m_busy_end(list(self.gauge()), r, timeout="1"), "gauge.timeout", str(r))
        # Driver ghi quá hạn là exit=-1 timeout=1: vẫn báo là quá hạn, không chỉ là lỗi.
        self.check(m_busy_end(list(self.gauge()), 2, timeout="1", exit="-1"), "gauge.timeout", "exit")

    def test_actual_time(self):
        g = self.gauge()
        cases = {
            "elapsed_short": m_busy(list(g), 0, elapsed_ns=str(10**10 - 1)),
            "elapsed_long": m_busy(list(g), 4, elapsed_ns=str(10**10 + 500_000_001)),
            "wall_below_elapsed": m_busy_end(list(g), 1, wall_ns=str(10**10)),
            "wall_long": m_busy_end(list(g), 3, wall_ns=str(15 * 10**9 + 1)),
        }
        for label, lines in cases.items():
            with self.subTest(label):
                self.check(lines, "gauge.elapsed", label)

    def test_fake_gauge_keeps_its_own_duration(self):
        # Thước đo giả 0,2 s của driver: đọc được với --allow-fake (không bao giờ mã 0), thời lượng kiểm theo RTX_META.
        data = fake_log("gauge", "gauge")[1]
        self.assertIn(b" seconds=0.2 ", data.split(b"\n", 1)[0])
        code, out = parse_main("--gauge", write("gd-fake.log", data), "--allow-fake")
        self.assertIn(code, (P.FAKE_EXIT, P.FAKE_EXIT + 1), out)
        self.assertNotIn("PARSE_ERROR", out)


def to_crlf(lines, every=1):
    """Kết thúc dòng CRLF cho dòng thứ `every` (1: mọi dòng; 2: xen kẽ LF/CRLF) của mọi khối stdout (giữa đầu phần
    `=== round`/`ADAPTER_CHECK begin` và `RUN_END`/`ADAPTER_CHECK end`). Chưa niêm lại: byte của khối đổi."""
    out, inside, k = [], False, 0
    for x in lines:
        if x.startswith("RUN_END ") or x.startswith("ADAPTER_CHECK end "):
            inside = False
        elif inside:
            k += 1
            if k % every == 0:
                x += "\r"
        out.append(x)
        if x.startswith("=== round ") or x.startswith("ADAPTER_CHECK begin "):
            inside, k = True, 0
    return out


def machine_lines(out):
    """Dòng máy đọc của một báo cáo (bỏ tên tệp: hai log khác tên nhưng cùng số)."""
    return [x for x in out.splitlines() if re.match(r"(RTX_|VERDICT=|GAUGE=|PATH_DETERMINISTIC_DIFF)", x)]


class CrlfTest(Base):
    """Mục 1 của Codex pathb9rtx-r1: stdout của tiến trình con có thể kết thúc dòng bằng CRLF (Windows). Parser băm
    NGUYÊN byte (gồm `\\r`) nhưng phân tích nội dung sau khi bỏ `\\r` cuối dòng: cùng số, cùng kết luận như LF."""

    def test_crlf_and_mixed_stdout_give_the_same_report(self):
        p1, p2, gauge = (lines_of(x) for x in self.base())
        _, want = self.verdict(join(p1), join(p2), join(gauge), tag="lf")
        for label, every in (("crlf", 1), ("mixed", 2)):
            with self.subTest(label):
                a, b, g = (reseal(to_crlf(x, every)) for x in (p1, p2, gauge))
                self.assertIn("\r", "".join(a))
                code, out = self.verdict(join(a), join(b), join(g), tag=label)
                self.assertEqual(code, 0, out[-600:])
                self.assertEqual(machine_lines(out), machine_lines(want))

    def test_crlf_gauge_busy_line(self):
        gauge = lines_of(self.base()[2])
        code, out = parse_main("--gauge", write("crlf-g.log", join(reseal(to_crlf(gauge)))))
        self.assertEqual(code, 0, out)
        self.assertIn("GAUGE=PASS", out)

    def test_crlf_bytes_are_still_hashed(self):
        # Đổi LF ⇒ CRLF mà không niêm lại: byte của stdout khác stdout_sha256 ⇒ [run.hash] (băm trên byte gốc).
        # Khối ADAPTER_CHECK đứng trước nên bị bắt trước; giữ nó LF thì khối của lần chạy bị bắt [run.hash].
        p1 = lines_of(self.base()[0])
        code, out = parse_main("--run", write("crlf-raw.log", join(to_crlf(p1))))
        self.expect_error(code, out, "run.adapter_check")
        self.assertIn("khác stdout_sha256", out)
        crlf, inside = [], False
        for x in to_crlf(p1):
            inside = (inside or x.startswith("ADAPTER_CHECK begin ")) and not x.startswith("ADAPTER_CHECK end ")
            crlf.append(x.rstrip("\r") if inside else x)
        code, out = parse_main("--run", write("crlf-raw-run.log", join(crlf)))
        self.expect_error(code, out, "run.hash")

    def test_driver_with_a_crlf_child(self):
        # Trọn quy trình: `frame_report` giả in CRLF (`RTX_FAKE_CRLF=1`), driver chép nguyên byte, parser chấp nhận.
        data = fake_log("crlf-P1", "measure", "--run", "P1", env={"RTX_FAKE_CRLF": "1"})[1]
        self.assertIn(b"PATHG done\r\n", data)
        code, out = parse_main("--run", write("crlf-e2e.log", realify(data)))
        self.assertEqual(code, 0, out[-600:])
        self.assertIn("RTX_ROW run=P1 row=gpu_chart_10k ", out)

    def test_crlf_lint(self):
        p1 = lines_of(self.base()[0])
        i, j = block(p1, 0, "Off", "path-gpu")
        path = write("crlf-lint.txt", ("".join(x + "\r\n" for x in p1[i + 1:j])).encode("utf-8"))
        code, out = parse_main("--lint", path, "--kind", "path-gpu", "--msaa", "Off", "--round", "0")
        self.assertEqual(code, 0, out)
        self.assertIn("LINT_OK kind=path-gpu", out)


def data_line(out, run, row, key):
    """Trường của dòng `RTX_DATA` (run, row, key)."""
    m = re.search(rf"^RTX_DATA run={run} row={row} key={re.escape(key)} (.*)$", out, re.M)
    return dict(x.split("=", 1) for x in m.group(1).split())


class DataOnlyTest(Base):
    """Mục 4 của Codex pathb9rtx-r1 (quyết định của PM): parser không tự đặt tiêu chí. Chỉ khoá `Off:H3` của
    `gpu_chart_10k` có kết luận (tiêu chí đăng ký ở 7.1); mọi khoá khác chỉ là số liệu nhãn CHƯA_ĐĂNG_KÝ, kể cả khi số
    rất lớn hay rất nhỏ so với 0,5 ms; Δ so `blank` chỉ là số, không dùng làm cận."""

    def test_slow_chart_fails_the_registered_row(self):
        code, out = self.verdict(*self.base("slow", 900_000), tag="slow")
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"(?m)^VERDICT=KHÔNG_ĐẠT concluded=gpu_chart_10k ")
        d = data_line(out, "P1", "gpu_chart_10k", "Off:H3")
        self.assertEqual((d["label"], d["used"], d["n"], d["det"]), ("KHÔNG_ĐẠT", "5/5", "1000", "0"))
        for k in ("p50", "p95", "p99", "round_median"):
            self.assertTrue(870_000 <= float(d[k]) <= 930_000, (k, d))
        self.assertLessEqual(float(d["p50"]), float(d["p95"]))
        self.assertLessEqual(float(d["p95"]), float(d["p99"]))

    def test_fast_chart_passes_and_the_delta_stays_data(self):
        code, out = self.verdict(*self.base(), tag="fast")
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"(?m)^VERDICT=ĐẠT concluded=gpu_chart_10k ")
        d = data_line(out, "P2", "gpu_chart_10k", "Off:H3-blank")
        self.assertEqual(d["label"], "CHƯA_ĐĂNG_KÝ")
        # Δ: số theo vòng, không có phân vị gộp (hai cảnh ở các khung riêng).
        self.assertEqual((d["used"], d["n"], d["p50"], d["p95"], d["p99"]), ("5/5", "5", "-", "-", "-"))
        self.assertTrue(80_000 <= float(d["round_median"]) <= 100_000, d)

    def test_every_key_is_listed(self):
        code, out = parse_main("--run", write("keys.log", self.base()[0]))
        self.assertEqual(code, 0, out)
        labelled = re.findall(r"(?m)^RTX_DATA run=P1 row=(\S+) key=(\S+) label=(\S+) ", out)
        keys = [(row, k) for row, k, _ in labelled]
        concluded = [(row, k) for row, k, label in labelled if label != "CHƯA_ĐĂNG_KÝ"]
        self.assertEqual(concluded, [("gpu_chart_10k", "Off:H3")])
        want = [(row, f"{m}:{s}{'-blank' if d else ''}") for row, ks in P.GPU_KEYS.items() for m, s, d in ks]
        want += [("cpu_path_modes", f"{m}:{k}") for m in K.MODES for k in P.CPU_KEYS]
        self.assertEqual(keys, want)

    def test_loaded_rounds_are_not_samples(self):
        data = realify(fake_log("loaded-P1", "measure", "--run", "P1", "--fake-load", "1.5")[1])
        code, out = parse_main("--run", write("loaded.log", data))
        self.assertEqual(code, 0, out)
        self.assertIn("RTX_DATA run=P1 row=gpu_chart_10k key=Off:H3 label=CHƯA_ĐỦ_DỮ_LIỆU used=0/5 n=0 p50=- p95=- p99=- "
                      "round_median=- round_min=- round_max=- det=0", out)
        self.assertIn("RTX_ROW run=P1 row=gpu_chart_10k label=CHƯA_ĐỦ_DỮ_LIỆU data=THIẾU_VÒNG", out)
        self.assertIn("RTX_ROW run=P1 row=cpu_path_modes label=CHƯA_ĐĂNG_KÝ data=THIẾU_VÒNG", out)

    def test_only_the_registered_acceptance_rule_is_in_the_parser(self):
        # Chỉ có ngưỡng đã đăng ký (0,5 ms của `gpu_chart_10k`); không mượn quy tắc khoá hay gộp của kit Linux.
        with open(os.path.join(HERE, "parse.py"), encoding="utf-8") as f:
            src = f.read()
        for word in ("key_status(", "combine(", "GPU_LIMIT", "MISS_LIMIT", "L.PASS", "L.FAIL", "L.INSUFFICIENT"):
            self.assertNotIn(word, src)
        self.assertEqual(re.findall(r"(?<![0-9_])500_?000(?![0-9_])", src), ["500_000"])
        self.assertEqual((P.CONCLUDED_ROWS, P.CHART_LIMIT_NS), (["gpu_chart_10k"], 500_000))


class FieldSweepTest(Base):
    """Mọi trường của mọi loại dòng máy đọc: xoá, nhân đôi, giá trị sai kiểu ⇒ mã 2."""

    BAD = ["", "x", "-1", "１"]

    SCHEMA_OF = {"meta": ("RTX_META", ""), "snap": ("SNAP", ""), "run_end": ("RUN_END", ""),
                 "config": ("PATHG", "config"), "burst": ("PATHG", "burst"), "gpu": ("PATHG", "gpu"),
                 "hit": ("PATHM", "hit"),
                 "miss": ("PATHM", "miss"), "reject": ("PATHM", "reject"), "bframe": ("PATHM", "bframe"),
                 "bsum": ("PATHM", "bsum"), "nvsmi": ("NVSMI", ""), "end": ("RTX_END", ""),
                 "lock": ("LOCK_CHECK", "")}

    def kinds(self, lines):
        """Chỉ số dòng đại diện cho mỗi loại dòng máy đọc."""
        picks = {"meta": 0}
        for i, x in enumerate(lines):
            for key, pred in (("snap", lambda y: y.startswith("== round 1 start ")),
                              ("run_end", lambda y: y.startswith("RUN_END round=1 run=1 ")),
                              ("config", lambda y: y.startswith("PATHG config mode=path ")),
                              ("burst", lambda y: y.startswith("PATHG burst scenario=B2 ")),
                              ("gpu", lambda y: y.startswith("PATHG gpu scene=H3 ")),
                              ("hit", lambda y: y.startswith("PATHM hit scene=H1 ")),
                              ("miss", lambda y: y.startswith("PATHM miss case=stroke10k ")),
                              ("reject", lambda y: y.startswith("PATHM reject ")),
                              ("bframe", lambda y: y.startswith("PATHM bframe scenario=B3 ")),
                              ("bsum", lambda y: y.startswith("PATHM bsum scenario=B1 burst=1 ")),
                              ("nvsmi", lambda y: y.startswith("NVSMI ")),
                              ("lock", lambda y: y.startswith("LOCK_CHECK phase=round1 ")),
                              ("end", lambda y: y.startswith("RTX_END "))):
                if key not in picks and pred(x):
                    picks[key] = i
        return picks

    def test_sweep(self):
        lines = lines_of(self.base()[0])
        picks = self.kinds(lines)
        self.assertEqual(sorted(picks), sorted(self.SCHEMA_OF))
        for kind, i in picks.items():
            items = lines[i].split(" ")
            start = {"meta": 1, "snap": 4, "run_end": 1, "nvsmi": 1, "end": 1, "lock": 1}.get(kind, 2)
            for pos in range(start, len(items)):
                key = items[pos].split("=", 1)[0]
                variants = [("xoá", items[:pos] + items[pos + 1:]), ("nhân đôi", items[:pos + 1] + items[pos:])]
                check = P.SCHEMAS[self.SCHEMA_OF[kind]][key]
                variants += [(f"{bad!r}", items[:pos] + [f"{key}={bad}"] + items[pos + 1:]) for bad in self.BAD
                             if self.invalid(check, bad)]
                for label, new in variants:
                    with self.subTest(kind=kind, key=key, change=label):
                        mutated = list(lines)
                        mutated[i] = " ".join(new)
                        unsealed = ("meta", "snap", "run_end", "nvsmi", "end", "lock")
                        mutated = mutated if kind in unsealed else reseal(mutated)
                        code, out = parse_main("--run", write("sweep.log", join(mutated)))
                        self.assertEqual(code, 2, out[-400:])
                        self.assertTrue(out.startswith("PARSE_ERROR"), out[-400:])

    @staticmethod
    def invalid(check, bad):
        """`bad` sai kiểu theo chính hàm kiểu của trường (vd. `-1` hợp lệ cho `exit`, `x` hợp lệ cho chữ tự do: những
        giá trị đó không thuộc phép quét kiểu; quan hệ ngữ nghĩa của chúng khoá ở `MUTATIONS`)."""
        try:
            check(bad)
        except ValueError:
            return True
        return False


if __name__ == "__main__":
    unittest.main()
