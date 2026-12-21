"""Mô hình tính của kế hoạch WP-PATH-PERF2 (`changes/WP-PATH-PERF2.md`, phụ lục A). Chỉ số học, không đo giờ, không
cargo. Đọc đúng một tệp ngoài chính nó: kế hoạch, và chỉ khi `--check`.

Chạy từ gốc repo: python -X utf8 changes/WP-PATH-PERF2/model.py
Kiểm lại (in `MODEL_CHECK=OK` khi mọi khẳng định đúng): python -X utf8 changes/WP-PATH-PERF2/model.py --check
(`-X utf8`: đầu ra có chữ Việt; trên Windows, bảng mã mặc định `cp1252` làm `print` lỗi `UnicodeEncodeError`.)

Một nguồn số. Mọi số mô hình sinh ra nằm trong một bảng `registered()` (khoá → giá trị); bảng `EXPECTED` là số đã đăng
ký trong kế hoạch. `--check` kiểm, không dung sai:
  1. tập khoá của `registered()` bằng tập khoá của `EXPECTED`, và từng giá trị bằng đúng (số thực của A.3 làm tròn 4 chữ
     số, đúng như đầu ra in); gồm cả A.3, tổng 600 khung và dòng ước lượng 15.000–25.000 đoạn của A.1 (ước lượng là về
     nghĩa: phần đếm cặp lấy tỉ lệ theo đoạn; còn phép tính là tất định nên số được kiểm đúng bằng);
  2. các khẳng định quan hệ (A dọc bản sao = bộ đếm probe b9, A ngang < A dọc, lượt nhiều path giữ byte `main`, ...);
  3. khối `text` đầu tiên sau tiêu đề "## Phụ lục A" của kế hoạch bằng từng dòng đầu ra của lần chạy này (kể cả dòng
     `MODEL_CHECK=OK` cuối);
  4. mỗi số trong `BODY_CITED` (số kế hoạch trích ở thân bài, ngoài phụ lục) xuất hiện trong thân bài đúng cách viết
     tiếng Việt (dấu chấm ngăn nghìn, dấu phẩy thập phân), và không chuỗi nào trong `STALE` (số sai đã sửa) còn trong kế
     hoạch. Phép 4 chỉ bắt số thiếu hay số cũ, không chứng minh mỗi lần trích đặt đúng chỗ.

Phần:
  A.1  Hoạt động quét `A` của vùng tô biểu đồ theo hướng quét dọc (lyon mặc định) và ngang
       (`FillOptions::sweep_orientation = Horizontal`), và công mô hình `u` suy ra.
  A.2  Byte tải lên và số buffer tạo mỗi khung của các cách ghi lưới (hôm nay, bố cục mới, lưới thường trú), và tổng
       600 khung tính theo từng khung (khung 1 không thường trú, khung 2 nâng lên, từ khung 3 thường trú).
  A.3  Phủ thừa M1 của nét `Round/Round` (lyon) theo bán kính cong nhỏ nhất, cho nét UI 1–4 dp.
  A.4  Tập nét UI của H-4: số cấu hình, số lưới, bán kính cong nhỏ nhất của `UI-S`.
  A.5  Số của thiết kế kho (3.1 mục 2): cỡ `ResidentKey`, trần byte lịch sử, số của test trần ứng viên.

Số "tất định đã ghi" dùng làm đầu vào (V, I, A, u đầy đủ của vài ca) là bộ đếm tất định của probe b9 (PR #171), không
phải số thời gian; chúng chỉ dùng để đối chiếu bản sao của mô hình, không làm cơ sở nghiệm thu. Số byte của A.2 là số học
trên V, I, P: không phải benchmark GPU hay CPU (quyết định chủ dự án 2026-12-21).
"""

import math
import pathlib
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


