"""Mô hình tính của kế hoạch WP-PATH-PERF2 (`changes/WP-PATH-PERF2.md`, phụ lục A). Chỉ số học, không đo giờ, không
cargo, không đọc tệp ngoài chính nó.

Chạy từ gốc repo: python -X utf8 changes/WP-PATH-PERF2/model.py
Kiểm lại (in `MODEL_CHECK=OK` khi mọi khẳng định đúng): python -X utf8 changes/WP-PATH-PERF2/model.py --check
(`-X utf8`: đầu ra có chữ Việt; trên Windows, bảng mã mặc định `cp1252` làm `print` lỗi `UnicodeEncodeError`.)

Kiểm (`--check`) so ĐÚNG BẰNG ở mọi số đăng ký (bộ đếm tất định của probe, công `u`, byte), không dung sai. Chỉ hai dòng
22.000/23.000 đoạn của A.1 là ước lượng (phần đếm cặp lấy tỉ lệ), chỉ in, không kiểm bằng số.

Phần:
  A.1  Hoạt động quét `A` của vùng tô biểu đồ theo hướng quét dọc (lyon mặc định) và ngang
       (`FillOptions::sweep_orientation = Horizontal`), và công mô hình `u` suy ra.
  A.2  Byte tải lên và số buffer tạo mỗi khung của các cách ghi lưới (hôm nay, bố cục mới, lưới thường trú).
  A.3  Phủ thừa M1 của nét `Round/Round` (lyon) theo bán kính cong nhỏ nhất, cho nét UI 1–4 dp.
  A.4  Tập nét UI của H-4: số cấu hình, số lưới, bán kính cong nhỏ nhất của `UI-S`.

Số "tất định đã ghi" dùng làm đầu vào (V, I, A, u đầy đủ của vài ca) là bộ đếm tất định của probe b9 (PR #171), không
phải số thời gian; chúng chỉ dùng để đối chiếu bản sao của mô hình, không làm cơ sở nghiệm thu.
"""

import math
import struct
import sys

# --- hằng của mã sản phẩm (`graphics/path.rs`, `gpu/path.rs` ở `origin/main` 2518887) -----------------------------
U_PATH = 16_000_000
BASE = 8_000
SEGMENT_FILL = 150
TEST = 3
STEP_FILL = 220
ACTIVITY = 7
ACTIVITY_COUNT = 170
FAR_PAIR = 1_300
MAX_FLATTEN_STEPS = 1 << 18
VERTEX_BYTES = 12
INDEX_BYTES = 4
RECORD_BYTES = 32
INSTANCE_BYTES = 4  # mới (3.1): chỉ số bản ghi `u32` mỗi path, buffer `step_mode: Instance`

# --- bộ đếm tất định của probe b9 (`WP-PATH-perf.md`, nhánh `feat/wp-path-b9`, lượt pfix1) ------------------------
B9_CHART_FILL_10K = {"segments": 10_004, "steps": 10_003, "A": 12_458_507, "u_full": 92_679_328}
B9_CHART_FILL_1K = {"segments": 1_004, "steps": 1_003, "A": 121_454, "u_full": 1_405_957}
B9_BEZ_FILL_1K_S1 = {"segments": 1_004, "steps": 51_053, "A": 6_956_529, "u_full": 68_770_982}
B9_HIT_SCENES = {  # cảnh: số path, V, I (khung trúng cache), path đứng riêng trong lượt (3.1, Q-F6)
    "H1": (100, 6_400, 18_600, False),  # 100 path liên tiếp cùng clip: một lượt, mã hoá như `main`
    "H2": (1, 10_000, 21_510, True),
    "H3": (1, 22_754, 61_206, True),
    "H4": (100, 6_400, 18_600, True),  # cảnh mới của f0: H1 xen hình chữ nhật, mỗi path đứng riêng (phần path)
}


def f32(x):
    """Làm tròn về `f32` (gần nhất, hoà chẵn) như Rust `as f32`."""
    return struct.unpack("<f", struct.pack("<f", x))[0]


class Lcg:
    """Bản sao `Lcg` của `examples/frame_report/path_fixtures.rs` (nhánh b9)."""

    MASK = (1 << 64) - 1

    def __init__(self, seed):
        self.s = (seed ^ 0x9E37_79B9_7F4A_7C15) & self.MASK

    def next(self):
        self.s = (self.s * 6_364_136_223_846_793_005 + 1_442_695_040_888_963_407) & self.MASK
        return f32(f32(f32((self.s >> 40)) / f32(1 << 24)) * 2.0 - 1.0)


FULL = (40.0, 60.0, 1200.0, 600.0)


