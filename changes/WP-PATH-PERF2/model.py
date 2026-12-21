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
  A.6  Mô hình tham chiếu ngẫu nhiên của kho và sổ (hạt giống cố định, SplitMix64 tự viết): chuỗi thao tác ngẫu nhiên
       (nâng lên, thu hồi, nhận chỗ, submit, GPU tiến, lần thử bị bỏ, lỗi scope, áp lực, đổi cỡ, ngân sách, mất
       device); SAU MỖI thao tác kiểm: sổ = byte buffer kho đang giữ + byte chờ trả, GPU giữ thật ≤ sổ ≤ trần kho, cấp
       phát không vượt ngân sách. Kèm một đột biến có chủ đích (thu hồi trả byte mà không drop buffer, cơ chế
       `evicted_in_attempt` của bản r3) mà `--check` đòi mô hình bắt ở mọi hạt giống, và ví dụ của review r3.
  A.7  Path đứng riêng theo lượt thực tế (`BatchPlan::push`): ca cull, lưới rỗng, chữ rỗng, nhóm clip rỗng, lỗi tất
       định xen giữa, và list ngẫu nhiên; so số lượt với `main` và với quy tắc hàng xóm của bản r3; phép nhận chỗ
       "đứng riêng tạm, chuyển khi gộp" so với `main` dưới ngân sách ngẫu nhiên.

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
    """Công mô hình đầy đủ của một lần tô (`fill_front_units` + kiểm trước + `fill_lyon_units`):
    `BASE + SEGMENT_FILL·segments + TEST·tests + (ACTIVITY_COUNT + STEP_FILL)·steps + ACTIVITY·activity + FAR_PAIR·far +
    ⌊far²/16⌋`. Phần theo bước là `390·steps`; khi `activity = tests = far = 0` còn `BASE + 150·segments + 390·steps`."""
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
    steps_only = (ACTIVITY_COUNT + STEP_FILL) * b["steps"]
    reg["a1.bez1k.steps"] = b["steps"]
    reg["a1.bez1k.segments"] = b["segments"]
    reg["a1.bez1k.steps_only"] = steps_only
    reg["a1.bez1k.floor"] = floor
    out.append(f"- tô Bézier 1.000 cubic s1: công khi A = 0 (BASE + 150·segments + 390·steps, segments = "
               f"{b['segments']:,}, steps = {b['steps']:,}; riêng 390·steps = {steps_only:,}) là {floor:,} > U_PATH = "
               f"{U_PATH:,}: {floor > U_PATH} (hướng quét không cứu được ca này)")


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


# --- A.6 mô hình tham chiếu ngẫu nhiên của kho + sổ (3.1 mục 2, I-F2, I-F4, I-F12) --------------------------------
MIB = 2**20
STORE_SEEDS = tuple(range(1, 33))
STORE_OPS = 2_000
LONE_RECORD = RECORD_BYTES + INSTANCE_BYTES  # chỗ khung của một path đứng riêng thường trú (36 B)


class SplitMix:
    """Bộ sinh số giả ngẫu nhiên SplitMix64 (tự viết, để số không phụ thuộc phiên bản `random` của Python)."""

    MASK = (1 << 64) - 1

    def __init__(self, seed):
        self.s = seed & self.MASK

    def next(self):
        self.s = (self.s + 0x9E37_79B9_7F4A_7C15) & self.MASK
        z = self.s
        z = ((z ^ (z >> 30)) * 0xBF58_476D_1CE4_E5B9) & self.MASK
        z = ((z ^ (z >> 27)) * 0x94D0_49BB_1331_11EB) & self.MASK
        return z ^ (z >> 31)

    def below(self, n):
        return self.next() % n


class Violation(Exception):
    """Một bất biến của kho bị vi phạm (kèm số thao tác và tên thao tác)."""


