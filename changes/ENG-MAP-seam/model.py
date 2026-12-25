"""Mô hình CPU so các cách vẽ tứ giác chung cạnh không lộ nền (ADR 0023, mục "Đề nghị").

    python changes/ENG-MAP-seam/model.py          # in bảng
    python changes/ENG-MAP-seam/model.py --check  # và kiểm các kết luận mà ADR dựa vào

Màu là số thực tuyến tính, độ phủ là diện tích chính xác (cùng công thức với `quads.wgsl`). Cần numpy.
"""

import functools
import math
import sys

import numpy as np

# Vị trí mẫu chuẩn của 4 mẫu, so với tâm pixel.
SAMPLES4 = [(-0.125, -0.375), (0.375, -0.125), (-0.375, 0.125), (0.125, 0.375)]
# Dung sai của phép thử "tâm pixel nằm trong hình", px.
SLACK = 1 / 16


def turned(x, y, c, s):
    return x * c - y * s, x * s + y * c


def ramp_between(y0, y1):
    c0, c1 = np.clip(y0 + 0.5, 0, 1), np.clip(y1 + 0.5, 0, 1)
    return 0.5 * (c1 - c0) * (c1 + c0) + np.maximum(y1 - 0.5, 0) - np.maximum(y0 - 0.5, 0)


def edge_area(ax, ay, bx, by):
    x0, x1 = np.clip(ax, -0.5, 0.5), np.clip(bx, -0.5, 0.5)
    dx = bx - ax
    slope = (by - ay) / np.where(dx == 0, 1, dx)
    y0, y1 = ay + (x0 - ax) * slope, ay + (x1 - ax) * slope
    rise = y1 - y0
    flat = np.abs(rise) <= 1e-9
    height = np.where(
        flat, np.clip(0.5 * (y0 + y1) + 0.5, 0, 1), ramp_between(y0, y1) / np.where(flat, 1, rise)
    )
    return np.where(x0 == x1, 0, (x1 - x0) * np.clip(height, 0, 1))


class Scene:
    """`quads`: (tâm x, tâm y, nửa rộng, nửa cao, góc) ở px; `colors`: (n, 3); `alpha`: (n,)."""

    def __init__(self, quads, colors, size, alpha=None):
        self.q = np.asarray(quads, float)
        self.colors = np.asarray(colors, float)
        self.alpha = np.ones(len(self.q)) if alpha is None else np.asarray(alpha, float)
        self.w, self.h = size
        ids, pxs = [], []
        for i, (x, y, hw, hh, a) in enumerate(self.q):
            c, s = abs(math.cos(a)), abs(math.sin(a))
            rx, ry = hw * c + hh * s + 2, hw * s + hh * c + 2
            for py in range(max(0, int(y - ry)), min(self.h, int(y + ry) + 1)):
                for px in range(max(0, int(x - rx)), min(self.w, int(x + rx) + 1)):
                    ids.append(i)
                    pxs.append(py * self.w + px)
        self.ids, self.pxs = np.array(ids), np.array(pxs)
        q = self.q[self.ids]
        self.dx = self.pxs % self.w + 0.5 - q[:, 0]
        self.dy = self.pxs // self.w + 0.5 - q[:, 1]
        self.hw, self.hh = q[:, 2], q[:, 3]
        self.c, self.s = np.cos(q[:, 4]), np.sin(q[:, 4])

    @functools.cache
    def area(self, grow=0.0):
        hw, hh = self.hw + grow, self.hh + grow
        ux, uy = turned(hw, 0, self.c, self.s)
        vx, vy = turned(0, hh, self.c, self.s)
        x, y = -self.dx, -self.dy
        p = [(x - ux - vx, y - uy - vy), (x + ux - vx, y + uy - vy)]
        p += [(x + ux + vx, y + uy + vy), (x - ux + vx, y - uy + vy)]
        total = sum(edge_area(*p[i], *p[(i + 1) % 4]) for i in range(4))
        return np.clip(np.abs(total), 0, 1)

    def inside(self, ox=0.0, oy=0.0, slack=1 / 256):
        x, y = turned(self.dx + ox, self.dy + oy, self.c, -self.s)
        return (np.abs(x) <= self.hw + slack) & (np.abs(y) <= self.hh + slack)

    def ramp(self, fade=None):
        """1 khi tâm pixel nằm trong hình, giảm thẳng về 0 trên dải `fade` px ở ngoài mỗi cạnh. `None`: dải theo cỡ từng chiều,
        1 px cho chiều tới 1 px, 0,5 px cho chiều từ 2 px. Hình bán trong suốt giữ diện tích chính xác."""
        x, y = turned(self.dx, self.dy, self.c, -self.s)
        cover = 1.0
        for local, half in [(x, self.hw), (y, self.hh)]:
            width = fade or 1 - 0.5 * np.clip(2 * half - 1, 0, 1)
            cover = cover * (1 - np.clip((np.abs(local) - half - SLACK) / width, 0, 1))
        return np.where(self.alpha[self.ids] < 1, self.area(), cover)

    def over(self, cover, under=None, back=1.0):
        out = np.full((self.w * self.h, 3), back) if under is None else under
        for i, p, k in zip(self.ids, self.pxs, cover):
            if k > 0:
                k *= self.alpha[i]
                out[p] += (self.colors[i] - out[p]) * k
        return out

    def add(self, back=1.0):
        """Cộng màu × độ phủ vào đích float riêng, ghép một lần, chia lại khi tổng vượt 1."""
        k = self.area() * self.alpha[self.ids]
        n = self.w * self.h
        total = np.bincount(self.pxs, k, n)
        out = np.stack(
            [np.bincount(self.pxs, k * self.colors[self.ids, c], n) for c in range(3)], 1
        )
        return out / np.maximum(total, 1)[:, None] + back * (1 - np.minimum(total, 1))[:, None]

    def saturate(self, back=1.0):
        """Trước ra sau, hệ số SrcAlphaSaturated, đích 8 bit riêng, ghép một lần."""
        n = self.w * self.h
        out, total = np.zeros((n, 3)), np.zeros(n)
        k = self.area() * self.alpha[self.ids]
        code = lambda v: np.round(np.clip(v, 0, 1) * 255) / 255
        for j in range(len(k) - 1, -1, -1):
            p = self.pxs[j]
            f = min(k[j], 1 - total[p])
            out[p] = code(out[p] + self.colors[self.ids[j]] * f)
            total[p] = code(total[p] + k[j])
        return out + back * (1 - total)[:, None]

    def draw(self, way, back=1.0):
        area = self.area
        if way == "nay":
            return self.over(area(), back=back)
        if way == "a: trần, 4 mẫu":
            return sum(self.over(self.inside(*o) * 1.0, back=back) for o in SAMPLES4) / 4
        if way == "a: trần, 1 mẫu":
            return self.over(self.inside() * 1.0, back=back)
        if way == "b: cộng, float16":
            return self.add(back)
        if way == "b: bão hoà, 8 bit":
            return self.saturate(back)
        if way == "c: nới 0,5 px":
            return self.over(area(0.5), back=back)
        if way == "c': tâm thì 1":
            return self.over(np.where(self.inside(slack=SLACK), 1, area()), back=back)
        if way == "c'': tâm thì 1, dốc đôi":
            soft = np.minimum(1, 2 * area())
            return self.over(np.where(self.inside(slack=SLACK), 1, soft), back=back)
        if way.startswith("c*"):
            fade = {"c*: dải 0,5 px": 0.5, "c*: dải 1 px": 1.0}.get(way)
            return self.over(self.ramp(fade), back=back)
        if way == "d: lót bản nới":
            return self.over(area(), self.over(area(0.5), back=back))
        raise ValueError(way)