def chart_fill_points(lines, seed=11, area=FULL, scale=1.0):
    """Đỉnh (pixel) của `chart_fill(lines, seed, area)` ở `scale`: biểu đồ, hai đoạn xuống đáy và về đầu (đóng ngầm).

    `sin` tính bằng `f64` rồi làm tròn `f32` (Rust `f32::sin` có thể lệch 1 ulp): bản sao gần đúng, đối chiếu bằng `A`."""
    ax, ay, aw, ah = area
    rng = Lcg(seed)
    pts = []
    for i in range(lines + 1):
        t = f32(f32(i) / f32(lines))
        s = f32(math.sin(f32(t * 37.0)))
        y = f32(f32(f32(0.5 + f32(0.3 * s)) + f32(0.15 * rng.next())))
        pts.append((f32(ax + f32(aw * t)), f32(ay + f32(ah * y))))
    pts.append((f32(ax + aw), f32(ay + ah)))
    pts.append((ax, f32(ay + ah)))
    return [(f32(x * scale), f32(y * scale)) for x, y in pts]


def sweep_activity(points, axis):
    """`Prepared::sweep_activity` (`graphics/path.rs:809`) trên một đường con đóng: Σ qua cạnh (cả cạnh đóng), số đỉnh
    nằm hẳn trong khoảng toạ độ `axis` của cạnh. `axis = 1` là quét dọc (lyon mặc định), `axis = 0` là quét ngang."""
    import bisect

    vs = sorted(p[axis] for p in points)
    n = len(points)
    total = 0
    for k in range(n):
        a, b = points[k][axis], points[(k + 1) % n][axis]
        lo, hi = min(a, b), max(a, b)
        total += max(0, bisect.bisect_left(vs, hi) - bisect.bisect_right(vs, lo))
    return total


