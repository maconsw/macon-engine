"""Test của `provenance.py` và phần ghim của `run.py` (mục 1 của Codex pathb9rtx-r4: cây sạch TOÀN BỘ theo git, không
danh sách tệp viết tay; ghim HEAD, tree, toolchain; băm binary kiểm lại trước mỗi lần chạy dùng GPU).

- Repo git nhỏ dựng trong thư mục tạm (cấu hình git toàn cục/hệ thống bị tắt để kết quả không phụ thuộc máy chạy test).
- Ca bắt buộc: thay đổi chưa commit ở `rust-toolchain.toml`, `Cargo.lock`, `.cargo/config.toml` (mới, chưa theo dõi), một
  `.rs` mới chưa theo dõi, một `.rs` đã sửa: MỖI cái bị từ chối (driver: mã 8, chưa ghi log); tệp trong thư mục đầu ra,
  `target/` (bỏ qua theo `.gitignore`) và `CARGO_TARGET_DIR` (`target-gpu/`) thì được phép.
- Cây bẩn sau build hay giữa lượt (mã 8, log `RTX_END status=failed`), HEAD/toolchain đổi giữa lượt (mã 7), tệp chạy đổi
  trước một lần chạy dùng GPU (mã 9).
- Workload (mục 3 của Codex pathb9rtx-r4): danh sách và băm mọi nguồn định nghĩa workload lấy từ git; đổi một byte ở
  `path_fixtures.rs` ⇒ từ chối.
- Kịch bản NGẪU NHIÊN: tập thao tác sửa/thêm/xoá/stage/đổi tên trên repo, so `provenance.dirty` với MÔ HÌNH THAM CHIẾU
  viết độc lập (ba bản HEAD/index/cây làm việc). Seed `RTX_PROV_SEED`, số ca `RTX_PROV_SCALE` (hệ số, 1 = 120 ca).
- Cờ `assume-unchanged`/`skip-worktree` che thay đổi khỏi `git status` (mục 3 của Codex pathb9rtx-r5): tệp có cờ ⇒
  từ chối (mã 8), kể cả khi đã sửa mà `git status` rỗng. Thước đo thật kiểm cây sạch trước khi đo (mục 5).
- Xuống dòng (mục 4 của Codex pathb9rtx-r5): tệp nguồn văn bản CRLF và LF cho cùng băm; tài nguyên nhị phân chỉ khác
  CRLF/LF cho băm KHÁC.
- ĐỘT BIẾN của `provenance.py`/`run.py` (bỏ kiểm cuối lượt, bỏ kiểm trước chạy GPU, chỉ kiểm tệp đã theo dõi, bỏ băm
  binary, bỏ kiểm cờ, đổi CRLF cả tệp nhị phân, bỏ kiểm sạch ở thước đo...): mỗi cái phải bị bắt.

Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import contextlib
import hashlib
import io
import os
import random
import re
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
import provenance as P  # noqa: E402
import run as R  # noqa: E402

GIT = shutil.which("git")
# Môi trường git của test: không đọc cấu hình toàn cục/hệ thống (excludesFile, hook, autocrlf của máy chạy test).
GIT_ENV = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "GIT_AUTHOR_NAME": "t",
           "GIT_AUTHOR_EMAIL": "t@example.invalid", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.invalid"}
EX = "crates/macon-engine/examples"
FILES = {
    ".gitignore": "/target\n__pycache__/\n",
    "Cargo.toml": '[workspace]\nmembers = ["crates/macon-engine"]\n',
    "Cargo.lock": "version = 4\n",
    "rust-toolchain.toml": '[toolchain]\nchannel = "1.0.0"\n',
    "crates/macon-engine/Cargo.toml": '[package]\nname = "macon-engine"\n',
    "crates/macon-engine/src/lib.rs": "//! x\npub fn f() {}\n",
    f"{EX}/frame_report.rs": ('#[path = "frame_report/path_fixtures.rs"]\nmod path_fixtures;\n'
                              '#[path = "term_grid_bench/workload.rs"]\nmod workload;\n'
                              'const FONT: &[u8] = include_bytes!("../tests/fonts/f.ttf");\n'
                              '// include_bytes!("khong-co.bin") trong comment: không tính\nfn main() {}\n'),
    f"{EX}/frame_report/path_fixtures.rs": "pub const H1: usize = 100;\n",
    f"{EX}/frame_report/scenes.txt": "H1 H2 H3\n",  # tệp trong frame_report/ không được mã nạp: vẫn là workload
    f"{EX}/term_grid_bench/workload.rs": "pub fn pieces() {}\n",
    f"{EX}/term_grid_bench/main.rs": "fn main() {}\n",
    f"{EX}/text_bench.rs": 'const F: &[u8] = include_bytes!("../tests/fonts/g.ttf");\nfn main() {}\n',
    "crates/macon-engine/tests/fonts/f.ttf": "font f\n",
    "crates/macon-engine/tests/fonts/g.ttf": "font g\n",
    "changes/WP-PATH-perf-rtx/run.py": "# kit\n",
}
OUT = "rtx-out"  # thư mục đầu ra cấp một trong repo (miễn trừ)
TARGET_GPU = "target-gpu"  # CARGO_TARGET_DIR của gpu-run.sh (miễn trừ)
TOOLCHAIN = ("rustc 1.0.0 (test)\nhost: x86_64-unknown-linux-gnu", "cargo 1.0.0 (test)")


def git(repo, *args):
    p = subprocess.run([GIT, *args], cwd=repo, capture_output=True, text=True, timeout=120,
                       env={**os.environ, **GIT_ENV})
    if p.returncode != 0:
        raise AssertionError(f"git {args}: {p.stderr}")
    return p.stdout


def write(repo, rel, text):
    path = os.path.join(repo, *rel.split("/"))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def make_repo(folder):
    """Repo git nhỏ có `FILES`, một commit; trả đường dẫn gốc."""
    repo = os.path.join(folder, "repo")
    os.makedirs(repo)
    git(repo, "init", "-q")
    git(repo, "config", "core.autocrlf", "false")
    for rel, text in FILES.items():
        write(repo, rel, text)
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", "init")
    return repo


def git_env():
    return mock.patch.dict(os.environ, GIT_ENV)


# --- Ca bắt buộc -----------------------------------------------------------------------------------------------------

REQUIRED_DIRTY = {
    "rust-toolchain.toml sửa": lambda repo: write(repo, "rust-toolchain.toml", '[toolchain]\nchannel = "1.1.0"\n'),
    "Cargo.lock sửa": lambda repo: write(repo, "Cargo.lock", "version = 4\n# x\n"),
    ".cargo/config.toml mới": lambda repo: write(repo, ".cargo/config.toml", "[build]\nrustflags = [\"-Cdebuginfo=0\"]\n"),
    ".rs mới chưa theo dõi": lambda repo: write(repo, "crates/macon-engine/src/extra.rs", "pub fn g() {}\n"),
    ".rs đã sửa": lambda repo: write(repo, "crates/macon-engine/src/lib.rs", "//! x\npub fn f() { }\n"),
    "tệp đã theo dõi bị xoá": lambda repo: os.remove(os.path.join(repo, "Cargo.toml")),
    "thay đổi đã stage": lambda repo: (write(repo, "Cargo.toml", "# y\n"), git(repo, "add", "Cargo.toml")),
}
REQUIRED_CLEAN = {
    "thư mục đầu ra": lambda repo: write(repo, f"{OUT}/rtx-P0.log", "x\n"),
    "target/ (.gitignore)": lambda repo: write(repo, "target/release/examples/frame_report", "bin\n"),
    "CARGO_TARGET_DIR": lambda repo: write(repo, f"{TARGET_GPU}/release/examples/frame_report.exe", "bin\n"),
    "__pycache__ (.gitignore)": lambda repo: write(repo, "changes/WP-PATH-perf-rtx/__pycache__/run.cpython-310.pyc", "x"),
}


def measure(Rm, repo, out, hook=None, env=None, extra=(), toolchain=None):
    """`Rm.main measure --fake --fake-counters --repo <repo>` trong tiến trình (kiểm cây sạch như lượt thật);
    `hook(phase)` chạy ở mỗi lần đọc `nvsmi` (`start`, `round<r>`); `toolchain(repo)` thay `provenance.toolchain`
    (mặc định: `TOOLCHAIN`, không chạy rustc). Trả `(mã thoát, stderr)`."""
    err = io.StringIO()

    def nvsmi(log, phase):
        if hook:
            hook(phase)

    argv = ["measure", "--fake", "--fake-counters", "--run", "P1", "--out", out, "--repo", repo, *extra]
    full_env = {"CARGO_TARGET_DIR": os.path.join(repo, TARGET_GPU), "MACON_GPU_LOCK_TAG": "", **(env or {})}
    with git_env(), mock.patch.dict(os.environ, full_env), mock.patch.object(Rm, "nvsmi", nvsmi), \
            mock.patch.object(Rm.P, "toolchain", toolchain or (lambda repo: TOOLCHAIN)), \
            contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
        code = Rm.main(argv)
    return code, err.getvalue()


def read_log(out):
    path = os.path.join(out, "rtx-P1.log")
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as f:
        return f.read()


def meta_of(text):
    return dict(item.partition("=")[::2] for item in text.split("\n", 1)[0].split()[1:])


# Mỗi kiểm dưới đây nhận (mô-đun run, thư mục tạm) và trả mô tả chỗ sai (chữ) hay None: dùng cho test thường và cho
# test đột biến (đột biến phải làm ít nhất một kiểm trả chỗ sai).


def check_required_dirty(Rm, tmp):
    """Mỗi thay đổi chưa commit ⇒ mã 8 ở kiểm TRƯỚC build: không build (không gọi `prepare`), chưa ghi log."""
    for i, (label, change) in enumerate(REQUIRED_DIRTY.items()):
        repo = make_repo(os.path.join(tmp, f"d{i}"))
        with git_env():
            change(repo)
        out = os.path.join(repo, OUT)
        real_prepare, built = Rm.prepare, []

        def prepare(args):
            built.append(1)
            return real_prepare(args)

        with mock.patch.object(Rm, "prepare", prepare):
            code, err = measure(Rm, repo, out)
        if code != 8 or built or read_log(out) is not None:
            return (f"{label}: mã {code}, build {bool(built)}, log {read_log(out) is not None} "
                    f"(cần mã 8, chưa build, chưa ghi log): {err[-300:]}")
    return None


def check_required_clean(Rm, tmp):
    for i, (label, change) in enumerate(REQUIRED_CLEAN.items()):
        repo = make_repo(os.path.join(tmp, f"c{i}"))
        change(repo)
        out = os.path.join(repo, OUT)
        code, err = measure(Rm, repo, out)
        if code != 0:
            return f"{label}: mã {code} (cần 0): {err[-300:]}"
    return None


def check_meta(Rm, tmp):
    """Lượt sạch: metadata ghi đúng HEAD, tree, cây sạch, toolchain và SHA-256 của tệp chạy."""
    repo = make_repo(os.path.join(tmp, "m"))
    out = os.path.join(tmp, "m-out")  # ngoài repo
    code, err = measure(Rm, repo, out)
    if code != 0:
        return f"lượt sạch: mã {code}: {err[-300:]}"
    m = meta_of(read_log(out))
    with git_env():
        head, tree = git(repo, "rev-parse", "HEAD").strip(), git(repo, "rev-parse", "HEAD^{tree}").strip()
    with open(R.FAKE_BIN, "rb") as f:
        bin_sha = hashlib.sha256(f.read()).hexdigest()
    want = {"head": head, "tree": tree, "tree_clean": "1", "rustc": K.enc(TOOLCHAIN[0]), "cargo": K.enc(TOOLCHAIN[1]),
            "bin": bin_sha, "workload": workload_reference(repo)}
    got = {k: m.get(k) for k in want}
    return None if got == want else f"metadata {got}, cần {want}"


# Nguồn định nghĩa workload của repo nhỏ (mục 3 của Codex pathb9rtx-r4), viết tay ĐỘC LẬP với `provenance`:
# `frame_report.rs`, mọi tệp trong `frame_report/`, tệp được nạp qua `#[path]` và phông qua `include_bytes!`; không có
# `text_bench.rs`, phông `g.ttf`, `term_grid_bench/main.rs`, `lib.rs`, tệp chỉ nêu trong comment.
WORKLOAD = [f"{EX}/frame_report.rs", f"{EX}/frame_report/path_fixtures.rs", f"{EX}/frame_report/scenes.txt",
            f"{EX}/term_grid_bench/workload.rs", "crates/macon-engine/tests/fonts/f.ttf"]
# Tệp văn bản của `WORKLOAD` (CRLF đổi LF trước khi băm); phông `.ttf` băm nguyên byte (mục 4 của Codex pathb9rtx-r5).
TEXT_WORKLOAD = {rel for rel in WORKLOAD if rel.endswith((".rs", ".txt"))}


def workload_reference(repo):
    lines = ""
    for rel in sorted(WORKLOAD):
        with open(os.path.join(repo, *rel.split("/")), "rb") as f:
            data = f.read()
        if rel in TEXT_WORKLOAD:
            data = data.replace(b"\r\n", b"\n")
        digest = hashlib.sha256(data).hexdigest()
        lines += f"{rel} {digest}\n"
    return hashlib.sha256(lines.encode("utf-8")).hexdigest()


def check_workload(Rm, tmp):
    """Danh sách và băm workload; đổi MỘT byte ở `path_fixtures.rs` (hay tệp được nạp) đổi băm, tệp khác thì không;
    đổi một byte ở `path_fixtures.rs` chưa commit ⇒ driver từ chối (mã 8), commit giữa lượt ⇒ mã 7 nêu `workload`."""
    Pm = Rm.P
    repo = make_repo(os.path.join(tmp, "w"))
    with git_env():
        files = Pm.workload_files(repo)
        if files != sorted(WORKLOAD):
            return f"workload_files {files}, cần {sorted(WORKLOAD)}"
        base = Pm.workload(repo)
        if base != workload_reference(repo):
            return "băm workload khác bản tham chiếu"
        cases = [(f"{EX}/frame_report/path_fixtures.rs", True), (f"{EX}/term_grid_bench/workload.rs", True),
                 (f"{EX}/frame_report/scenes.txt", True),
                 ("crates/macon-engine/tests/fonts/f.ttf", True), ("crates/macon-engine/src/lib.rs", False),
                 (f"{EX}/text_bench.rs", False)]
        for rel, changes_hash in cases:
            path = os.path.join(repo, *rel.split("/"))
            with open(path, "rb") as f:
                old = f.read()
            with open(path, "wb") as f:
                f.write(old[:-2] + bytes([old[-2] ^ 1]) + old[-1:])  # đổi MỘT byte
            now = Pm.workload(repo)
            with open(path, "wb") as f:
                f.write(old)
            if (now != base) != changes_hash:
                return f"đổi một byte ở {rel}: băm workload {'không ' if changes_hash else ''}đổi"
    path = os.path.join(repo, *f"{EX}/frame_report/path_fixtures.rs".split("/"))
    with open(path, "rb") as f:
        old = f.read()
    with open(path, "wb") as f:
        f.write(old.replace(b"100", b"101"))
    out = os.path.join(tmp, "w-out")
    code, err = measure(Rm, repo, out)
    if code != 8 or "path_fixtures.rs" not in err:
        return f"path_fixtures.rs đổi một byte, chưa commit: mã {code} (cần 8): {err[-300:]}"
    with open(path, "wb") as f:
        f.write(old)

    def commit(phase):
        if phase == "round1":
            with open(path, "wb") as f:
                f.write(old.replace(b"100", b"102"))
            git(repo, "commit", "-q", "-am", "fixture")

    code, err = measure(Rm, repo, os.path.join(tmp, "w-out2"), hook=commit)
    if code != 7 or "workload" not in err:
        return f"path_fixtures.rs đổi và commit giữa lượt: mã {code} (cần 7, nêu workload): {err[-300:]}"
    return None


def check_dirty_after_build(Rm, tmp):
    repo = make_repo(os.path.join(tmp, "b"))
    out = os.path.join(tmp, "b-out")
    real = Rm.prepare

    def prepare(args):
        exe = real(args)
        write(repo, "crates/macon-engine/src/late.rs", "pub fn h() {}\n")  # một tệp xuất hiện trong lúc build
        return exe

    with mock.patch.object(Rm, "prepare", prepare):
        code, err = measure(Rm, repo, out)
    if code != 8 or read_log(out) is not None:
        return f"bẩn sau build: mã {code}, log {read_log(out) is not None} (cần 8, chưa ghi log): {err[-300:]}"
    return None


def check_dirty_mid_run(Rm, tmp):
    cases = {"tệp .rs mới": lambda repo: write(repo, "crates/macon-engine/src/mid.rs", "pub fn m() {}\n"),
             "rust-toolchain.toml sửa": lambda repo: write(repo, "rust-toolchain.toml", "[toolchain]\n"),
             # Chỉ tệp CHƯA theo dõi trong thư mục miễn trừ được miễn: tệp được stage vào đó là mục bẩn.
             "tệp được stage trong thư mục đầu ra": lambda repo: (write(repo, f"{OUT}/staged.txt", "x\n"),
                                                                 git(repo, "add", "-f", f"{OUT}/staged.txt")),
             "tệp mới trong thư mục đầu ra (được phép)": lambda repo: write(repo, f"{OUT}/note.txt", "x\n")}
    for i, (label, change) in enumerate(cases.items()):
        repo = make_repo(os.path.join(tmp, f"r{i}"))
        out = os.path.join(repo, OUT)
        code, err = measure(Rm, repo, out, hook=lambda phase, repo=repo, change=change:
                            change(repo) if phase == "round1" else None)
        text = read_log(out) or ""
        want = 0 if "được phép" in label else 8
        if code != want:
            return f"giữa lượt, {label}: mã {code}, cần {want}: {err[-300:]}"
        if want == 8 and not re.search(r"\nRTX_END status=failed ended=\S+\n\Z", text):
            return f"giữa lượt, {label}: log không kết thúc failed"
    return None


def check_pin_change_mid_run(Rm, tmp):
    repo = make_repo(os.path.join(tmp, "h"))
    out = os.path.join(tmp, "h-out")

    def commit(phase):
        if phase == "round2":
            write(repo, "Cargo.lock", "version = 4\n# commit giữa lượt\n")
            git(repo, "commit", "-q", "-am", "mid")

    code, err = measure(Rm, repo, out, hook=commit)
    if code != 7:
        return f"commit giữa lượt (cây vẫn sạch): mã {code}, cần 7: {err[-300:]}"
    repo = make_repo(os.path.join(tmp, "t"))
    out = os.path.join(tmp, "t-out")
    calls = []

    def toolchain(repo):
        calls.append(1)
        return TOOLCHAIN if len(calls) < 3 else (TOOLCHAIN[0], "cargo 9.9.9 (khác)")

    code, err = measure(Rm, repo, out, toolchain=toolchain)
    if code != 7 or "cargo 9.9.9" not in err:
        return f"toolchain đổi giữa lượt: mã {code}, cần 7: {err[-300:]}"
    return None


def fake_bin_copy(tmp):
    """Bản chép của `fake_frame_report.py` (kèm `kitlib.py` mà nó import) để test đổi được tệp chạy."""
    os.makedirs(tmp, exist_ok=True)
    path = os.path.join(tmp, "fake_frame_report.py")
    shutil.copyfile(R.FAKE_BIN, path)
    shutil.copyfile(os.path.join(HERE, "kitlib.py"), os.path.join(tmp, "kitlib.py"))
    return path


def check_binary_changed(Rm, tmp):
    """Tệp chạy đổi giữa lượt (sau vòng 1) ⇒ mã 9 trước lần chạy kế, log `failed`; đổi sau build (trước kiểm adapter)
    ⇒ mã 9, chưa ghi log."""
    repo = make_repo(os.path.join(tmp, "x"))
    out = os.path.join(tmp, "x-out")
    copy = fake_bin_copy(os.path.join(tmp, "bin1"))

    def touch_bin(phase):
        if phase == "round1":
            with open(copy, "a", encoding="utf-8") as f:
                f.write("# đổi\n")

    with mock.patch.object(Rm, "FAKE_BIN", copy):
        code, err = measure(Rm, repo, out, hook=touch_bin)
    text = read_log(out) or ""
    if code != 9 or "=== round 2 run 0" in text or not re.search(r"\nRTX_END status=failed ended=\S+\n\Z", text):
        return f"tệp chạy đổi giữa lượt: mã {code} (cần 9, không chạy vòng 2): {err[-300:]}"
    out = os.path.join(tmp, "y-out")
    copy = fake_bin_copy(os.path.join(tmp, "bin2"))  # ngoài repo `x`: tệp lạ trong repo làm cây bẩn (mã 8)
    real_pin, n = Rm.source_pin, []

    def source_pin(repo, exempt):
        n.append(1)
        if len(n) == 2:  # ghim sau build: tệp chạy đổi ngay sau đó, trước kiểm adapter
            with open(copy, "a", encoding="utf-8") as f:
                f.write("# đổi\n")
        return real_pin(repo, exempt)

    with mock.patch.object(Rm, "FAKE_BIN", copy), mock.patch.object(Rm, "source_pin", source_pin):
        code, err = measure(Rm, repo, out)
    if code != 9 or read_log(out) is not None:
        return f"tệp chạy đổi trước kiểm adapter: mã {code} (cần 9, chưa ghi log): {err[-300:]}"
    return None


def check_hidden_flags(Rm, tmp):
    """Mục 3 của Codex pathb9rtx-r5: tệp đã theo dõi có cờ `assume-unchanged`/`skip-worktree` bị `git status` bỏ qua.
    Đặt cờ rồi sửa tệp (`git status` rỗng, kiểm ở đây) ⇒ driver vẫn từ chối (mã 8, nêu tệp, chưa ghi log); cờ đặt mà
    tệp chưa sửa cũng bị từ chối (không chứng minh được nội dung khớp HEAD)."""
    for i, (flag, edit) in enumerate([("--assume-unchanged", True), ("--skip-worktree", True),
                                      ("--assume-unchanged", False), ("--skip-worktree", False)]):
        repo = make_repo(os.path.join(tmp, f"f{i}"))
        with git_env():
            git(repo, "update-index", flag, "Cargo.lock")
            if edit:
                write(repo, "Cargo.lock", "version = 4\n# sửa sau khi đặt cờ\n")
            if git(repo, "status", "--porcelain=v1", "--untracked-files=all"):
                return f"{flag}: git status không rỗng, ca kiểm không còn ý nghĩa"
        out = os.path.join(tmp, f"f{i}-out")
        code, err = measure(Rm, repo, out)
        if code != 8 or "Cargo.lock" not in err or read_log(out) is not None:
            return f"cờ {flag}, sửa={edit}: mã {code} (cần 8, nêu Cargo.lock, chưa ghi log): {err[-300:]}"
    return None


def check_line_endings(Rm, tmp):
    """Mục 4 của Codex pathb9rtx-r5: băm workload chỉ đổi CRLF thành LF ở tệp nguồn văn bản; tài nguyên nhị phân
    (`include_bytes!` phông) băm nguyên byte."""
    Pm = Rm.P
    folder = os.path.join(tmp, "crlf")
    os.makedirs(folder)
    pairs = {"f.ttf": False, "g.otf": False, "i.png": False, "a.rs": True, "b.wgsl": True, "c.toml": True}
    for name, same in pairs.items():
        lf, crlf = os.path.join(folder, "lf-" + name), os.path.join(folder, "crlf-" + name)
        with open(lf, "wb") as f:
            f.write(b"\x00\x01line\nmore\n")
        with open(crlf, "wb") as f:
            f.write(b"\x00\x01line\r\nmore\r\n")
        if (Pm.file_sha256(lf) == Pm.file_sha256(crlf)) != same:
            return f"{name}: CRLF và LF cho băm {'khác' if same else 'giống'} (cần {'giống' if same else 'khác'})"
    repo = make_repo(os.path.join(tmp, "crlf-repo"))
    with git_env():
        base = Pm.workload(repo)
        for rel, changes_hash in [("crates/macon-engine/tests/fonts/f.ttf", True),
                                  (f"{EX}/frame_report/path_fixtures.rs", False)]:
            path = os.path.join(repo, *rel.split("/"))
            with open(path, "rb") as f:
                old = f.read()
            with open(path, "wb") as f:
                f.write(old.replace(b"\n", b"\r\n"))
            now = Pm.workload(repo)
            with open(path, "wb") as f:
                f.write(old)
            if (now != base) != changes_hash:
                return f"{rel} đổi LF thành CRLF: băm workload {'không ' if changes_hash else ''}đổi"
    return None


def check_gauge_clean(Rm, tmp):
    """Mục 5 của Codex pathb9rtx-r5: thước đo thật kiểm cây sạch TRƯỚC khi đo (parser đòi `tree_clean=1` ở mọi lượt
    thật): cây bẩn ⇒ mã 8, chưa ghi log (trước cả phép kiểm hệ điều hành, nên kiểm được ngoài Windows)."""
    out = os.path.join(tmp, "g-out")
    pin = {"head": "a" * 40, "tree": "b" * 40, "dirty": ("?? crates/macon-engine/src/x.rs",), "rustc": "r",
           "cargo": "c", "workload": "f" * 64}
    err = io.StringIO()
    with mock.patch.object(Rm, "source_pin", lambda repo, exempt: dict(pin)), \
            mock.patch.dict(os.environ, {"MACON_GPU_LOCK_TAG": ""}), \
            contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
        code = Rm.main(["gauge", "--out", out])
    if code != 8 or "x.rs" not in err.getvalue() or os.path.exists(os.path.join(out, "rtx-gauge.log")):
        return f"thước đo thật, cây bẩn: mã {code} (cần 8, chưa ghi log): {err.getvalue()[-300:]}"
    return None


def check_exempt_rules(Rm, tmp):
    repo = make_repo(os.path.join(tmp, "e"))
    bad = {"gốc repo": repo, "thư mục lồng": os.path.join(repo, "crates", "new-out"),
           "thư mục lồng, cha không có tệp theo dõi": os.path.join(repo, "newtop", "inner"),
           ".cargo": os.path.join(repo, ".cargo"), "thư mục có tệp đã theo dõi": os.path.join(repo, "changes")}
    for label, out in bad.items():
        code, err = measure(Rm, repo, out)
        if code != 2:
            return f"--out {label}: mã {code}, cần 2: {err[-300:]}"
    code, err = measure(Rm, repo, os.path.join(tmp, "e-out"), env={"CARGO_TARGET_DIR": os.path.join(repo, "crates")})
    if code != 2:
        return f"CARGO_TARGET_DIR có tệp đã theo dõi: mã {code}, cần 2"
    return None


def check_git_warning_is_refused(Rm, tmp):
    """`git status` hay `git ls-files` mã 0 nhưng có cảnh báo ở stderr ⇒ không đọc được cây ⇒ mã 2, chưa ghi log, cảnh
    báo tới được người chạy."""
    warning = b"warning: could not open directory 'x/': Permission denied\n"
    real = subprocess.run
    for i, (command, option) in enumerate((("status", "--porcelain=v1"), ("ls-files", "-v"))):
        repo = make_repo(os.path.join(tmp, f"warn{i}"))

        def run(argv, *args, **kw):
            p = real(argv, *args, **kw)
            if list(argv[:3]) == ["git", command, option]:
                p.stderr = warning
            return p

        out = os.path.join(tmp, f"warn{i}-out")
        with mock.patch.object(subprocess, "run", run):
            code, err = measure(Rm, repo, out)
        if code != 2 or "could not open directory" not in err or read_log(out) is not None:
            return f"git {command} có cảnh báo: mã {code} (cần 2, nêu cảnh báo, chưa ghi log): {err[-300:]}"
    return None


CHECKS = [check_git_warning_is_refused, check_required_dirty, check_required_clean, check_meta, check_dirty_after_build, check_dirty_mid_run,
          check_pin_change_mid_run, check_binary_changed, check_exempt_rules, check_workload, check_hidden_flags,
          check_line_endings, check_gauge_clean]


@unittest.skipUnless(GIT, "cần git")
class ProvenanceDriverTest(unittest.TestCase):
    """Các ca bắt buộc, qua `run.main` thật (`--fake --repo`: kiểm cây sạch như lượt thật)."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rtx-prov-")
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_git_warnings_are_refused(self):
        self.assertIsNone(check_git_warning_is_refused(R, self.tmp))

    def test_required_dirty_cases_are_refused(self):
        self.assertIsNone(check_required_dirty(R, self.tmp))

    def test_output_target_and_ignored_files_are_allowed(self):
        self.assertIsNone(check_required_clean(R, self.tmp))

    def test_meta_records_the_pin(self):
        self.assertIsNone(check_meta(R, self.tmp))

    def test_tree_dirtied_during_build_is_refused(self):
        self.assertIsNone(check_dirty_after_build(R, self.tmp))

    def test_tree_dirtied_mid_run_fails_the_run(self):
        self.assertIsNone(check_dirty_mid_run(R, self.tmp))

    def test_head_or_toolchain_change_mid_run_fails_the_run(self):
        self.assertIsNone(check_pin_change_mid_run(R, self.tmp))

    def test_binary_change_before_a_gpu_run_stops_the_run(self):
        self.assertIsNone(check_binary_changed(R, self.tmp))

    def test_workload_covers_every_source_that_defines_it(self):
        self.assertIsNone(check_workload(R, self.tmp))

    def test_exempt_folder_rules(self):
        self.assertIsNone(check_exempt_rules(R, self.tmp))

    def test_assume_unchanged_and_skip_worktree_are_refused(self):
        self.assertIsNone(check_hidden_flags(R, self.tmp))

    def test_only_text_sources_have_line_endings_normalized(self):
        self.assertIsNone(check_line_endings(R, self.tmp))

    def test_real_gauge_checks_the_tree_before_measuring(self):
        self.assertIsNone(check_gauge_clean(R, self.tmp))

    def test_repo_option_needs_fake(self):
        code, err = measure(R, self.tmp, os.path.join(self.tmp, "o"), extra=())
        self.assertNotEqual(code, 0)  # self.tmp không phải repo git: không đọc được ⇒ mã 2
        argv = ["measure", "--run", "P1", "--out", os.path.join(self.tmp, "o2"), "--repo", self.tmp]
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(R.main(argv), 2)

    def test_not_a_repo_or_inside_another_repo_is_unreadable(self):
        repo = make_repo(self.tmp)
        sub = os.path.join(repo, "crates")
        with git_env():
            self.assertIsNone(P.head(sub), "thư mục con của repo không phải gốc ⇒ không tin")
            self.assertIsNone(P.dirty(sub, []))
            self.assertIsNone(P.head(os.path.dirname(repo)))
            self.assertIsNotNone(P.head(repo))