def part_a1(out, reg):
    out.append("## A.1 Hoạt động quét A của vùng tô biểu đồ (dọc so ngang) và công u")
    for lines, ref in ((1_000, B9_CHART_FILL_1K), (10_000, B9_CHART_FILL_10K)):
        pts = chart_fill_points(lines)
        a_y, a_x = sweep_activity(pts, 1), sweep_activity(pts, 0)
        # Phần còn lại của u (đếm cặp: TEST·tests + FAR_PAIR·far + far²/16) suy từ u đầy đủ đã ghi; không phụ thuộc hướng
        # quét (đếm cặp dùng hộp bao, `overlapping_pairs`).
        rest = ref["u_full"] - fill_u(ref["segments"], ref["steps"], ref["A"], 0, 0)
        u_x = fill_u(ref["segments"], ref["steps"], a_x, 0, 0) + rest
        # Quy tắc 3.3: chỉ quét ngang khi u dọc > U_PATH, và lần đếm A thứ hai cũng tiêu ACTIVITY_COUNT·steps.
        u_x2 = u_x + ACTIVITY_COUNT * ref["steps"]
        reg.update({f"a1.{lines}.a_y": a_y, f"a1.{lines}.a_y_probe": ref["A"], f"a1.{lines}.a_x": a_x,
                    f"a1.{lines}.rest": rest, f"a1.{lines}.u_y": ref["u_full"], f"a1.{lines}.u_x1": u_x,
                    f"a1.{lines}.u_x2": u_x2})
        out.append(
            f"- biểu đồ {lines} đoạn: A dọc (bản sao) = {a_y:,}, A dọc (probe b9) = {ref['A']:,}; "
            f"A ngang = {a_x:,}; phần đếm cặp suy ra = {rest:,}; u dọc = {ref['u_full']:,}; u ngang (một lần đếm) = "
            f"{u_x:,}; u ngang gồm lần đếm A thứ hai = {u_x2:,}; ≤ U_PATH: {u_x2 <= U_PATH}")
    # Cỡ lớn nhất của biểu đồ còn trong U_PATH khi quét ngang, gồm lần đếm A thứ hai (phần đếm cặp lấy theo tỉ lệ đoạn
    # của ca 10k: ước lượng về nghĩa; phép tính tất định).
    rest_per_seg = reg["a1.10000.rest"] / B9_CHART_FILL_10K["segments"]
    best = None
    for lines in (15_000, 20_000, 21_000, 22_000, 23_000, 25_000):
        pts = chart_fill_points(lines)
        a_x = sweep_activity(pts, 0)
        seg, steps = lines + 4, lines + 3
        u_x = fill_u(seg, steps, a_x, 0, 0) + int(rest_per_seg * seg) + ACTIVITY_COUNT * steps
        reg[f"a1.est.{lines}.a_x"] = a_x
        reg[f"a1.est.{lines}.u_x2"] = u_x
        out.append(f"- biểu đồ {lines} đoạn, quét ngang (gồm đếm hai lần): A = {a_x:,}, u ước = {u_x:,} "
                   f"(≤ U_PATH: {u_x <= U_PATH})")
        if u_x <= U_PATH:
            best = lines
    reg["a1.est.best"] = best
    out.append(f"- cỡ biểu đồ lớn nhất trong lưới thử còn ≤ U_PATH khi quét ngang: {best} đoạn")
    # Bézier 1.000 cubic tô (`bez-fill-1k-s1`): riêng phần theo bước đã vượt U_PATH, A = 0 cũng không cứu.
    b = B9_BEZ_FILL_1K_S1
    floor = fill_u(b["segments"], b["steps"], 0, 0, 0)
    reg["a1.bez1k.steps"] = b["steps"]
    reg["a1.bez1k.floor"] = floor
    out.append(f"- tô Bézier 1.000 cubic s1: công khi A = 0 là {floor:,} > U_PATH = {U_PATH:,}: {floor > U_PATH} "
               f"(steps = {b['steps']:,}; hướng quét không cứu được ca này)")