WAYS = [
    "nay",
    "a: trần, 4 mẫu",
    "a: trần, 1 mẫu",
    "b: cộng, float16",
    "b: bão hoà, 8 bit",
    "c: nới 0,5 px",
    "c': tâm thì 1",
    "c'': tâm thì 1, dốc đôi",
    "c*: dải 0,5 px",
    "c*: dải 1 px",
    "c*: dải theo cỡ",
    "d: lót bản nới",
]


def grid(columns, rows, pitch, size, middle, angle):
    c, s = math.cos(angle), math.sin(angle)
    out = []
    for r in range(rows):
        for k in range(columns):
            x, y = turned((k - (columns - 1) / 2) * pitch[0], (r - (rows - 1) / 2) * pitch[1], c, s)
            out.append((middle[0] + x, middle[1] + y, size[0] / 2, size[1] / 2, angle))
    return out


def deep(size, middle, half, angle, margin=1.5):
    """Pixel nằm trọn trong hình chữ nhật bao cả lưới, cách mép `margin` px."""
    y, x = np.mgrid[0 : size[1], 0 : size[0]] + 0.5
    x, y = turned(x - middle[0], y - middle[1], math.cos(angle), -math.sin(angle))
    return ((np.abs(x) < half[0] - margin) & (np.abs(y) < half[1] - margin)).ravel()


def rms(v):
    return float(np.sqrt(np.mean(np.square(v))))


@functools.cache
def shared(key):
    """Cảnh dùng chung cho mọi cách: dựng một lần."""
    quads, colors, size, alpha = key
    return Scene(quads, colors, size, alpha)


def scene_of(quads, colors, size, alpha=None):
    colors = tuple(map(tuple, np.asarray(colors, float).tolist()))
    return shared((tuple(quads), colors, size, None if alpha is None else tuple(alpha)))