# --- Mô hình tham chiếu ngẫu nhiên -----------------------------------------------------------------------------------

IGNORED_PREFIXES = ("target/",)
EXEMPT_PREFIXES = (f"{OUT}/", f"{TARGET_GPU}/")
NEW_DIRS = ["", ".cargo/", "crates/macon-engine/src/", f"{EX}/", f"{EX}/frame_report/", "changes/", f"{OUT}/",
            f"{OUT}/sub/", f"{TARGET_GPU}/release/", "target/debug/", "crates/macon-engine/src/__pycache__/", "newdir/"]


class Model:
    """MÔ HÌNH THAM CHIẾU (viết độc lập với `provenance`): ba bản `head`, `index`, `work` (đường dẫn → nội dung).
    Mục bẩn = đường dẫn mà index khác HEAD, hay đã có trong index mà cây làm việc khác index, hay chưa có trong index mà
    có trên đĩa, không bị bỏ qua và không nằm trong thư mục miễn trừ. Bị bỏ qua: `target/...`, `.../__pycache__/...`,
    chỉ khi `.gitignore` còn trên đĩa (git đọc `.gitignore` của cây làm việc; thao tác ngẫu nhiên có thể xoá hay đổi
    tên nó; dòng thêm vào cuối nó không khớp tên tệp nào của kịch bản)."""

    def __init__(self, files):
        self.head = dict(files)
        self.index = dict(files)
        self.work = dict(files)

    def ignored(self, path):
        return ".gitignore" in self.work and (path.startswith(IGNORED_PREFIXES) or "__pycache__/" in path)

    def dirty(self):
        out = set()
        for p in set(self.head) | set(self.index):
            if self.head.get(p) != self.index.get(p) or (p in self.index and self.work.get(p) != self.index[p]):
                out.add(p)
        for p in self.work:
            if p not in self.index and not self.ignored(p) and not p.startswith(EXEMPT_PREFIXES):
                out.add(p)
        return out