class StoreModel:
    """Kho lưới thường trú và sổ của nó theo thiết kế 3.1 mục 2 (fix3: thu hồi là quyết định thật, không hoàn tác).

    Tài nguyên thật được mô hình riêng với sổ, để một thiết kế sai làm hai bên lệch nhau:
    - `buffers`: `wgpu::Buffer` kho đang giữ (id → byte); kho không giữ buffer ở nơi nào khác (`kept` chỉ dùng cho đột
      biến);
    - `deferred`: buffer kho đã drop nhưng wgpu còn giữ vì GPU chưa xong submit `s` (wgpu tự hoãn việc giải phóng);
    - sổ: `ledger` (byte sổ `macon.path_gpu` = phần của kho trong `gpu_bytes_held`) và `waves` (byte chờ trả theo mốc).
    `gpu_done` là mốc GPU xong thật; `completed` là mốc kho đã biết (≤ `gpu_done`), tiến qua `poll`/callback hay lần chờ.

    `mutation = "refund_without_drop"`: thu hồi tự nguyện trả byte nhưng giữ buffer tới submit (rollback khi lần thử bị
    bỏ): đúng cơ chế `evicted_in_attempt` của bản r3 mà review r3 bác."""

    def __init__(self, cap, budget, mutation=None):
        self.cap, self.budget, self.other, self.mutation = cap, budget, 0, mutation
        self.entries = {}  # khoá → [byte, last_submit, last_used, buffer id, tạo ở lần thử số]
        self.buffers, self.next_buffer, self.deferred, self.kept = {}, 0, [], []
        self.waves, self.ledger = {}, 0
        self.submitted = self.completed = self.gpu_done = 0
        self.frame, self.in_attempt, self.pinned, self.window = 0, False, set(), False
        self.evicted_in_attempt = 0
        self.stats = {k: 0 for k in ("promoted", "voluntary", "forced", "pending", "waves_released", "submits",
                                     "discards", "lost_to_discard", "refused", "evict_then_promote")}

    # --- sổ và tài nguyên -----------------------------------------------------------------------------------------
    def live_bytes(self):
        return sum(self.buffers.values()) + sum(e[0] for _, e in self.kept)

    def check(self, step, op, allocated=False):
        pending = sum(self.waves.values())
        live = self.live_bytes()
        real = live + sum(b for _, b in self.deferred)
        if self.ledger != live + pending:
            raise Violation(f"thao tác {step} ({op}): sổ {self.ledger:,} ≠ byte buffer sống {live:,} + chờ trả "
                            f"{pending:,}")
        if self.ledger != sum(e[0] for e in self.entries.values()) + pending:
            raise Violation(f"thao tác {step} ({op}): sổ ≠ byte mục + chờ trả")
        if real > self.ledger:
            raise Violation(f"thao tác {step} ({op}): GPU giữ thật {real:,} > sổ {self.ledger:,}")
        if self.ledger > self.cap:
            raise Violation(f"thao tác {step} ({op}): sổ {self.ledger:,} > trần kho {self.cap:,}")
        if not self.completed <= self.gpu_done <= self.submitted:
            raise Violation(f"thao tác {step} ({op}): mốc sai thứ tự")
        if any(s <= self.completed for s in self.waves):
            raise Violation(f"thao tác {step} ({op}): đợt chờ trả đã tới mốc mà chưa trả")
        if allocated and self.other + self.ledger + self.frame > self.budget:
            raise Violation(f"thao tác {step} ({op}): cấp phát vượt ngân sách")

    def release_waves(self):
        for s in sorted(s for s in self.waves if s <= self.completed):
            self.ledger -= self.waves.pop(s)
            self.stats["waves_released"] += 1

    def learn(self):
        """`poll(Poll)` hay callback: kho biết mốc GPU đã xong thật."""
        self.completed = self.gpu_done
        self.release_waves()

    def gpu_progress(self, rng):
        self.gpu_done += rng.below(self.submitted - self.gpu_done + 1)
        self.deferred = [(s, b) for s, b in self.deferred if s > self.gpu_done]

    def wait(self):
        """Lần chờ có sẵn của offscreen (`read_back`, `reclaim_textures`): `completed ← submitted`."""
        self.gpu_done = self.submitted
        self.deferred = []
        self.learn()

    # --- thu hồi -------------------------------------------------------------------------------------------------
    def idle_releasable(self):
        """Mục rảnh (không dùng ở lần thử này) mà GPU đã xong (`last_submit ≤ completed`), theo LRU."""
        keys = [k for k, e in self.entries.items() if k not in self.pinned and e[1] <= self.completed]
        return sorted(keys, key=lambda k: (self.entries[k][2], k))

    def evict(self, key):
        """Thu hồi tự nguyện: chỉ mục rảnh trả ngay được; drop buffer và trả byte NGAY (quyết định thật)."""
        entry = self.entries.pop(key)
        assert key not in self.pinned and entry[1] <= self.completed
        self.ledger -= entry[0]
        del self.buffers[entry[3]]
        if self.mutation == "refund_without_drop":
            self.kept.append((key, entry))  # buffer vẫn sống (giữ tới submit), dù byte đã trả
        self.stats["voluntary"] += 1
        if self.in_attempt:
            self.evicted_in_attempt += 1

    def drop_forced(self, key):
        """Thả bắt buộc (áp lực, lỗi scope, mất device): drop buffer NGAY; byte trả ngay nếu GPU đã xong, không thì vào
        đợt chờ trả `last_submit` (wgpu còn giữ bộ nhớ tới khi GPU xong)."""
        entry = self.entries.pop(key)
        self.pinned.discard(key)
        del self.buffers[entry[3]]
        if entry[1] <= self.completed:
            self.ledger -= entry[0]
        else:
            self.waves[entry[1]] = self.waves.get(entry[1], 0) + entry[0]
            self.stats["pending"] += 1
            if entry[1] > self.gpu_done:
                self.deferred.append((entry[1], entry[0]))
        self.stats["forced"] += 1

    def fits(self, n):
        return self.other + self.ledger + self.frame + n <= self.budget

    # --- thao tác của lần thử ------------------------------------------------------------------------------------
    def begin(self, window):
        self.in_attempt, self.frame, self.pinned, self.window = True, 0, set(), window
        self.evicted_in_attempt = 0
        if window and (self.entries or self.waves):
            self.learn()  # `poll(Poll)` mỗi lần vẽ khi kho có mục (sống hay chờ trả), độc lập GPU timing
        if self.other + self.ledger > self.budget:  # ngân sách vừa giảm (I-F4 (c)): chỉ mục trả ngay được
            for key in self.idle_releasable():
                if self.other + self.ledger <= self.budget:
                    break
                self.evict(key)

    def promote(self, key, size):
        """Nâng lên: cần chỗ trong trần kho (thu hồi LRU mục rảnh trả ngay được nếu thiếu) và vừa ngân sách mà không
        thả gì ngoài kho (I-F4 (b)); chỗ khung của path là 36 B."""
        evicted = 0
        if self.ledger + size > self.cap:
            for k in self.idle_releasable():
                if self.ledger + size <= self.cap:
                    break
                self.evict(k)
                evicted += 1
        if self.ledger + size > self.cap or not self.fits(size + LONE_RECORD):
            self.stats["refused"] += 1
            return False
        buffer = self.next_buffer
        self.next_buffer += 1
        self.buffers[buffer] = size
        # Lệnh tải lên của `create_buffer_init` đi cùng submit KẾ, nên `last_submit` = submitted + 1 ngay từ lúc tạo.
        self.entries[key] = [size, self.submitted + 1, self.submitted + 1, buffer, self.submitted + 1]
        self.ledger += size
        self.frame += LONE_RECORD
        self.pinned.add(key)
        self.stats["promoted"] += 1
        self.stats["evict_then_promote"] += 1 if evicted else 0
        return True

    def use(self, key):
        if self.fits(LONE_RECORD):
            self.frame += LONE_RECORD
            self.pinned.add(key)

    def reserve(self, n):
        """Phép nhận chỗ của primitive: thiếu chỗ thì thang (2): thả mục rảnh trả ngay được của kho, LRU."""
        if not self.fits(n):
            for key in self.idle_releasable():
                if self.fits(n):
                    break
                self.evict(key)
        if not self.fits(n):
            return False
        self.frame += n
        return True

    def submit(self):
        self.submitted += 1
        s = self.submitted
        for key in self.pinned:
            self.entries[key][1] = s
            self.entries[key][2] = s
        if self.mutation == "refund_without_drop":
            self.kept = []  # commit của r3: drop buffer giữ trong `evicted_in_attempt` (GPU đã xong)
        self.in_attempt, self.pinned, self.frame = False, set(), 0
        self.stats["submits"] += 1

    def discard(self):
        """Lần thử bị bỏ trước submit: không hoàn tác thu hồi (mục mất là chi phí hiệu năng); mục tạo trong lần thử ở
        lại như mục thường (lệnh tải lên đi cùng submit kế)."""
        if self.mutation == "refund_without_drop":
            for key, entry in self.kept:  # rollback của r3
                self.entries[key] = entry
                self.buffers[entry[3]] = entry[0]
                self.ledger += entry[0]
            self.kept = []
        self.stats["lost_to_discard"] += self.evicted_in_attempt
        self.in_attempt, self.pinned, self.frame = False, set(), 0
        self.stats["discards"] += 1

    def scope_error(self):
        """Lỗi scope ở lần thử vừa submit: mọi mục tạo ở lần thử đó rời kho (bắt buộc)."""
        for key in [k for k, e in self.entries.items() if e[4] == self.submitted]:
            self.drop_forced(key)

    def pressure(self):
        for key in list(self.entries):
            self.drop_forced(key)

    def device_loss(self):
        self.gpu_done = self.completed = self.submitted
        self.deferred = []
        self.release_waves()
        for key in list(self.entries):
            self.drop_forced(key)