def upload_series(p, v, i, lone, frames, mode):
    """Byte tải lên của từng khung 1..`frames` cho một cảnh trúng cache CPU, theo đúng thiết kế 3.1.

    `mode`: `today` (mã `main`); `static` (path tĩnh, kho rỗng lúc đầu: khung 1 không thường trú, khung 2 nâng lên: tải
    lưới vào buffer thường trú cộng bản ghi, từ khung 3 chỉ bản ghi); `warm` (kho đã thường trú từ trước khung 1);
    `scroll` (dịch đổi mỗi khung: không bao giờ nâng lên). Lượt nhiều path (`lone` sai) mã hoá như `main` ở mọi chế độ."""
    today = VERTEX_BYTES * v + INDEX_BYTES * i + RECORD_BYTES * p
    if mode == "today" or not lone:
        return [today] * frames
    mesh = 8 * v + INDEX_BYTES * i  # NDC 8 B mỗi đỉnh + chỉ số thô
    record = (RECORD_BYTES + INSTANCE_BYTES) * p  # bản ghi 32 B + chỉ số bản ghi 4 B mỗi path
    if mode == "scroll":
        return [mesh + record] * frames
    if mode == "warm":
        return [record] * frames
    assert mode == "static"
    return [mesh + record if f == 1 else (mesh + record if f == 2 else record) for f in range(1, frames + 1)]


def part_a2(out, reg):
    out.append("## A.2 Byte tải lên và buffer tạo mỗi khung trúng cache (P path, V đỉnh, I chỉ số)")
    for name, (p, v, i, lone) in B9_HIT_SCENES.items():
        today = VERTEX_BYTES * v + INDEX_BYTES * i + RECORD_BYTES * p
        reg[f"a2.{name}.today"] = today
        if not lone:
            # Lượt nhiều path (Q-F6: một lời gọi mỗi lượt): mã hoá như `main`, không thường trú.
            reg[f"a2.{name}.layout"] = today
            out.append(f"- {name}: hôm nay {today:,} B/khung (+2 buffer path mỗi lớp); lượt nhiều path: như main, "
                       f"{today:,} B/khung (1.000×), không thường trú")
            continue
        # Path đứng riêng, bố cục mới, không thường trú: NDC 8 B mỗi đỉnh, chỉ số thô, bản ghi 32 B trong buffer paint,
        # chỉ số bản ghi 4 B mỗi path trong buffer `step_mode: Instance` của lớp.
        layout = 8 * v + INDEX_BYTES * i + (RECORD_BYTES + INSTANCE_BYTES) * p
        once = 8 * v + INDEX_BYTES * i  # thường trú: tải một lần lúc nâng lên (khung 2)
        frame = (RECORD_BYTES + INSTANCE_BYTES) * p  # mỗi khung: bản ghi + chỉ số bản ghi
        reg.update({f"a2.{name}.layout": layout, f"a2.{name}.once": once, f"a2.{name}.frame": frame,
                    f"a2.{name}.ratio": round(layout / today, 3)})
        out.append(
            f"- {name}: hôm nay {today:,} B/khung (+2 buffer path mỗi lớp); đứng riêng, không thường trú {layout:,} B/khung "
            f"({layout / today:.3f}×, +3 buffer path mỗi lớp); thường trú: {once:,} B một lần, rồi "
            f"{frame:,} B/khung ({frame / today:.5f}×, +1 buffer path mỗi lớp)")
    k = 600  # 10 s ở 60 Hz
    for name, (p, v, i, lone) in B9_HIT_SCENES.items():
        if not lone:
            continue
        tot = {m: sum(upload_series(p, v, i, lone, k, m)) for m in ("today", "static", "warm", "scroll")}
        for m, val in tot.items():
            reg[f"a2.{name}.600.{m}"] = val
        out.append(f"- {name}, {k} khung tĩnh: hôm nay {tot['today']:,} B; thường trú từ kho rỗng (khung 1 không thường "
                   f"trú, khung 2 nâng lên, từ khung 3 thường trú) {tot['static']:,} B; từ kho đã thường trú "
                   f"{tot['warm']:,} B; cuộn (offset đổi mỗi khung, không nâng lên): {tot['scroll']:,} B")
    held_23 = reg["a2.H2.once"] + reg["a2.H3.once"]
    held = held_23 + reg["a2.H4.once"]
    reg["a2.held.H2H3"] = held_23
    reg["a2.held.H2H3H4"] = held
    out.append(f"- byte GPU thường trú, H2 và H3 cùng lúc: {held_23:,} B ({held_23 / 2**20:.2f} MiB); "
               f"thêm H4: {held:,} B ({held / 2**20:.2f} MiB)")
    out.append("- số học trên V, I, P; không phải benchmark GPU hay CPU (thời gian đo ở f7, mục 7.2)")