def random_ops(rng, model, repo, n):
    """`n` thao tác ngẫu nhiên lên cả repo thật và mô hình; trả danh sách mô tả."""
    done = []
    for _ in range(n):
        kind = rng.choice(["modify", "same", "delete", "add", "add", "stage", "rename"])
        tracked = sorted(p for p in model.work if p in model.index)
        if kind in ("modify", "same", "delete", "rename") and not tracked:
            kind = "add"
        if kind == "modify":
            p = rng.choice(tracked)
            text = model.work[p] + rng.choice(["x\n", "\n", "// y\n"])
            write(repo, p, text)
            model.work[p] = text
        elif kind == "same":  # ghi lại đúng nội dung cũ (git so nội dung, không chỉ thời gian sửa)
            p = rng.choice(tracked)
            write(repo, p, model.work[p])
        elif kind == "delete":
            p = rng.choice(tracked)
            os.remove(os.path.join(repo, *p.split("/")))
            del model.work[p]
        elif kind == "add":
            p = rng.choice(NEW_DIRS) + f"n{rng.randrange(10**6)}" + rng.choice([".rs", ".toml", ".log", ""])
            if p in model.work or p in model.index:
                continue
            text = f"new {rng.randrange(1000)}\n"
            write(repo, p, text)
            model.work[p] = text
        elif kind == "stage":
            cands = sorted((set(model.work) | set(model.index)) - {p for p in model.work if model.ignored(p)})
            if not cands:
                continue
            p = rng.choice(cands)
            git(repo, "add", "-A", "--", p)
            if p in model.work:
                model.index[p] = model.work[p]
            else:
                model.index.pop(p, None)
        else:  # rename (git mv, cùng thư mục): đổi cả index và cây làm việc
            p = rng.choice(tracked)
            if model.work[p] != model.index[p]:
                continue
            q = p.rsplit("/", 1)[0] + f"/mv{rng.randrange(10**6)}.rs" if "/" in p else f"mv{rng.randrange(10**6)}.rs"
            if q in model.work or q in model.index:
                continue
            git(repo, "mv", "--", p, q)
            model.index[q] = model.index.pop(p)
            model.work[q] = model.work.pop(p)
        done.append((kind, p))
    return done


