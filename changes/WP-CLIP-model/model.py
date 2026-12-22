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
TOOLS = HERE.parent.parent / "tools"
sys.path.insert(0, str(TOOLS))
import rust_scan  # noqa: E402  (bộ che comment/chuỗi dùng chung của repo)
SLACK = 1.0 / 64.0  # nới của phép bỏ clip thừa, bù sai số f32 của shader
DOMAIN = 32768.0  # V8: miền số của mặt nạ, như SHAPE_DOMAIN_PX của bóng
F32_MAX = (2.0 - 2.0**-23) * 2.0**127

ERRORS = []


def need(ok, message):
    if not ok:
        ERRORS.append(message)


def f32(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]


# --- Hình: (x, y, w, h, r) ở pixel vật lý, mỗi số là một f32 ---------------------------------------------------
# Đúng năm số mà shader nhận. Đây là nguồn DUY NHẤT của quy tắc số học (bảng "Số học" ở mục 3.3 của kế hoạch):
#   to_px                          f32: dp nhân scale, làm tròn một lần
#   far, outer_box, in_domain      f64 trên năm số đó; cạnh phải và dưới là x + w, y + h cộng bằng f64
#   plain                          so chính xác trên x, y, w, h; không xét cạnh đã cộng
#   redundant                      f64, có phần nới SLACK
#   mask(.., f32)                  shader: làm tròn sau từng phép tính; mask(..) là f64 để đối chiếu


def to_px(dp, scale):
    """Chỗ đổi đơn vị duy nhất. Tràn f32 thì kẹp về số hữu hạn lớn nhất, để x + w không bao giờ là NaN."""
    limit = F32_MAX
    return tuple(f32(min(max(f32(v) * f32(scale), -limit), limit)) for v in dp)


def far(shape):
    """Cạnh phải và cạnh dưới (f64)."""
    return shape[0] + shape[2], shape[1] + shape[3]


def inside(shape, px, py, r=lambda v: v):
    """Khoảng cách dương bên trong, theo thứ tự phép tính của `rect.wgsl`; `r` làm tròn sau mỗi phép tính."""
    x, y, w, h, radius = shape
    hx, hy = r(w * 0.5), r(h * 0.5)
    qx = r(r(abs(r(px - r(x + hx))) - hx) + radius)
    qy = r(r(abs(r(py - r(y + hy))) - hy) + radius)
    ax, ay = max(qx, 0.0), max(qy, 0.0)
    corner = r(math.sqrt(r(r(ax * ax) + r(ay * ay))))
    return -r(r(corner + min(max(qx, qy), 0.0)) - radius)


def mask(shape, px, py, r=lambda v: v):
    return min(max(r(0.5 + inside(shape, px, py, r)), 0.0), 1.0)


def contains(shape, x, y):
    return inside(shape, x, y) >= 0.0


def cell(v):
    """`as i64` của Rust: bão hoà."""
    return min(max(int(v), -(2**63)), 2**63 - 1)


def outer_box(shape):
    right, bottom = far(shape)
    return (cell(math.floor(shape[0])), cell(math.floor(shape[1])), cell(math.ceil(right)), cell(math.ceil(bottom)))


def group_box(group):
    """Hộp của một nhóm clip: nhóm chữ nhật (bốn số nguyên x0, y0, x1, y1) hoặc hình bo góc (năm số)."""
    return group if len(group) == 4 else outer_box(group)


def rect_clip_box(shape):
    """`PixelRect::from_clip` trên cùng số pixel: gốc làm tròn, cỡ `ceil`."""
    x, y = cell(math.floor(shape[0] + 0.5)), cell(math.floor(shape[1] + 0.5))
    return (x, y, x + math.ceil(shape[2]), y + math.ceil(shape[3]))


def redundant(shape, box):
    """Clip không đổi pixel nào trong `box`: tâm bốn pixel góc của `box` đều ở sâu ít nhất 0,5 px (cộng nới).
    Đủ vì tập `khoảng cách >= 0,5` của một hình bo góc là tập lồi."""
    x0, y0, x1, y1 = box
    return all(
        inside(shape, cx, cy) >= 0.5 + SLACK for cx in (x0 + 0.5, x1 - 0.5) for cy in (y0 + 0.5, y1 - 0.5)
    )