def store_size(key):
    gen, k = key
    return (1 + (3 * k + gen) % 4) * MIB


def run_store(seed, mutation=None, ops=STORE_OPS):
    """Một chuỗi thao tác ngẫu nhiên; kiểm mọi bất biến SAU MỖI thao tác. Trả (thống kê, lỗi đầu tiên hay None)."""
    rng = SplitMix(seed)
    store = StoreModel(8 * MIB, 14 * MIB, mutation)
    gen = 0
    try:
        for step in range(ops):
            if store.in_attempt:
                pick = rng.below(100)
                key = (gen, rng.below(8))
                if pick < 30:
                    op = "nâng lên"
                    allocated = key not in store.entries and store.promote(key, store_size(key))
                    if key in store.entries:
                        store.use(key)
                elif pick < 45:
                    op = "nhận chỗ"
                    allocated = store.reserve((1 + rng.below(4)) * MIB)
                elif pick < 75:
                    op, allocated = "submit", False
                    store.submit()
                    if store.window:
                        pass  # callback `on_submitted_work_done(s)` đã đăng ký; tới khi `poll` kế
                    elif rng.below(4) != 0:
                        store.wait()  # offscreen: `read_back` thành công; còn lại là `Err` vẫn submit, không chờ
                    if rng.below(20) == 0:
                        op = "submit + lỗi scope"
                        store.scope_error()
                elif pick < 90:
                    op, allocated = "lần thử bị bỏ", False
                    store.discard()
                else:
                    op, allocated = "GPU tiến", False
                    store.gpu_progress(rng)
            else:
                pick = rng.below(100)
                allocated = False
                if pick < 60:
                    op = "bắt đầu lần vẽ"
                    store.begin(window=rng.below(2) == 0)
                elif pick < 70:
                    op = "GPU tiến"
                    store.gpu_progress(rng)
                elif pick < 77:
                    op = "set_budget"
                    store.budget = (6 + 4 * rng.below(4)) * MIB
                elif pick < 84:
                    op = "tài nguyên khác"
                    store.other = rng.below(7) * MIB
                elif pick < 90:
                    op = "đổi cỡ đích"
                    gen += 1
                elif pick < 95:
                    op = "áp lực"
                    store.pressure()
                elif pick < 98:
                    op = "chờ GPU"
                    store.wait()
                else:
                    op = "mất device"
                    store.device_loss()
            store.check(step, op, allocated)
    except Violation as v:
        return store.stats, str(v)
    return store.stats, None


