#!/usr/bin/env python3
"""Mô hình tham chiếu của WP-CLIP (clip bo góc). Chỉ thư viện chuẩn, tất định, chạy trong khoảng một phút.

  model.py            chạy mô hình, in số
  model.py --check    như trên, rồi so khối `gen:model` và neo mã trong ../WP-CLIP.md (lệch thì thoát 1)
  model.py --write    chạy mô hình rồi ghi khối `gen:model`

Không dùng `assert`: `python3 -O` phải cho cùng kết quả.
"""

import itertools
import math
import random
import re
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PLAN = HERE.parent / "WP-CLIP.md"
SRC = HERE.parent.parent / "crates" / "macon-engine" / "src"
SLACK = 1.0 / 64.0  # nới của phép bỏ clip thừa, bù sai số f32 của shader

ERRORS = []


def need(ok, message):
    if not ok:
        ERRORS.append(message)


def f32(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]


# --- Hình: (x0, y0, x1, y1, r) ở pixel vật lý ---------------------------------------------------------------


def inside(shape, px, py, r=lambda v: v):
    """Khoảng cách dương bên trong; `r` là phép làm tròn sau mỗi phép tính (f32 hoặc giữ nguyên)."""
    x0, y0, x1, y1, radius = (r(v) for v in shape)
    hx, hy = r(r(x1 - x0) * 0.5), r(r(y1 - y0) * 0.5)
    qx = r(r(abs(r(px - r(x0 + hx))) - hx) + radius)
    qy = r(r(abs(r(py - r(y0 + hy))) - hy) + radius)
    ax, ay = max(qx, 0.0), max(qy, 0.0)
    corner = r(math.sqrt(r(r(ax * ax) + r(ay * ay))))
    return -r(r(corner + min(max(qx, qy), 0.0)) - radius)


def mask(shape, px, py, r=lambda v: v):
    return min(max(r(0.5 + inside(shape, px, py, r)), 0.0), 1.0)


def contains(shape, x, y):
    return inside(shape, x, y) >= 0.0


def outer_box(shape):
    return (math.floor(shape[0]), math.floor(shape[1]), math.ceil(shape[2]), math.ceil(shape[3]))


def redundant(shape, box):
    """Clip không đổi pixel nào trong `box`: tâm bốn pixel góc của `box` đều ở sâu ít nhất 0,5 px (cộng nới).
    Đủ vì tập `khoảng cách >= 0,5` của một hình bo góc là tập lồi."""
    x0, y0, x1, y1 = box
    return all(
        inside(shape, cx, cy) >= 0.5 + SLACK for cx in (x0 + 0.5, x1 - 0.5) for cy in (y0 + 0.5, y1 - 0.5)
    )


def random_shape(rng, size=24.0):
    x0, y0 = rng.uniform(-2, size / 2), rng.uniform(-2, size / 2)
    w, h = rng.uniform(3, size), rng.uniform(3, size)
    return (x0, y0, x0 + w, y0 + h, rng.choice([0.0, rng.uniform(0, min(w, h) / 2), min(w, h) / 2]))


# --- 1. Hộp ngoài và phép bỏ clip thừa ----------------------------------------------------------------------


