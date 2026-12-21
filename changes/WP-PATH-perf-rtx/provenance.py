"""Nguồn gốc của binary đo WP-PATH b9 (issue #177; tài liệu `changes/WP-PATH-perf-rtx.md` mục 3.0).

Đây là NƠI DUY NHẤT của kit kiểm cây làm việc và ghim đầu vào build (mục 1 của Codex pathb9rtx-r4). Không có danh sách
tệp viết tay: git là nguồn sự thật.

- **Cây sạch TOÀN BỘ** (`dirty`): `git status --porcelain=v1 -z --untracked-files=all` phải rỗng. Mọi tệp đã theo dõi
  bị sửa, xoá hay đổi tên, và mọi tệp CHƯA theo dõi (kể cả `.rs` mới, `rust-toolchain.toml`, `.cargo/config.toml`)
  làm cây bẩn. Miễn trừ duy nhất: tệp CHƯA theo dõi nằm trong một thư mục miễn trừ (`exempt_dirs`: thư mục đầu ra của
  kit và `CARGO_TARGET_DIR` mà gpu-run.sh đặt là `<worktree>/target-gpu`). Tệp bị bỏ qua theo `.gitignore` (`/target`,
  `__pycache__/`...) hay `info/exclude` không hiện ở `git status` nên không được xét (giới hạn ghi ở tài liệu mục 7).
- **Thư mục miễn trừ** phải là thư mục CẤP MỘT của repo, tên không bắt đầu bằng `.` (không thể là `.cargo`), và không
  chứa tệp đã theo dõi nào; nằm ngoài repo thì không cần miễn trừ. Sai ⇒ `Invalid` (driver: mã 2).
- **Ghim** (`snapshot`): HEAD, `git rev-parse HEAD^{tree}`, danh sách bẩn, `rustc -Vv` và `cargo -V` chạy ở gốc repo
  (toolchain thật theo `rust-toolchain.toml`, qua rustup).
- **Binary** (`binary_sha256`): SHA-256 từng byte của tệp chạy; driver băm ngay sau build và kiểm lại trước MỖI lần
  chạy dùng GPU.

Mọi lệnh git chạy với `cwd` = gốc repo và chỉ được tin khi `git rev-parse --show-toplevel` đúng là gốc đó (thư mục
không phải repo, hay nằm trong một repo khác ⇒ không đọc được, `None`).
"""

import hashlib
import os
import re
import subprocess

# Các khoá của một ghim (`snapshot` trả dict; driver thêm khoá riêng của nó).
PIN_KEYS = ["head", "tree", "dirty", "rustc", "cargo"]


class Invalid(Exception):
    """Thư mục miễn trừ không hợp lệ (driver: mã 2)."""


def _run(argv, repo):
    """stdout (bytes) của một lệnh chạy ở `repo`, hay None nếu lỗi."""
    try:
        p = subprocess.run(argv, capture_output=True, timeout=120, cwd=repo)
    except (OSError, subprocess.SubprocessError):
        return None
    return p.stdout if p.returncode == 0 else None


def _same(a, b):
    return os.path.normcase(os.path.realpath(a)) == os.path.normcase(os.path.realpath(b))


def git(repo, *args):
    """stdout (bytes) của `git <args>` ở `repo`; None nếu lỗi hay `repo` không phải gốc của một repo git."""
    top = _run(["git", "rev-parse", "--show-toplevel"], repo)
    if top is None or not _same(top.decode("utf-8", errors="replace").strip(), repo):
        return None
    return _run(["git", *args], repo)


def _text(out):
    return None if out is None else out.decode("utf-8", errors="replace").strip()


def head(repo):
    h = _text(git(repo, "rev-parse", "--verify", "HEAD"))
    return h if h and re.fullmatch(r"[0-9a-f]{40}", h) else None


def tree(repo):
    t = _text(git(repo, "rev-parse", "--verify", "HEAD^{tree}"))
    return t if t and re.fullmatch(r"[0-9a-f]{40}", t) else None