def codex_r3_scenario(mutation):
    """Ví dụ của review r3: kho đầy 8 MiB (hai mục 4 MiB, GPU đã xong), lần thử mới nâng một mục 4 MiB (phải thu hồi một
    mục). Trả (byte buffer GPU đang sống, sổ) ngay sau khi nâng lên, trước submit."""
    store = StoreModel(8 * MIB, 64 * MIB, mutation)
    store.begin(window=False)
    store.promote((0, 0), 4 * MIB)
    store.promote((0, 1), 4 * MIB)
    store.submit()
    store.wait()
    store.begin(window=False)
    store.promote((0, 2), 4 * MIB)
    return store.live_bytes(), store.ledger


def part_a6(out, reg):
    out.append("## A.6 Mô hình tham chiếu ngẫu nhiên của kho và sổ (3.1 mục 2; bất biến kiểm sau MỖI thao tác)")
    totals = {}
    for seed in STORE_SEEDS:
        stats, err = run_store(seed)
        if err:
            raise SystemExit(f"LỖI mô hình kho, hạt giống {seed}: {err}")
        for k, v in stats.items():
            totals[k] = totals.get(k, 0) + v
    seeds = f"{STORE_SEEDS[0]}..{STORE_SEEDS[-1]}"
    reg["a6.seeds"] = len(STORE_SEEDS)
    reg["a6.ops"] = len(STORE_SEEDS) * STORE_OPS
    for k, v in totals.items():
        reg[f"a6.{k}"] = v
    out.append(f"- hạt giống SplitMix64 {seeds} ({len(STORE_SEEDS)} chuỗi × {STORE_OPS:,} thao tác = "
               f"{len(STORE_SEEDS) * STORE_OPS:,}); trần kho 8 MiB; vi phạm: 0")
    out.append(f"- đã chạy: nâng lên {totals['promoted']:,} (có thu hồi để lấy chỗ: {totals['evict_then_promote']:,}), "
               f"thu hồi tự nguyện {totals['voluntary']:,}, thả bắt buộc {totals['forced']:,} (vào chờ trả: "
               f"{totals['pending']:,}), đợt chờ trả đã trả {totals['waves_released']:,}, submit {totals['submits']:,}, "
               f"lần thử bị bỏ {totals['discards']:,} (mục mất vì thu hồi trong lần thử bị bỏ: "
               f"{totals['lost_to_discard']:,}), không nâng được {totals['refused']:,}")
    detected, first = 0, None
    for seed in STORE_SEEDS:
        _, err = run_store(seed, "refund_without_drop")
        if err:
            detected += 1
            first = first or (seed, err)
    reg["a6.mut.detected"] = detected
    out.append(f"- đột biến 'thu hồi trả byte mà không drop buffer' (cơ chế evicted_in_attempt của r3): bắt ở "
               f"{detected}/{len(STORE_SEEDS)} hạt giống; đầu tiên: hạt giống {first[0]}, {first[1]}")
    live_mut, ledger_mut = codex_r3_scenario("refund_without_drop")
    live_ok, ledger_ok = codex_r3_scenario(None)
    reg.update({"a6.r3.live_mut": live_mut, "a6.r3.ledger_mut": ledger_mut, "a6.r3.live_ok": live_ok,
                "a6.r3.ledger_ok": ledger_ok})
    out.append(f"- ví dụ review r3 (kho 8 MiB, thu hồi một mục 4 MiB rồi nâng một mục 4 MiB trong cùng lần thử): "
               f"đột biến giữ {live_mut:,} B buffer, sổ {ledger_mut:,} B; thiết kế fix3 giữ {live_ok:,} B, sổ "
               f"{ledger_ok:,} B")


