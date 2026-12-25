#!/usr/bin/env python3
"""Đột biến của vòng bộ đệm nạp (issue #452): mỗi đột biến phải làm đỏ ít nhất một test `uploads::` hay test offscreen của vòng.

Dùng, từ gốc repo (sửa tệp nguồn rồi trả lại, nên chạy trên một bản chép):  python3 changes/ISSUE-452-upload-ring/mutate.py [--part I/N] [tên ...]
`ring_off` là mã trước issue #452: test "không tạo bộ đệm" phải đỏ ở đó.
`--part 1/2` và `--part 2/2` chạy cùng lúc trên hai bản chép: dịch song song, còn test GPU chạy lần lượt qua một khoá chung.
"""
import re
import subprocess
import sys
from pathlib import Path

GPU = Path("crates/macon-engine/src/gpu")
RING, STORE, CONTEXT = GPU / "uploads.rs", GPU / "textures.rs", GPU / "context.rs"
OFFSCREEN = GPU.parent / "offscreen.rs"
MUTATIONS = {
    "ring_off": (RING, "if self.off {", "if self.off || !self.off {"),
    "never_mapped_again": (RING, "if mapped.is_ok() { MAPPED } else { DEAD }", "if mapped.is_ok() { DEAD } else { DEAD }"),
    "reuse_while_busy": (RING, "slot.is(MAPPED) && slot.buffer.size() >= bytes", "slot.buffer.size() >= bytes"),
    "ignore_row_padding": (RING, "view.slice(y * stride..y * stride + row)", "view.slice(y * row..y * row + row)"),
    "no_cap": (RING, "self.room = room.min(MAX_UPLOAD_RING_BYTES);", "self.room = room;"),
    "ignore_budget": (RING, "self.room = room.min(MAX_UPLOAD_RING_BYTES);", "let _ = room; self.room = MAX_UPLOAD_RING_BYTES;"),
    "small_uploads_too": (RING, "pub(super) const LARGE_UPLOAD: u64 = 1 << 20;", "pub(super) const LARGE_UPLOAD: u64 = 1;"),
    "never_idle": (RING, "} else if now >= *self.since.get_or_insert(now) + T_IDLE {", "} else if now < *self.since.get_or_insert(now) {"),
    "upload_keeps_old_deadline": (RING, "} else if std::mem::take(&mut self.used) {\n            self.since = Some(now);",
                                  "} else if std::mem::take(&mut self.used) {\n            self.since.get_or_insert(now);"),
    "kept_until_the_next_frame": (OFFSCREEN, "            self.gpu.note_uploads(t);\n", "            let _ = t;\n"),
    "dropped_without_destroy": (RING, "        self.buffer.destroy();\n", ""),
    "kept_after_loss": (STORE, "            self.uploads.clear();\n", ""),
    "frame_does_not_shrink": (CONTEXT, "        self.fit_uploads(now);\n        self.advance", "        self.advance"),
}
BUILD = ["cargo", "test", "-p", "macon-engine", "--lib", "--locked"]
TEST = ["flock", "/tmp/macon-452-mutate.lock", *BUILD, "--", "uploads::", "an_upload_without_a_frame"]


def run():
    built = subprocess.run([*BUILD, "--no-run"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if built.returncode:
        return built.stdout, [], 0
    done = subprocess.run(TEST, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    failed = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", done.stdout, re.M)))
    passed = re.search(r"^test result: ok\. (\d+) passed", done.stdout, re.M)
    return done.stdout, failed, int(passed.group(1)) if passed else 0


def main(names):
    part, parts = 1, 1
    if names[:1] == ["--part"]:
        part, parts = map(int, names[1].split("/"))
        names = names[2:]
        assert 1 <= part <= parts, "--part I/N"
    out, failed, passed = run()
    print(f"BASE passed={passed} failed={failed}", flush=True)
    if failed or not passed or "SKIPPED" in out:
        print(out[-6000:])
        return 1
    alive = 0
    for name in list(names or MUTATIONS)[part - 1::parts]:
        path, old, new = MUTATIONS[name]
        source = path.read_text(encoding="utf-8")
        assert source.count(old) == 1, (name, source.count(old))
        path.write_text(source.replace(old, new), encoding="utf-8")
        try:
            out, failed, passed = run()
        finally:
            path.write_text(source, encoding="utf-8")
        if failed:
            print(f"KILLED {name}: {' '.join(t.rsplit('::', 1)[-1] for t in failed)}", flush=True)
        else:
            alive += 1
            print(f"{'ALIVE' if passed else 'NO RESULT'} {name}\n{'' if passed else out[-1500:]}", flush=True)
    return 1 if alive else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