def check_boxes(rng, cases):
    dropped = wrong_drop = leaked = 0
    for _ in range(cases):
        shape = tuple(f32(v) for v in random_shape(rng))
        bx0, by0, bx1, by1 = outer_box(shape)
        for y in range(by0 - 2, by1 + 2):
            for x in range(bx0 - 2, bx1 + 2):
                out = not (bx0 <= x < bx1 and by0 <= y < by1)
                leaked += out and mask(shape, x + 0.5, y + 0.5) > 0.0
        x0, y0 = rng.randint(bx0, bx1 - 1), rng.randint(by0, by1 - 1)
        box = (x0, y0, rng.randint(x0 + 1, bx1), rng.randint(y0 + 1, by1))
        if redundant(shape, box):
            dropped += 1
            wrong_drop += any(
                mask(shape, x + 0.5, y + 0.5, f32) != 1.0
                for y in range(box[1], box[3])
                for x in range(box[0], box[2])
            )
    need(leaked == 0, f"mặt nạ khác 0 ngoài hộp ngoài: {leaked} pixel")
    need(wrong_drop == 0, f"bỏ nhầm clip còn tác dụng: {wrong_drop} ca")
    need(dropped > cases // 20, "quá ít ca bỏ clip, kiểm không có nghĩa")
    return dropped


def check_large(rng, cases):
    """Hình lớn hoặc nằm xa, toạ độ tới 2^15 px: sai số f32 lớn hơn, xét hộp nhỏ quanh một góc hình."""
    dropped = wrong_drop = 0
    worst = 0.0
    for _ in range(cases):
        w, h = rng.uniform(8, 16000), rng.uniform(8, 16000)
        x0, y0 = rng.uniform(-32768, 32768 - w), rng.uniform(-32768, 32768 - h)
        radius = rng.uniform(0, min(w, h, 200) / 2)
        shape = tuple(f32(v) for v in (x0, y0, x0 + w, y0 + h, radius))
        cx = int(rng.choice([shape[0], shape[2] - 12])) + rng.randint(0, 8)
        cy = int(rng.choice([shape[1], shape[3] - 12])) + rng.randint(0, 8)
        box = (cx, cy, cx + rng.randint(1, 6), cy + rng.randint(1, 6))
        drop = redundant(shape, box)
        dropped += drop
        for y in range(box[1], box[3]):
            for x in range(box[0], box[2]):
                got = mask(shape, x + 0.5, y + 0.5, f32)
                worst = max(worst, abs(got - mask(shape, x + 0.5, y + 0.5)))
                wrong_drop += drop and got != 1.0
    need(wrong_drop == 0, f"hình lớn: bỏ nhầm {wrong_drop} pixel")
    need(dropped > cases // 20, "hình lớn: quá ít ca bỏ clip")
    need(worst < SLACK, f"sai số f32 {worst} vượt phần nới")
    return dropped, worst


# --- 2. Ghép clip lồng: nhỏ nhất hay tích --------------------------------------------------------------------

GRID = 16


def area(shapes, x, y):
    hit = 0
    for j in range(GRID):
        for i in range(GRID):
            sx, sy = x + (i + 0.5) / GRID, y + (j + 0.5) / GRID
            hit += all(contains(s, sx, sy) for s in shapes)
    return hit / (GRID * GRID)


def nested_scene(kind, rng):
    outer = random_shape(rng)
    if kind == "trùng nhau":
        return [outer, outer]
    if kind == "chung cạnh":
        x0, y0, x1, y1, r = outer
        return [outer, (x0, y0, x1, y0 + (y1 - y0) * rng.uniform(0.4, 0.9), min(r, (y1 - y0) * 0.2))]
    return [outer, random_shape(rng)]


def compare_nesting(rng, cases):
    rows = {}
    for kind in ("trùng nhau", "chung cạnh", "bất kỳ"):
        worst = {"min": 0.0, "tích": 0.0}
        total = {"min": 0.0, "tích": 0.0}
        count = 0
        for _ in range(cases):
            shapes = nested_scene(kind, rng)
            for y in range(-3, 40):
                for x in range(-3, 40):
                    ms = [mask(s, x + 0.5, y + 0.5) for s in shapes]
                    if min(ms) <= 0.0 or min(ms) >= 1.0:
                        continue
                    truth = area(shapes, x, y)
                    count += 1
                    for name, value in (("min", min(ms)), ("tích", math.prod(ms))):
                        error = abs(value - truth)
                        worst[name] = max(worst[name], error)
                        total[name] += error
        rows[kind] = {n: (total[n] / count, worst[n]) for n in worst}
    for kind in ("trùng nhau", "chung cạnh"):
        need(rows[kind]["min"][0] < rows[kind]["tích"][0], f"min không tốt hơn tích ở ca {kind}")
    return rows


# --- 3. Danh tính clip trong damage ---------------------------------------------------------------------------
# Khung = dãy nhóm clip (hộp, bán kính), mỗi nhóm chứa một segment giữ nguyên Arc. Pixel của segment là hàm của
# (hộp, bán kính, nội dung). Damage đúng khi mọi segment đổi pixel đều nằm trong damage.

BOXES, RADII, CONTENTS, CAP = ("A", "B"), (0, 4, 8), ("c0", "c1"), 3


class Interner:
    """Mã hoá hình clip thành số nguyên sống qua khung; đầy thì xoá và buộc khung toàn phần."""

    def __init__(self, reset_forces_full=True):
        self.ids, self.reset_forces_full = {}, reset_forces_full

    def begin(self):
        if len(self.ids) >= CAP:
            self.ids.clear()
            return self.reset_forces_full
        return False

    def get(self, value):
        return self.ids.setdefault(value, len(self.ids) + 1) if value[1] else 0


def stale(frames, identity, reset_forces_full=True):
    interner, previous, shown = Interner(reset_forces_full), None, None
    for frame in frames:
        full = interner.begin() or previous is None
        record = {}
        for slot, (box, radius, content) in enumerate(frame):
            shape = interner.get((box, radius)) if identity else 0
            record[slot] = (box, shape, content)
        if full:
            shown = list(frame)
        else:
            shown = [frame[s] if record[s] != previous[s] else shown[s] for s in range(len(frame))]
        if shown != list(frame):
            return True
        previous = record
    return False


def check_damage(rng):
    cells = list(itertools.product(BOXES, RADII, CONTENTS))
    runs = [[(c,) for c in run] for run in itertools.product(cells, repeat=3)]
    for _ in range(4000):
        runs.append([tuple(rng.choice(cells) for _ in range(2)) for _ in range(12)])
    bad = sum(stale(r, True) for r in runs)
    scissor_only = sum(stale(r, False) for r in runs)
    no_full = sum(stale(r, True, reset_forces_full=False) for r in runs)
    need(bad == 0, f"damage theo thiết kế để ảnh cũ: {bad}")
    need(scissor_only > 0, "đột biến 'chỉ so scissor' sống")
    need(no_full > 0, "đột biến 'xoá bảng mà không vẽ toàn khung' sống")
    return len(runs), scissor_only, no_full


# --- 4. Chồng lớp ở dải khử răng cưa; byte --------------------------------------------------------------------


def stacked(n, c=0.5):
    """n hình đục chồng nhau, mỗi hình tự nhân độ phủ c: (độ phủ tổng, phần màu của các hình bị che)."""
    total = 1.0 - (1.0 - c) ** n
    return total, total - c


def report():
    rng = random.Random(20261222)
    boxes = 4000
    dropped = check_boxes(rng, boxes)
    large, f32_error = check_large(rng, 20000)
    nesting = compare_nesting(rng, 25)
    runs, scissor_only, no_full = check_damage(rng)
    lines = [
        f"hộp ngoài: {boxes} hình, 0 pixel có mặt nạ khác 0 nằm ngoài",
        f"bỏ clip thừa: {dropped}/{boxes} ca được bỏ, 0 ca bỏ nhầm (mặt nạ tính bằng f32)",
    ]
    lines.append(
        f"hình tới 2^15 px: {large}/20000 ca được bỏ, 0 bỏ nhầm; sai số f32 của mặt nạ tối đa {f32_error:.4f}"
        f" (phần nới {SLACK:.4f})"
    )
    for kind, row in nesting.items():
        text = "; ".join(
            f"{n} trung bình {mean:.3f}, lớn nhất {worst:.3f}" for n, (mean, worst) in row.items()
        )
        lines.append(f"hai clip {kind}, sai số so diện tích thật: {text}")
    lines += [
        f"damage: {runs} chuỗi khung, 0 ảnh cũ",
        f"đột biến 'chỉ so scissor' như mã hôm nay: {scissor_only} chuỗi để ảnh cũ",
        f"đột biến 'xoá bảng mà không vẽ toàn khung': {no_full} chuỗi để ảnh cũ",
    ]
    for n in (1, 2, 3):
        total, hidden = stacked(n)
        lines.append(f"mép phủ 0,5, {n} hình đục chồng nhau: phủ {total:.3f}, màu bị che lộ {hidden:.3f}")
    layer = 600 * 450 * 4
    lines.append(f"một vùng 400x300 dp ở 1,5x: target của Layer {layer} B, bản ghi clip 256 B")
    return "\n".join(lines)


# --- Đối chiếu tài liệu ---------------------------------------------------------------------------------------

BLOCK = re.compile(r"(<!-- gen:model -->\n```text\n)(.*?)(\n```\n<!-- /gen -->)", re.S)
ANCHOR = re.compile(r"`([A-Za-z_:]+)` \(`([a-z_/]+\.(?:rs|wgsl)):(\d+)`\)")


def check_anchors(text):
    found = ANCHOR.findall(text)
    need(len(found) >= 15, f"chỉ đọc được {len(found)} neo mã")
    for name, path, line in found:
        lines = (SRC / path).read_text(encoding="utf-8").splitlines()
        near = "\n".join(lines[max(0, int(line) - 2) : int(line) + 1])
        need(name.split("::")[-1] in near, f"neo lệch: {name} {path}:{line}")
    return len(found)


def main():
    text = report()
    print(text)
    mode = sys.argv[1] if len(sys.argv) > 1 else ""
    if mode in ("--check", "--write"):
        plan = PLAN.read_text(encoding="utf-8")
        block = BLOCK.search(plan)
        need(block is not None, "không thấy khối gen:model")
        if block and mode == "--write":
            plan = plan[: block.start(2)] + text + plan[block.end(2) :]
            PLAN.write_text(plan, encoding="utf-8", newline="\n")
        elif block:
            need(block.group(2) == text, "khối gen:model lệch với mô hình")
        print(f"neo mã: {check_anchors(plan)}")
    for error in ERRORS:
        print(f"LỖI: {error}")
    print("model: " + ("LỖI" if ERRORS else "OK"))
    return 1 if ERRORS else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