def plain(shape):
    """Bán kính 0, gốc và CỠ nguyên: hình là đúng một scissor, không cần mặt nạ (T12)."""
    return shape[4] == 0.0 and all(float(v).is_integer() for v in shape[:4])


def in_domain(shape):
    """V8: ngoài miền này thì không có mặt nạ, chỉ cắt theo hộp ngoài."""
    return all(abs(v) <= DOMAIN for v in (*shape[:4], *far(shape)))


def clip_state(groups, use_plain=True):
    """Mục 3.3: dãy nhóm từ ngoài vào trong thành (scissor, tập hình). Nhóm chữ nhật là hộp bốn số nguyên."""
    scissor, kept = None, ()
    for group in groups:
        box = group_box(group)
        if scissor is not None:
            box = (*map(max, scissor[:2], box[:2]), *map(min, scissor[2:], box[2:]))
        if box[0] >= box[2] or box[1] >= box[3]:
            return None, ()
        scissor = box
        if len(group) == 5 and in_domain(group) and not (use_plain and plain(group)):
            kept += (group,)
        kept = tuple(s for s in kept if not redundant(s, scissor))
    return scissor, kept


def random_shape(rng, size=24.0):
    x, y = rng.uniform(-2, size / 2), rng.uniform(-2, size / 2)
    w, h = rng.uniform(3, size), rng.uniform(3, size)
    return (x, y, w, h, rng.choice([0.0, rng.uniform(0, min(w, h) / 2), min(w, h) / 2]))


# --- 1. Hộp ngoài và phép bỏ clip thừa ----------------------------------------------------------------------


# V5 với f32: x + w là số nguyên nhưng x + w/2 bị làm tròn. Tâm pixel sát ngoài hộp có M dương, không phải 0.
F32_LEAKS = (
    ((-12207.869140625, 0.0, 32767.869140625, 10.0, 0.0), 20560.5, 5.5, 2.0**-10),
    ((-5268.18994140625, 0.0, 8191.18994140625, 10.0, 0.0), 2923.5, 5.5, 2.0**-12),
    # Mép trái ở x = 4, đủ gần gốc cho một target nhỏ; đổi vai hai trục cho mép trên (ca GPU ở T11).
    ((4.0, 4.0, 32763.994140625, 32763.994140625, 0.0), 3.5, 8.5, 2.0**-10),
)


def swap(shape):
    """Đổi vai hai trục."""
    x, y, w, h, *rest = shape
    return (y, x, h, w, *rest)


def check_f32_leak_cases():
    """Ca biên cố định: số học chính xác cho 0, f32 cho số dương nhỏ hơn phần nới."""
    cases = [*F32_LEAKS, *((swap(shape), py, px, want) for shape, px, py, want in F32_LEAKS)]
    for shape, px, py, want in cases:
        need(shape == tuple(map(f32, shape)) and in_domain(shape), f"ca biên {shape}: không phải f32 trong miền")
        x0, y0, x1, y1 = outer_box(shape)
        need(not (x0 <= px < x1 and y0 <= py < y1), f"ca biên {shape}: pixel không nằm ngoài hộp")
        need(mask(shape, px, py) == 0.0, f"ca biên {shape}: f64 khác 0")
        need(mask(shape, px, py, f32) == want, f"ca biên {shape}: f32 không cho {want}")
    return len(cases)