def fill_u(segments, steps, activity, tests, far):
    """Công mô hình đầy đủ của một lần tô (`fill_front_units` + kiểm trước + `fill_lyon_units`)."""
    return (BASE + SEGMENT_FILL * segments + TEST * tests + ACTIVITY_COUNT * steps
            + STEP_FILL * steps + ACTIVITY * activity + FAR_PAIR * far + far * far // 16)


def part_a1(out):
    out.append("## A.1 Hoạt động quét A của vùng tô biểu đồ (dọc so ngang) và công u")
    rows = []
    for lines, ref in ((1_000, B9_CHART_FILL_1K), (10_000, B9_CHART_FILL_10K)):
        pts = chart_fill_points(lines)
        a_y, a_x = sweep_activity(pts, 1), sweep_activity(pts, 0)
        # Phần còn lại của u (đếm cặp: TEST·tests + FAR_PAIR·far + far²/16) suy từ u đầy đủ đã ghi; không phụ thuộc hướng
        # quét (đếm cặp dùng hộp bao, `overlapping_pairs`).
        rest = ref["u_full"] - fill_u(ref["segments"], ref["steps"], ref["A"], 0, 0)
        u_x = fill_u(ref["segments"], ref["steps"], a_x, 0, 0) + rest
        # Quy tắc 3.3: chỉ quét ngang khi u dọc > U_PATH, và lần đếm A thứ hai cũng tiêu ACTIVITY_COUNT·steps.
        u_x2 = u_x + ACTIVITY_COUNT * ref["steps"]
        rows.append((lines, a_y, ref["A"], a_x, rest, ref["u_full"], u_x2))
        out.append(
            f"- biểu đồ {lines} đoạn: A dọc (bản sao) = {a_y:,}, A dọc (probe b9) = {ref['A']:,}; "
            f"A ngang = {a_x:,}; phần đếm cặp suy ra = {rest:,}; u dọc = {ref['u_full']:,}; u ngang (một lần đếm) = "
            f"{u_x:,}; u ngang gồm lần đếm A thứ hai = {u_x2:,}; ≤ U_PATH: {u_x2 <= U_PATH}")
    # Cỡ lớn nhất của biểu đồ còn trong U_PATH khi quét ngang, gồm lần đếm A thứ hai (phần đếm cặp lấy theo tỉ lệ đoạn
    # của ca 10k: ước lượng).
    rest_per_seg = rows[-1][4] / B9_CHART_FILL_10K["segments"]
    best = None
    for lines in (15_000, 20_000, 21_000, 22_000, 23_000, 25_000):
        pts = chart_fill_points(lines)
        a_x = sweep_activity(pts, 0)
        seg, steps = lines + 4, lines + 3
        u_x = fill_u(seg, steps, a_x, 0, 0) + int(rest_per_seg * seg) + ACTIVITY_COUNT * steps
        out.append(f"- biểu đồ {lines} đoạn, quét ngang (gồm đếm hai lần): A = {a_x:,}, u ước = {u_x:,} "
                   f"(≤ U_PATH: {u_x <= U_PATH})")
        if u_x <= U_PATH:
            best = lines
    out.append(f"- cỡ biểu đồ lớn nhất trong lưới thử còn ≤ U_PATH khi quét ngang: {best} đoạn")
    # Bézier 1.000 cubic tô (`bez-fill-1k-s1`): riêng phần theo bước đã vượt U_PATH, A = 0 cũng không cứu.
    b = B9_BEZ_FILL_1K_S1
    floor = fill_u(b["segments"], b["steps"], 0, 0, 0)
    out.append(f"- tô Bézier 1.000 cubic s1: công khi A = 0 là {floor:,} > U_PATH = {U_PATH:,}: {floor > U_PATH} "
               f"(steps = {b['steps']:,}; hướng quét không cứu được ca này)")
    return rows, best, floor


def part_a2(out):
    out.append("## A.2 Byte tải lên và buffer tạo mỗi khung trúng cache (P path, V đỉnh, I chỉ số)")
    res = {}
    for name, (p, v, i, lone) in B9_HIT_SCENES.items():
        today = VERTEX_BYTES * v + INDEX_BYTES * i + RECORD_BYTES * p
        if not lone:
            # Lượt nhiều path (Q-F6: một lời gọi mỗi lượt): mã hoá như `main`, không thường trú.
            res[name] = (today, today, 0, today, lone)
            out.append(f"- {name}: hôm nay {today:,} B/khung (+2 buffer path mỗi lớp); lượt nhiều path: như main, "
                       f"{today:,} B/khung (1.000×), không thường trú")
            continue
        # Path đứng riêng, bố cục mới, không thường trú: NDC 8 B mỗi đỉnh, chỉ số thô, bản ghi 32 B trong buffer paint,
        # chỉ số bản ghi 4 B mỗi path trong buffer `step_mode: Instance` của lớp.
        layout = 8 * v + INDEX_BYTES * i + (RECORD_BYTES + INSTANCE_BYTES) * p
        resident_once = 8 * v + INDEX_BYTES * i  # thường trú: tải một lần lúc nâng lên
        resident_frame = (RECORD_BYTES + INSTANCE_BYTES) * p  # mỗi khung: bản ghi + chỉ số bản ghi
        res[name] = (today, layout, resident_once, resident_frame, lone)
        out.append(
            f"- {name}: hôm nay {today:,} B/khung (+2 buffer path mỗi lớp); đứng riêng, không thường trú {layout:,} B/khung "
            f"({layout / today:.3f}×, +3 buffer path mỗi lớp); thường trú: {resident_once:,} B một lần, rồi "
            f"{resident_frame:,} B/khung ({resident_frame / today:.5f}×, +1 buffer path mỗi lớp)")
    k = 600  # 10 s ở 60 Hz
    for name, (today, layout, once, frame, lone) in res.items():
        if lone:
            out.append(f"- {name}, {k} khung tĩnh: hôm nay {today * k:,} B; thường trú {once + frame * k:,} B; cuộn "
                       f"(offset đổi mỗi khung, không nâng lên): {layout * k:,} B")
    held_23 = res["H2"][2] + res["H3"][2]
    held = sum(r[2] for r in res.values())
    out.append(f"- byte GPU thường trú, H2 và H3 cùng lúc: {held_23:,} B ({held_23 / 2**20:.2f} MiB); "
               f"thêm H4: {held:,} B ({held / 2**20:.2f} MiB)")
    return res, held_23, held


def part_a3(out):
    out.append("## A.3 Phủ thừa M1 của nét Round/Round: h·τ/(R − τ) (h = nửa bề rộng px, τ = 0,05 px, R = bán kính cong px)")
    tau = 0.05
    worst = 0.0
    table = []
    for w_dp in (1.0, 1.5, 2.0, 3.0, 4.0):
        for scale in (1.0, 1.25, 1.5, 2.0):
            h = w_dp * scale / 2
            for r in (0.5, 1.0, 2.0, 4.0):
                over = h * tau / (r - tau) if r > tau else float("inf")
                table.append((w_dp, scale, r, over))
                worst = max(worst, over)
    for r in (0.5, 1.0, 2.0, 4.0):
        m = max(o for (_, _, rr, o) in table if rr == r)
        out.append(f"- R = {r} px: phủ thừa lớn nhất (w ≤ 4 dp, scale ≤ 2) = {m:.4f} px")
    out.append(f"- cận không phụ thuộc R (θ → 90°): 0,414·h, ở w = 4 dp, scale 2: {0.41421356 * 4.0:.3f} px")
    return table, worst


# --- tập nét UI của H-4 (3.4, D7) ------------------------------------------------------------------------------------
UI_FIXTURES = ["UI-C4", "UI-C8", "UI-C16", "UI-R2", "UI-R4", "UI-R8", "UI-K90", "UI-K60", "UI-V30", "UI-G200", "UI-S"]
UI_WIDTHS_DP = (1.0, 1.5, 2.0, 3.0, 4.0)
UI_SCALES = (1.0, 1.25, 1.5, 2.0)
UI_S_CUBICS = (((8, 20), (8, 8), (12, 8), (12, 20)), ((12, 20), (12, 32), (16, 32), (16, 20)))


def cubic_radius(c, t):
    """Bán kính cong của cubic `c` tại `t` (dp): |B'|³ / |B' × B''|."""
    (x0, y0), (x1, y1), (x2, y2), (x3, y3) = c
    u = 1 - t
    dx = 3 * (u * u * (x1 - x0) + 2 * u * t * (x2 - x1) + t * t * (x3 - x2))
    dy = 3 * (u * u * (y1 - y0) + 2 * u * t * (y2 - y1) + t * t * (y3 - y2))
    ddx = 6 * (u * (x2 - 2 * x1 + x0) + t * (x3 - 2 * x2 + x1))
    ddy = 6 * (u * (y2 - 2 * y1 + y0) + t * (y3 - 2 * y2 + y1))
    cross = abs(dx * ddy - dy * ddx)
    return math.inf if cross == 0 else (dx * dx + dy * dy) ** 1.5 / cross


def part_a4(out):
    out.append("## A.4 Tập nét UI của H-4 (3.4, D7)")
    per_style = len(UI_FIXTURES) * len(UI_WIDTHS_DP) * len(UI_SCALES)
    out.append(f"- {len(UI_FIXTURES)} cấu hình × {len(UI_WIDTHS_DP)} bề rộng × {len(UI_SCALES)} scale = {per_style} lưới "
               f"Round/Round; cộng {per_style} lưới Miter/Butt đối chứng: {2 * per_style}")
    # Bán kính cong nhỏ nhất của `UI-S`: quét t trên lưới 1/10.000 của mỗi cubic; giá trị tại t = 0,5 là 3·g²/(8·h) với
    # g = 4, h = 12 (dp), đúng 0,5.
    radii = [min(cubic_radius(c, k / 10_000) for k in range(10_001)) for c in UI_S_CUBICS]
    at_half = [cubic_radius(c, 0.5) for c in UI_S_CUBICS]
    out.append(f"- UI-S: bán kính cong nhỏ nhất (quét) = {min(radii):.6f} dp; tại t = 0,5: {at_half} dp")
    return per_style, min(radii), at_half


def main():
    check = "--check" in sys.argv[1:]
    out = []
    rows, best, floor = part_a1(out)
    res, held_23, held = part_a2(out)
    table, worst = part_a3(out)
    per_style, s_min, s_half = part_a4(out)
    print("\n".join(out))
    if check:
        ok = True
        # Bản sao của A dọc phải khớp ĐÚNG bộ đếm tất định của probe b9 (không dung sai; nếu `sin` của Python lệch `f32::sin`
        # ở một đỉnh thì phép kiểm này đỏ và bản sao phải sửa, không nới).
        for lines, a_y, a_ref, a_x, rest, u_y, u_x in rows:
            ok &= a_y == a_ref
            ok &= a_x < a_y
        ok &= [(r[0], r[3], r[4]) for r in rows] == [(1_000, 999, 6_009), (10_000, 9_999, 60_009)]
        ok &= [r[6] for r in rows] == [733_282, 7_240_282]
        ok &= rows[-1][6] <= U_PATH < rows[-1][5]
        ok &= best is not None and best >= 20_000  # ước lượng: chỉ kiểm chiều, không kiểm số
        ok &= floor > U_PATH
        ok &= all(r[3] < r[0] for r in res.values() if r[4])  # đứng riêng, thường trú: ít byte mỗi khung hơn hôm nay
        ok &= all(r[1] == r[0] for r in res.values() if not r[4])  # lượt nhiều path: đúng như hôm nay
        ok &= (held_23, held) == (592_896, 718_496)
        ok &= {k: (r[1], r[2], r[3]) for k, r in res.items()} == {
            "H1": (154_400, 0, 154_400),
            "H2": (166_076, 166_040, 36),
            "H3": (426_892, 426_856, 36),
            "H4": (129_200, 125_600, 3_600),
        }
        ok &= len(UI_FIXTURES) == len(set(UI_FIXTURES)) == 11 and per_style == 220
        ok &= s_half == [0.5, 0.5] and s_min == 0.5
        print("MODEL_CHECK=" + ("OK" if ok else "FAIL"))
        sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