def part_a3(out, reg):
    out.append("## A.3 Phủ thừa M1 của nét Round/Round: h·τ/(R − τ) (h = nửa bề rộng px, τ = 0,05 px, R = bán kính cong px)")
    tau = 0.05
    table = []
    for w_dp in (1.0, 1.5, 2.0, 3.0, 4.0):
        for scale in (1.0, 1.25, 1.5, 2.0):
            h = w_dp * scale / 2
            for r in (0.5, 1.0, 2.0, 4.0):
                table.append((r, h * tau / (r - tau)))
    for r in (0.5, 1.0, 2.0, 4.0):
        m = round(max(o for (rr, o) in table if rr == r), 4)
        reg[f"a3.R{r}"] = m
        out.append(f"- R = {r} px: phủ thừa lớn nhất (w ≤ 4 dp, scale ≤ 2) = {m:.4f} px")
    bound = round(0.41421356 * 4.0, 3)
    reg["a3.bound"] = bound
    out.append(f"- cận không phụ thuộc R (θ → 90°): 0,414·h, ở w = 4 dp, scale 2: {bound:.3f} px")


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


def part_a4(out, reg):
    out.append("## A.4 Tập nét UI của H-4 (3.4, D7)")
    per_style = len(UI_FIXTURES) * len(UI_WIDTHS_DP) * len(UI_SCALES)
    reg["a4.fixtures"] = len(set(UI_FIXTURES))
    reg["a4.round"] = per_style
    reg["a4.total"] = 2 * per_style
    out.append(f"- {len(UI_FIXTURES)} cấu hình × {len(UI_WIDTHS_DP)} bề rộng × {len(UI_SCALES)} scale = {per_style} lưới "
               f"Round/Round; cộng {per_style} lưới Miter/Butt đối chứng: {2 * per_style}")
    # Bán kính cong nhỏ nhất của `UI-S`: quét t trên lưới 1/10.000 của mỗi cubic; giá trị tại t = 0,5 là 3·g²/(8·h) với
    # g = 4, h = 12 (dp), đúng 0,5.
    radii = [min(cubic_radius(c, k / 10_000) for k in range(10_001)) for c in UI_S_CUBICS]
    at_half = [cubic_radius(c, 0.5) for c in UI_S_CUBICS]
    reg["a4.s_min"] = min(radii)
    reg["a4.s_half"] = tuple(at_half)
    out.append(f"- UI-S: bán kính cong nhỏ nhất (quét) = {min(radii):.6f} dp; tại t = 0,5: {at_half} dp")


# --- số của thiết kế kho (3.1 mục 2) ---------------------------------------------------------------------------------
PATH_KEY_BYTES = 40  # `PathKey`, `gpu/path.rs:79-84` (ước với đệm; kiểm bằng `size_of` ở f4)
OFFSET_BITS_BYTES = 2 * 8  # `[u64; 2]`
FRAME_COORDS_BYTES = 2 * 4 + 2 * 4  # `size: (u32, u32)`, `origin: (i32, i32)`
MAX_PROMOTION_CANDIDATES = 4_096
PATH_GPU_BYTES = 8 * 2**20