# --- A.7 phân loại path đứng riêng theo lượt thực tế (3.1 mục 0, I-F11) --------------------------------------------
# Primitive của mô hình: ("path", clip, trạng thái) với trạng thái "draw" | "culled" | "empty" (lưới rỗng) |
# "invalid" (lỗi tất định, có đếm); ("text", clip, số glyph); ("rect", clip); ("group", clip | None, [con]) với None =
# giao clip rỗng (cả nhóm bị bỏ, `gpu/draw.rs:1688-1692`). Con của nhóm mang clip của nhóm.
COST_V, COST_I = 64, 186  # một path nhỏ (H1: 64 đỉnh, 186 chỉ số)


def multi_cost(v=COST_V, i=COST_I):
    return VERTEX_BYTES * v + INDEX_BYTES * i + RECORD_BYTES


def lone_cost(v=COST_V, i=COST_I):
    return 8 * v + INDEX_BYTES * i + LONE_RECORD


def flatten(prims, clip=None):
    """Thứ tự duyệt của bộ vẽ: (loại, clip, trạng thái); nhóm rỗng bỏ cả nhóm."""
    for p in prims:
        if p[0] == "group":
            if p[1] is not None:
                yield from flatten(p[2], p[1])
        else:
            yield (p[0], clip if clip is not None else p[1], p[2] if len(p) > 2 else None)


def pushes(prims):
    """Lần `BatchPlan::push` có `count > 0` của `main` (`gpu/batch.rs:58-86`): path vẽ được, chữ có glyph, hình."""
    for kind, clip, state in flatten(prims):
        if kind == "path" and state == "draw":
            yield ("Path", clip)
        elif kind == "text" and state:
            yield ("Glyph", clip)
        elif kind == "rect":
            yield ("Rect", clip)