def measure(way):
    row = {}
    black = lambda n: np.zeros((n, 3))
    # 1. Khe: 6 lô đen trên nền trắng, chung cạnh, nhiều góc; và lưới 4 × 4 có góc chung.
    leak = 0.0
    for angle in [0.0, 0.13, 0.4, math.pi / 4]:
        for at in [(20.0, 14.0), (20.5, 14.5), (20.27, 14.61)]:
            for n, m, p in [(6, 1, (5, 12)), (4, 4, (5.3, 4.1))]:
                scene = scene_of(grid(n, m, p, p, at, angle), black(n * m), (40, 28))
                keep = deep((40, 28), at, (n * p[0] / 2, m * p[1] / 2), angle)
                leak = max(leak, float(scene.draw(way)[keep].max()))
    row["khe"] = leak
    # 2. Mép ngoài: hình 12 × 12 to thêm bao nhiêu px mỗi cạnh, trung bình nhiều vị trí.
    grown = []
    for i in range(12):
        at = (14 + i * 0.083, 14 + i * 0.29)
        image = scene_of(grid(1, 1, (12, 12), (12, 12), at, 0.13), black(1), (28, 28)).draw(way)
        grown.append((math.sqrt(np.sum(1 - image[:, 0])) - 12) / 2)
    row["mép"] = float(np.mean(grown))
    # 3. Lô rời 0,3 px: tổng độ phủ nhỏ nhất và lớn nhất khi dịch, chia cho diện tích thật.
    light = []
    for i in range(10):
        for j in range(10):
            at = (4 + i / 10, 4 + j / 10)
            image = scene_of(grid(1, 1, (1, 1), (0.3, 0.3), at, 0.13), black(1), (8, 8)).draw(way)
            light.append(float(np.sum(1 - image[:, 0])) / 0.09)
    row["rời"] = (min(light), max(light))
    # 4. Lưới 0,3 px kín một màu: nền lộ nhiều nhất.
    size, mid, n = (16, 16), (8.0, 8.0), 60
    tiles = lambda at, s: grid(n, n, (0.3, 0.3), (s, s), at, 0.13)
    keep = deep(size, mid, (n * 0.15, n * 0.15), 0.13)
    one = scene_of(tiles(mid, 0.3), black(n * n), size).draw(way)
    row["kín"] = float(one[keep].max())
    # 5. Lưới 0,3 px nhiều màu, kín và có đường (lô 0,24 px): lệch RMS so với trung bình theo diện tích; mức đổi ảnh khi
    #    dịch 0,3 px chéo.
    colors = np.random.default_rng(459).choice([0.05, 0.3, 0.7], (n * n, 1)) * np.ones(3)
    for name, s in [("màu kín", 0.3), ("màu hở", 0.24)]:
        a, b = scene_of(tiles(mid, s), colors, size), scene_of(tiles((8.21, 8.21), s), colors, size)
        first, ideal = a.draw(way)[keep], a.add()[keep]
        row[name] = rms(first - ideal)
        row[name + ", dịch"] = rms(b.draw(way)[keep] - first)
    # 6. Bán trong suốt 0,5 đen, 6 lô chung cạnh: lệch lớn nhất khỏi 0,5 ở trong lòng.
    scene = scene_of(grid(6, 1, (5, 12), (5, 12), (20, 14), 0.13), black(6), (40, 28), np.full(6, 0.5))
    keep = deep((40, 28), (20, 14), (15, 6), 0.13)
    row["mờ"] = float(np.abs(scene.draw(way)[keep] - 0.5).max())
    # 7. Thứ tự: đường đen vẽ sau đè lô xám; lòng đường phải đen.
    quads = grid(1, 1, (1, 1), (30, 20), (20, 14), 0.13) + grid(1, 1, (1, 1), (24, 6), (20, 14), 0.13)
    scene = scene_of(quads, [[0.7] * 3, [0.0] * 3], (40, 28))
    row["đè"] = float(scene.draw(way)[deep((40, 28), (20, 14), (12, 3), 0.13)].max())
    return row


def main():
    rows = {way: measure(way) for way in WAYS}
    print("| Cách | Khe | Mép ngoài (px) | Lô rời 0,3 px | Lưới 0,3 px kín | Nhiều màu, kín (lệch / đổi khi dịch) "
          "| Nhiều màu, hở (lệch / đổi khi dịch) | Alpha 0,5 | Đè sai |")
    print("|---|---|---|---|---|---|---|---|---|")
    f = lambda v, d=3: f"{v:.{d}f}".replace(".", ",").replace("-0,000", "0,000")
    for way, r in rows.items():
        print(
            f"| {way} | {f(r['khe'])} | {f(r['mép'], 2)} | {f(r['rời'][0], 1)}–{f(r['rời'][1], 1)} × | {f(r['kín'])} "
            f"| {f(r['màu kín'])} / {f(r['màu kín, dịch'])} | {f(r['màu hở'])} / {f(r['màu hở, dịch'])} "
            f"| {f(r['mờ'])} | {f(r['đè'])} |"
        )
    if "--check" in sys.argv:
        chosen = rows["c*: dải theo cỡ"]
        assert rows["nay"]["khe"] > 0.24 and rows["nay"]["kín"] > 0.2
        assert chosen["khe"] < 1e-9 and chosen["kín"] < 1e-9 and chosen["đè"] < 1e-9
        assert chosen["mép"] < rows["c: nới 0,5 px"]["mép"]
        print("CHECK OK")


if __name__ == "__main__":
    main()