# (tên, dp (x, y, w, h, r), scale, hộp ngoài, số bản ghi clip). Mỗi ca chạy cả khi đổi vai hai trục.
LOW, UP = -(2**63), 2.0**-8  # UP: bước f32 ngay trên 2^15
UNITS = (
    ("cỡ lẻ mà x + w tròn thành số nguyên ở f32", (10, 0, 1.0000001192092896, 10, 0), 1, (10, 0, 12, 10), 1),
    ("tích f32 là số nguyên, tích f64 thì không", (0.8, 0, 8, 8, 0), 1.25, (1, 0, 11, 10), 0),
    ("trên lưới, x + w không biểu diễn được ở f32", (2.0**24, 0, 1, 10, 0), 1, (2**24, 0, 2**24 + 1, 10), 0),
    ("trên lưới nhưng bo góc", (0, 0, 10, 10, 2), 1, (0, 0, 10, 10), 1),
    ("đúng giới hạn âm và cỡ", (-DOMAIN, 0.5, DOMAIN, 10, 0), 1, (-32768, 0, 0, 11), 1),
    ("đúng giới hạn dương", (DOMAIN - 10, 0.5, 10, 10, 0), 1, (32758, 0, 32768, 11), 1),
    ("gốc âm vượt miền", (-DOMAIN - UP, 0.5, 100, 10, 0), 1, (-32769, 0, -32668, 11), 0),
    ("chỉ cỡ vượt miền", (-20000, 0.5, 40000, 10, 2), 1, (-20000, 0, 20000, 11), 0),
    ("chỉ x + w vượt miền, f32 giấu mất", (32767, 0.5, 1.001, 10, 0), 1, (32767, 0, 32769, 11), 0),
    ("nhân scale chưa vượt miền", (16383.5, 0, 0.5, 10, 2), 2, (32767, 0, 32768, 20), 1),
    ("nhân scale vượt miền", (16384.5, 0, 10, 10, 2), 2, (32769, 0, 32789, 20), 0),
    ("nhân scale tràn f32", (-3e38, 0, 3e38, 10, 2), 2, (LOW, 0, 0, 20), 0),
)