def plan(seq):
    """`BatchPlan::push` của `main`, thêm số path mỗi lượt. Trả danh sách [loại, clip, số path]."""
    out = []
    for kind, clip in seq:
        if out and out[-1][0] == kind and out[-1][1] == clip:
            out[-1][2] += kind == "Path"
        else:
            out.append([kind, clip, int(kind == "Path")])
    return out


def classify_new(prims):
    """fix3: đứng riêng ⇔ lượt `Path` thực tế (sau cull, primitive rỗng, nhóm rỗng, bỏ) chỉ có một path khi đóng.
    Trả (số lượt, số lượt path đứng riêng, số lời gọi vẽ path)."""
    batches = plan(pushes(prims))
    paths = [b for b in batches if b[0] == "Path"]
    return len(batches), sum(1 for b in paths if b[2] == 1), len(paths)


def classify_old(prims):
    """r3 (bị bác): đứng riêng ⇔ primitive liền trước và liền sau trong list (nhóm là một primitive ở vị trí của nó,
    tính cả primitive bị bỏ) không phải path cùng clip. `LonePath` không bao giờ gộp."""
    items = []

    def walk(ps, clip):
        for p in ps:
            if p[0] == "group":
                items.append(("group", p[1], None))
                if p[1] is not None:
                    walk(p[2], p[1])
            else:
                items.append((p[0], clip if clip is not None else p[1], p[2] if len(p) > 2 else None))

    walk(prims, None)
    seq = []
    for n, (kind, clip, state) in enumerate(items):
        if kind == "path" and state == "draw":
            near = [items[m] for m in (n - 1, n + 1) if 0 <= m < len(items)]
            lone = not any(k == "path" and c == clip for k, c, _ in near)
            seq.append(("LonePath" if lone else "Path", clip))
        elif kind == "text" and state:
            seq.append(("Glyph", clip))
        elif kind == "rect":
            seq.append(("Rect", clip))
    batches = []
    for kind, clip in seq:
        if batches and batches[-1][0] == kind and batches[-1][1] == clip and kind != "LonePath":
            batches[-1][2] += 1
        else:
            batches.append([kind, clip, 1])
    paths = [b for b in batches if b[0] in ("Path", "LonePath")]
    return len(batches), sum(1 for b in batches if b[0] == "LonePath"), len(paths)


BATCH_CASES = {  # mã ca → list; clip 1 là clip của lớp, clip 2 là một nhóm clip lồng
    "cull": [("path", 1, "draw"), ("path", 1, "culled"), ("path", 1, "draw")],
    "cull_other_clip": [("path", 1, "draw"), ("group", 2, [("path", 2, "culled")]), ("path", 1, "draw")],
    "empty_text": [("path", 1, "draw"), ("text", 1, 0), ("path", 1, "draw")],
    "empty_mesh": [("path", 1, "draw"), ("path", 1, "empty"), ("path", 1, "draw")],
    "empty_group": [("path", 1, "draw"), ("group", None, [("rect", 3)]), ("path", 1, "draw")],
    "invalid": [("path", 1, "draw"), ("path", 1, "invalid"), ("path", 1, "draw")],
    "rect_between": [("path", 1, "draw"), ("rect", 1), ("path", 1, "draw")],
    "two_paths": [("path", 1, "draw"), ("path", 1, "draw")],
}


def random_list(rng, depth=0):
    prims = []
    for _ in range(1 + rng.below(8)):
        pick = rng.below(10)
        clip = 1 + rng.below(2)
        if pick < 5:
            prims.append(("path", clip, ("draw", "draw", "culled", "empty", "invalid")[rng.below(5)]))
        elif pick < 6:
            prims.append(("text", clip, rng.below(2)))
        elif pick < 8:
            prims.append(("rect", clip))
        elif depth < 2:
            prims.append(("group", (None, 2, 3)[rng.below(3)], random_list(rng, depth + 1)))
    return prims


