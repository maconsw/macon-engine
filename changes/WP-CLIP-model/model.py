#!/usr/bin/env python3
"""Mô hình tham chiếu của WP-CLIP (clip bo góc). Chỉ thư viện chuẩn, tất định. Python 3.8 trở lên.

  model.py            chạy mô hình, in số
  model.py --check    như trên, rồi so khối `gen:model` và neo mã trong ../WP-CLIP.md (lệch thì thoát 1)
  model.py --write    như trên, rồi ghi khối `gen:model`; có bất kỳ lỗi nào thì thoát 1 và KHÔNG ghi

Không dùng `assert`: `python3 -O` phải cho cùng kết quả. `mut_model.py` kiểm rằng mô hình biết báo lỗi.
"""

import functools
import itertools
import math
import random
import re
import struct
import sys
from collections import Counter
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


def plain(shape):
    """Bán kính 0 và cạnh nguyên: hình là đúng một scissor, không cần mặt nạ (T12)."""
    return shape[4] == 0.0 and all(float(v).is_integer() for v in shape[:4])


def clip_state(groups, use_plain=True):
    """Mục 3.3: dãy nhóm từ ngoài vào trong thành (scissor, tập hình). Nhóm chữ nhật là hộp bốn số nguyên."""
    scissor, kept = None, ()
    for group in groups:
        box = group if len(group) == 4 else outer_box(group)
        if scissor is not None:
            box = (*map(max, scissor[:2], box[:2]), *map(min, scissor[2:], box[2:]))
        if box[0] >= box[2] or box[1] >= box[3]:
            return None, ()
        scissor = box
        if len(group) == 5 and not (use_plain and plain(group)):
            kept += (group,)
        kept = tuple(s for s in kept if not redundant(s, scissor))
    return scissor, kept


def random_shape(rng, size=24.0):
    x0, y0 = rng.uniform(-2, size / 2), rng.uniform(-2, size / 2)
    w, h = rng.uniform(3, size), rng.uniform(3, size)
    return (x0, y0, x0 + w, y0 + h, rng.choice([0.0, rng.uniform(0, min(w, h) / 2), min(w, h) / 2]))


# --- 1. Hộp ngoài và phép bỏ clip thừa ----------------------------------------------------------------------


# V5 với f32: cạnh phải (dưới) nguyên, cạnh kia xa. Tâm pixel sát ngoài hộp có M đúng bằng 2^-10, không phải 0.
F32_LEAKS = (
    ((-16383.9990234375, 0.0, 1.0, 10.0, 0.0), 1.5, 5.5),
    ((0.0, -16383.9990234375, 10.0, 1.0, 0.0), 5.5, 1.5),
)


def check_f32_leak_cases():
    """Ca biên cố định: số học chính xác cho 0, f32 cho số dương nhỏ hơn phần nới."""
    for shape, px, py in F32_LEAKS:
        x0, y0, x1, y1 = outer_box(shape)
        need(not (x0 <= px < x1 and y0 <= py < y1), f"ca biên {shape}: pixel không nằm ngoài hộp")
        need(mask(shape, px, py) == 0.0, f"ca biên {shape}: f64 khác 0")
        need(mask(shape, px, py, f32) == 2.0**-10, f"ca biên {shape}: f32 không cho 2^-10")
    return len(F32_LEAKS)