def part_a5(out, reg):
    out.append("## A.5 Số của thiết kế kho (3.1 mục 2)")
    key = PATH_KEY_BYTES + OFFSET_BITS_BYTES + FRAME_COORDS_BYTES
    history = 2 * MAX_PROMOTION_CANDIDATES * key
    reg["a5.key"] = key
    reg["a5.history"] = history
    out.append(f"- ResidentKey: {PATH_KEY_BYTES} + {OFFSET_BITS_BYTES} + {FRAME_COORDS_BYTES} = {key} B; lịch sử hai thế hệ "
               f"≤ 2 × {MAX_PROMOTION_CANDIDATES:,} × {key} = {history:,} B ({history / 2**20:.2f} MiB), chưa gồm bảng băm")
    # Test `the_candidate_cap_defers_the_rest`: 5.000 tam giác tĩnh đứng riêng.
    n = 5_000
    mesh = 8 * 3 + INDEX_BYTES * 3
    total = n * mesh
    first = min(n, MAX_PROMOTION_CANDIDATES)
    reg.update({"a5.tri_mesh": mesh, "a5.tri_total": total, "a5.tri_first": first, "a5.tri_rest": n - first})
    out.append(f"- trần ứng viên: {n:,} tam giác, lưới {mesh} B mỗi tam giác, tổng {total:,} B < trần "
               f"{PATH_GPU_BYTES:,} B: {total < PATH_GPU_BYTES}; khung 2 nâng {first:,}, khung 3 nâng {n - first:,}")


def registered():
    """Chạy bốn phần; trả (dòng đầu ra, bảng số khoá → giá trị). Mọi số in ra đều lấy từ bảng này."""
    out, reg = [], {}
    part_a1(out, reg)
    part_a2(out, reg)
    part_a3(out, reg)
    part_a4(out, reg)
    part_a5(out, reg)
    return out, reg


# --- số đã đăng ký trong kế hoạch (một bảng; đổi số = sửa bảng này và kế hoạch cùng lúc, rồi `--check`) -------------
EXPECTED = {
    "a1.1000.a_y": 121_454, "a1.1000.a_y_probe": 121_454, "a1.1000.a_x": 999, "a1.1000.rest": 6_009,
    "a1.1000.u_y": 1_405_957, "a1.1000.u_x1": 562_772, "a1.1000.u_x2": 733_282,
    "a1.10000.a_y": 12_458_507, "a1.10000.a_y_probe": 12_458_507, "a1.10000.a_x": 9_999, "a1.10000.rest": 60_009,
    "a1.10000.u_y": 92_679_328, "a1.10000.u_x1": 5_539_772, "a1.10000.u_x2": 7_240_282,
    "a1.est.15000.a_x": 14_999, "a1.est.15000.u_x2": 10_855_274,
    "a1.est.20000.a_x": 19_999, "a1.est.20000.u_x2": 14_470_267,
    "a1.est.21000.a_x": 20_999, "a1.est.21000.u_x2": 15_193_265,
    "a1.est.22000.a_x": 21_999, "a1.est.22000.u_x2": 15_916_264,
    "a1.est.23000.a_x": 22_999, "a1.est.23000.u_x2": 16_639_262,
    "a1.est.25000.a_x": 24_999, "a1.est.25000.u_x2": 18_085_259,
    "a1.est.best": 22_000, "a1.bez1k.steps": 51_053, "a1.bez1k.floor": 20_069_270,
    "a2.H1.today": 154_400, "a2.H1.layout": 154_400,
    "a2.H2.today": 206_072, "a2.H2.layout": 166_076, "a2.H2.once": 166_040, "a2.H2.frame": 36,
    "a2.H3.today": 517_904, "a2.H3.layout": 426_892, "a2.H3.once": 426_856, "a2.H3.frame": 36,
    "a2.H4.today": 154_400, "a2.H4.layout": 129_200, "a2.H4.once": 125_600, "a2.H4.frame": 3_600,
    "a2.H2.600.today": 123_643_200, "a2.H2.600.static": 353_680, "a2.H2.600.warm": 21_600,
    "a2.H2.600.scroll": 99_645_600,
    "a2.H3.600.today": 310_742_400, "a2.H3.600.static": 875_312, "a2.H3.600.warm": 21_600,
    "a2.H3.600.scroll": 256_135_200,
    "a2.H4.600.today": 92_640_000, "a2.H4.600.static": 2_411_200, "a2.H4.600.warm": 2_160_000,
    "a2.H4.600.scroll": 77_520_000,
    "a2.held.H2H3": 592_896, "a2.held.H2H3H4": 718_496,
    "a3.R0.5": 0.4444, "a3.R1.0": 0.2105, "a3.R2.0": 0.1026, "a3.R4.0": 0.0506, "a3.bound": 1.657,
    "a2.H2.ratio": 0.806, "a2.H3.ratio": 0.824, "a2.H4.ratio": 0.837,
    "a5.key": 72, "a5.history": 589_824, "a5.tri_mesh": 36, "a5.tri_total": 180_000, "a5.tri_first": 4_096,
    "a5.tri_rest": 904,
    "a4.fixtures": 11, "a4.round": 220, "a4.total": 440, "a4.s_min": 0.5, "a4.s_half": (0.5, 0.5),
}