def exempt_dirs(repo, dirs):
    """Tiền tố (đường dẫn tương đối kiểu POSIX, kết thúc `/`) của các thư mục miễn trừ NẰM TRONG repo; thư mục ngoài
    repo bị bỏ (không cần miễn trừ). Không hợp lệ (gốc repo, không phải cấp một, tên bắt đầu `.`, chứa tệp đã theo
    dõi, hay không liệt kê được tệp đã theo dõi) ⇒ `Invalid`."""
    root = os.path.realpath(repo)
    out = []
    for d in dirs:
        if not d:
            continue
        try:
            rel = os.path.relpath(os.path.realpath(d), root)
        except ValueError:  # ổ đĩa khác (Windows): ngoài repo
            continue
        parts = rel.replace("\\", "/").split("/")
        if parts[0] == "..":
            continue
        if rel == "." or len(parts) != 1 or parts[0].startswith("."):
            raise Invalid(f"thư mục {d!r} ({rel!r} trong repo): thư mục đầu ra hay CARGO_TARGET_DIR trong repo phải là "
                          f"thư mục cấp một, tên không bắt đầu bằng '.', không phải gốc repo")
        listed = git(repo, "ls-files", "-z", "--", parts[0])
        if listed is None or listed:
            raise Invalid(f"thư mục {d!r} chứa tệp đã theo dõi (hay không liệt kê được): không miễn trừ được")
        out.append(parts[0] + "/")
    return out


def dirty(repo, exempt):
    """Danh sách (đã sắp) `XY đường dẫn` của mọi mục làm cây bẩn, rỗng nếu sạch; None nếu không đọc được. `exempt`:
    tiền tố từ `exempt_dirs`; chỉ tệp CHƯA theo dõi (`??`) trong đó được miễn."""
    out = git(repo, "status", "--porcelain=v1", "-z", "--untracked-files=all")
    if out is None:
        return None
    items = out.decode("utf-8", errors="surrogateescape").split("\0")
    entries, i = [], 0
    while i < len(items):
        item = items[i]
        i += 1
        if not item:
            continue
        xy, path = item[:2], item[3:]
        paths = [path]
        if "R" in xy or "C" in xy:  # đổi tên/chép: mục kế là đường dẫn gốc
            paths.append(items[i])
            i += 1
        if xy == "??" and any(path.startswith(p) for p in exempt):
            continue
        entries.append(f"{xy} {' <- '.join(paths)}")
    return sorted(entries)


def dirty_paths(entries):
    """Tập đường dẫn của các mục `dirty` (cả đường dẫn gốc của mục đổi tên)."""
    return {p for e in entries for p in e[3:].split(" <- ")}


def toolchain(repo):
    """`(rustc -Vv, cargo -V)` chạy ở gốc repo (rustup chọn toolchain theo `rust-toolchain.toml`); mỗi phần None nếu
    lỗi."""
    return _text(_run(["rustc", "-Vv"], repo)), _text(_run(["cargo", "-V"], repo))


def binary_sha256(path):
    """SHA-256 từng byte của tệp chạy; None nếu không đọc được."""
    try:
        with open(path, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()
    except OSError:
        return None


def snapshot(repo, exempt):
    """Ghim của lúc này: dict với các khoá `PIN_KEYS` (`dirty`: tuple các mục bẩn, rỗng nếu sạch, None nếu không đọc
    được)."""
    rustc, cargo = toolchain(repo)
    d = dirty(repo, exempt)
    return {"head": head(repo), "tree": tree(repo), "dirty": None if d is None else tuple(d), "rustc": rustc,
            "cargo": cargo}


def unclean(pin):
    """Lý do (chữ) mà ghim `pin` không chứng minh được binary là của HEAD sạch, hay None: danh sách bẩn khác rỗng ⇒ bẩn
    (nêu ≤ 20 mục đầu); không thì khoá nào của `PIN_KEYS` là None ⇒ không đọc được."""
    if pin["dirty"]:
        more = f" (+{len(pin['dirty']) - 20} mục)" if len(pin["dirty"]) > 20 else ""
        return f"cây làm việc không sạch: {'; '.join(pin['dirty'][:20])}{more}"
    missing = [k for k in PIN_KEYS if pin[k] is None]
    return f"không đọc được {', '.join(missing)}" if missing else None


def changes(a, b):
    """Chữ mô tả các khoá của ghim `b` khác ghim `a` (`khoá: cũ → mới`), hay None."""
    diff = [f"{k}: {a[k]!r} → {b.get(k)!r}" for k in a if b.get(k) != a[k]]
    return ", ".join(diff) or None


def toolchain_sha256(rustc, cargo):
    """Băm (hex) của `rustc -Vv` + `cargo -V`, hay None nếu thiếu một phần."""
    if rustc is None or cargo is None:
        return None
    return hashlib.sha256(f"{rustc}\n{cargo}\n".encode("utf-8")).hexdigest()