def admit(prims, budget, head):
    """Phép nhận chỗ tuần tự. `main`: path `12·V + 4·I + 32`. HEAD (fix3): path mở lượt mới nhận chỗ đứng riêng tạm
    `8·V + 4·I + 36`; path gộp vào lượt đang có đúng một path xin `12·V + 4·I + 32` của nó cộng phần chuyển path trước
    sang mã hoá nhiều path (`4·V − 4`), cả hai hay không gì; gộp vào lượt đã nhiều path xin `12·V + 4·I + 32`. Hình
    `RECT_COST`. Trả (kết quả từng primitive, byte đã nhận, danh sách lượt)."""
    used, seq, outcome = 0, [], []
    for kind, clip, state in flatten(prims):
        if kind == "path" and state == "draw":
            batches = plan(seq)
            last = batches[-1] if batches else None
            merging = last is not None and last[0] == "Path" and last[1] == clip
            if not head:
                need = multi_cost()
            elif merging and last[2] == 1:
                need = multi_cost() + (multi_cost() - lone_cost())
            elif merging:
                need = multi_cost()
            else:
                need = lone_cost()
            ok = used + need <= budget
            outcome.append(ok)
            if ok:
                used += need
                seq.append(("Path", clip))
        elif kind == "rect":
            ok = used + RECT_COST <= budget
            outcome.append(ok)
            if ok:
                used += RECT_COST
                seq.append(("Rect", clip))
        elif kind == "text" and state:
            seq.append(("Glyph", clip))
    return outcome, used, plan(seq)


RECT_COST = 48
BATCH_RANDOM_LISTS = 3_000


def admitted(prims):
    """Primitive có phép nhận chỗ trong `admit`, đúng thứ tự kết quả của nó (path vẽ được và hình)."""
    return [f for f in flatten(prims) if f[0] == "rect" or (f[0] == "path" and f[2] == "draw")]


def part_a7(out, reg):
    out.append("## A.7 Path đứng riêng theo lượt thực tế (3.1 mục 0, I-F11): main, fix3, r3 (bị bác)")
    for name, prims in BATCH_CASES.items():
        main_batches = len(plan(pushes(prims)))
        new, old = classify_new(prims), classify_old(prims)
        reg[f"a7.case.{name}"] = (main_batches, new, old)
        out.append(f"- {name}: lượt main {main_batches}; fix3 (lượt, đứng riêng, lời gọi path) = {new}; r3 = {old}")
    rng = SplitMix(0xBA7C)
    new_bad = old_bad = diverged = wrong_first = bytes_bad = 0
    for _ in range(BATCH_RANDOM_LISTS):
        prims = random_list(rng)
        main_batches = len(plan(pushes(prims)))
        new, old = classify_new(prims), classify_old(prims)
        new_bad += new[0] != main_batches
        old_bad += old[0] != main_batches
        budget = rng.below(6) * 1_000 + rng.below(1_000)
        m_out, _, _ = admit(prims, budget, head=False)
        h_out, h_used, h_batches = admit(prims, budget, head=True)
        diff = [n for n, (a, b) in enumerate(zip(m_out, h_out)) if a != b]
        if diff:
            diverged += 1
            wrong_first += not (h_out[diff[0]] and not m_out[diff[0]])
        else:
            # Byte HEAD đúng bằng công thức theo phân loại CUỐI: lượt một path ⇒ đứng riêng, còn lại nhiều path.
            want = sum(lone_cost() if b[2] == 1 else b[2] * multi_cost() for b in h_batches if b[0] == "Path")
            want += RECT_COST * sum(1 for (kind, _, _), ok in zip(admitted(prims), h_out) if kind == "rect" and ok)
            bytes_bad += h_used != want
    reg.update({"a7.random": BATCH_RANDOM_LISTS, "a7.new_bad": new_bad, "a7.old_bad": old_bad,
                "a7.diverged": diverged, "a7.wrong_first": wrong_first, "a7.bytes_bad": bytes_bad})
    out.append(f"- {BATCH_RANDOM_LISTS:,} list ngẫu nhiên (hạt giống 0xBA7C; cull, lưới rỗng, lỗi tất định, chữ rỗng, nhóm "
               f"clip rỗng, lồng): số lượt fix3 khác main {new_bad}; r3 khác main {old_bad}")
    out.append(f"- cùng list, ngân sách ngẫu nhiên: {diverged:,} list có primitive vẽ ở một cây mà cây kia bỏ; khác biệt "
               f"đầu tiên không phải 'HEAD vẽ, main bỏ': {wrong_first}; byte HEAD khác công thức theo lượt cuối "
               f"(list không khác biệt): {bytes_bad}")