def vi_int(n):
    return f"{n:,}".replace(",", ".")


def vi_dec(x, digits):
    return f"{x:.{digits}f}".replace(".", ",")


def vi_mega(n):
    return vi_dec(n / 1e6, 2) + " triệu"


# Số kế hoạch trích ở thân bài (ngoài phụ lục A): khoá → cách viết. Cách viết suy từ giá trị bằng `vi_int`/`vi_dec`/
# `vi_mega`, không gõ tay, nên số trong thân bài phải theo bảng.
BODY_CITED = {
    "a1.10000.a_y": vi_int, "a1.10000.a_x": vi_int, "a1.10000.rest": vi_int, "a1.10000.u_x1": vi_int,
    "a1.10000.u_x2": vi_int, "a1.1000.a_y": vi_int, "a1.est.22000.u_x2": vi_mega, "a1.est.23000.u_x2": vi_mega,
    "a1.est.best": vi_int, "a1.bez1k.steps": vi_int, "a1.bez1k.floor": vi_mega,
    "a2.H1.today": vi_int, "a2.H2.today": vi_int, "a2.H3.today": vi_int,
    "a2.H2.layout": vi_int, "a2.H3.layout": vi_int, "a2.H4.layout": vi_int,
    "a2.H2.once": vi_int, "a2.H3.once": vi_int, "a2.H4.once": vi_int, "a2.H4.frame": vi_int,
    "a2.H3.600.today": vi_int, "a2.H3.600.static": vi_int, "a2.H3.600.warm": vi_int,
    "a2.held.H2H3": vi_int, "a2.held.H2H3H4": vi_int,
    "a3.R0.5": lambda x: vi_dec(x, 4), "a3.R1.0": lambda x: vi_dec(x, 4), "a3.R2.0": lambda x: vi_dec(x, 4),
    "a3.R4.0": lambda x: vi_dec(x, 4), "a3.bound": lambda x: vi_dec(x, 3),
    "a4.round": vi_int, "a4.total": vi_int,
    "a2.H2.ratio": lambda x: vi_dec(x, 3), "a2.H3.ratio": lambda x: vi_dec(x, 3), "a2.H4.ratio": lambda x: vi_dec(x, 3),
    "a5.history": vi_int, "a5.tri_first": vi_int,
}

# Số sai đã sửa, không được còn ở bất cứ đâu trong kế hoạch: tổng 600 khung thường trú cũ tính `một lần + mỗi khung · k`
# (bỏ khung 1 không thường trú; review Codex r2b).
STALE = ("448.456", "187.640", "2.285.600")

PLAN = pathlib.Path(__file__).resolve().parent.parent / "WP-PATH-PERF2.md"


