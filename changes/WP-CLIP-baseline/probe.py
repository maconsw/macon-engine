#!/usr/bin/env python3
"""Bản vá thăm dò của WP-CLIP: `rt1_ab` ghi thêm bộ đếm của từng ca. KHÔNG commit kết quả vá.

  probe.py            vá tests/offscreen/rt1_ab.rs tại chỗ (chạy trên bản sao dùng một lần của cây)
  probe.py --collect <thư mục rt1-ab>   in danh sách sha256 và bộ đếm, định dạng của baseline.txt

Sau khi vá, mỗi ca có thêm `<ca>.stats` = `{:#?}` của `FrameStats` của đúng khung đó, tám trường không tất định đặt về
`None`/0 (danh sách của changes/WP-LAYER.md 6.3). WP-LAYER b4 định commit bản ghi `.stats`; khi đó bỏ tệp này.
"""

import hashlib
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
TARGET = ROOT / "crates" / "macon-engine" / "tests" / "offscreen" / "rt1_ab.rs"
CLOSURE = "|name, result, _| record(&name, result)"
PATCHED = "|name, result, stats| { save_stats(&name, stats); record(&name, result) }"
SAVE = """
fn save_stats(name: &str, mut stats: FrameStats) {
    stats.frame_ns = None;
    stats.encode_ns = None;
    stats.upload_ns = None;
    stats.acquire_ns = None;
    stats.present_ns = None;
    stats.present_interval_ns = None;
    stats.gpu = None;
    stats.gpu_samples_dropped = 0;
    std::fs::write(out_dir().join(format!("{name}.stats")), format!("{stats:#?}")).expect("stats");
}
"""
SHOWN = ("primitives", "batches", "passes", "instance_bytes", "bytes_uploaded", "buffers_created", "targets_created")


def patch():
    text = TARGET.read_text(encoding="utf-8")
    if text.count(CLOSURE) != 2:
        sys.exit(f"probe: cần đúng 2 closure ghi ảnh, thấy {text.count(CLOSURE)}")
    TARGET.write_text(text.replace(CLOSURE, PATCHED) + SAVE, encoding="utf-8", newline="\n")


def collect(folder):
    for path in sorted(folder.iterdir()):
        data = path.read_bytes()
        line = f"{hashlib.sha256(data).hexdigest()}  {path.name}"
        if path.suffix == ".stats":
            fields = dict(re.findall(r"^    (\w+): (\d+),$", data.decode("utf-8"), re.M))
            line += "  " + " ".join(f"{name}={fields[name]}" for name in SHOWN)
        print("AB " + line)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        patch()
    elif len(sys.argv) == 3 and sys.argv[1] == "--collect":
        collect(Path(sys.argv[2]))
    else:
        sys.exit(__doc__)