def check_units(rng, cases):
    """Phản ví dụ của số học: phân loại lưới, hộp ngoài và miền V8 phải theo đúng năm số f32 của shader."""
    for name, dp, scale, box, records in UNITS:
        for turn in (tuple, swap):
            shape = to_px(turn(dp), scale)
            want = turn(box[:2] + (0, 0))[:2] + turn(box[2:] + (0, 0))[:2]
            got, kept = clip_state([shape])
            need(got == want, f"số học, {name}: hộp {got}, cần {want}")
            need(len(kept) == records, f"số học, {name}: {len(kept)} bản ghi, cần {records}")
    grid = 0
    for _ in range(cases):
        scale = rng.choice((1.0, 1.25, 1.5, 2.0))
        dp = [rng.randint(-50, 50) / scale, rng.randint(-50, 50) / scale, rng.randint(1, 50) / scale, rng.randint(1, 50) / scale]
        dp[rng.randrange(4)] *= 1.0 + rng.choice((0.0, 0.0, 2.0**-23, 2.0**-20))
        shape = to_px((*dp, 0.0), scale)
        if plain(shape):
            grid += 1
            need(outer_box(shape) == rect_clip_box(shape), f"trên lưới mà hộp khác `Rect`: {shape}")
        else:
            need(clip_state([shape])[1] == (shape,), f"ngoài lưới mà mất bản ghi: {shape}")
    need(cases // 10 < grid < cases, "số học: thiếu ca trên lưới hoặc ngoài lưới, kiểm không có nghĩa")
    return 2 * len(UNITS), cases, grid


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


def far_axis(rng):
    """(gốc, cỡ) của một trục, cạnh xa tới 2^15. Hai phần ba có cạnh xa nguyên; nửa số đó có cỡ sát dưới luỹ thừa
    của 2, chỗ x + w/2 dễ bị làm tròn nhất."""
    kind = rng.randrange(3)
    if kind == 0:
        size = 2.0 ** rng.randint(12, 15) - rng.random()
        return f32(rng.randint(math.ceil(size) - 32768, 32768) - size), f32(size)
    x = f32(rng.uniform(-32768, 32000))
    end = rng.uniform(x + 8, min(32768, x + 32768))
    return x, f32((math.ceil(end) if kind == 1 else end) - x)


def check_far_leak(rng, cases):
    """V5 trong miền V8: tám pixel sát ngoài hộp."""
    leaked = positive = used = 0
    worst = 0.0
    for _ in range(cases):
        (x, w), (y, h) = far_axis(rng), far_axis(rng)
        shape = (x, y, w, h, f32(rng.choice([0.0, rng.uniform(0, min(w, h) / 2)])))
        if not in_domain(shape):
            continue
        used += 1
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
    need(used > cases // 2, "hình xa: quá nhiều hình ngoài miền")
    return used, leaked, positive, worst


def check_grid(rng, cases):
    """T12: bán kính 0, gốc và cỡ nguyên. Mặt nạ f32 đúng bằng scissor, nên không cần bản ghi clip."""
    wrong = records = without_rule = 0
    shapes = [(0.0, 0.0, 10.0, 10.0, 0.0)]
    for _ in range(cases):
        x, y = rng.randint(-32768, 32700), rng.randint(-32768, 32700)
        w, h = rng.randint(1, min(32768, 32768 - x)), rng.randint(1, min(32768, 32768 - y))
        shapes.append((float(x), float(y), float(w), float(h), 0.0))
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
    """Hình lớn hoặc nằm xa, toạ độ tới 2^15 px: sai số f32 lớn hơn, xét hộp nhỏ quanh một góc hình. Xét cả hình đã
    trừ gốc nguyên của target lớp bằng f32 (mục 4), trong khi quyết định bỏ clip dùng hình chưa trừ."""
    dropped = wrong_drop = 0
    worst = worst_moved = 0.0
    for _ in range(cases):
        w, h = rng.uniform(8, 16000), rng.uniform(8, 16000)
        x0, y0 = rng.uniform(-32768, 32768 - w), rng.uniform(-32768, 32768 - h)
        radius = rng.uniform(0, min(w, h, 200) / 2)
        shape = tuple(f32(v) for v in (x0, y0, w, h, radius))
        ox, oy = rng.randint(0, 16384), rng.randint(0, 16384)
        moved = (f32(shape[0] - ox), f32(shape[1] - oy), *shape[2:])
        cx = int(rng.choice([shape[0], far(shape)[0] - 12])) + rng.randint(0, 8)
        cy = int(rng.choice([shape[1], far(shape)[1] - 12])) + rng.randint(0, 8)
        box = (cx, cy, cx + rng.randint(1, 6), cy + rng.randint(1, 6))
        drop = redundant(shape, box)
        dropped += drop
        for y in range(box[1], box[3]):
            for x in range(box[0], box[2]):
                got = mask(shape, x + 0.5, y + 0.5, f32)
                got_moved = mask(moved, x - ox + 0.5, y - oy + 0.5, f32)
                exact = mask(shape, x + 0.5, y + 0.5)
                worst = max(worst, abs(got - exact))
                worst_moved = max(worst_moved, abs(got_moved - exact))
                wrong_drop += drop and not got == got_moved == 1.0
    need(wrong_drop == 0, f"hình lớn: bỏ nhầm {wrong_drop} pixel")
    need(dropped > cases // 20, "hình lớn: quá ít ca bỏ clip")
    need(max(worst, worst_moved) < SLACK, f"sai số f32 {worst}, {worst_moved} vượt phần nới")
    return dropped, wrong_drop, worst, worst_moved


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
        x, y, w, h, r = outer
        return [outer, (x, y, w, h * rng.uniform(0.4, 0.9), min(r, h * 0.2))]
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
                x0, y0, x1, y1 = group_box(g)
                hit = x0 <= x < x1 and y0 <= y < y1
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
        if not kept:
            return 0
        key = b"".join(struct.pack("<5f", *s) for s in kept)  # bit f32: -0 khác +0, như mục 3.5
        return self.ids.setdefault(key, len(self.ids) + 1)


def squared(groups):
    """Khung thiếu ngân sách: mọi nhóm bo góc chỉ còn cắt theo hộp ngoài."""
    return tuple(map(group_box, groups))


def stale(frames, identity="tập", short=(), dropped_full=(0, 1), **options):
    """Có khung nào để lại ảnh cũ không. `identity`: tập (thiết kế), scissor (mã hôm nay), cuối (chỉ hình trong cùng).
    `short`: số thứ tự các khung thiếu ngân sách. `dropped_full`: khung thiếu (0) và khung ngay sau nó (1) vẽ toàn khung."""
    interner, previous, shown = Interner(**options), None, {}

    def clip(groups):
        scissor, kept = state(groups)
        return scissor, interner.get({"tập": kept, "cuối": kept[-1:], "scissor": ()}[identity])

    for index, frame in enumerate(frames):
        full = interner.begin() or previous is None or any(index - after in short for after in dropped_full)
        seen = squared if index in short else tuple
        old, record, right = {} if full else previous, {}, {}
        for key, (p, c, q, d) in frame.items():
            place, content = clip(p), (c, q, d)
            a = old.get(key)
            if a and a[0] == place and a[1] == content:
                record[key] = a  # dùng lại nhánh: T không được ghi lại, giữ số cấp ở khung trước
            else:
                record[key] = (place, content, (clip(p + q), d))
            right[key] = [(pixels(seen(p)), c), (pixels(seen(p + q)), d)]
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


def check_budget(rng, sequences):
    """T14: ảnh retained qua chuỗi đủ, thiếu, đủ ngân sách. Cảnh tĩnh là ca khó nhất: danh tính clip không đổi."""
    cells = list(itertools.product(OUTER, CONTENTS, INNER, CONTENTS))
    runs = [([{0: (OUTER[2], "c0", (), "c0")}] * 5, {1, 2})]
    for _ in range(sequences):
        runs.append((random_run(rng, cells), {i for i in range(12) if rng.random() < 0.3}))
    bad = sum(stale(frames, short=short) for frames, short in runs)
    need(bad == 0, f"ngân sách: {bad} chuỗi để ảnh cũ")
    mutants = {"không góp vào drop_mark": (), "chỉ khung thiếu vẽ toàn khung": (0,), "chỉ khung sau vẽ toàn khung": (1,)}
    caught = {name: sum(stale(f, short=s, dropped_full=when) for f, s in runs) for name, when in mutants.items()}
    for name, count in caught.items():
        need(count > 0, f"đột biến '{name}' sống")
    return len(runs), bad, caught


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

    table = Interner()
    plus, minus = (((z, 0.0, 10.0, 10.0, 2.0),) for z in (0.0, -0.0))
    ids = [table.get(s) for s in (plus, minus, plus)]
    need(ids == [1, 2, 1], f"+0 và -0 phải là hai tập: {ids}")

    def one(i):
        return ((float(i), 0.0, 10.0, 10.0, 2.0),)

    # Khung đầu 1 tập; các khung sau thêm dần tới 1.023; rồi thêm hai mục trong một khung; rồi hai khung một tập.
    grow = play([[one(0)], [one(i) for i in range(1, 1023)], [one(2000), one(2001)], [one(0)], [one(0)]])
    need(grow == [(False, 1), (False, 1023), (False, 1025), (True, 1), (False, 1)], f"ngưỡng bảng sai: {grow}")
    static = [[one(i) for i in range(1100)]] * 10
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
    boxes, far_cases = 4000, 20000
    fixed_leaks = check_f32_leak_cases()
    dropped, wrong_drop, leaked, leak32 = check_boxes(rng, boxes)
    large, large_wrong, f32_error, moved_error = check_large(rng, far_cases)
    far_used, far_leaked, positive, far_leak32 = check_far_leak(rng, far_cases)
    units, unit_cases, unit_grid = check_units(rng, 4000)
    grid, grid_wrong, records, without_rule = check_grid(rng, 2000)
    nesting = compare_nesting(rng, 25)
    pairs, sequences, fixed_runs, bad, caught = check_damage(rng)
    budget_runs, budget_bad, budget_caught = check_budget(rng, 1000)
    resets, fixed_resets = check_interner()
    lines = [
        f"hộp ngoài, hình nhỏ: {boxes} hình; ngoài hộp: f64 {leaked} pixel khác 0, f32 lớn nhất {leak32:.7f}",
        f"hộp ngoài, hình tới 2^15 px: {far_used} hình; ngoài hộp: f64 {far_leaked} pixel khác 0,"
        f" f32 {positive} pixel khác 0, lớn nhất {far_leak32:.4f}",
        f"hộp ngoài, ca biên cố định: {fixed_leaks} ca, f64 cho 0, f32 cho {2.0**-10:.10f} hoặc {2.0**-12:.10f}",
        f"số học: {units} ca cố định đúng hộp và số bản ghi; {unit_cases} hình quanh lưới, {unit_grid} trên lưới,"
        f" đều có hộp bằng hộp của `Rect`",
        f"bỏ clip thừa: {dropped}/{boxes} ca được bỏ, {wrong_drop} ca bỏ nhầm (mặt nạ tính bằng f32)",
        f"hình tới 2^15 px: {large}/{far_cases} ca được bỏ, {large_wrong} pixel bỏ nhầm; sai số f32 của mặt nạ tối đa"
        f" {f32_error:.4f}, sau khi trừ gốc lớp {moved_error:.4f} (phần nới {SLACK:.4f})",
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
    lines.append(f"ngân sách đủ và thiếu xen kẽ: {budget_runs} chuỗi, {budget_bad} chuỗi để ảnh cũ")
    lines += [f"đột biến '{name}': {count} chuỗi để ảnh cũ" for name, count in budget_caught.items()]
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
    "BuiltLayer::used",
    "Clip",
    "DamageTracker::enter",
    "DamageTracker::reuse_in_place",
    "Diff::pair",
    "DisplayList::max_clip_depth",
    "Gpu::add_list",
    "Gpu::discard_frame",
    "Gpu::paint_bind_group",
    "LayerBuild::used",
    "LayerPrimitive",
    "LayerShape",
    "LayerShape::rounded_rect",
    "MAX_CLIP_DEPTH",
    "PixelRect::from_clip",
    "content_bounds",
    "create_rect_pipeline",
    "drop_mark",
    "encode_pass",
    "layers_not_drawn",
    "loose_eq",
    "rect_instance_filled",
    "same_clip",
)


def enclosing_header(code):
    """Đầu khối `{` trong cùng còn mở ở cuối `code` (đã che comment/chuỗi); rỗng nếu ở mức ngoài cùng."""
    stack, start = [], 0
    for token in re.finditer(r"[{};]", code):
        if token.group() == "{":
            stack.append(code[start : token.start()])
        elif token.group() == "}" and stack:
            stack.pop()
        start = token.end()
    return stack[-1] if stack else ""


def owner_of(header):
    """Tên kiểu của khối `impl ..` hoặc `struct ..`; `None` cho khối khác."""
    header = re.sub(r"#\[[^\]]*\]", " ", header).strip()
    found = re.match(r"(?:pub(?:\([^)]*\))?\s+)?(impl|struct)\b(.*)", header, re.S)
    if not found:
        return None
    if found.group(1) == "impl":
        return rust_scan.impl_header(found.group(2))[1].split("<")[0]
    return re.match(r"\s*(\w*)", found.group(2)).group(1)


def declares(lines, number, name):
    """Dòng `number` khai báo đúng tên (định danh trọn vẹn, ngoài comment và chuỗi); với `Kiểu::tên` thì khối trong cùng
    bao dòng đó phải là `impl Kiểu`, `impl Trait for Kiểu` hoặc `struct Kiểu`."""
    if not 1 <= number <= len(lines):
        return False
    owner, _, item = name.rpartition("::")
    masked = rust_scan.mask("\n".join(lines)).split("\n")
    code = masked[number - 1]
    keyword = rf"\b(?:fn|struct|enum|type|const|static|trait|mod)\s+{re.escape(item)}\b"
    field = rf"^\s*(?:pub(?:\([^)]*\))?\s+)?{re.escape(item)}\s*:(?!:)"
    found = re.search(keyword, code) or re.search(field, code)
    if not found:
        return False
    if not owner:
        return True
    before = "\n".join([*masked[: number - 1], code[: found.start()]])
    return owner_of(enclosing_header(before)) == owner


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