SEED = int(os.environ.get("RTX_PROV_SEED", "20261221"))
N_RANDOM = 120 * max(1, int(os.environ.get("RTX_PROV_SCALE", "1")))


def random_mismatch(Pm, template, tmp, seed):
    """Một kịch bản ngẫu nhiên: chép repo mẫu, thao tác, so `Pm.dirty` với mô hình. Trả mô tả chỗ lệch hay None."""
    rng = random.Random(seed)
    repo = os.path.join(tmp, f"s{seed}")
    shutil.copytree(template, repo, symlinks=True)
    model = Model(FILES)
    with git_env():
        # Như driver: thư mục miễn trừ xác định MỘT lần đầu lượt; sau đó tệp được stage vào đó vẫn là mục bẩn.
        exempt = Pm.exempt_dirs(repo, [os.path.join(repo, OUT), os.path.join(repo, TARGET_GPU)])
        ops = random_ops(rng, model, repo, rng.randrange(0, 7))
        entries = Pm.dirty(repo, exempt)
    shutil.rmtree(repo, ignore_errors=True)
    if entries is None:
        return f"seed={seed}: không đọc được git"
    got, want = Pm.dirty_paths(entries), model.dirty()
    if got != want:
        return f"seed={seed} ops={ops}: provenance {sorted(got)}, mô hình {sorted(want)}"
    if (Pm.unclean({"head": "a", "tree": "b", "dirty": tuple(entries), "rustc": "r", "cargo": "c", "workload": "w"})
            is None) != \
            (not want):
        return f"seed={seed}: unclean không khớp mô hình"
    return None