def registered():
    """Chạy các phần; trả (dòng đầu ra, bảng số khoá → giá trị). Mọi số in ra đều lấy từ bảng này."""
    out, reg = [], {}
    part_a1(out, reg)
    part_a2(out, reg)
    part_a3(out, reg)
    part_a4(out, reg)
    part_a5(out, reg)
    part_a6(out, reg)
    part_a7(out, reg)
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
    "a1.est.best": 22_000, "a1.bez1k.steps": 51_053, "a1.bez1k.segments": 1_004, "a1.bez1k.steps_only": 19_910_670,
    "a1.bez1k.floor": 20_069_270,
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
    "a6.seeds": 32, "a6.ops": 64_000, "a6.promoted": 5_071, "a6.voluntary": 2_335, "a6.forced": 2_689,
    "a6.pending": 948, "a6.waves_released": 681, "a6.submits": 11_006, "a6.discards": 5_464,
    "a6.lost_to_discard": 752, "a6.refused": 4_310, "a6.evict_then_promote": 938, "a6.mut.detected": 32,
    "a6.r3.live_mut": 12_582_912, "a6.r3.ledger_mut": 8_388_608, "a6.r3.live_ok": 8_388_608,
    "a6.r3.ledger_ok": 8_388_608,
    "a7.case.cull": (1, (1, 0, 1), (1, 0, 1)), "a7.case.cull_other_clip": (1, (1, 0, 1), (2, 2, 2)),
    "a7.case.empty_text": (1, (1, 0, 1), (2, 2, 2)), "a7.case.empty_mesh": (1, (1, 0, 1), (1, 0, 1)),
    "a7.case.empty_group": (1, (1, 0, 1), (2, 2, 2)), "a7.case.invalid": (1, (1, 0, 1), (1, 0, 1)),
    "a7.case.rect_between": (3, (3, 2, 2), (3, 2, 2)), "a7.case.two_paths": (1, (1, 0, 1), (1, 0, 1)),
    "a7.random": 3_000, "a7.new_bad": 0, "a7.old_bad": 179, "a7.diverged": 311, "a7.wrong_first": 0,
    "a7.bytes_bad": 0,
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
    "a1.bez1k.steps_only": vi_int, "a1.bez1k.segments": vi_int,
    "a6.ops": vi_int, "a6.r3.live_mut": vi_int, "a6.r3.ledger_mut": vi_int, "a7.old_bad": vi_int,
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
    if reg["a1.bez1k.floor"] != BASE + SEGMENT_FILL * reg["a1.bez1k.segments"] + reg["a1.bez1k.steps_only"]:
        errs.append("Bézier 1.000 cubic: công khi A = 0 khác BASE + 150·segments + 390·steps")
    # A.6: mô hình bắt đột biến ở MỌI hạt giống (phép thử của chính mô hình), và ví dụ r3 tái hiện đúng.
    if reg["a6.mut.detected"] != reg["a6.seeds"]:
        errs.append("mô hình kho không bắt đột biến 'trả byte mà không drop' ở mọi hạt giống")
    if not (reg["a6.r3.live_mut"] > reg["a6.r3.ledger_mut"] and reg["a6.r3.live_ok"] == reg["a6.r3.ledger_ok"]
            <= PATH_GPU_BYTES):
        errs.append("ví dụ r3: đột biến phải giữ nhiều byte hơn sổ, thiết kế fix3 phải khớp sổ và ≤ trần")
    for k in ("voluntary", "forced", "pending", "waves_released", "lost_to_discard", "evict_then_promote"):
        if not reg[f"a6.{k}"] > 0:
            errs.append(f"mô hình kho không chạy tới nhánh {k}")
    # A.7: fix3 bằng main ở mọi ca; r3 sai ở ít nhất một ca (mô hình phân biệt được hai quy tắc).
    for name in BATCH_CASES:
        main_batches, new, old = reg[f"a7.case.{name}"]
        if new[0] != main_batches or new[2] != sum(1 for b in plan(pushes(BATCH_CASES[name])) if b[0] == "Path"):
            errs.append(f"ca {name}: fix3 khác số lượt hay số lời gọi path của main")
    if not (reg["a7.new_bad"] == 0 < reg["a7.old_bad"] and reg["a7.wrong_first"] == 0 == reg["a7.bytes_bad"]):
        errs.append("A.7: fix3 phải bằng main trên mọi list, r3 phải lệch ít nhất một list, khác biệt đầu tiên chỉ là "
                    "'HEAD vẽ, main bỏ', byte HEAD bằng công thức theo lượt cuối")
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