def check_plan(lines):
    """Phép 3 và 4 của docstring; trả danh sách lỗi (rỗng = đạt)."""
    errs = []
    text = PLAN.read_text(encoding="utf-8")
    start = text.index("## Phụ lục A")
    block_start = text.index("```text\n", start) + len("```text\n")
    block_end = text.index("```", block_start)
    block = text[block_start:block_end].rstrip("\n").split("\n")
    if block != lines:
        diff = [(n, a, b) for n, (a, b) in enumerate(zip(block, lines)) if a != b][:3]
        errs.append(f"khối đầu ra của phụ lục A khác đầu ra mô hình ({len(block)} so {len(lines)} dòng; {diff})")
    body = text[:start]
    for key, fmt in BODY_CITED.items():
        if fmt(EXPECTED[key]) not in body:
            errs.append(f"thân bài thiếu {key} = {fmt(EXPECTED[key])}")
    for stale in STALE:
        if stale in text:
            errs.append(f"kế hoạch còn số cũ {stale}")
    return errs


def main():
    check = "--check" in sys.argv[1:]
    out, reg = registered()
    if not check:
        print("\n".join(out))
        return
    errs = []
    if set(reg) != set(EXPECTED):
        errs.append(f"khoá khác: thiếu {sorted(set(EXPECTED) - set(reg))}, thừa {sorted(set(reg) - set(EXPECTED))}")
    errs += [f"{k}: tính {reg[k]!r}, đăng ký {EXPECTED[k]!r}" for k in EXPECTED if k in reg and reg[k] != EXPECTED[k]]
    # Khẳng định quan hệ (không chỉ là số).
    for n in (1_000, 10_000):
        if not reg[f"a1.{n}.a_y"] == reg[f"a1.{n}.a_y_probe"]:
            errs.append(f"A dọc bản sao khác probe b9 ở {n} đoạn")
        if not reg[f"a1.{n}.a_x"] < reg[f"a1.{n}.a_y"]:
            errs.append(f"A ngang không nhỏ hơn A dọc ở {n} đoạn")
    if not reg["a1.10000.u_x2"] <= U_PATH < reg["a1.10000.u_y"]:
        errs.append("biểu đồ 10.000 đoạn: không phải 'dọc vượt, ngang (gồm đếm hai lần) vừa'")
    if not reg["a1.bez1k.floor"] > U_PATH:
        errs.append("Bézier 1.000 cubic s1 không vượt U_PATH khi A = 0")
    for name, (_, _, _, lone) in B9_HIT_SCENES.items():
        if not lone and reg[f"a2.{name}.layout"] != reg[f"a2.{name}.today"]:
            errs.append(f"{name}: lượt nhiều path phải giữ byte của main")
        if lone and not reg[f"a2.{name}.frame"] < reg[f"a2.{name}.layout"] < reg[f"a2.{name}.today"]:
            errs.append(f"{name}: thứ tự byte thường trú < không thường trú < hôm nay sai")
        if lone and reg[f"a2.{name}.600.static"] != (reg[f"a2.{name}.layout"] + reg[f"a2.{name}.once"]
                                                     + 599 * reg[f"a2.{name}.frame"]):
            errs.append(f"{name}: tổng 600 khung từ kho rỗng không bằng khung 1 + khung 2 + 598 khung thường trú")
    if not reg["a5.tri_total"] < PATH_GPU_BYTES:
        errs.append("test trần ứng viên: tổng lưới không dưới trần kho")
    if not (reg["a4.s_half"] == (0.5, 0.5) and reg["a4.s_min"] == 0.5):
        errs.append("bán kính cong nhỏ nhất của UI-S khác 0,5 dp")
    status = "MODEL_CHECK=" + ("OK" if not errs else "FAIL")
    errs += check_plan(out + [status]) if not errs else []
    status = "MODEL_CHECK=" + ("OK" if not errs else "FAIL")
    print("\n".join(out))
    for e in errs:
        print("LỖI: " + e)
    print(status)
    sys.exit(0 if not errs else 1)


if __name__ == "__main__":
    main()