def check_random(Pm, tmp, n=N_RANDOM):
    template = make_repo(os.path.join(tmp, "template"))
    for i in range(n):
        problem = random_mismatch(Pm, template, tmp, SEED + i)
        if problem:
            return problem
    return None


@unittest.skipUnless(GIT, "cần git")
class ProvenanceModelTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rtx-provm-")
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_random_changes_follow_the_model(self):
        template = make_repo(os.path.join(self.tmp, "template"))
        dirty_cases = 0
        for i in range(N_RANDOM):
            self.assertIsNone(random_mismatch(P, template, self.tmp, SEED + i))
            rng = random.Random(SEED + i)
            model = Model(FILES)
            repo = os.path.join(self.tmp, "count")
            shutil.copytree(template, repo, symlinks=True)
            with git_env():
                random_ops(rng, model, repo, rng.randrange(0, 7))
            shutil.rmtree(repo, ignore_errors=True)
            dirty_cases += bool(model.dirty())
        # Phủ cả hai kết quả: có kịch bản sạch (gồm chỉ tệp miễn trừ/bỏ qua) và kịch bản bẩn.
        self.assertTrue(0 < dirty_cases < N_RANDOM, dirty_cases)
        print(f"\nPROV_MODEL random={N_RANDOM} dirty={dirty_cases} clean={N_RANDOM - dirty_cases} seed={SEED}",
              file=sys.stderr)