def check_boxes(rng, cases):
    dropped = wrong_drop = leaked = 0
    leak32 = 0.0
    for _ in range(cases):
        shape = tuple(f32(v) for v in random_shape(rng))
        bx0, by0, bx1, by1 = outer_box(shape)
        for y in range(by0 - 2, by1 + 2):
            for x in range(bx0 - 2, bx1 + 2):
                if not (bx0 <= x < bx1 and by0 <= y < by1):
                    leaked += mask(shape, x + 0.5, y + 0.5) > 0.0
                    leak32 = max(leak32, mask(shape, x + 0.5, y + 0.5, f32))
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
    need(leak32 < SLACK, f"mặt nạ f32 ngoài hộp ngoài tới {leak32}, vượt phần nới")
    need(wrong_drop == 0, f"bỏ nhầm clip còn tác dụng: {wrong_drop} ca")
    need(dropped > cases // 20, "quá ít ca bỏ clip, kiểm không có nghĩa")
    return dropped, wrong_drop, leaked, leak32


def check_far_leak(rng, cases):
    """V5 ở toạ độ tới 2^15: tám pixel sát ngoài hộp. Nửa số cạnh phải/dưới là số nguyên, chỗ f32 dễ rò nhất."""
    leaked = positive = 0
    worst = 0.0
    for _ in range(cases):
        x0, y0 = rng.uniform(-32768, 32000), rng.uniform(-32768, 32000)
        x1, y1 = rng.uniform(x0 + 8, 32768), rng.uniform(y0 + 8, 32768)
        if rng.random() < 0.5:
            x1, y1 = math.ceil(x1), math.ceil(y1)
        radius = rng.choice([0.0, rng.uniform(0, min(x1 - x0, y1 - y0) / 2)])
        shape = tuple(f32(v) for v in (x0, y0, x1, y1, radius))
        bx0, by0, bx1, by1 = outer_box(shape)
        xs = (bx0 - 0.5, (bx0 + bx1) // 2 + 0.5, bx1 + 0.5)
        ys = (by0 - 0.5, (by0 + by1) // 2 + 0.5, by1 + 0.5)
        for i, j in itertools.product(range(3), repeat=2):
            if (i, j) != (1, 1):
                leaked += mask(shape, xs[i], ys[j]) > 0.0
                got = mask(shape, xs[i], ys[j], f32)
                positive += got > 0.0
                worst = max(worst, got)
    need(leaked == 0, f"hình xa: mặt nạ khác 0 ngoài hộp ngoài: {leaked} pixel")
    need(worst < SLACK, f"hình xa: mặt nạ f32 ngoài hộp tới {worst}, vượt phần nới")
    need(positive > 0, "hình xa: không gặp ca f32 rò nào, kiểm không có nghĩa")
    return leaked, positive, worst


def check_grid(rng, cases):
    """T12: bán kính 0, cạnh nguyên. Mặt nạ f32 đúng bằng scissor, nên không cần bản ghi clip."""
    wrong = records = without_rule = 0
    shapes = [(0.0, 0.0, 10.0, 10.0, 0.0)]
    for _ in range(cases):
        x0, y0 = rng.randint(-32768, 32700), rng.randint(-32768, 32700)
        shapes.append((float(x0), float(y0), float(rng.randint(x0 + 1, 32768)), float(rng.randint(y0 + 1, 32768)), 0.0))
    for shape in shapes:
        x0, y0, x1, y1 = outer_box(shape)
        for px in (x0 - 0.5, x0 + 0.5, x1 - 0.5, x1 + 0.5):
            for py in (y0 - 0.5, y0 + 0.5, y1 - 0.5, y1 + 0.5):
                want = 1.0 if x0 <= px < x1 and y0 <= py < y1 else 0.0
                wrong += mask(shape, px, py, f32) != want
        scissor, kept = clip_state([shape])
        need(scissor == (x0, y0, x1, y1), f"trên lưới: scissor sai ở {shape}")
        records += len(kept)
        without_rule += len(clip_state([shape], use_plain=False)[1])
    for off_grid in ((0.0, 0.0, 10.5, 10.0, 0.0), (0.0, 0.25, 10.0, 10.0, 0.0), (0.0, 0.0, 10.0, 10.0, 2.0)):
        need(clip_state([off_grid])[1] == (off_grid,), f"ngoài lưới hoặc bo góc mà mất bản ghi: {off_grid}")
    need(wrong == 0, f"trên lưới: {wrong} pixel khác scissor")
    need(records == 0, f"trên lưới, bán kính 0: còn {records} bản ghi clip")
    need(without_rule == len(shapes), "trên lưới: bỏ luật chuyển thành scissor mà không thấy bản ghi thừa")
    return len(shapes), wrong, records, without_rule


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
    return dropped, wrong_drop, worst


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
    """Sai số trên mọi pixel mà mép vùng giao có thể đi qua (khoảng cách tới tâm < √½), kể cả pixel mặt nạ đoán 0
    hoặc 1. Ngoài dải đó diện tích thật và cả hai cách ghép cùng là 0 hoặc cùng là 1."""
    rows = {}
    for kind in ("trùng nhau", "chung cạnh", "bất kỳ"):
        worst = {"min": 0.0, "tích": 0.0}
        total = {"min": 0.0, "tích": 0.0}
        count = saturated = 0
        for _ in range(cases):
            shapes = nested_scene(kind, rng)
            for y in range(-3, 40):
                for x in range(-3, 40):
                    if abs(min(inside(s, x + 0.5, y + 0.5) for s in shapes)) >= math.sqrt(0.5):
                        continue
                    truth = area(shapes, x, y)
                    ms = [mask(s, x + 0.5, y + 0.5) for s in shapes]
                    count += 1
                    saturated += min(ms) in (0.0, 1.0)
                    for name, value in (("min", min(ms)), ("tích", math.prod(ms))):
                        error = abs(value - truth)
                        worst[name] = max(worst[name], error)
                        total[name] += error
        need(count > 0, f"clip {kind}: không có pixel mép nào để so")
        need(saturated > 0, f"clip {kind}: không xét pixel mép nào có mặt nạ 0 hoặc 1")
        rows[kind] = (count, saturated, {n: (total[n] / max(count, 1), worst[n]) for n in worst})
    for kind in ("trùng nhau", "chung cạnh"):
        means = rows[kind][2]
        need(means["min"][0] < means["tích"][0], f"min không tốt hơn tích ở ca {kind}")
    return rows


# --- 3. Danh tính clip trong damage ---------------------------------------------------------------------------
# Khung = {khoá: (P, c, Q, d)}: segment S dưới dãy clip P có phần rời c và một segment con T dưới dãy clip Q, nội
# dung d. Danh tính tính từ `clip_state` (đã bỏ hình thừa); ảnh đúng tính riêng, từ mặt nạ của MỌI hình.

SIDE = 12
_ROUND = {r: (0.0, 0.0, 12.0, 12.0, float(r)) for r in (0, 2, 4, 6)}
OUTER = (
    (_ROUND[0],),
    (_ROUND[4],),
    (_ROUND[6],),
    (_ROUND[4], _ROUND[2]),  # lồng: scissor không đổi, chỉ tập hình đổi
    (_ROUND[6], _ROUND[2]),
    (_ROUND[4], (0, 0, 12, 6)),
    (_ROUND[6], (0, 0, 12, 6)),
    (_ROUND[4], (3, 3, 9, 9)),  # hình ngoài thành thừa
    (_ROUND[6], (3, 3, 9, 9)),
)
INNER = ((), ((4, 4, 8, 8),), (_ROUND[2],))
CONTENTS, CAP = ("c0", "c1"), 3
state = functools.lru_cache(maxsize=None)(clip_state)


@functools.lru_cache(maxsize=None)
def pixels(groups):
    """Độ phủ đúng của từng pixel, không qua `clip_state`."""
    out = []
    for y in range(SIDE):
        for x in range(SIDE):
            cover = 1.0
            for g in groups:
                hit = outer_box(g)[0] <= x < outer_box(g)[2] and outer_box(g)[1] <= y < outer_box(g)[3]
                cover = min(cover, (mask(g, x + 0.5, y + 0.5, f32) if len(g) == 5 else 1.0) if hit else 0.0)
            out.append(cover)
    return tuple(out)


class Interner:
    """Số nguyên sống qua khung cho từng tập hình. Ngưỡng CHỈ xét ở đầu khung; trong khung bảng được vượt ngưỡng.
    Sau mỗi khung dựng bảng từ rỗng, ngưỡng là max(cap, 2 × số mục) để cảnh tĩnh lớn không xoá bảng mọi khung."""

    def __init__(self, cap=CAP, reset_forces_full=True, adaptive=True, every_frame=False):
        self.ids, self.cap, self.limit, self.rebuilt = {}, cap, cap, False
        self.reset_forces_full, self.adaptive, self.every_frame = reset_forces_full, adaptive, every_frame

    def begin(self):
        """Trả `True` nếu bảng vừa bị xoá và khung này phải bỏ bản ghi cũ, vẽ toàn khung."""
        if self.rebuilt and self.adaptive:
            self.limit = max(self.cap, 2 * len(self.ids))
        full = len(self.ids) >= self.limit or self.every_frame
        if full:
            self.ids.clear()
        self.rebuilt = not self.ids
        return full and self.reset_forces_full

    def get(self, kept):
        return self.ids.setdefault(kept, len(self.ids) + 1) if kept else 0


def stale(frames, identity="tập", **options):
    """Có khung nào để lại ảnh cũ không. `identity`: tập (thiết kế), scissor (mã hôm nay), cuối (chỉ hình trong cùng)."""
    interner, previous, shown = Interner(**options), None, {}

    def clip(groups):
        scissor, kept = state(groups)
        return scissor, interner.get({"tập": kept, "cuối": kept[-1:], "scissor": ()}[identity])

    for frame in frames:
        full = interner.begin() or previous is None
        old, record, right = {} if full else previous, {}, {}
        for key, (p, c, q, d) in frame.items():
            place, content = clip(p), (c, q, d)
            a = old.get(key)
            if a and a[0] == place and a[1] == content:
                record[key] = a  # dùng lại nhánh: T không được ghi lại, giữ số cấp ở khung trước
            else:
                record[key] = (place, content, (clip(p + q), d))
            right[key] = [(pixels(p), c), (pixels(p + q), d)]
        if full:
            shown = {k: list(v) for k, v in right.items()}
        else:
            shown = {k: v for k, v in shown.items() if k in frame}
            for key, b in record.items():
                a = old.get(key)
                if a is b:
                    continue
                if a is None or a[0] != b[0]:
                    shown[key] = list(right[key])
                    continue
                if a[1][0] != b[1][0]:
                    shown[key][0] = right[key][0]
                if a[2] != b[2]:
                    shown[key][1] = right[key][1]
        if shown != right:
            return True
        previous = record
    return False


def random_run(rng, cells, length=12):
    """Mỗi khung đổi nhiều nhất một thứ của một segment, hoặc thêm/bớt một segment (0 đến 2 segment)."""
    frame, run = {0: rng.choice(cells)}, []
    for _ in range(length):
        run.append(dict(frame))
        key, action = rng.randrange(2), rng.random()
        if key not in frame:
            if action < 0.5:
                frame[key] = rng.choice(cells)
        elif action < 0.1:
            del frame[key]
        elif action < 0.7:
            cell, part = list(frame[key]), rng.randrange(4)
            cell[part] = rng.choice((OUTER, CONTENTS, INNER, CONTENTS)[part])
            frame[key] = tuple(cell)
    return run


def check_damage(rng, sequences=4000, step=1):
    cells = list(itertools.product(OUTER, CONTENTS, INNER, CONTENTS))
    pairs = [[{0: a}, {0: b}] for a, b in itertools.product(cells, repeat=2)][::step]
    runs = pairs + [random_run(rng, cells) for _ in range(sequences)]
    # Ca lồng cố định: chỉ bán kính của hình NGOÀI đổi; scissor, hình trong và nội dung giữ nguyên.
    nested = [[{0: (OUTER[i], "c0", (), "c0")} for i in order] for order in ((3, 4), (4, 3))]
    for before, after in nested:
        a, b = state(before[0][0]), state(after[0][0])
        need(a[0] == b[0] and a[1] != b[1], "ca lồng cố định không còn giữ nguyên scissor")
    need(not any(stale(r) for r in nested), "ca lồng cố định để ảnh cũ")
    # Ca xoá bảng cố định: khung 4 xoá bảng đầy, rồi segment 0 đổi tập mà nhận lại đúng số 1 của tập cũ.
    reused = [{0: OUTER[a], 1: OUTER[b]} for a, b in ((1, 2), (1, 3), (1, 4), (2, 4))]
    reused = [{key: (p, "c0", (), "c0") for key, p in frame.items()} for frame in reused]
    need(not stale(reused), "ca xoá bảng cố định để ảnh cũ")
    need(stale(reused, reset_forces_full=False), "ca xoá bảng cố định không bắt 'xoá bảng mà không vẽ toàn khung'")
    fixed = [*nested, reused]
    runs += fixed
    bad = sum(stale(r) for r in runs)
    need(bad == 0, f"damage theo thiết kế để ảnh cũ: {bad}")
    mutants = {
        "chỉ so scissor (mã hôm nay)": {"identity": "scissor"},
        "chỉ so hình trong cùng": {"identity": "cuối"},
        "xoá bảng mà không vẽ toàn khung": {"reset_forces_full": False},
        "cấp số lại mỗi khung": {"reset_forces_full": False, "every_frame": True},
    }
    caught = {name: sum(stale(r, **options) for r in runs) for name, options in mutants.items()}
    for name, count in caught.items():
        need(count > 0, f"đột biến '{name}' sống")
    for name in ("chỉ so scissor (mã hôm nay)", "chỉ so hình trong cùng"):
        need(all(stale(r, **mutants[name]) for r in nested), f"ca lồng cố định không bắt '{name}'")
    return len(pairs), sequences, len(fixed), bad, caught


def check_interner():
    """T05 với bảng 1.024 mục: vượt ngưỡng giữa khung, xoá ở đầu khung kế tiếp, và cảnh tĩnh nhiều tập hơn ngưỡng."""

    def play(frames, **options):
        table, log = Interner(cap=1024, **options), []
        for sets in frames:
            full = table.begin()
            ids = [table.get(s) for s in sets]
            need(len(set(ids)) == len(set(sets)), "hai tập khác nhau trùng số trong một khung")
            log.append((full, len(table.ids)))
        return log

    # Khung đầu 1 tập; các khung sau thêm dần tới 1.023; rồi thêm hai mục trong một khung; rồi hai khung một tập.
    grow = play([[(0,)], [(i,) for i in range(1, 1023)], [(2000,), (2001,)], [(0,)], [(0,)]])
    need(grow == [(False, 1), (False, 1023), (False, 1025), (True, 1), (False, 1)], f"ngưỡng bảng sai: {grow}")
    static = [[(i,) for i in range(1100)]] * 10
    resets = sum(full for full, _ in play(static))
    fixed = sum(full for full, _ in play(static, adaptive=False))
    need(resets == 0, f"cảnh tĩnh 1.100 tập xoá bảng {resets} lần")
    need(fixed > 0, "đột biến 'ngưỡng cố định' sống")
    return resets, fixed


# --- 4. Chồng lớp ở dải khử răng cưa; byte --------------------------------------------------------------------


def stacked(n, c=0.5):
    """n hình đục chồng nhau, mỗi hình tự nhân độ phủ c: (độ phủ tổng, phần màu của các hình bị che)."""
    total = 1.0 - (1.0 - c) ** n
    return total, total - c


def report():
    rng = random.Random(20261222)
    boxes, far = 4000, 20000
    fixed_leaks = check_f32_leak_cases()
    dropped, wrong_drop, leaked, leak32 = check_boxes(rng, boxes)
    large, large_wrong, f32_error = check_large(rng, far)
    far_leaked, positive, far_leak32 = check_far_leak(rng, far)
    grid, grid_wrong, records, without_rule = check_grid(rng, 2000)
    nesting = compare_nesting(rng, 25)
    pairs, sequences, fixed_runs, bad, caught = check_damage(rng)
    resets, fixed_resets = check_interner()
    lines = [
        f"hộp ngoài, hình nhỏ: {boxes} hình; ngoài hộp: f64 {leaked} pixel khác 0, f32 lớn nhất {leak32:.7f}",
        f"hộp ngoài, hình tới 2^15 px: {far} hình; ngoài hộp: f64 {far_leaked} pixel khác 0,"
        f" f32 {positive} pixel khác 0, lớn nhất {far_leak32:.4f}",
        f"hộp ngoài, ca biên cố định: {fixed_leaks} ca, f64 cho 0, f32 cho {2.0**-10:.10f}",
        f"bỏ clip thừa: {dropped}/{boxes} ca được bỏ, {wrong_drop} ca bỏ nhầm (mặt nạ tính bằng f32)",
        f"hình tới 2^15 px: {large}/{far} ca được bỏ, {large_wrong} pixel bỏ nhầm; sai số f32 của mặt nạ tối đa"
        f" {f32_error:.4f} (phần nới {SLACK:.4f})",
        f"bán kính 0 trên lưới: {grid} hình, {grid_wrong} pixel khác scissor, {records} bản ghi clip;"
        f" không có luật chuyển thành scissor: {without_rule} bản ghi",
    ]
    for kind, (count, saturated, row) in nesting.items():
        text = "; ".join(
            f"{n} trung bình {mean:.3f}, lớn nhất {worst:.3f}" for n, (mean, worst) in row.items()
        )
        lines.append(f"hai clip {kind}, {count} pixel mép ({saturated} có min bằng 0 hoặc 1), sai số so diện tích thật: {text}")
    lines.append(
        f"damage: {pairs} cặp khung (đủ), {sequences} chuỗi 12 khung (ngẫu nhiên), {fixed_runs} ca cố định:"
        f" {bad} chuỗi để ảnh cũ"
    )
    lines += [f"đột biến '{name}': {count} chuỗi để ảnh cũ" for name, count in caught.items()]
    lines.append(
        f"bảng số, cảnh tĩnh 1.100 tập, 10 khung: xoá {resets} lần; đột biến 'ngưỡng cố định 1.024': {fixed_resets} lần"
    )
    for n in (1, 2, 3):
        total, hidden = stacked(n)
        lines.append(f"mép phủ 0,5, {n} hình đục chồng nhau: phủ {total:.3f}, màu bị che lộ {hidden:.3f}")
    layer = 600 * 450 * 4
    lines.append(f"một vùng 400x300 dp ở 1,5x: target của Layer {layer} B, bản ghi clip 256 B")
    return "\n".join(lines)


# --- Đối chiếu tài liệu ---------------------------------------------------------------------------------------

BLOCK = re.compile(r"(<!-- gen:model -->\n```text\n)(.*?)(\n```\n<!-- /gen -->)", re.S)
ANCHOR = re.compile(r"`([A-Za-z_]\w*(?:::[A-Za-z_]\w*)*)`\s*\(`([\w/]+\.(?:rs|wgsl)):(\d+)`\)")
CODE_REF = re.compile(r"[\w/]+\.(?:rs|wgsl):\d+")
DOC_REF = re.compile(r"[\w/.-]+\.md:\d+")
EXPECTED_ANCHORS = (
    "Batch",
    "BatchPlan::push",
    "Clip",
    "DamageTracker::enter",
    "DamageTracker::reuse_in_place",
    "Diff::pair",
    "DisplayList::max_clip_depth",
    "Gpu::add_list",
    "LayerBuild::used",
    "LayerPrimitive",
    "LayerShape",
    "MAX_CLIP_DEPTH",
    "PixelRect::from_clip",
    "content_bounds",
    "create_rect_pipeline",
    "drop_mark",
    "encode_pass",
    "layers_not_drawn",
    "loose_eq",
    "same_clip",
)


def declares(lines, number, name):
    """Dòng `number` khai báo đúng tên (định danh trọn vẹn, ngoài chú thích); `Kiểu::hàm` phải nằm trong `impl Kiểu`."""
    if not 1 <= number <= len(lines):
        return False
    owner, _, item = name.rpartition("::")
    code = lines[number - 1].split("//")[0]
    keyword = rf"\b(?:fn|struct|enum|type|const|static|trait|mod)\s+{re.escape(item)}\b"
    field = rf"^\s*(?:pub(?:\([^)]*\))?\s+)?{re.escape(item)}\s*:(?!:)"
    if not (re.search(keyword, code) or re.search(field, code)):
        return False
    if not owner:
        return True
    heads = [line for line in lines[: number - 1] if re.match(r"(?:impl|(?:pub(?:\([^)]*\))?\s+)?struct)\b", line)]
    return bool(heads) and re.search(rf"\b{re.escape(owner)}\b", heads[-1]) is not None


def check_anchors(text):
    """Kiểm VỊ TRÍ khai báo trong văn bản mã. Không xác minh chữ ký, kiểu hay hành vi của API."""
    found = ANCHOR.findall(text)
    unread = Counter(CODE_REF.findall(text)) - Counter(f"{path}:{line}" for _, path, line in found)
    need(not unread, f"neo mã không ở dạng `tên` (`tệp:dòng`): {sorted(unread)}")
    names = sorted({name for name, _, _ in found})
    need(names == sorted(EXPECTED_ANCHORS), f"danh sách neo khác dự kiến: {names}")
    for name, path, line in found:
        source = SRC / path
        ok = source.is_file() and declares(source.read_text(encoding="utf-8").splitlines(), int(line), name)
        need(ok, f"neo lệch: {name} {path}:{line}")
    return len(found), sorted(set(DOC_REF.findall(text)))


def main(argv):
    if argv not in ([], ["--check"], ["--write"]):
        print("dùng: model.py [--check | --write]")
        return 2
    text = report()
    print(text)
    if argv:
        plan = PLAN.read_text(encoding="utf-8")
        blocks = list(BLOCK.finditer(plan))
        need(len(blocks) == 1, f"cần đúng một khối gen:model, thấy {len(blocks)}")
        anchors, skipped = check_anchors(plan)
        print(f"neo mã: {anchors}; neo tài liệu không kiểm: {', '.join(skipped)}")
        if argv == ["--check"] and blocks:
            need(blocks[0].group(2) == text, "khối gen:model lệch với mô hình")
        if argv == ["--write"] and not ERRORS:
            plan = plan[: blocks[0].start(2)] + text + plan[blocks[0].end(2) :]
            PLAN.write_bytes(plan.encode("utf-8"))
    for error in ERRORS:
        print(f"LỖI: {error}")
    print("model: " + ("LỖI" if ERRORS else "OK"))
    return 1 if ERRORS else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