# --- Đột biến --------------------------------------------------------------------------------------------------------

MUTANTS = [
    ("run.py", "bỏ kiểm cuối lượt", [('    require_clean(now, strict, "cuối lượt", log, lot.path)\n', "")]),
    ("run.py", "bỏ kiểm trước chạy GPU", [("    check_binary(lot, label)\n", "")]),
    ("provenance.py", "chỉ kiểm tệp đã theo dõi", [('"--untracked-files=all"', '"--untracked-files=no"')]),
    ("run.py", "bỏ băm binary", [("P.binary_sha256(exe[-1])", '"-"'), ("    now = P.binary_sha256(lot.exe)\n",
                                                                       "    now = lot.bin_sha\n")]),
    ("run.py", "bỏ kiểm trước build", [('    require_clean(pin, strict, "trước build")\n', "")]),
    ("run.py", "bỏ kiểm sau build", [('    require_clean(now, strict, "sau build")\n', "")]),
    ("provenance.py", "miễn trừ cả mục đã theo dõi trong thư mục miễn trừ",
     [('        if xy == "??" and any(', "        if any(")]),
    ("provenance.py", "nhận thư mục miễn trừ lồng nhau", [("len(parts) != 1 or ", "")]),
    ("provenance.py", "workload bỏ thư mục frame_report*/ (lỗ hổng kiểu kit Linux)",
     [(', f":(glob){EXAMPLES}/frame_report*/**"]', "]")]),
    ("provenance.py", "workload bỏ tệp nạp qua #[path]/include_*!",
     [("                    todo.append(ref)\n", "                    pass\n")]),
    ("provenance.py", "băm workload không vào ghim", [('"cargo": cargo, "workload": workload(repo)}',
                                                         '"cargo": cargo, "workload": "0" * 64}')]),
    ("provenance.py", "bỏ kiểm cờ assume-unchanged/skip-worktree", [("    return sorted(entries + hidden)\n",
                                                                       "    return sorted(entries)\n")]),
    ("provenance.py", "đổi CRLF cả tài nguyên nhị phân",
     [("    if os.path.splitext(path)[1].lower() in TEXT_SUFFIXES:\n", "    if True:\n")]),
    ("provenance.py", "không đổi CRLF tệp văn bản",
     [("    if os.path.splitext(path)[1].lower() in TEXT_SUFFIXES:\n", "    if False:\n")]),
    ("provenance.py", "bỏ kiểm stderr của lệnh git", [("p.returncode == 0 and not err else None", "p.returncode == 0 else None")]),
    ("run.py", "bỏ kiểm sạch ở thước đo", [('    require_clean(pin, not args.fake, "trước thước đo")\n', "")]),
]


def load_mutant(file, pairs, name):
    path = os.path.join(HERE, file)
    with open(path, encoding="utf-8") as f:
        src = f.read()
    for old, new in pairs:
        if src.count(old) != 1:
            raise AssertionError(f"{file}: mẫu đột biến xuất hiện {src.count(old)} lần: {old!r}")
        src = src.replace(old, new)
    mod = types.ModuleType(name)
    mod.__file__ = path
    exec(compile(src, path, "exec"), mod.__dict__)  # noqa: S102 - mã của chính kit
    return mod


@unittest.skipUnless(GIT, "cần git")
class ProvenanceMutationTest(unittest.TestCase):
    def test_every_mutant_is_killed(self):
        summary = []
        for file, label, pairs in MUTANTS:
            with self.subTest(label):
                tmp = tempfile.mkdtemp(prefix="rtx-provmut-")
                self.addCleanup(shutil.rmtree, tmp, True)
                mod = load_mutant(file, pairs, f"{file[:-3]}_mutant")
                if file == "provenance.py":
                    Rm, ctx = R, mock.patch.object(R, "P", mod)
                else:
                    Rm, ctx = mod, contextlib.nullcontext()
                killed = None
                with ctx:
                    for check in CHECKS + [lambda Rm, tmp: check_random(Rm.P, tmp, 30)]:
                        try:
                            problem = check(Rm, tmp)
                        except Exception as e:  # noqa: BLE001 - đột biến làm driver lỗi cũng là bị bắt
                            problem = f"ngoại lệ {type(e).__name__}: {e}"
                        if problem:
                            killed = getattr(check, "__name__", "random")
                            break
                self.assertIsNotNone(killed, f"đột biến sống: {label}")
                summary.append(f"{label}: {killed}")
        print(f"\nPROV_MUTANTS {len(summary)}/{len(MUTANTS)} bị bắt: " + " | ".join(summary), file=sys.stderr)


if __name__ == "__main__":
    unittest.main()
