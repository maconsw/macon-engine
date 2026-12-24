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
  4. số ghim ở thân bài THEO HÀNG (`PINS`, sửa review r4): mỗi mục có một neo xuất hiện ở đúng một dòng (hàng bảng hay
     dòng văn) và một mẫu mà, điền bằng cách viết tiếng Việt (dấu chấm ngăn nghìn, dấu phẩy thập phân) của giá trị
     `EXPECTED`, phải là chuỗi con của đúng dòng đó; không chuỗi nào trong `STALE` (số sai đã sửa) còn trong kế hoạch. Phép
     4 tự kiểm bằng đột biến: đổi chữ số cuối của MỖI số ghim trong đúng hàng của nó (bản sao trong bộ nhớ) phải làm phép
     4 báo lỗi, và ví dụ review r4 (H2 của D2 thành 999.999) cũng vậy; dòng kết quả in trước `MODEL_CHECK` (chỉ khi
     `--check`, vì cần đọc kế hoạch);
  5. (fix8, review r8) bảng 7.4 của kế hoạch (giữa hai dấu `bảng sinh A.8`) bằng từng dòng bảng của A.8, các quan hệ
     chéo của A.8 (H1 0 mục kho ở mọi khung, chỉ hàng list không path trong phạm vi I-F3 (a) và bằng `main`, hàng H2–H4
     theo công thức 3.1 mục 1), đột biến mô hình của A.8 đổi ít nhất một ô, và đột biến đổi từng số của bảng 7.4 bị bắt.

Phần:
  A.1  Hoạt động quét `A` của vùng tô biểu đồ theo hướng quét dọc (lyon mặc định) và ngang
       (`FillOptions::sweep_orientation = Horizontal`), và công mô hình `u` suy ra.
  A.2  Byte tải lên và số buffer tạo mỗi khung của các cách ghi lưới (hôm nay, bố cục mới, lưới thường trú), và tổng
       600 khung tính theo từng khung (khung 1 không thường trú, khung 2 nâng lên, từ khung 3 thường trú). Từ fix8 mọi
       số đọc từ `simulate_scene` (mô hình kho của A.6), không có định nghĩa phân loại riêng.
  A.3  Phủ thừa M1 của nét `Round/Round` (lyon) theo bán kính cong nhỏ nhất, cho nét UI 1–4 dp.
  A.4  Tập nét UI của H-4: số cấu hình, số lưới, bán kính cong nhỏ nhất của `UI-S`.
  A.5  Số của thiết kế kho (3.1 mục 2): cỡ `ResidentKey`, trần byte lịch sử, số của test trần ứng viên.
  A.6  Mô hình tham chiếu của kho và sổ. Hai cách SINH tổ hợp thao tác: (i) ngẫu nhiên (hạt giống cố định, SplitMix64
       tự viết; vẽ path (dùng, nâng lên, vẽ không thường trú hay bị bỏ), thu hồi, nhận chỗ, submit, đọc ngược,
       `reclaim_textures`, GPU tiến, lần thử bị bỏ (chỉ offscreen), lỗi scope, áp lực, đổi sổ (`attach_memory` gắn được
       hay lỗi), huỷ texture, đổi cỡ, ngân sách, mất device trong và ngoài lần thử); (ii) vét cạn mọi chuỗi ≤
       `STORE_ENUM_DEPTH` (lịch sử trừu tượng hoá) hay ≤ `HISTORY_ENUM_DEPTH` (lịch sử `prev`/`cur`) thao tác từ kho
       rỗng. SAU MỖI thao tác kiểm: sổ = byte buffer kho đang giữ + byte chờ trả, GPU giữ thật ≤ sổ ≤ trần kho, mốc kho
       ≤ mốc GPU xong thật, không mục hay đợt chờ trả nào của device đã mất, cấp phát không vượt ngân sách, sổ đang gắn
       báo đúng byte kho, lịch sử và nâng lên đúng oracle I-F12 (a) tính từ sự kiện thô (khung nào path THỰC SỰ được vẽ
       không thường trú), list không path trong phạm vi I-F3 (b) như chuỗi kho tắt. Mười đột biến có chủ đích mà
       `--check` đòi bắt ở mọi hạt giống và bằng phép vét cạn; ví dụ của review r3, r4, r5, r6. Fix7 (review r7): ca
       offscreen sau `render` trả `Err` (submit, không `read_back`) ở ngân sách sát; ca chuyển path đứng riêng tạm sang
       lượt nhiều path giữa các khung (fix8, review r8 chặn: khoá do lần nhận chỗ ghi rời `cur`, mục không còn lần dùng
       bị thả; đột biến `convert_keeps_history`, `convert_keeps_entry`, cả hai = luật fix7); trần ứng viên tham số hoá (2 thay 4.096) trong lịch
       sử và oracle, ca nhỏ và phần ngẫu nhiên (đột biến `no_candidate_cap`). Giới hạn của (H) và phần ngẫu nhiên mặc
       định: ≤ 8 khoá mỗi thế hệ nên trần 4.096 không chạm; trần chỉ được kiểm ở phần trần 2.
  A.7  Hai mô hình nhận chỗ ĐỘC LẬP của một lớp (sửa review r4): `main` (chép `place_path`, `add_rect_shape`,
       `add_gradient_rect`, `add_shadowed_rect`, `LayerRoom::admit`, `BatchPlan::push`: gradient, đường lùi gradient
       về màu đặc, bóng, trần buffer paint, byte thả được theo thang) và fix3 (đứng riêng tạm, cắt đuôi và ghi lại khi
       gộp, đóng lượt, lưới rỗng xin chỗ như `main`), mỗi bên trên buffer của riêng nó; so ở đầu ra: quyết định từng
       primitive, lượt, lời gọi path, byte. Ca cull, lưới rỗng, chữ rỗng, nhóm clip rỗng, lỗi tất định xen giữa; ca
       sát ngân sách (gradient rồi hình, bóng rồi hình) ở các biên đủ và thiếu 1 B của Q-F10 = A, với bộ đếm
       `over_budget`, `effects_skipped`, `rects_dropped`; list ngẫu nhiên với ngân sách đủ và ngẫu nhiên; quy tắc hàng xóm
       của r3; ba đột biến của mô hình fix3. Fix7 (review r7): giới hạn byte mỗi buffer path của lớp (`exceeds_limits`)
       theo bố cục của từng cây: ca biên cho từng bố cục và cho phép chuyển hai path sang lượt gộp, ngoại lệ chỉ số
       `i32`, cùng list với giới hạn ngẫu nhiên; đột biến `no_buffer_limit`, `limit_skips_conversion`. Fix8 (review r8
       mục 4): bộ đếm `BatchPlan` (`batch_counters`): ca `r8`, `index_u32`, `index_u32_edge`; đột biến
       `resident_counts_indices`, `no_count_check`.
  A.8  (fix8, review r8) Bảng sinh "kịch bản × bất biến": mỗi hàng một khung của một cảnh (H1, H1 sau khung chỉ có path
       đầu, H2, H2 kho tắt, H3, S1, H4, list không path) qua `simulate_scene`; cột byte tải lên, `instance_bytes`, buffer
       path tạo, mục và byte kho, lời gọi, `main`, I-F3 (a). Chép nguyên văn ở 7.4; số của D1–D4, D8, D2', I-F3 (a),
       `resident_len` của 6.2 ghim vào ô của bảng.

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
B9_HIT_SCENES = {  # cảnh: số path, V, I (khung trúng cache, tổng của cảnh), mỗi path một lượt (đầu vào: cấu trúc lượt)
    "H1": (100, 6_400, 18_600, False),  # 100 path liên tiếp cùng clip: một lượt (Q-F6); chia đều 64 đỉnh, 186 chỉ số
    "H2": (1, 10_000, 21_510, True),
    "H3": (1, 22_754, 61_206, True),
    "H4": (100, 6_400, 18_600, True),  # cảnh mới của f0: H1 xen hình chữ nhật, mỗi path đứng riêng (phần path)
}
SCENES = {**B9_HIT_SCENES, "L0": (0, 0, 0, True)}  # L0: list không path (I-F3 (a), D8; chỉ dùng ở A.8)
# Fix8 (review r8 mục 2): cờ cuối chỉ là CẤU TRÚC lượt của cảnh (đầu vào). Thường trú hay không là ĐẦU RA của một hàm
# duy nhất, `simulate_scene`, chạy cảnh qua mô hình kho của A.6 (`StoreModel`, phép chuyển lượt); A.2, ca H1 nhiều khung
# và bảng sinh A.8 đều đọc số từ hàm đó (bản trước: A.2 mặc định "lượt nhiều path không thường trú" bằng `if not lone`,
# còn A.6 giữ mục khi chuyển; hai phần không kiểm chéo).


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


def simulate_scene(name, frames, mode="static", lone_first=False, ab=False, mutation=None, checked=True):
    """MỘT định nghĩa cho A.2, A.6 (ca H1 nhiều khung) và A.8 (sửa review r8 mục 2): chạy cảnh `name` qua mô hình kho
    của A.6 (`StoreModel`: nâng lên theo lịch sử `prev`/`cur`, phép chuyển lượt của 3.1 mục 0) trên bộ vẽ offscreen với
    ngân sách đủ (`render` `Ok`, `read_back` sau mỗi khung), `frames` khung trúng cache CPU. Cấu trúc lượt là đầu vào
    (`B9_HIT_SCENES`): mỗi path một lượt (đứng riêng tạm rồi đứng riêng cuối), hay mọi path một lượt (path đầu mở lượt là
    đứng riêng tạm, path thứ hai gộp vào và chuyển nó, các path sau gộp như `main`). Thường trú hay không là ĐẦU RA.

    `mode`: `static` (khoá như nhau mọi khung), `scroll` (dịch đổi mỗi khung nên khoá đổi), `off` (kho tắt: trần 0, mọi
    phép nâng lên bị từ chối). `lone_first`: khung 1 chỉ có path đầu (đứng riêng), từ khung 2 đủ cảnh. `ab`: kịch bản 6.2
    (trước khung 4 thu hồi mọi mục rảnh như `hooks::evict_resident`; trước khung 5 áp lực `Hidden`).

    Trả mỗi khung: byte tải lên path (byte khung của path + lưới tạo vào kho), Δ`instance_bytes` do path, buffer path tạo
    (buffer của lớp theo phân loại cuối: đỉnh 12 B khi có lượt nhiều path, đỉnh 8 B khi có path đứng riêng không thường
    trú, chỉ số khi có một trong hai, bản ghi instance khi có path đứng riêng; cộng 2 mỗi mục kho tạo), số mục kho và byte
    kho sau khung (sau `read_back`), số lời gọi vẽ path. `checked`: kiểm mọi bất biến của A.6 (sổ, lịch sử và phép chuyển
    so oracle) sau mỗi khung; tắt chỉ để đo đột biến làm đổi ô nào của bảng A.8 (oracle bắt chúng ở A.6)."""
    p, v, i, own = SCENES[name]
    pv, pi = (v // p, i // p) if p else (0, 0)
    mesh, multi = 8 * pv + INDEX_BYTES * pi, VERTEX_BYTES * pv + INDEX_BYTES * pi + RECORD_BYTES
    s = StoreModel(0 if mode == "off" else PATH_GPU_BYTES, HUGE, mutation)
    rows = []
    for f in range(1, frames + 1):
        if ab and f == 4:
            for key in s.idle_releasable():
                s.evict(key)
        if ab and f == 5:
            act_pressure(s)
        act_begin(s, False)
        count = 1 if lone_first and f == 1 else p
        promoted, lone_new, lone_res, merged = 0, 0, 0, 0

        def key(j, f=f):
            """MỘT hàm khoá cho lần vẽ và phép chuyển (fix9, review r9 mục nhỏ 4: phép chuyển từng dùng khoá tĩnh)."""
            return (f, j) if mode == "scroll" else ("p", j)

        def draw(j):
            nonlocal promoted, lone_new, lone_res
            out = act_draw(s, key(j), mesh)
            assert out in ALLOCATING, "ngân sách đủ: không path nào bị bỏ"
            promoted += out == "promoted"
            return out

        if own:
            for j in range(count):
                out = draw(j)
                lone_res += out != "drawn"
                lone_new += out == "drawn"
        elif count:
            out = draw(0)
            charged = LONE_RECORD if out != "drawn" else mesh + LONE_RECORD
            if count == 1:
                lone_res += out != "drawn"
                lone_new += out == "drawn"
            else:
                assert act_convert(s, key(0), multi + (multi - charged))  # path thứ hai + phần chuyển (3.1 mục 0)
                for _ in range(2, count):
                    assert s.admit(multi)  # gộp vào lượt đã nhiều path: như `main`
                merged = count
        instance = s.frame
        layer = (merged > 0) + (lone_new > 0) + (merged > 0 or lone_new > 0) + (lone_new + lone_res > 0)
        act_submit(s)
        s.wait()
        s.report()
        if checked:
            s.check(f, f"{name} khung {f}")
        rows.append({"upload": instance + promoted * mesh, "instance": instance, "buffers": layer + 2 * promoted,
                     "entries": len(s.entries), "store": s.ledger, "calls": (count if own else min(count, 1))})
    return rows


def main_frame(name):
    """`main` (mã hôm nay, công thức độc lập với `simulate_scene`): mỗi path `12·V + 4·I + 32`, 2 buffer path mỗi lớp có
    path, một lời gọi mỗi lượt `Path`, không kho."""
    p, v, i, own = SCENES[name]
    return {"upload": VERTEX_BYTES * v + INDEX_BYTES * i + RECORD_BYTES * p, "buffers": 2 if p else 0,
            "calls": (p if own else 1) if p else 0}


def part_a2(out, reg):
    out.append("## A.2 Byte tải lên và buffer tạo mỗi khung trúng cache (P path, V đỉnh, I chỉ số)")
    out.append("- mọi số dưới đây đọc từ simulate_scene (mô hình kho A.6 + phép chuyển lượt), cùng hàm với A.8")
    sims = {}
    for name, (p, v, i, own) in B9_HIT_SCENES.items():
        if not p:
            continue
        today = main_frame(name)["upload"]
        rows = sims[name] = simulate_scene(name, 3)
        reg[f"a2.{name}.today"] = today
        reg.update({f"a2.{name}.p": p, f"a2.{name}.v": v, f"a2.{name}.i": i})  # đầu vào (bộ đếm b9), ghim ở bảng 2.2
        layout = rows[0]["upload"]
        reg[f"a2.{name}.layout"] = layout
        if not rows[2]["entries"]:
            # Lượt nhiều path (Q-F6: một lời gọi mỗi lượt): mã hoá như `main`; kho 0 mục ở mọi khung (phép chuyển, 3.1).
            out.append(f"- {name}: hôm nay {today:,} B/khung (+2 buffer path mỗi lớp); lượt nhiều path: như main, "
                       f"{layout:,} B/khung ({layout / today:.3f}×, +{rows[0]['buffers']} buffer path mỗi lớp), kho "
                       f"{rows[2]['entries']} mục ở khung 1..3")
            continue
        once, frame = rows[1]["store"], rows[2]["upload"]
        reg.update({f"a2.{name}.once": once, f"a2.{name}.frame": frame,
                    f"a2.{name}.ratio": round(layout / today, 3), f"a2.{name}.frame_ratio": round(frame / today, 5)})
        out.append(
            f"- {name}: hôm nay {today:,} B/khung (+2 buffer path mỗi lớp); đứng riêng, không thường trú {layout:,} B/khung "
            f"({layout / today:.3f}×, +{rows[0]['buffers']} buffer path mỗi lớp); thường trú: {once:,} B một lần, rồi "
            f"{frame:,} B/khung ({frame / today:.5f}×, +{rows[2]['buffers']} buffer path mỗi lớp)")
    k = 600  # 10 s ở 60 Hz
    for name, rows in sims.items():
        if not rows[2]["entries"]:
            continue
        tot = {"today": k * main_frame(name)["upload"],
               "static": sum(r["upload"] for r in simulate_scene(name, k)),
               "warm": sum(r["upload"] for r in simulate_scene(name, k + 2)[2:]),
               "scroll": sum(r["upload"] for r in simulate_scene(name, k, "scroll"))}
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
    # Cơ sở của ngưỡng 0,25 px (sửa review r5 mục 4): khe lớn nhất giữa hình chiếu các mẫu X4 (lặp theo pixel) lên pháp
    # tuyến của một cạnh thẳng có pháp tuyến hữu tỉ (a, b) nguyên tố cùng nhau. Dời cạnh song song hơn khe này thì chắc
    # chắn đổi độ phủ ít nhất một mẫu ở mọi pha; dời ít hơn thì có pha không đổi mẫu nào (chỉ cạnh thẳng, một cạnh). |(a, b)| > 2√2 cho khe
    # ≤ 1/|(a, b)| < √2/4, nên quét |a|, |b| ≤ 8 là đủ cho cực đại.
    gaps = {}
    for a in range(0, 9):
        for b in range(-8, 9):
            if (a, b) == (0, 0) or math.gcd(a, b) != 1 or (a == 0 and b < 0):
                continue
            vals = sorted({(a * x + b * y) % 16 for x, y in X4_POSITIONS})
            gap = max((vals[(k + 1) % len(vals)] - vals[k]) % 16 or 16 for k in range(len(vals)))
            gaps[(a, b)] = gap / (16 * math.hypot(a, b))
    worst = max(gaps, key=lambda d: (gaps[d], d[1]))
    reg["a4.x4_gap_axis"] = (round(gaps[(1, 0)], 4), round(gaps[(0, 1)], 4))
    reg["a4.x4_gap_max"] = (worst, round(gaps[worst], 4))
    out.append(f"- khe lớn nhất giữa hình chiếu mẫu X4 lên pháp tuyến cạnh thẳng: cạnh dọc/ngang {gaps[(1, 0)]:.4f} / "
               f"{gaps[(0, 1)]:.4f} px; lớn nhất ở pháp tuyến {worst}: {gaps[worst]:.4f} px")


# --- số của thiết kế kho (3.1 mục 2) ---------------------------------------------------------------------------------
X4_POSITIONS = ((6, 2), (14, 6), (2, 10), (10, 14))  # `STANDARD_POSITIONS`, `graphics/golden_cpu.rs:518` (1/16 px)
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


class HistoryOracle:
    """Oracle độc lập của I-F12 (a) (sửa review r6, chặn), tính từ BỘ SỰ KIỆN thô, không từ lịch sử của mô hình. Kết cục
    mỗi lần vẽ do bộ điều khiển suy từ thay đổi tài nguyên quan sát được (`classify_draw`: byte khung tăng bao nhiêu, mục
    kho của khoá có sinh ra không), không đọc nhánh hay `prev`/`cur` của `StoreModel`; các sự kiện bắt đầu, submit, lần
    thử bị bỏ và xoá lịch sử (áp lực, mất device, đổi sổ: luật của 3.1 mục 2) cũng do bộ điều khiển phát. Các phương thức
    của `StoreModel` không đọc, không ghi oracle.

    `attempt`: khoá THỰC SỰ được vẽ không thường trú ở lần thử đang dở; `last`: như vậy ở khung đã submit gần nhất (sau lần
    xoá lịch sử gần nhất). Luật: nâng lên hợp lệ chỉ khi khoá có trong `last`; ở bảng (H) (`track`), `prev`/`cur` của mô
    hình phải bằng `last`/`attempt` sau MỌI thao tác (`compare`; tắt được để thấy riêng hệ quả ở lần nâng lên). Bảng (S)
    (`track` sai): chỉ kiểm mọi lần vẽ có kết cục phân loại được.

    `cap` = `MAX_PROMOTION_CANDIDATES` (review r7 mục 4): khoá vẽ không thường trú chỉ vào `attempt` khi đã có ở đó hay
    `attempt` còn dưới trần (khoá sau đó theo thứ tự vẽ không ghi). Với trần 4.096 và ≤ 8 khoá mỗi thế hệ, trần không
    bao giờ chạm; phần "trần ứng viên" của A.6 chạy với trần 2 trên 3 khoá.

    Chuyển path sang lượt nhiều path (fix8, review r8 chặn; 3.1 mục 0) là sự kiện thô `convert`: lần vẽ đứng riêng tạm
    vừa quan sát bị chuyển. Luật của oracle, tính từ sự kiện: khoá mà chính lần vẽ đó ghi vào `attempt` thì rời
    `attempt` (lịch sử theo phân loại CUỐI); lần vẽ đó dùng mục hay nâng lên thì bớt một lần dùng của mục trong lần thử,
    và mục phải còn trong kho khi và chỉ khi còn lần dùng khác (`has_entry` do bộ điều khiển quan sát)."""

    def __init__(self, track, cap=MAX_PROMOTION_CANDIDATES):
        self.track = self.compare = track
        self.cap = cap
        self.attempt, self.last, self.bad = set(), set(), None
        self.uses, self.occurrence = {}, None  # lần dùng mục kho trong lần thử; lần vẽ vừa quan sát (khoá, kết cục, đã ghi)

    def clone(self):
        c = HistoryOracle.__new__(HistoryOracle)
        c.__dict__.update(self.__dict__)
        c.attempt, c.last, c.uses = set(self.attempt), set(self.last), dict(self.uses)
        return c

    def sig(self):
        return tuple(sorted(self.attempt)), tuple(sorted(self.last)), self.bad

    def begin(self):
        self.attempt, self.uses, self.occurrence = set(), {}, None

    def observe(self, key, outcome):
        inserted = False
        if outcome is None:
            self.bad = f"lần vẽ {key}: thay đổi tài nguyên không ứng với kết cục nào (dùng, nâng lên, vẽ, bị bỏ)"
        elif outcome == "drawn" and self.track:
            if key not in self.attempt and len(self.attempt) < self.cap:
                self.attempt.add(key)
                inserted = True
        elif outcome == "promoted" and self.track and key not in self.last:
            self.bad = f"I-F12 (a): nâng {key} mà khung đã submit ngay trước không vẽ nó (không thường trú)"
        if outcome in ("resident", "promoted"):
            self.uses[key] = self.uses.get(key, 0) + 1
        self.occurrence = (key, outcome, inserted)

    def convert(self, key, has_entry):
        """Lần vẽ đứng riêng tạm vừa quan sát (`key`) bị chuyển sang lượt nhiều path; `has_entry`: kho còn mục của
        `key` ngay sau phép chuyển (quan sát được)."""
        if self.occurrence is None or self.occurrence[0] != key:
            self.bad = f"chuyển {key}: không phải lần vẽ đứng riêng tạm vừa quan sát"
            return
        _, outcome, inserted = self.occurrence
        self.occurrence = None
        if inserted:
            self.attempt.discard(key)
        if outcome in ("resident", "promoted"):
            self.uses[key] -= 1
            if has_entry != (self.uses[key] > 0):
                self.bad = (f"3.1 mục 0 (fix8): chuyển {key} ({outcome}): mục kho "
                            f"{'còn' if has_entry else 'mất'} khi còn {self.uses[key]} lần dùng khác trong lần thử")
        elif has_entry:
            self.bad = f"chuyển {key} ({outcome}): kho có mục của path vẽ không thường trú"

    def submit(self):
        if self.track:
            self.last, self.attempt = self.attempt, set()
        self.uses, self.occurrence = {}, None

    def discard(self):
        self.attempt, self.uses, self.occurrence = set(), {}, None

    def clear(self):
        self.attempt, self.last, self.uses, self.occurrence = set(), set(), {}, None


# --- Bảng trình tự bước (fix10, review r10; kế hoạch 4.1) -------------------------------------------------------------
# Lớp lỗi r6–r10: mô hình chép SAI TRÌNH TỰ hay ĐIỀU KIỆN của mã thật (từ chối trước khi chạy thang, thiếu phía CPU,
# xoá khoản chờ chưa tới mốc, chỉ thả ô rảnh khi thả xong sẽ đủ). Mỗi thao tác kho / nhận chỗ là MỘT chuỗi bước: `STEPS`
# ghi tên bước, chỗ trong mã thật (cây `REF`, đọc bằng Strix) hay trong thiết kế f4, và việc làm; kế hoạch chép bảng sinh
# từ đây (4.1, `--check` so từng ô). Mô hình CHẠY đúng chuỗi đó (`run_steps`): bước `b` của thao tác `t` là phương thức
# `t__b`; bước trả `AGAIN` quay về bước đầu (vòng lặp của mã thật), trả giá trị khác None là kết cục. Sau MỖI bước,
# `step_check` kiểm các bất biến phải giữ cả giữa thao tác. A.9: mọi đột biến theo bước (bỏ một bước, đổi chỗ hai bước kề
# nhau) phải đỏ ở ít nhất một ca của thao tác đó.
AGAIN = "again"
REF = "c1f5059"
STEPS = {
    "use": (
        ("pin", "f4 (3.1 mục 2, «Ghim và chỗ trong trần»)",
         "ghim mục cần dùng TRƯỚC thang (nhớ đã ghim trước chưa): thang không thu hồi được chính nó"),
        ("admit", "bảng `admit`", "phép nhận chỗ thường 36 B instance (CPU và GPU) qua thang"),
        ("settle", "f4", "từ chối ⇒ bỏ ghim vừa thêm (thu hồi đã làm không hoàn tác); kết cục")),
    "promote": (
        ("cap", "f4 (3.1 mục 2, «Ghim và chỗ trong trần» (1); I-F4 (b1))",
         "byte kho + lưới > trần ⇒ thu hồi tự nguyện LRU mục rảnh trả ngay được tới khi vừa; vẫn vượt ⇒ từ chối"),
        ("budget", "`resource/mod.rs:503-506` (`Accounting::fits`; `totals` `:511-525`); I-F4 (b2)",
         "`Demand { gpu: lưới, instance: 36 }` vừa CPU VÀ GPU, không thả gì; không vừa ⇒ từ chối"),
        ("create", "f4 (`create_buffer_init`)",
         "tạo buffer và mục (`last_submit = submitted + 1`), byte kho += lưới, ghim, byte khung += 36; nâng lên")),
    "admit": (
        ("fits", "`gpu/draw.rs:1736-1738`; `gpu/admit.rs:221`, `:226`",
         "vừa CPU và GPU (`headroom`; `Admission::Fits`) ⇒ nhận, byte khung += n"),
        ("gpu_short", "`gpu/draw.rs:1740`, `:1746`; `gpu/admit.rs:134-137`, `:228`; `resource/mod.rs:496-499`",
         "phía GPU (gồm `R`) không thiếu, tức chỉ thiếu CPU ⇒ từ chối, không thả gì"),
        ("pool", "`gpu/draw.rs:1741-1744` (`release_next_idle`, `gpu/targets.rs:384-389`); `gpu/admit.rs:139-146`",
         "thả bậc ô rảnh kế của pool; có ⇒ xét lại từ bước đầu"),
        ("store", "f4 (3.1 mục 2, «Sổ và ngân sách», thang (2))",
         "thu hồi tự nguyện mục kho rảnh trả ngay được kế (LRU, không ghim); có ⇒ xét lại từ bước đầu"),
        ("scene", "`gpu/admit.rs:227-228`, `:237-242` (`FitsAfterShed`, `NoFit { scene_short }` ⇒ `shed_scene`)",
         "`R` sống ⇒ thả `R` (cả khi rồi vẫn từ chối); xét lại từ bước đầu"),
        ("reject", "`gpu/draw.rs:1746`; `gpu/admit.rs:228`", "từ chối (`over_budget` + 1)")),
    "room": (
        ("fits", "`gpu/draw.rs:1736-1738`; `gpu/admit.rs:221`, `:226`", "vừa CPU và GPU ⇒ nhận"),
        ("gpu_short", "`gpu/draw.rs:1740`, `:1746`; `gpu/admit.rs:134-137`, `:228`",
         "chỉ thiếu CPU ⇒ từ chối, không thả gì"),
        ("pool", "`gpu/draw.rs:1741-1744`; `gpu/admit.rs:139-146`",
         "thả bậc ô rảnh kế (thả là thật cả khi cuối cùng từ chối); có ⇒ xét lại từ bước đầu"),
        ("scene", "`gpu/admit.rs:227-228`, `:237-242`", "`R` sống ⇒ thả `R`; xét lại từ bước đầu"),
        ("reject", "`gpu/draw.rs:1746`; `gpu/admit.rs:228`", "từ chối")),
    "release": (
        ("unlink", "f4 (3.1 mục 2, «Thu hồi là quyết định thật», «Handle ngoài bảng tra»)",
         "tách mục khỏi bảng tra và tập ghim, drop `wgpu::Buffer` (GPU chưa xong `last_submit` ⇒ wgpu còn giữ bộ nhớ)"),
        ("refund", "f4 (như byte chờ trả của texture, 3.1 mục 2)",
         "`last_submit ≤ completed` ⇒ trả byte ngay; không ⇒ vào đợt chờ trả `last_submit`")),
    "reclaim": (
        ("pending", "`gpu/textures.rs:244-246`", "`pending_release() == 0` ⇒ `Ok(false)` ngay: không chờ, không đặt mốc"),
        ("wait", "`gpu/textures.rs:247-248` (`check_health`, `wait_idle` `:608`)",
         "chờ GPU xong mọi việc đã gửi; wgpu bỏ khoản đã drop có mốc ≤ mốc xong, giữ khoản của lần thử chưa submit"),
        ("idle", "`gpu/textures.rs:249-250` (`gpu_idle`, `Ok(true)`); kho: f4",
         "sổ texture trả byte chờ; kho `completed ← submitted`, trả đợt tới mốc; `Ok(true)`")),
    "read_back": (
        ("wait", "`offscreen.rs:885-889` (`poll(wait_indefinitely)`, `:888`)", "như bước `wait` của `reclaim`"),
        ("idle", "`offscreen.rs:524` (`gpu_idle` khi `render` `Ok`); kho: f4", "như bước `idle` của `reclaim`")),
    "poll": (
        ("learn", "f4 (3.1 mục 2, «Mốc submit và mốc xong» (ii): `poll(Poll)`, đọc `AtomicU64`)",
         "kho biết mốc GPU xong: `completed ← mốc của callback`"),
        ("waves", "f4", "trả các đợt chờ trả có mốc ≤ `completed`")),
}
STEP_ORDER = {op: tuple(name for name, _, _ in steps) for op, steps in STEPS.items()}


def run_steps(obj, op, ctx):
    """Chạy thao tác `op` của `obj` theo bảng bước đang gắn (`obj.tables[op]`). Bảng hết mà không có kết cục là lỗi."""
    table, i, rounds = obj.tables[op], 0, 0
    while i < len(table):
        verdict = getattr(obj, f"{op}__{table[i]}")(ctx)
        obj.step_check(op, table[i])
        if verdict is AGAIN:
            rounds += 1
            if rounds > 10_000:
                raise Violation(f"bảng bước {op}: vòng lặp không dừng")
            i = 0
        elif verdict is not None:
            return verdict
        else:
            i += 1
    if obj.bad is None:
        obj.bad = f"bảng bước {op} hết mà không có kết cục"
    return False


class StoreModel:
    """Kho lưới thường trú và sổ của nó theo thiết kế 3.1 mục 2 (fix3: thu hồi là quyết định thật, không hoàn tác).

    Tài nguyên thật được mô hình riêng với sổ, để một thiết kế sai làm hai bên lệch nhau:
    - `buffers`: `wgpu::Buffer` kho đang giữ (id → byte); kho không giữ buffer ở nơi nào khác (`kept` chỉ dùng cho đột
      biến);
    - `deferred`: buffer kho đã drop nhưng wgpu còn giữ vì GPU chưa xong submit `s` (wgpu tự hoãn việc giải phóng);
    - sổ: `ledger` (byte kho = phần của kho trong `gpu_bytes_held`, tính vào trần và ngân sách) và `waves` (byte chờ trả
      theo mốc); `reported` là byte kho báo ở hàng `macon.path_gpu` của sổ đang gắn (`linked`, `registered`).
    `gpu_done` là mốc GPU xong thật; `completed` là mốc kho đã biết (≤ `gpu_done`), tiến qua `poll`/callback hay lần chờ.

    `mutation = "refund_without_drop"`: thu hồi tự nguyện trả byte nhưng giữ buffer tới submit (rollback khi lần thử bị
    bỏ): đúng cơ chế `evicted_in_attempt` của bản r3 mà review r3 bác. `mutation = "device_loss_keeps_unsubmitted"`:
    mất device của bản fix3 (review r4 bác): chỉ đặt `completed ← submitted` rồi thả bắt buộc, nên mục tạo ở lần thử
    chưa submit (`last_submit = submitted + 1`) vào đợt chờ trả của device đã mất và giữ byte trong sổ mãi.

    `mutation = "mark_on_ok_false"` (review r5 mục 1): kho đặt `completed ← submitted` sau MỌI lời gọi
    `reclaim_textures`, kể cả khi nó trả `Ok(false)` ngay vì không có byte texture chờ trả (`gpu/textures.rs:244-245`,
    trước `wait_idle` ở `:248`), tức là không có lần chờ GPU nào.

    Ba trạng thái của một lần vẽ path đứng riêng trong khung (sửa review r6, chặn): (i) được nhận chỗ và vẽ: dùng mục có
    sẵn (36 B), hay vẽ không thường trú (phép nhận chỗ thường `lưới + 36` B, qua thang (2)); (ii) bị bỏ (không đủ ngân
    sách): không vẽ, không ghi gì vào lịch sử, nên không thành ứng viên ở khung sau; (iii) được nâng lên (mục mới, 36 B).
    Lịch sử nâng lên (`history=True`, mặc định): hai thế hệ `prev`, `cur` như 3.1 mục 2; CHỈ (i) không thường trú ghi khoá
    vào `cur`. Path chưa có mục: có trong `prev` thì thử nâng lên; không được (hay không phải ứng viên) thì thử vẽ không
    thường trú; không vừa thì bị bỏ. Submit: `prev ← cur`, `cur` rỗng; lần thử bị bỏ (chỉ offscreen): `cur` của lần thử
    bỏ, `prev` giữ; áp lực, mất device, đổi sổ: xoá cả hai. Oracle độc lập: `HistoryOracle`. Bốn đột biến của lịch sử:
    `promote_first_frame` (nâng ngay khung đầu), `cur_not_cleared` (submit không xoá `cur`: bỏ qua một khung vẫn nâng),
    `discard_swaps_history` (lần thử bị bỏ vẫn đổi thế hệ), `record_rejected` (review r6: path bị bỏ vẫn ghi khoá vào
    `cur`). `history=False`: mọi lần vẽ path chưa có mục đều thử nâng lên trước; đó là trừu tượng hoá lịch sử thành
    "nâng được bất cứ lúc nào", bao mọi chuỗi mà lịch sử cho phép (lịch sử chỉ thu hẹp lúc nào được thử nâng lên), dùng
    cho phép vét cạn của sổ.

    I-F3 (b) giao I-F10 (c) (review r5 mục 2): ở lần thử chưa vẽ path nào (list không path), mỗi phép nhận chỗ so với
    chuỗi kho tắt (cùng `other`, không có byte kho). Phạm vi của I-F3 (b): (b-i) ngân sách đủ chứa kho (nhu cầu của khung
    + byte kho, sống và chờ trả, ≤ ngân sách) hoặc (b-ii) mọi byte kho trả ngay được (không đợt chờ trả, mọi mục
    `last_submit ≤ completed`). Trong phạm vi: quyết định phải bằng chuỗi kho tắt; ngoài phạm vi: khác biệt được đếm
    (I-F10 (c)). `mutation = "ladder_skips_store"`: thang ngân sách không thả mục của kho (bước (2) vắng).

    Đổi sổ (`attach_memory`, review r6 mục 4): `mutation = "attach_fail_forgets_pending"`: gắn lỗi thì kho rời sổ "như
    trước lần gắn đầu" và xoá luôn byte chờ trả khỏi byte kho (GPU vẫn giữ chúng); `mutation =
    "register_on_entries_only"`: kho đăng ký hàng sổ lười theo số mục như cache lưới CPU (`gpu/path.rs:964-978`, điều kiện
    `entries > 0`), nên ngay sau đổi sổ byte chờ trả không được báo ở sổ mới.

    Mỗi mục và mỗi đợt chờ trả mang `epoch` (thế hệ device; mất device tăng 1): tài nguyên của device đã mất không còn
    tồn tại, nên bất biến "không mục, không đợt nào của thế hệ cũ" được kiểm sau mỗi thao tác.

    Fix7 (review r7): `cand_cap` = trần ứng viên của `cur` (`MAX_PROMOTION_CANDIDATES`; khoá vẽ không thường trú sau khi
    `cur` đầy không ghi, đếm `cap_skipped`; đột biến `no_candidate_cap`: bỏ trần). `convert`: path đứng riêng tạm (vừa
    vẽ, dùng mục hay nâng lên ở lần thử này) bị chuyển sang lượt nhiều path khi một path gộp vào (3.1 mục 0): một phép
    nhận chỗ thường (phần chuyển + path gộp). Fix8 (review r8 chặn: luật fix7 giữ khoá và mục, nên H1 tĩnh nâng path
    đầu ở khung 2, trái D3): phép chuyển xoá khoá khỏi `cur` nếu chính lần nhận chỗ đứng riêng tạm của path đã ghi nó,
    và thả mục kho mà path dùng hay vừa nâng (luật thả bắt buộc: byte trả ngay hay vào đợt chờ trả `last_submit`) khi
    không còn lần vẽ đứng riêng nào khác của lần thử dùng mục đó (`uses`). Hai đột biến: `convert_keeps_history` (giữ
    khoá trong `cur`), `convert_keeps_entry` (giữ mục); cả hai cùng lúc là luật fix7.

    Fix9 (review r9 mục 3): `uses[key]` cũng là số handle `wgpu::Buffer` của mục mà các `PathDraw` của lần thử đang dựng
    giữ (ngoài bảng tra; từ `place_path` tới hết `encode_pass`, nên về 0 ở submit và lần thử bị bỏ). Quy tắc: mọi handle
    ngoài bảng tra được drop TRƯỚC khi kho trả byte của mục (trả ngay hay vào đợt chờ trả): thả mục khi `uses[key] > 0`
    là vi phạm (`lend_check`). Phép chuyển cắt `PathDraw` của path trước (giảm `uses`) rồi mới thả; mất device giữa lần
    thử bỏ lần thử (drop mọi `PathDraw`) trước khi thả kho. Đột biến: `release_before_cut` (phép chuyển thả mục trước khi
    cắt `PathDraw`), `loss_releases_before_abandon` (mất device thả kho trước khi bỏ lần thử). `converts=True`: bảng chữ
    vét cạn có phép chuyển (`uses`, `tentative` vào `signature`)."""

    def __init__(self, cap, budget, mutation=None, history=True, cand_cap=MAX_PROMOTION_CANDIDATES, converts=False):
        self.cap, self.budget, self.other, self.mutation, self.history = cap, budget, 0, mutation, history
        # Fix10 (review r10 mục 2), fix11 (review r11 mục 2): phía CPU của ngân sách (`max_cpu_bytes`) và hai thành phần
        # ngoài lớp của `Accounting::totals` (`resource/mod.rs:511-525`): `reserved_cpu` (chỉ phía CPU) và
        # `pending_instance` (byte instance của lớp ngoài khi viewport lồng dựng lớp trong: vào cả hai phía); ô rảnh của
        # pool (byte mỗi bậc) và `R`: mặc định không chạm (chỉ ca bước A.9 đặt).
        self.cpu_budget, self.reserved_cpu, self.pending_instance = HUGE, 0, 0
        self.pool, self.scene, self.over_budget = [], 0, 0
        self.begun_with = None  # fix11: (ngân sách GPU, CPU) lúc `begin` của lần thử gần nhất
        self.tables = dict(STEP_ORDER)  # bảng bước đang chạy (4.1); ca bước A.9 thay bằng bản đột biến
        if mutation == "ladder_skips_store":  # đột biến PF-13 = bỏ bước `store` của bảng `admit`
            self.tables["admit"] = tuple(s for s in STEP_ORDER["admit"] if s != "store")
        self.cand_cap, self.cap_skipped = cand_cap, 0
        # Lần dùng mục kho của các lần vẽ đứng riêng tạm trong lần thử (khoá → số), lần vẽ đứng riêng tạm gần nhất
        # (khoá, kết cục, đã ghi `cur`), số mục thả vì chuyển. Chỉ phép chuyển đọc chúng; bảng chữ vét cạn không có phép
        # chuyển nên chúng không vào `signature`.
        self.uses, self.tentative, self.convert_released, self.converts = {}, None, 0, converts
        self.mutations = set(mutation) if isinstance(mutation, tuple) else {mutation}
        self.entries = {}  # khoá → [byte, last_submit, last_used, buffer id, tạo ở lần thử số, epoch]
        self.buffers, self.next_buffer, self.deferred, self.kept = {}, 0, [], []
        self.waves, self.ledger = {}, 0  # (epoch, mốc submit) → byte chờ trả
        self.submitted = self.completed = self.gpu_done = 0
        self.frame, self.in_attempt, self.pinned, self.window = 0, False, set(), False
        self.evicted_in_attempt, self.epoch = 0, 0
        self.prev, self.cur = set(), set()  # lịch sử nâng lên (3.1 mục 2)
        self.oracle = HistoryOracle(history, cand_cap)  # chỉ bộ điều khiển ghi vào (`act_*`)
        # Sổ đang gắn: bộ vẽ gắn sổ ngay lúc tạo (`offscreen.rs:314`); hàng `macon.path_gpu` đăng ký lười.
        self.linked, self.registered, self.reported = True, False, 0
        self.tex_pending = False  # sổ texture còn byte của texture đã huỷ chờ GPU (`pending_release() > 0`)
        self.path_free, self.pf_diverged, self.bad = False, False, None
        self.stats = {k: 0 for k in ("promoted", "voluntary", "forced", "pending", "waves_released", "submits",
                                     "discards", "lost_to_discard", "refused", "evict_then_promote",
                                     "evict_then_refused", "drawn", "rejected", "device_losses", "lost_attempts",
                                     "lost_unsubmitted", "reclaim_ok_false", "reclaim_waited", "attaches",
                                     "attach_failures", "attach_pending", "path_free_differs", "path_free_in_scope")}

    def clone(self):
        """Bản sao độc lập (cho phép duyệt vét cạn); thống kê dùng chung không cần."""
        c = StoreModel.__new__(StoreModel)
        c.__dict__.update(self.__dict__)
        c.entries = {k: list(e) for k, e in self.entries.items()}
        c.buffers, c.deferred, c.waves = dict(self.buffers), list(self.deferred), dict(self.waves)
        c.kept = [(k, list(e)) for k, e in self.kept]
        c.pinned, c.uses = set(self.pinned), dict(self.uses)
        c.pool = list(self.pool)
        c.prev, c.cur, c.oracle = set(self.prev), set(self.cur), self.oracle.clone()
        return c

    def signature(self):
        """Trạng thái quyết định mọi thao tác sau (không gồm id buffer và thống kê), gồm trạng thái của oracle."""
        return (tuple(sorted((k, tuple(e[:3]), e[4], e[5]) for k, e in self.entries.items())),
                tuple(sorted(self.buffers.values())), tuple(sorted(self.deferred)), tuple(sorted(self.waves.items())),
                tuple(sorted((k, tuple(e[:3])) for k, e in self.kept)), self.ledger, self.submitted, self.completed,
                self.gpu_done, self.frame, self.in_attempt, tuple(sorted(self.pinned)), self.window, self.epoch,
                self.budgets(), self.other, self.reserved_cpu, self.pending_instance, tuple(self.pool), self.scene,
                tuple(sorted(self.prev)), tuple(sorted(self.cur)), self.oracle.sig(),
                self.linked, self.registered, self.reported, self.tex_pending, self.path_free, self.pf_diverged,
                self.bad) + ((tuple(sorted(self.uses.items())), self.tentative) if self.converts else ())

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
        if any(s <= self.completed for _, s in self.waves):
            raise Violation(f"thao tác {step} ({op}): đợt chờ trả đã tới mốc mà chưa trả")
        if any(s > self.submitted + 1 for _, s in self.waves):
            raise Violation(f"thao tác {step} ({op}): đợt chờ trả gắn mốc submit chưa có lệnh nào mang")
        stale = sum(b for (epoch, _), b in self.waves.items() if epoch != self.epoch)
        stale += sum(e[0] for e in self.entries.values() if e[5] != self.epoch)
        if stale:
            raise Violation(f"thao tác {step} ({op}): sổ còn {stale:,} B của device đã mất")
        if self.linked and self.reported != self.ledger:
            raise Violation(f"thao tác {step} ({op}): sổ đang gắn báo {self.reported:,} B ≠ byte kho {self.ledger:,}")
        if not self.linked and (self.registered or self.reported):
            raise Violation(f"thao tác {step} ({op}): kho không gắn sổ nào mà vẫn báo {self.reported:,} B")
        # Fix10 (review r10 mục 3): byte GPU còn giữ thật theo mốc: với mỗi mốc `s > gpu_done`, khoản wgpu còn giữ
        # (`deferred`) đúng bằng đợt chờ trả của kho (thả bắt buộc thêm cả hai cùng lúc; GPU xong `s` mới bỏ cả hai).
        for mark in {s for s, _ in self.deferred} | {s for (e, s) in self.waves if e == self.epoch}:
            if mark > self.gpu_done:
                held = sum(b for s, b in self.deferred if s == mark)
                if held != self.waves.get((self.epoch, mark), 0):
                    raise Violation(f"thao tác {step} ({op}): mốc {mark}: GPU còn giữ {held:,} B ≠ đợt chờ trả "
                                    f"{self.waves.get((self.epoch, mark), 0):,} B")
        gpu_ok, cpu_ok = self.within(self.held()) if allocated else (True, True)
        if not gpu_ok:
            raise Violation(f"thao tác {step} ({op}): cấp phát vượt ngân sách")
        if not cpu_ok:
            raise Violation(f"thao tác {step} ({op}): cấp phát vượt ngân sách CPU")
        if self.oracle.bad:
            raise Violation(f"thao tác {step} ({op}): {self.oracle.bad}")
        if self.history and self.oracle.compare and (self.prev != self.oracle.last or self.cur != self.oracle.attempt):
            raise Violation(f"thao tác {step} ({op}): lịch sử của kho (prev {sorted(self.prev)}, cur "
                            f"{sorted(self.cur)}) khác oracle (khung đã submit {sorted(self.oracle.last)}, lần thử "
                            f"{sorted(self.oracle.attempt)})")
        if self.bad:
            raise Violation(f"thao tác {step} ({op}): {self.bad}")

    def report(self):
        """Kho báo sổ đang gắn sau mỗi thao tác (như `PathState::report`, `gpu/path.rs:964-978`); hàng `macon.path_gpu`
        đăng ký lười ở lần đầu byte kho > 0, sống HAY chờ trả (đột biến `register_on_entries_only`: chỉ khi có mục)."""
        if self.linked and not self.registered:
            self.registered = bool(self.entries) if self.mutation == "register_on_entries_only" else self.ledger > 0
        self.reported = self.ledger if self.registered else 0

    def release_waves(self):
        for key in sorted(k for k in self.waves if k[0] == self.epoch and k[1] <= self.completed):
            self.ledger -= self.waves.pop(key)
            self.stats["waves_released"] += 1

    def learn(self):
        """`poll(Poll)` hay callback: kho biết mốc GPU đã xong thật (bảng `poll`)."""
        run_steps(self, "poll", {})

    def poll__learn(self, ctx):
        self.completed = self.gpu_done

    def poll__waves(self, ctx):
        self.release_waves()
        return True

    def gpu_progress(self, rng):
        self.gpu_done += rng.below(self.submitted - self.gpu_done + 1)
        self.deferred = [(s, b) for s, b in self.deferred if s > self.gpu_done]

    def gpu_wait(self):
        """Bước `wait` của `read_back` và `reclaim`: lần chờ GPU ĐÃ XẢY RA và thành công, GPU xong mọi việc đã gửi
        (`gpu_done ← submitted`). Fix10 (review r10 mục 3): wgpu chỉ giải phóng buffer đã drop mà submit mang nó đã xong
        (`s ≤ gpu_done`); khoản của lần thử chưa submit (`s = submitted + 1`, vd. mục vừa nâng rồi bị chuyển) còn giữ.
        Đột biến `wait_clears_deferred`: xoá hết (bản trước)."""
        self.gpu_done = self.submitted
        if "wait_clears_deferred" in self.mutations:
            self.deferred = []
        else:
            self.deferred = [(s, b) for s, b in self.deferred if s > self.gpu_done]

    def gpu_idle(self):
        """Bước `idle` của `read_back` và `reclaim`: `TextureStore::gpu_idle` (byte texture đã huỷ về sổ texture); kho
        đặt `completed ← submitted` cùng chỗ (f4) và trả các đợt tới mốc."""
        self.tex_pending = False
        self.completed = self.submitted
        self.release_waves()

    def wait(self):
        """`read_back` của `render` thành công (bảng `read_back`): `poll(wait_indefinitely)` (`offscreen.rs:885-889`),
        rồi `gpu_idle` khi `Ok` (`offscreen.rs:522-524`)."""
        return run_steps(self, "read_back", {})

    def read_back__wait(self, ctx):
        self.gpu_wait()

    def read_back__idle(self, ctx):
        self.gpu_idle()
        return True

    def reclaim_textures(self):
        """`Gpu::reclaim_textures` (`gpu/context.rs:789-791`) → `TextureStore::reclaim` (`gpu/textures.rs:239-251`, bảng
        `reclaim`), gọi ở thang ngân sách của đích (`offscreen.rs:761`): không có byte texture chờ trả ⇒ `Ok(false)` NGAY,
        không chờ GPU (`:244-246`, trước `check_health` và `wait_idle` ở `:247-248`); có ⇒ chờ rồi `Ok(true)`. Kho chỉ
        đặt mốc ở `Ok(true)` (sửa review r5)."""
        return run_steps(self, "reclaim", {})

    def reclaim__pending(self, ctx):
        if not self.tex_pending:
            self.stats["reclaim_ok_false"] += 1
            if self.mutation == "mark_on_ok_false":
                self.completed = self.submitted  # đột biến: suy mốc từ một lời gọi không chờ GPU
                self.release_waves()
            return False

    def reclaim__wait(self, ctx):
        self.gpu_wait()

    def reclaim__idle(self, ctx):
        self.stats["reclaim_waited"] += 1
        self.gpu_idle()
        return True

    def clear_history(self):
        """Áp lực `Low`/`Hidden`, mất device, `attach_memory`: xoá cả hai thế hệ."""
        self.prev, self.cur = set(), set()

    # --- thu hồi -------------------------------------------------------------------------------------------------
    def idle_releasable(self):
        """Mục rảnh (không dùng ở lần thử này) mà GPU đã xong (`last_submit ≤ completed`), theo LRU."""
        keys = [k for k, e in self.entries.items() if k not in self.pinned and e[1] <= self.completed]
        return sorted(keys, key=lambda k: (self.entries[k][2], k))

    def evict(self, key):
        """Thu hồi tự nguyện: chỉ mục rảnh trả ngay được; drop buffer và trả byte NGAY (quyết định thật)."""
        return run_steps(self, "release", {"key": key, "voluntary": True})

    def drop_forced(self, key):
        """Thả bắt buộc (áp lực, lỗi scope, đổi sổ, phép chuyển): drop buffer NGAY; byte trả ngay nếu GPU đã xong,
        không thì vào đợt chờ trả `last_submit` (wgpu còn giữ bộ nhớ tới khi GPU xong)."""
        return run_steps(self, "release", {"key": key, "voluntary": False})

    def release__unlink(self, ctx):
        key = ctx["key"]
        self.lend_check(key)
        entry = ctx["entry"] = self.entries.pop(key)
        if ctx["voluntary"]:
            assert key not in self.pinned and entry[1] <= self.completed
        self.pinned.discard(key)
        del self.buffers[entry[3]]
        if ctx["voluntary"] and self.mutation == "refund_without_drop":
            self.kept.append((key, entry))  # đột biến: buffer vẫn sống (giữ tới submit), dù byte đã trả
        elif entry[1] > self.gpu_done:
            self.deferred.append((entry[1], entry[0]))  # wgpu giữ bộ nhớ tới khi GPU xong submit `last_submit`

    def release__refund(self, ctx):
        entry = ctx.get("entry") or self.entries[ctx["key"]]
        if entry[1] <= self.completed:
            self.ledger -= entry[0]
        else:
            wave = (entry[5], entry[1])
            self.waves[wave] = self.waves.get(wave, 0) + entry[0]
            self.stats["pending"] += 1
        if ctx["voluntary"]:
            self.stats["voluntary"] += 1
            if self.in_attempt:
                self.evicted_in_attempt += 1
        else:
            self.stats["forced"] += 1
        return True

    def lend_check(self, key):
        """Fix9 (review r9 mục 3): kho trả byte của mục `key` chỉ khi không `PathDraw` nào còn giữ handle của nó."""
        if self.uses.get(key, 0) and self.bad is None:
            self.bad = f"thả mục {key} (trả byte) khi {self.uses[key]} PathDraw còn giữ handle buffer"

    def held(self):
        """Byte GPU đang giữ ngoài lớp đang dựng: phần khác, ô rảnh của pool, `R`, byte kho (sống + chờ trả)."""
        return self.other + sum(self.pool) + self.scene + self.ledger

    def budgets(self):
        """(ngân sách GPU, CPU) đang đặt: chỉ để ghi lại và so BẰNG (`begin`, `signature`, `a9_verdict`)."""
        return self.budget, self.cpu_budget

    def totals(self, held, gpu=0, inst=0, drop=()):
        """`Accounting::totals` (`resource/mod.rs:511-525`), phép cộng DUY NHẤT của mô hình (issue #205 mục 1): `live =
        pending_instance + used_here + demand.instance`; tổng GPU = `reserved_gpu + held + live + demand.gpu` (không gồm
        `R` trừ khi `held` gồm nó; `reserved_gpu` nằm trong `other`); phía CPU: `reserved_cpu + live ≤ max_cpu_bytes`
        (lưới của kho là buffer GPU, không tốn CPU). `used_here` = `frame`. Trả (tổng GPU, CPU vừa). `drop`: đột biến bỏ
        đúng một số hạng ở một phía (`gpu_no_pending`; `cpu_no_reserved`, `cpu_no_pending`, `cpu_no_used_here`,
        `cpu_no_demand`)."""
        live = self.pending_instance + self.frame + inst
        gpu_total, cpu_total = held + live + gpu, self.reserved_cpu + live
        if "gpu_no_pending" in drop:
            gpu_total -= self.pending_instance
        for name, term in (("cpu_no_reserved", self.reserved_cpu), ("cpu_no_pending", self.pending_instance),
                           ("cpu_no_used_here", self.frame), ("cpu_no_demand", inst)) if drop else ():
            if name in drop:
                cpu_total -= term
        return gpu_total, cpu_total <= self.cpu_budget

    def within(self, held, gpu=0, inst=0, drop=()):
        """(GPU vừa, CPU vừa) khi giữ `held`: phép so DUY NHẤT của `totals` với `max_gpu_bytes`. Mọi phép nhận chỗ, phép
        đối chiếu với chuỗi kho tắt và bất biến "không cấp phát vượt" đi qua đây (kiểm tĩnh: `budget_offenders`)."""
        total, cpu_ok = self.totals(held, gpu, inst, drop)
        return total <= self.budget, cpu_ok

    def gpu_over_budget(self):
        """`Accounting::gpu_over_budget` (`resource/mod.rs:547-549`): chỉ phần giữ, không gồm `live`."""
        return self.held() > self.budget

    def fits(self, gpu=0, inst=0):
        """`Accounting::fits` (`resource/mod.rs:503-506`): `cpu_ok && gpu ≤ max_gpu_bytes` (fix10, review r10 mục 2:
        bản trước chỉ kiểm GPU). `gpu` = byte GPU cố định (`Demand::gpu`: lưới của mục kho mới), `inst` = byte instance
        (`Demand::instance`). Đột biến `no_cpu_limit`, `no_gpu_limit`: bỏ một phía; đột biến số hạng: `totals`."""
        gpu_ok, cpu_ok = self.within(self.held(), gpu, inst, self.mutations)
        return (cpu_ok or "no_cpu_limit" in self.mutations) and (gpu_ok or "no_gpu_limit" in self.mutations)

    def gpu_short(self, n):
        """`Accounting::gpu_short` (`resource/mod.rs:496-499`): phía GPU (gồm `R`) thiếu chỗ cho `n` byte instance."""
        return not self.within(self.held(), 0, n)[0]

    # --- thao tác của lần thử ------------------------------------------------------------------------------------
    def begin(self, window):
        # Fix11 (review r11 chặn): cờ vòng đời "ngân sách đặt trước begin": ngân sách (GPU, CPU) mà lần thử này mở với;
        # ca A.9 đòi ngân sách không đổi sau đó (`a9_verdict`), vì `set_budget` chỉ xảy ra giữa hai khung (I-F4 (c)).
        self.begun_with = self.budgets()
        self.in_attempt, self.frame, self.pinned, self.window = True, 0, set(), window
        self.evicted_in_attempt, self.uses, self.tentative = 0, {}, None
        self.path_free, self.pf_diverged = True, False
        if window and (self.entries or self.waves):
            self.learn()  # `poll(Poll)` mỗi lần vẽ khi kho có mục (sống hay chờ trả), độc lập GPU timing
        if self.gpu_over_budget():  # ngân sách vừa giảm (I-F4 (c)): chỉ mục trả ngay được
            for key in self.idle_releasable():
                if not self.gpu_over_budget():
                    break
                self.evict(key)

    def promote(self, key, size):
        """Nâng lên, theo thứ tự (sửa review r6 mục 5; I-F4 (b)): (1) TRẦN KHO trước: `byte kho + lưới > trần` thì thu hồi
        tự nguyện LRU mục rảnh trả ngay được tới khi vừa trần (thu hồi NỘI BỘ theo trần, ngoại lệ duy nhất của "không
        thả gì"; nó cũng giảm byte kho, tức `gpu_bytes_held`); vẫn không vừa trần ⇒ không nâng. (2) Rồi NGÂN SÁCH, không
        thả thêm gì (không ô pool, không `R`, không thu hồi thêm vì ngân sách): byte ngoài kho + byte kho (sau (1)) + byte
        khung đã nhận + lưới + 36 B ≤ ngân sách GPU VÀ (fix10, review r10 mục 2) phía CPU + byte khung đã nhận + 36 B ≤
        `max_cpu_bytes` (`Accounting::fits` với `Demand { gpu: lưới, instance: 36 }`); không vừa ⇒ không nâng, và mục
        đã thu hồi ở (1) không trở lại (thu hồi là thật; đếm `evict_then_refused`)."""
        return run_steps(self, "promote", {"key": key, "size": size, "evicted": 0})

    def promote__cap(self, ctx):
        size = ctx["size"]
        if self.ledger + size > self.cap:
            for k in self.idle_releasable():
                if self.ledger + size <= self.cap:
                    break
                self.evict(k)
                ctx["evicted"] += 1
        if self.ledger + size > self.cap:
            return self.refuse_promotion(ctx)

    def promote__budget(self, ctx):
        if not self.fits(ctx["size"], LONE_RECORD):
            return self.refuse_promotion(ctx)

    def promote__create(self, ctx):
        key, size = ctx["key"], ctx["size"]
        buffer = self.next_buffer
        self.next_buffer += 1
        self.buffers[buffer] = size
        # Lệnh tải lên của `create_buffer_init` đi cùng submit KẾ, nên `last_submit` = submitted + 1 ngay từ lúc tạo.
        self.entries[key] = [size, self.submitted + 1, self.submitted + 1, buffer, self.submitted + 1, self.epoch]
        self.ledger += size
        self.frame += LONE_RECORD
        self.pinned.add(key)
        self.stats["promoted"] += 1
        self.stats["evict_then_promote"] += 1 if ctx["evicted"] else 0
        return True

    def refuse_promotion(self, ctx):
        self.stats["refused"] += 1
        self.stats["evict_then_refused"] += 1 if ctx["evicted"] else 0
        return False

    def use(self, key):
        """Dùng một mục đã có TRƯỚC thao tác (không gọi sau `promote` thành công: `promote` đã nhận 36 B của nó). Fix10
        (review r10 mục 1, chặn; I-F4 (b)): ghim mục TRƯỚC, rồi phép nhận chỗ thường 36 B qua thang (thả ô rảnh, mục kho
        rảnh khác, `R`) như mọi primitive; chỉ từ chối khi thang không đủ. Từ chối ⇒ bỏ ghim vừa thêm (mục không được
        dùng ở lần thử); thu hồi đã làm không hoàn tác. Bản trước từ chối ngay khi chưa vừa, không chạy thang."""
        return run_steps(self, "use", {"key": key})

    def use__pin(self, ctx):
        ctx["new_pin"] = ctx["key"] not in self.pinned
        self.pinned.add(ctx["key"])

    def use__admit(self, ctx):
        ctx["ok"] = self.admit(LONE_RECORD)

    def use__settle(self, ctx):
        ok = bool(ctx.get("ok"))
        if not ok and ctx.get("new_pin"):
            self.pinned.discard(ctx["key"])
        return ok

    def admit(self, n):
        """Phép nhận chỗ thường `n` byte instance (bảng `admit`): vừa CPU và GPU ⇒ nhận; chỉ thiếu CPU ⇒ từ chối, không
        thả gì (thả byte GPU không giúp, `gpu/draw.rs:1740`, `gpu/admit.rs:134-137`); thiếu GPU ⇒ thang: (1) bậc ô rảnh
        của pool, (2) mục kho rảnh trả ngay được (LRU), (3) `R`, mỗi lần thả một thứ rồi xét lại từ đầu; (4) từ chối."""
        return run_steps(self, "admit", {"n": n})

    def admit__fits(self, ctx):
        if self.fits(0, ctx["n"]):
            self.frame += ctx["n"]
            return True

    def admit__gpu_short(self, ctx):
        if not self.gpu_short(ctx["n"]):
            return self.deny()

    def admit__pool(self, ctx):
        if self.pool:
            self.pool.pop(0)
            return AGAIN

    def admit__store(self, ctx):
        keys = self.idle_releasable()
        if keys:
            self.evict(keys[0])
            return AGAIN

    def admit__scene(self, ctx):
        if self.scene:
            self.scene = 0
            return AGAIN

    def admit__reject(self, ctx):
        return self.deny()

    def deny(self):
        self.over_budget += 1
        return False

    def step_check(self, op, step):
        """Bất biến phải giữ cả GIỮA các bước của một thao tác (fix10): GPU giữ thật ≤ sổ (không byte nào trả khi buffer
        còn sống), mốc kho ≤ mốc GPU xong, mọi khoá ghim có mục trong bảng tra. Vi phạm ghi `bad` (báo ở `check`)."""
        if self.bad is not None:
            return
        real = self.live_bytes() + sum(b for _, b in self.deferred)
        if real > self.ledger:
            self.bad = f"sau bước {op}.{step}: GPU giữ thật {real:,} B > sổ {self.ledger:,} B"
        elif self.completed > self.gpu_done:
            self.bad = f"sau bước {op}.{step}: mốc kho {self.completed} > mốc GPU xong {self.gpu_done}"
        elif not self.pinned <= self.entries.keys():
            self.bad = f"sau bước {op}.{step}: ghim khoá không có mục {sorted(self.pinned - self.entries.keys())}"

    def draw(self, key, size):
        """Một lần vẽ path đứng riêng có khoá `key`, lưới `size` B (ba trạng thái, sửa review r6): mục đã có thì dùng
        (36 B; review r4 mục 7: không cộng hai lần); chưa có thì thử nâng lên khi khoá có trong `prev` (I-F12 (a);
        `history=False`: luôn thử); không nâng thì vẽ không thường trú bằng phép nhận chỗ thường `lưới + 36` B (ghi khoá
        vào `cur` CHỈ khi được nhận chỗ); không vừa thì bị bỏ: không vẽ, không ghi lịch sử. Trả kết cục ("resident",
        "promoted", "drawn", "rejected"); bộ điều khiển không dùng giá trị này cho oracle (`classify_draw`)."""
        self.path_free = False
        self.tentative = None
        if key in self.entries:
            if not self.use(key):
                return self.reject(key)
            self.uses[key] = self.uses.get(key, 0) + 1
            self.tentative = (key, "resident", False)
            return "resident"
        candidate = not self.history or key in self.prev or self.mutation == "promote_first_frame"
        if candidate and self.promote(key, size):
            self.uses[key] = self.uses.get(key, 0) + 1
            self.tentative = (key, "promoted", False)
            return "promoted"
        if self.admit(size + LONE_RECORD):
            inserted = False
            if self.history and key not in self.cur and (len(self.cur) < self.cand_cap
                                                         or self.mutation == "no_candidate_cap"):
                self.cur.add(key)
                inserted = True
            elif self.history and key not in self.cur:
                self.cap_skipped += 1  # trần ứng viên: khoá sau đó (theo thứ tự vẽ) không ghi (3.1 mục 2)
            self.stats["drawn"] += 1
            self.tentative = (key, "drawn", inserted)
            return "drawn"
        return self.reject(key)

    def convert(self, key, n):
        """Path `key` (đứng riêng tạm, lần vẽ gần nhất của lần thử này) bị chuyển sang lượt nhiều path vì một path gộp
        vào: một phép nhận chỗ thường `n` B (phần chuyển + path gộp, 3.1 mục 0); không vừa thì path gộp bị bỏ, `key` vẫn
        đứng riêng (không đổi gì). Vừa thì (fix8, review r8 chặn): khoá rời `cur` nếu chính lần nhận chỗ đứng riêng tạm
        đã ghi nó; mục kho mà lần vẽ đó dùng hay vừa nâng bị thả (thả bắt buộc) khi không còn lần dùng nào khác trong
        lần thử. Lịch sử và kho khớp phân loại CUỐI; H1 không bao giờ nâng (D3)."""
        assert self.in_attempt and self.tentative is not None and self.tentative[0] == key
        ok = self.admit(n)
        if not ok:
            return ok
        _, outcome, inserted = self.tentative
        self.tentative = None
        if inserted and "convert_keeps_history" not in self.mutations:
            self.cur.discard(key)
        if outcome in ("resident", "promoted") and "convert_keeps_entry" not in self.mutations:
            early = "release_before_cut" in self.mutations and self.uses[key] == 1
            if early:
                self.drop_forced(key)  # đột biến: thả mục khi `PathDraw` của path trước còn giữ handle
            self.uses[key] -= 1  # cắt `PathDraw` của path trước: drop handle của mục (fix9)
            if self.uses[key] == 0:
                if not early:
                    self.drop_forced(key)  # rời bảng, drop buffer; byte trả ngay hay vào đợt `last_submit` (mục 2)
                self.stats["forced"] -= 1  # không phải thả bắt buộc của áp lực / lỗi scope: đếm riêng
                self.convert_released += 1
        return ok

    def reject(self, key):
        self.stats["rejected"] += 1
        if self.mutation == "record_rejected" and self.history:
            self.cur.add(key)  # đột biến (review r6): path không được vẽ vẫn vào lịch sử
        return "rejected"

    def reserve(self, n):
        """Phép nhận chỗ của primitive khác path (`admit`). Ở lần thử chưa vẽ path nào (list không path) so với chuỗi kho
        tắt (I-F3 (b) và I-F10 (c), review r5 mục 2). Issue #205 mục 1 (review r12): chuỗi kho tắt và phạm vi (b-i) dùng
        cùng `totals` với phép nhận chỗ; bản trước cộng tay và quên `pending_instance` ở phía GPU (đột biến
        `store_off_no_pending`, `scope_no_pending`)."""
        def drop(name):
            return ("gpu_no_pending",) if name in self.mutations else ()
        store_off = all(self.within(self.other, 0, n, drop("store_off_no_pending")))
        in_scope = (self.within(self.held(), 0, n, drop("scope_no_pending"))[0]
                    or (not self.waves and all(e[1] <= self.completed for e in self.entries.values())))
        ok = self.admit(n)
        if self.path_free and not self.pf_diverged and ok != store_off:
            self.pf_diverged = True  # hai chuỗi tách nhau; các phép nhận chỗ sau không còn so được
            if in_scope:
                self.bad = (f"I-F3 (b): list không path, ngân sách trong phạm vi mà kho {'nhận' if ok else 'bỏ'} "
                            f"còn chuỗi kho tắt {'nhận' if store_off else 'bỏ'}")
            else:
                self.stats["path_free_differs"] += 1  # I-F10 (c): byte kho GPU chưa xong, ngân sách sát
        elif self.path_free and in_scope:
            self.stats["path_free_in_scope"] += 1
        return ok

    def submit(self):
        self.submitted += 1
        s = self.submitted
        for key in self.pinned:
            self.entries[key][1] = s
            self.entries[key][2] = s
        if self.mutation == "refund_without_drop":
            self.kept = []  # commit của r3: drop buffer giữ trong `evicted_in_attempt` (GPU đã xong)
        if self.mutation == "cur_not_cleared":
            self.prev = set(self.cur)  # đột biến: `cur` không xoá, khoá của khung cũ còn là ứng viên
        else:
            self.prev, self.cur = self.cur, set()
        self.in_attempt, self.pinned, self.frame, self.uses, self.tentative = False, set(), 0, {}, None
        self.stats["submits"] += 1

    def discard(self):
        """Lần thử bị bỏ trước submit, CHỈ ở offscreen (atlas đầy, `discard_frame`, `offscreen.rs:811-826`; sửa review r6
        mục 3: cửa sổ luôn submit, 8.4 hàng 3): không hoàn tác thu hồi (mục mất là chi phí hiệu năng); mục tạo trong lần
        thử ở lại như mục thường (lệnh tải lên đi cùng submit kế); `cur` của lần thử bỏ, thế hệ lịch sử giữ."""
        assert not self.window, "cửa sổ không có lần thử bị bỏ"
        if self.mutation == "refund_without_drop":
            for key, entry in self.kept:  # rollback của r3
                self.entries[key] = entry
                self.buffers[entry[3]] = entry[0]
                self.ledger += entry[0]
            self.kept = []
        if self.mutation == "discard_swaps_history":
            self.prev, self.cur = self.cur, set()  # đột biến: lần thử bị bỏ vẫn đổi thế hệ
        else:
            self.cur = set()
        self.stats["lost_to_discard"] += self.evicted_in_attempt
        self.in_attempt, self.pinned, self.frame, self.uses, self.tentative = False, set(), 0, {}, None
        self.stats["discards"] += 1

    def scope_error(self):
        """Lỗi scope ở lần thử vừa submit: mọi mục tạo ở lần thử đó rời kho (bắt buộc)."""
        for key in [k for k, e in self.entries.items() if e[4] == self.submitted]:
            self.drop_forced(key)

    def pressure(self):
        for key in list(self.entries):
            self.drop_forced(key)
        self.clear_history()

    def attach_memory(self, ok):
        """`Gpu::attach_memory` (`gpu/context.rs:545-564`; ngoài lần vẽ; offscreen trong khoá GPU, `offscreen.rs:330`).
        Thiết kế (sửa review r6 mục 4): (1) TRƯỚC bước có thể lỗi (như `R`, `:548-551`): thả bắt buộc mọi mục (mục còn
        bay: byte vào đợt chờ trả của nó) và xoá lịch sử; (2) bỏ liên kết sổ cũ (drop `CacheLink` huỷ đăng ký,
        `memory/mod.rs:1049-1053`): sổ cũ không còn hàng `macon.path_gpu`; (3) byte chờ trả thuộc KHO, không thuộc sổ: ở
        lại byte kho (trần, `gpu_bytes_held`) và trả theo mốc như mọi đợt; (4) gắn được: báo sổ mới, đăng ký lười khi byte
        kho > 0; (5) lỗi (`:556-559`): kho rời mọi sổ, không báo ở đâu, byte chờ trả vẫn tính ở kho."""
        assert not self.in_attempt
        for key in list(self.entries):
            self.drop_forced(key)
        self.clear_history()
        pending = sum(self.waves.values())
        if not ok and self.mutation == "attach_fail_forgets_pending":
            self.ledger -= pending  # đột biến: rời sổ "như trước lần gắn đầu" xoá cả byte GPU chưa xong
            self.waves = {}
        self.linked, self.registered, self.reported = ok, False, 0
        self.stats["attaches"] += 1
        self.stats["attach_failures"] += not ok
        self.stats["attach_pending"] += pending > 0

    def device_loss(self):
        """Mất device (sửa review r4): device huỷ mọi tài nguyên, không lệnh nào còn bay. Thả MỌI mục sống, kể cả mục
        tạo ở lần thử chưa submit (`last_submit = submitted + 1`), và xoá MỌI đợt chờ trả; sổ về 0 ngay. Lần thử đang
        dở (nếu có) bị bỏ, không submit (`lost_attempt`)."""
        abandon = self.in_attempt and self.mutation != "loss_releases_before_abandon"
        if abandon:  # bỏ lần thử đang dở TRƯỚC: drop mọi `PathDraw` (handle ngoài bảng tra) rồi mới thả kho (fix9)
            self.in_attempt, self.pinned, self.frame, self.uses, self.tentative = False, set(), 0, {}, None
        if self.mutation == "device_loss_keeps_unsubmitted":
            self.gpu_done = self.completed = self.submitted
            self.deferred = []
            self.release_waves()
            for key in list(self.entries):
                self.drop_forced(key)
        else:
            for key, entry in list(self.entries.items()):
                self.lend_check(key)
                self.stats["lost_unsubmitted"] += entry[1] > self.submitted
                del self.buffers[entry[3]]
                self.ledger -= entry[0]
            for wave in list(self.waves):
                self.ledger -= self.waves.pop(wave)
            self.entries, self.deferred = {}, []
            self.gpu_done = self.completed = self.submitted
        self.epoch += 1
        self.clear_history()
        self.stats["device_losses"] += 1
        if abandon or self.in_attempt:
            self.in_attempt, self.pinned, self.frame, self.uses, self.tentative = False, set(), 0, {}, None
            self.stats["lost_attempts"] += 1


# --- bộ điều khiển: thao tác qua kho, rồi báo oracle sự kiện thô (kho không biết oracle) ------------------------------
ALLOCATING = ("resident", "promoted", "drawn")


def classify_draw(frame_before, had_entry, store, key, size):
    """Kết cục của một lần vẽ path đứng riêng, suy CHỈ từ thay đổi tài nguyên quan sát được (không đọc nhánh của `draw`
    hay lịch sử): byte khung tăng 36 B và khoá có mục ⇒ dùng mục có sẵn ("resident") hay mục vừa sinh ("promoted");
    tăng `lưới + 36` B và khoá không có mục ⇒ vẽ không thường trú ("drawn"); không tăng, mục không đổi ⇒ bị bỏ
    ("rejected"); khác ⇒ None (oracle báo lỗi)."""
    grown, has = store.frame - frame_before, key in store.entries
    if grown == 0 and has == had_entry:
        return "rejected"
    if grown == LONE_RECORD and has:
        return "resident" if had_entry else "promoted"
    if grown == size + LONE_RECORD and not has and not had_entry:
        return "drawn"
    return None


def act_begin(store, window):
    store.begin(window)
    store.oracle.begin()


def act_draw(store, key, size):
    """Vẽ path đứng riêng `key` qua kho, rồi báo oracle kết cục quan sát được. Trả kết cục."""
    frame, had = store.frame, key in store.entries
    store.draw(key, size)
    outcome = classify_draw(frame, had, store, key, size)
    store.oracle.observe(key, outcome)
    return outcome


def act_convert(store, key, n):
    """Path gộp vào lượt có đúng path `key`: `key` chuyển sang mã hoá nhiều path. Vừa chỗ thì báo oracle sự kiện thô
    "chuyển" cùng điều quan sát được (kho còn mục của `key` không; fix8, 3.1 mục 0)."""
    ok = store.convert(key, n)
    if ok:
        store.oracle.convert(key, key in store.entries)
    return ok


def act_submit(store):
    store.submit()
    store.oracle.submit()


def act_discard(store):
    store.discard()
    store.oracle.discard()


def act_pressure(store):
    store.pressure()
    store.oracle.clear()


def act_device_loss(store):
    store.device_loss()
    store.oracle.clear()


def act_attach(store, ok):
    store.attach_memory(ok)
    store.oracle.clear()


def store_size(key):
    gen, k = key
    return (1 + (3 * k + gen) % 4) * MIB


def run_store(seed, mutation=None, ops=STORE_OPS, history=False, cand_cap=MAX_PROMOTION_CANDIDATES):
    """Một chuỗi thao tác ngẫu nhiên; kiểm mọi bất biến SAU MỖI thao tác. `history=False`: lịch sử trừu tượng hoá (vẽ =
    thử nâng lên trước; 8 khoá mỗi thế hệ cỡ đích); `True`: lịch sử `prev`/`cur` và oracle I-F12 (a), 3 khoá mỗi thế hệ
    (nâng lên cần cùng khoá ở hai khung đã submit liên tiếp). `cand_cap`: trần ứng viên (mặc định không chạm). Trả
    (thống kê, lỗi đầu tiên hay None, mô hình cuối)."""
    rng = SplitMix(seed)
    store = StoreModel(8 * MIB, 14 * MIB, mutation, history, cand_cap)
    keys = 3 if history else 8
    gen = 0
    try:
        for step in range(ops):
            if store.in_attempt:
                pick = rng.below(100)
                key = (gen, rng.below(keys))
                if pick < 30:
                    op = "vẽ path đứng riêng (dùng, nâng lên, không thường trú hay bị bỏ)"
                    allocated = act_draw(store, key, store_size(key)) in ALLOCATING
                elif pick < 33:
                    op, allocated = "mất device giữa lần thử", False
                    act_device_loss(store)
                elif pick < 45:
                    op = "nhận chỗ"
                    allocated = store.reserve((1 + rng.below(4)) * MIB)
                elif pick < 75:
                    op, allocated = "submit", False
                    act_submit(store)
                    if store.window:
                        pass  # callback `on_submitted_work_done(s)` đã đăng ký; tới khi `poll` kế
                    elif rng.below(4) != 0:
                        store.wait()  # offscreen: `read_back` thành công; còn lại là `Err` vẫn submit, không chờ
                    if rng.below(20) == 0:
                        op = "submit + lỗi scope"
                        store.scope_error()
                elif pick < 90 and not store.window:
                    op, allocated = "lần thử bị bỏ (offscreen)", False
                    act_discard(store)
                elif pick < 95 and not store.window:
                    op, allocated = "reclaim_textures (thang ngân sách của đích)", False
                    store.reclaim_textures()
                else:
                    op, allocated = "GPU tiến", False
                    store.gpu_progress(rng)
            else:
                pick = rng.below(100)
                allocated = False
                if pick < 60:
                    op = "bắt đầu lần vẽ"
                    act_begin(store, window=rng.below(2) == 0)
                elif pick < 70:
                    op = "GPU tiến"
                    store.gpu_progress(rng)
                elif pick < 77:
                    op = "set_budget"
                    store.budget = (6 + 4 * rng.below(4)) * MIB
                elif pick < 84:
                    op = "tài nguyên khác"
                    store.other = rng.below(7) * MIB
                elif pick < 89:
                    op = "đổi cỡ đích"
                    gen += 1
                elif pick < 93:
                    op = "áp lực"
                    act_pressure(store)
                elif pick < 96:
                    ok = rng.below(2) == 0
                    op = "attach_memory " + ("gắn được" if ok else "lỗi")
                    act_attach(store, ok)
                elif pick < 98:
                    op = "huỷ texture của ứng dụng"
                    store.tex_pending = True
                else:
                    op = "mất device"
                    act_device_loss(store)
            store.report()
            store.check(step, op, allocated)
    except Violation as v:
        return store.stats, str(v), store
    return store.stats, None, store


# Bảng chữ của phép duyệt vét cạn (A.6): mọi chuỗi thao tác hợp lệ dài ≤ `STORE_ENUM_DEPTH` từ kho rỗng. Ba khoá cỡ 4,
# 4, 2 MiB trên trần 8 MiB, ngân sách 14 MiB (giảm còn 6 MiB): đủ để thu hồi lấy chỗ, từ chối, thang ngân sách, chờ trả,
# path bị bỏ vì ngân sách.
STORE_ENUM_DEPTH = 10
ENUM_SIZES = {"A": 4 * MIB, "B": 4 * MIB, "C": 2 * MIB}


def enum_ops(store):
    """Thao tác hợp lệ ở trạng thái `store`: (tên, hàm nhận bản sao, có cấp phát không). Lần thử bị bỏ, đọc ngược và
    `reclaim_textures` chỉ có ở lần thử offscreen (`discard_frame`, `read_back`, thang ngân sách của đích
    `offscreen.rs:761`; sửa review r6 mục 3); cửa sổ không chờ GPU và luôn submit. Đổi sổ chỉ ngoài lần thử."""
    if store.in_attempt:
        ops = [(f"vẽ {k}", (lambda s, k=k: act_draw(s, k, ENUM_SIZES[k]) in ALLOCATING), True) for k in ENUM_SIZES]
        ops += [("nhận chỗ 2 MiB", lambda s: s.reserve(2 * MIB), True),
                ("submit", act_submit, False),
                ("submit + lỗi scope", lambda s: (act_submit(s), s.scope_error()), False),
                ("mất device", act_device_loss, False)]
        if store.converts and store.tentative is not None:  # (C): path gộp vào chuyển path đứng riêng tạm vừa vẽ
            ops.append(("chuyển", lambda s: act_convert(s, s.tentative[0], 2 * MIB), True))
        if not store.window:  # cửa sổ không bao giờ chờ GPU (Q-F1) và không bỏ lần thử (8.4 hàng 3)
            ops += [("lần thử bị bỏ", act_discard, False),
                    ("submit + đọc ngược", lambda s: (act_submit(s), s.wait()), False),
                    ("reclaim_textures", lambda s: s.reclaim_textures(), False)]
    else:
        ops = [("bắt đầu (cửa sổ)", lambda s: act_begin(s, True), False),
               ("bắt đầu (offscreen)", lambda s: act_begin(s, False), False),
               ("áp lực", act_pressure, False),
               ("gắn sổ mới", lambda s: act_attach(s, True), False),
               ("gắn sổ lỗi", lambda s: act_attach(s, False), False),
               ("huỷ texture", lambda s: setattr(s, "tex_pending", True), False),
               ("ngân sách 6 MiB", lambda s: setattr(s, "budget", 6 * MIB), False),
               ("mất device", act_device_loss, False)]
    ops.append(("GPU tiến 1", lambda s: setattr(s, "gpu_done", min(s.submitted, s.gpu_done + 1))
                or setattr(s, "deferred", [(t, b) for t, b in s.deferred if t > s.gpu_done]), False))
    return ops


def enumerate_store(mutation=None, depth=STORE_ENUM_DEPTH, history=False, cand_cap=MAX_PROMOTION_CANDIDATES,
                    converts=False):
    """Duyệt theo chiều rộng MỌI chuỗi thao tác của `enum_ops` dài ≤ `depth` từ kho rỗng; trạng thái trùng ở cùng độ sâu
    gộp lại (bất biến chỉ phụ thuộc trạng thái) nhưng vẫn đếm số chuỗi. Kiểm mọi bất biến sau mỗi thao tác.
    `history=False`: lịch sử trừu tượng hoá (vẽ = thử nâng lên trước); `True`: lịch sử `prev`/`cur` và oracle I-F12 (a).
    `converts=True` (fix9, bảng (C)): thêm phép chuyển sau mỗi lần vẽ đứng riêng tạm; `cand_cap`: trần ứng viên.
    Trả (số chuỗi, số trạng thái khác nhau đã mở, số bước chuyển đã kiểm, chuỗi phản ví dụ ngắn nhất hay None)."""
    root = StoreModel(8 * MIB, 14 * MIB, mutation, history, cand_cap, converts)
    layer = {root.signature(): (root, 1, ())}
    sequences, seen, steps = 0, set(), 0
    for _ in range(depth):
        nxt = {}
        for state, count, path in layer.values():
            seen.add(state.signature())
            for name, op, allocated in enum_ops(state):
                s = state.clone()
                did = op(s)
                steps += 1
                s.report()
                try:
                    s.check(len(path), name, allocated and did is True)
                except Violation:
                    return sequences + count, len(seen), steps, path + (name,)
                sig = s.signature()
                if sig in nxt:
                    nxt[sig] = (nxt[sig][0], nxt[sig][1] + count, nxt[sig][2])
                else:
                    nxt[sig] = (s, count, path + (name,))
                sequences += count
        layer = nxt
    return sequences, len(seen), steps, None


# Mọi thứ tự của ba thao tác "nâng lên", "lần thử bị bỏ", "mất device" (review r4), mỗi thao tác cần đúng một lần vào
# lần thử: nâng lên và lần thử bị bỏ ở trong lần thử, mất device ở trong hay ngoài lần thử. Chuỗi cụ thể chạy trên cả thiết
# kế và đột biến; phép duyệt vét cạn phủ chúng (độ sâu ≤ 4 mỗi chuỗi).
def ordering_scenarios():
    import itertools
    out = []
    for order in itertools.permutations(("nâng lên", "bỏ", "mất device")):
        for loss_inside in (True, False):
            seq, inside = [], False
            for op in order:
                needs_attempt = op != "mất device" or loss_inside
                if needs_attempt and not inside:
                    seq.append("bắt đầu")
                    inside = True
                if not needs_attempt and inside:
                    seq.append("submit")  # kết thúc lần thử mà không dùng "bỏ" (thao tác đó có chỗ riêng trong thứ tự)
                    inside = False
                seq.append(op)
                inside = inside and op == "nâng lên"
            out.append((order, loss_inside, tuple(seq)))
    return out


ORDERING_PREFIX = ("bắt đầu", "vẽ A không thường trú", "submit")  # A vào `prev`: "nâng lên" kế tiếp hợp lệ (I-F12 (a))


def run_ordering(seq, mutation=None):
    """Chạy `ORDERING_PREFIX` rồi một chuỗi của `ordering_scenarios` (lần thử offscreen); trả lỗi bất biến đầu tiên hay
    None, và sổ cuối."""
    s = StoreModel(8 * MIB, 14 * MIB, mutation)
    acts = {"bắt đầu": lambda: act_begin(s, False), "nâng lên": lambda: act_draw(s, "A", 4 * MIB),
            "bỏ": lambda: act_discard(s), "submit": lambda: act_submit(s), "mất device": lambda: act_device_loss(s),
            "vẽ A không thường trú": lambda: act_draw(s, "A", 4 * MIB)}
    try:
        for n, op in enumerate(ORDERING_PREFIX + seq):
            acts[op]()
            s.report()
            s.check(n, op)
    except Violation as v:
        return str(v), s.ledger
    return None, s.ledger


def codex_r3_scenario(mutation):
    """Ví dụ của review r3: kho đầy 8 MiB (hai mục 4 MiB, GPU đã xong), lần thử mới nâng một mục 4 MiB (phải thu hồi một
    mục). Trả (byte buffer GPU đang sống, sổ) ngay sau khi nâng lên, trước submit. Ví dụ DỰNG trạng thái bằng `promote`
    trực tiếp (bỏ qua lịch sử): nó chỉ về thu hồi trong lần thử, không về luật nâng lên."""
    store = StoreModel(8 * MIB, 64 * MIB, mutation)
    store.begin(window=False)
    store.promote((0, 0), 4 * MIB)
    store.promote((0, 1), 4 * MIB)
    store.submit()
    store.wait()
    store.begin(window=False)
    store.promote((0, 2), 4 * MIB)
    return store.live_bytes(), store.ledger


def rejected_scenario(first_budget, mutation=None, compare=True):
    """Sửa review r6 (chặn): path bị bỏ vì ngân sách không vào lịch sử, không thành ứng viên ở khung sau. Offscreen, path A
    lưới 4 MiB (khung không thường trú cần thêm 36 B). Khung 1 với ngân sách `first_budget`, khung 2 và 3 với 14 MiB; mỗi
    khung: bắt đầu, vẽ A, submit (đọc ngược khi khung vẽ được A, như `render` `Ok`; khung bỏ A là `Err(Budget)` vẫn submit,
    không đọc ngược). `compare=False`: tắt phép so `prev`/`cur` với oracle, chỉ còn luật nâng lên của oracle. Trả (kết cục
    ba lần vẽ, `prev` sau khung 1, (thao tác, lỗi) đầu tiên hay None)."""
    s = StoreModel(8 * MIB, first_budget, mutation)
    s.oracle.compare = compare
    outcomes, prev1, step = [], None, 0
    try:
        for frame in range(3):
            if frame == 1:
                s.budget = 14 * MIB
            for name, op in (("bắt đầu", lambda: act_begin(s, False)),
                             ("vẽ A", lambda: outcomes.append(act_draw(s, "A", 4 * MIB))),
                             ("submit", lambda: act_submit(s))):
                op()
                if name == "submit" and outcomes[-1] != "rejected":
                    s.wait()
                s.report()
                s.check(step, f"khung {frame + 1}, {name}", name == "vẽ A" and outcomes[-1] in ALLOCATING)
                step += 1
            if frame == 0:
                prev1 = tuple(sorted(s.prev))
    except Violation as v:
        return tuple(outcomes), prev1, str(v)
    return tuple(outcomes), prev1, None


def path_free_scenario(window, budget, mutation=None, read_back=True):
    """I-F3 (b) giao I-F10 (c) (review r5 mục 2): kho có một mục 4 MiB (nâng ở khung trước), rồi một list không path xin
    2 MiB. Cửa sổ: lần chờ duy nhất là `poll`, GPU chưa xong ⇒ mục còn bay; offscreen: `read_back` đã chờ, trừ khi lần
    `render` trước trả `Err` (vẫn submit, không `read_back`: `read_back=False`, review r7 mục 3) ⇒ mục còn bay như cửa
    sổ. Trả (kho nhận, chuỗi kho tắt nhận, sổ kho sau)."""
    store = StoreModel(8 * MIB, 64 * MIB, mutation, history=False)
    act_begin(store, window)
    act_draw(store, "A", 4 * MIB)
    act_submit(store)
    if not window and read_back:
        store.wait()
    store.budget = budget
    act_begin(store, window)
    ok = store.reserve(2 * MIB)
    store.report()
    store.check(0, "list không path")
    return ok, 2 * MIB <= budget, store.ledger


def frames_scenario(frames, mutation=None, cand_cap=MAX_PROMOTION_CANDIDATES):
    """Chuỗi khung offscreen (mỗi khung: bắt đầu, các thao tác, submit, `read_back`); lịch sử `prev`/`cur` so oracle sau
    MỖI thao tác. `frames`: danh sách khung, mỗi khung là danh sách ("vẽ", khoá, MiB) hay ("chuyển", khoá, MiB). Trả
    (kết cục mọi lần vẽ theo khung, mục kho và sổ sau mỗi khung, (thao tác, lỗi) đầu tiên hay None)."""
    s = StoreModel(8 * MIB, 14 * MIB, mutation, True, cand_cap)
    outcomes, after, step = [], [], 0
    try:
        for f, ops in enumerate(frames):
            act_begin(s, False)
            got = []
            for op, key, mib in ops:
                if op == "vẽ":
                    got.append(act_draw(s, key, mib * MIB))
                    allocated = got[-1] in ALLOCATING
                else:
                    allocated = act_convert(s, key, mib * MIB)
                s.report()
                s.check(step, f"khung {f + 1}, {op} {key}", allocated)
                step += 1
            act_submit(s)
            s.wait()
            s.report()
            s.check(step, f"khung {f + 1}, submit")
            step += 1
            outcomes.append(tuple(got))
            after.append((tuple(sorted(s.entries)), s.ledger))
    except Violation as v:
        return tuple(outcomes), tuple(after), str(v).split(":")[0]
    return tuple(outcomes), tuple(after), None


# Review r7 mục 2, fix8 (review r8 chặn): path A (4 MiB) đứng riêng tạm rồi bị chuyển sang lượt nhiều path (một path
# gộp vào; phần chuyển + path gộp 2 MiB) ở khung 1 hay khung 2, ba khung liên tiếp. Luật fix8 (3.1 mục 0): phép nhận
# chỗ và phép nâng lên dùng phân loại TẠM; phép chuyển xoá khoá mà lần nhận chỗ đó ghi vào `cur` và thả mục mà nó dùng
# hay vừa nâng, nên lịch sử và kho theo phân loại CUỐI. Đột biến: `convert_keeps_history`, `convert_keeps_entry`.
CONVERT_MUTATIONS = ("convert_keeps_history", "convert_keeps_entry")
CONVERT_CASES = {
    "chuyển ở khung 1": [[("vẽ", "A", 4), ("chuyển", "A", 2)], [("vẽ", "A", 4)], [("vẽ", "A", 4)]],
    "chuyển ở khung 2": [[("vẽ", "A", 4)], [("vẽ", "A", 4), ("chuyển", "A", 2)], [("vẽ", "A", 4)]],
    "chuyển ở khung 1 và 2": [[("vẽ", "A", 4), ("chuyển", "A", 2)], [("vẽ", "A", 4), ("chuyển", "A", 2)],
                              [("vẽ", "A", 4)]],
}
# Review r7 mục 4: trần ứng viên 2 (tham số hoá) trên ba khoá 1 MiB, hai khung: khung 1 ghi A, B, bỏ C (trần); khung 2
# nâng A, B, vẽ C không thường trú.
CAP_CASE = [[("vẽ", "A", 1), ("vẽ", "B", 1), ("vẽ", "C", 1)], [("vẽ", "A", 1), ("vẽ", "B", 1), ("vẽ", "C", 1)]]
CAP_SMALL = 2
# Fix9 (review r9 mục 3 và lớp lỗi "giới hạn chỉ kiểm ở đường đã nghĩ tới"): bảng (C) = lịch sử prev/cur như (H) cộng
# phép chuyển sau mỗi lần vẽ đứng riêng tạm và trần ứng viên nhỏ `CAP_SMALL`, vét cạn ≤ `CONVERT_ENUM_DEPTH` thao tác.
CONVERT_ENUM_DEPTH = 9
C_MUTATIONS = ("release_before_cut", "loss_releases_before_abandon", "convert_keeps_history", "convert_keeps_entry",
               "no_candidate_cap")


LEDGER_MUTATIONS = ("refund_without_drop", "device_loss_keeps_unsubmitted", "mark_on_ok_false", "ladder_skips_store",
                    "attach_fail_forgets_pending", "register_on_entries_only")
HISTORY_MUTATIONS = ("promote_first_frame", "cur_not_cleared", "discard_swaps_history", "record_rejected")
HISTORY_ENUM_DEPTH = 11


def random_runs(mutation=None, history=False, cand_cap=MAX_PROMOTION_CANDIDATES):
    """Mọi hạt giống; trả (tổng thống kê, số hạt giống có vi phạm, vi phạm đầu tiên). `cand_cap` khác mặc định: thêm
    `cap_skipped` (số lần vẽ không thường trú mà khoá không ghi vì trần) vào tổng."""
    totals, detected, first = {}, 0, None
    for seed in STORE_SEEDS:
        stats, err, store = run_store(seed, mutation, history=history, cand_cap=cand_cap)
        if err:
            detected += 1
            first = first or (seed, err)
        for k, v in stats.items():
            totals[k] = totals.get(k, 0) + v
        if cand_cap != MAX_PROMOTION_CANDIDATES:
            totals["cap_skipped"] = totals.get("cap_skipped", 0) + store.cap_skipped
    return totals, detected, first


def part_a6(out, reg):
    out.append("## A.6 Mô hình tham chiếu ngẫu nhiên của kho và sổ (3.1 mục 2; bất biến kiểm sau MỖI thao tác)")
    seeds = f"{STORE_SEEDS[0]}..{STORE_SEEDS[-1]}"
    reg["a6.seeds"] = len(STORE_SEEDS)
    reg["a6.ops"] = len(STORE_SEEDS) * STORE_OPS
    for history, tag in ((False, ""), (True, "h.")):
        totals, detected, first = random_runs(history=history)
        if detected:
            raise SystemExit(f"LỖI mô hình kho (lịch sử: {history}), hạt giống {first[0]}: {first[1]}")
        for k, v in totals.items():
            reg[f"a6.{tag}{k}"] = v
        label = ("lịch sử prev/cur, 3 khoá mỗi thế hệ" if history
                 else "lịch sử trừu tượng hoá: vẽ = thử nâng lên, 8 khoá mỗi thế hệ")
        out.append(f"- ngẫu nhiên ({label}): hạt giống SplitMix64 {seeds} ({len(STORE_SEEDS)} chuỗi × {STORE_OPS:,} thao "
                   f"tác = {len(STORE_SEEDS) * STORE_OPS:,}); trần kho 8 MiB; vi phạm: 0")
        out.append(f"  đã chạy: nâng lên {totals['promoted']:,} (có thu hồi để lấy chỗ: {totals['evict_then_promote']:,}), "
                   f"thu hồi tự nguyện {totals['voluntary']:,}, thả bắt buộc {totals['forced']:,} (vào chờ trả: "
                   f"{totals['pending']:,}), đợt chờ trả đã trả {totals['waves_released']:,}, submit {totals['submits']:,}, "
                   f"lần thử bị bỏ {totals['discards']:,} (mục mất vì thu hồi trong lần thử bị bỏ: "
                   f"{totals['lost_to_discard']:,}), không nâng được {totals['refused']:,} (sau khi đã thu hồi theo trần "
                   f"kho: {totals['evict_then_refused']:,}), vẽ không thường trú {totals['drawn']:,}, bị bỏ vì ngân sách "
                   f"{totals['rejected']:,}, mất device "
                   f"{totals['device_losses']:,} (giữa lần thử: {totals['lost_attempts']:,}; mục chưa submit bị thả: "
                   f"{totals['lost_unsubmitted']:,}), reclaim_textures Ok(false) không chờ {totals['reclaim_ok_false']:,} "
                   f"/ có chờ {totals['reclaim_waited']:,}, attach_memory {totals['attaches']:,} (lỗi: "
                   f"{totals['attach_failures']:,}; còn byte chờ trả lúc đổi sổ: {totals['attach_pending']:,}), list "
                   f"không path: nhận chỗ trong phạm vi I-F3 (b) "
                   f"{totals['path_free_in_scope']:,}, khác chuỗi kho tắt ngoài phạm vi (I-F10 (c)) "
                   f"{totals['path_free_differs']:,}")
    labels = {"refund_without_drop": "thu hồi trả byte mà không drop buffer (cơ chế evicted_in_attempt của r3)",
              "device_loss_keeps_unsubmitted": "mất device bỏ sót mục chưa submit (bản fix3, review r4)",
              "mark_on_ok_false": "đặt mốc completed khi reclaim_textures trả Ok(false) không chờ GPU (review r5)",
              "ladder_skips_store": "thang ngân sách không thả mục kho (I-F3 (b), review r5)",
              "promote_first_frame": "nâng lên ngay khung đầu (review r5)",
              "cur_not_cleared": "submit không xoá cur: bỏ qua một khung vẫn nâng (PF-18)",
              "discard_swaps_history": "lần thử bị bỏ vẫn đổi thế hệ lịch sử (PF-20)",
              "record_rejected": "path bị bỏ vì ngân sách vẫn ghi vào lịch sử (review r6, PF-27)",
              "attach_fail_forgets_pending": "attach_memory lỗi xoá byte chờ trả khỏi kho (review r6, PF-28)",
              "register_on_entries_only": "kho chỉ đăng ký sổ mới khi có mục (review r6, PF-28)"}
    for mutation in LEDGER_MUTATIONS + HISTORY_MUTATIONS:
        _, detected, first = random_runs(mutation, history=mutation in HISTORY_MUTATIONS)
        reg[f"a6.mut.{mutation}"] = detected
        out.append(f"- đột biến '{labels[mutation]}': bắt ở {detected}/{len(STORE_SEEDS)} hạt giống; đầu tiên: hạt giống "
                   f"{first[0]}, {first[1]}")
    # Duyệt vét cạn mọi chuỗi thao tác (mọi thứ tự, gồm nâng lên → lần thử bị bỏ → mất device), hai bảng chữ trạng thái.
    alphabet = ("vẽ A/B/C 4/4/2 MiB (dùng, nâng lên, không thường trú hay bị bỏ), nhận chỗ, submit, submit + lỗi scope, "
                "lần thử bị bỏ, submit + đọc ngược và reclaim_textures (ba thao tác chỉ ở lần thử offscreen), mất device "
                "trong và ngoài lần thử, bắt đầu cửa sổ/offscreen, áp lực, gắn sổ mới, gắn sổ lỗi, huỷ texture, giảm ngân "
                "sách, GPU tiến")
    for history, depth, tag, label in ((False, STORE_ENUM_DEPTH, "", "lịch sử trừu tượng hoá"),
                                       (True, HISTORY_ENUM_DEPTH, "h.", "lịch sử prev/cur")):
        seqs, states, steps, bad = enumerate_store(depth=depth, history=history)
        reg.update({f"a6.enum.{tag}depth": depth, f"a6.enum.{tag}sequences": seqs, f"a6.enum.{tag}states": states,
                    f"a6.enum.{tag}steps": steps, f"a6.enum.{tag}violation": bad})
        out.append(f"- duyệt vét cạn ({label}) mọi chuỗi ≤ {depth} thao tác từ kho rỗng (bảng chữ: {alphabet}): "
                   f"{seqs:,} chuỗi, {states:,} trạng thái khác nhau, {steps:,} bước chuyển kiểm; vi phạm: {bad}")
        for mutation in HISTORY_MUTATIONS if history else LEDGER_MUTATIONS:
            m_bad = enumerate_store(mutation, depth, history)[3]
            reg[f"a6.enum.mut.{mutation}"] = m_bad
            out.append(f"  đột biến '{mutation}': phản ví dụ ngắn nhất {' → '.join(m_bad) if m_bad else None}")
    caught, total, codex = 0, 0, None
    for order, inside, seq in ordering_scenarios():
        err, ledger = run_ordering(seq)
        if err or ledger != 0 and seq[-1] == "mất device":
            raise SystemExit(f"LỖI mô hình kho, thứ tự {seq}: {err}, sổ {ledger}")
        m_err, m_ledger = run_ordering(seq, "device_loss_keeps_unsubmitted")
        total += 1
        caught += m_err is not None
        if seq == ("bắt đầu", "nâng lên", "bỏ", "mất device"):
            codex = (ledger, m_ledger, m_err is not None)
    reg.update({"a6.order.total": total, "a6.order.mut_caught": caught, "a6.order.codex": codex})
    out.append(f"- mọi thứ tự của nâng lên, lần thử bị bỏ, mất device (mất device trong hay ngoài lần thử; mở đầu "
               f"{' → '.join(ORDERING_PREFIX)} để A có trong prev): {total} chuỗi, thiết kế: 0 vi phạm; đột biến 'mất "
               f"device bỏ sót mục chưa submit' bị bắt ở {caught}/{total} (các chuỗi còn mục chưa submit lúc mất device); "
               f"ví dụ review r4 (bắt đầu → nâng lên 4 MiB → bỏ → mất device): thiết kế sổ {codex[0]:,} B, đột biến sổ "
               f"{codex[1]:,} B, bắt: {codex[2]}")
    # Review r6 (chặn): path bị bỏ ở khung 1 (ngân sách 0 B, thiếu 1 B) không vào lịch sử; ngân sách đủ thì vào.
    short = 4 * MIB + LONE_RECORD
    rej = []
    for label, budget in (("0 B", 0), ("thiếu 1 B", short - 1), ("đủ", short)):
        outcomes, prev1, err = rejected_scenario(budget)
        if err:
            raise SystemExit(f"LỖI mô hình kho, ca path bị bỏ {label}: {err}")
        caught = rejected_scenario(budget, "record_rejected")[2]
        alone = rejected_scenario(budget, "record_rejected", compare=False)[2]
        rej.append((label, outcomes, prev1, caught, alone))
    reg["a6.reject_case"] = tuple((label, outcomes, prev1) for label, outcomes, prev1, _, _ in rej)
    reg["a6.reject_case.mut"] = tuple((caught.split(":")[0] if caught else None, alone.split(":")[0] if alone else None)
                                   for _, _, _, caught, alone in rej)
    out.append("- path A (lưới 4 MiB) bị bỏ vì ngân sách ở khung 1 (offscreen; khung 2, 3 đủ ngân sách; review r6): "
               + "; ".join(f"ngân sách khung 1 {label}: kết cục ba khung {' → '.join(o)}, prev sau khung 1 "
                           f"{list(p)}; đột biến record_rejected bắt ở {c.split(':')[0] if c else None}, khi tắt phép so "
                           f"lịch sử với oracle bắt ở {a.split(':')[0] if a else None}"
                           for label, o, p, c, a in rej))
    live_mut, ledger_mut = codex_r3_scenario("refund_without_drop")
    live_ok, ledger_ok = codex_r3_scenario(None)
    reg.update({"a6.r3.live_mut": live_mut, "a6.r3.ledger_mut": ledger_mut, "a6.r3.live_ok": live_ok,
                "a6.r3.ledger_ok": ledger_ok})
    out.append(f"- ví dụ review r3 (kho 8 MiB, thu hồi một mục 4 MiB rồi nâng một mục 4 MiB trong cùng lần thử): "
               f"đột biến giữ {live_mut:,} B buffer, sổ {ledger_mut:,} B; thiết kế fix3 giữ {live_ok:,} B, sổ "
               f"{ledger_ok:,} B")
    cases = (("cửa sổ, mục còn bay, ngân sách 6 MiB (đủ chứa kho, b-i)", True, 6 * MIB, True),
             ("cửa sổ, mục còn bay, ngân sách 6 MiB − 1 B (ngoài phạm vi, I-F10 (c))", True, 6 * MIB - 1, True),
             ("offscreen sau read_back, ngân sách 6 MiB − 1 B (mục trả ngay được, b-ii)", False, 6 * MIB - 1, True),
             ("offscreen sau render Err (submit, không read_back), ngân sách 6 MiB (đủ chứa kho, b-i)", False,
              6 * MIB, False),
             ("offscreen sau render Err, ngân sách 6 MiB − 1 B (mục còn bay, ngoài phạm vi, I-F10 (c))", False,
              6 * MIB - 1, False))
    pf = tuple(path_free_scenario(window, budget, read_back=rb) for _, window, budget, rb in cases)
    reg["a6.path_free"] = pf
    out.append("- list không path xin 2 MiB sau khi kho có một mục 4 MiB (I-F3 (b) giao I-F10 (c)): "
               + "; ".join(f"{label}: kho {'nhận' if ok else 'bỏ'}, chuỗi kho tắt {'nhận' if off else 'bỏ'}, sổ kho "
                           f"{ledger:,} B" for (label, _, _, _), (ok, off, ledger) in zip(cases, pf)))
    # Review r7 mục 2, fix8 (review r8 chặn): chuyển path đứng riêng tạm sang lượt nhiều path giữa hai khung (3.1 mục 0).
    conv = {}
    for name, frames in CONVERT_CASES.items():
        outcomes, after, err = frames_scenario(frames)
        if err:
            raise SystemExit(f"LỖI mô hình kho, ca {name}: {err}")
        conv[name] = (outcomes, after, tuple(frames_scenario(frames, mu)[2] for mu in CONVERT_MUTATIONS))
    reg["a6.convert"] = tuple((name, o, a) for name, (o, a, _) in conv.items())
    reg["a6.convert.mut"] = tuple(m for _, _, m in conv.values())
    out.append("- path A 4 MiB đứng riêng tạm bị chuyển sang lượt nhiều path (phần chuyển + path gộp 2 MiB), ba khung "
               "offscreen: " + "; ".join(
                   f"{name}: kết cục {' → '.join('/'.join(x) for x in o)}, mục kho sau khung 1..3 "
                   f"{' / '.join(str(list(k)) for k, _ in a)} (sổ sau khung 3 {a[2][1]:,} B); đột biến "
                   + ", ".join(f"{mu} bắt ở {r}" for mu, r in zip(CONVERT_MUTATIONS, m))
                   for name, (o, a, m) in conv.items()))
    reg["a6.convert.handle"] = tuple(frames_scenario(frames, "release_before_cut")[2] for frames in CONVERT_CASES.values())
    seqs, states, steps, bad = enumerate_store(depth=CONVERT_ENUM_DEPTH, history=True, cand_cap=CAP_SMALL, converts=True)
    reg.update({"a6.enum.c.sequences": seqs, "a6.enum.c.states": states, "a6.enum.c.steps": steps,
                "a6.enum.c.violation": bad})
    for mu in C_MUTATIONS:
        reg[f"a6.enum.c.mut.{mu}"] = enumerate_store(mu, CONVERT_ENUM_DEPTH, True, CAP_SMALL, True)[3]
    _, loss_caught, _ = random_runs("loss_releases_before_abandon")
    reg["a6.mut.loss_releases_before_abandon"] = loss_caught
    out.append(f"- handle của PathDraw (fix9, review r9 mục 3: mọi handle ngoài bảng tra drop TRƯỚC khi trả byte): đột "
               f"biến release_before_cut ở ba ca chuyển: bắt ở " + ", ".join(str(x) for x in reg["a6.convert.handle"])
               + f"; loss_releases_before_abandon bắt ở {loss_caught}/{len(STORE_SEEDS)} hạt giống (lịch sử trừu tượng)")
    out.append(f"- bảng (C) (fix9): lịch sử prev/cur, phép chuyển sau mỗi lần vẽ đứng riêng tạm, trần ứng viên {CAP_SMALL}, "
               f"vét cạn ≤ {CONVERT_ENUM_DEPTH} thao tác: {seqs:,} chuỗi, {states:,} trạng thái, {steps:,} bước, vi phạm "
               f"{bad}; đột biến (phản ví dụ ngắn nhất): "
               + "; ".join(f"{mu}: {' → '.join(reg[f'a6.enum.c.mut.{mu}'] or ('KHÔNG bắt',))}" for mu in C_MUTATIONS))
    # Review r7 mục 4: trần ứng viên tham số hoá (2) trong mô hình lịch sử và oracle; ca nhỏ, rồi phần ngẫu nhiên.
    cap_out, cap_after, cap_err = frames_scenario(CAP_CASE, cand_cap=CAP_SMALL)
    cap_mut = frames_scenario(CAP_CASE, "no_candidate_cap", CAP_SMALL)[2]
    if cap_err:
        raise SystemExit(f"LỖI mô hình kho, ca trần ứng viên: {cap_err}")
    totals, detected, first = random_runs(history=True, cand_cap=CAP_SMALL)
    if detected:
        raise SystemExit(f"LỖI mô hình kho (trần ứng viên {CAP_SMALL}), hạt giống {first[0]}: {first[1]}")
    _, cap_caught, cap_first = random_runs("no_candidate_cap", history=True, cand_cap=CAP_SMALL)
    reg.update({"a6.cap.case": cap_out, "a6.cap.case_mut": cap_mut, "a6.cap.skipped": totals["cap_skipped"],
                "a6.cap.promoted": totals["promoted"], "a6.cap.mut": cap_caught})
    out.append(f"- trần ứng viên {CAP_SMALL} (thay {MAX_PROMOTION_CANDIDATES:,}; lịch sử prev/cur và oracle cùng trần), "
               f"ba khoá 1 MiB, hai khung offscreen: kết cục {' → '.join('/'.join(x) for x in cap_out)}; đột biến "
               f"no_candidate_cap (bỏ trần) bắt ở {cap_mut}. Ngẫu nhiên (lịch sử prev/cur, 3 khoá mỗi thế hệ, {len(STORE_SEEDS)} × {STORE_OPS:,} thao "
               f"tác): vi phạm 0; khoá không ghi vì trần {totals['cap_skipped']:,}, nâng lên {totals['promoted']:,}; "
               f"đột biến no_candidate_cap bắt ở {cap_caught}/{len(STORE_SEEDS)} hạt giống (đầu tiên: hạt giống "
               f"{cap_first[0] if cap_first else None})")


# --- A.7 phân loại path đứng riêng theo lượt thực tế và phép nhận chỗ (3.1 mục 0, I-F10, I-F11) --------------------
# Primitive của mô hình (con của nhóm mang clip của nhóm):
#   ("path", clip, trạng thái, V, I, gradient, thường trú) với trạng thái "draw" | "culled" (`PathCache::screen` cull) |
#     "empty" (lưới rỗng: I = 0, có thể V > 0) | "invalid" (lỗi tất định); gradient None hay id của `GRADIENT_STOPS`;
#     thường trú: mục kho có sẵn (HEAD tính 36 B khi đứng riêng; byte kho là I-F10 (c), không trong A.7);
#   ("text", clip, số glyph); ("rect", clip, gradient, bóng ngoài, bóng trong); ("group", clip | None, [con]) với None =
#     giao clip rỗng (cả nhóm bị bỏ, `gpu/draw.rs:1688-1692`).
# Hai mô hình nhận chỗ ĐỘC LẬP (sửa review r4 mục 2, 3): `MainLayer` chép `place_path`, `add_rect_shape`,
# `add_gradient_rect`, `add_shadowed_rect`, `LayerRoom::admit` và `BatchPlan::push` của `main`; `Fix3Layer` mô hình đứng
# riêng tạm, chuyển khi gộp (cắt phần đuôi, ghi lại bằng `write_mesh`), đóng lượt, trên buffer của chính nó. Không bên
# nào gọi `plan()` hay đọc trạng thái của bên kia; so sánh chỉ ở đầu ra (quyết định từng primitive, lượt, lời gọi, byte).
QUAD_BYTES = 64  # `BYTES_PER_QUAD` (`resource/mod.rs:17-19`: 16 float)
SHADOW_BYTES = 96  # `BYTES_PER_SHADOW` (`gpu/shadow.rs:57-59`: 24 float)
GLYPH_BYTES = 64  # gần đúng: mỗi glyph một phép nhận chỗ cỡ một quad (chữ thật còn atlas, ngoài A.7)
GRADIENT_STOPS = {1: 2, 2: 4, 3: 16}
COST_V, COST_I = 64, 186  # một path nhỏ (H1: 64 đỉnh, 186 chỉ số)
HUGE = 1 << 60
U32_MAX, I32_MAX = 2**32 - 1, 2**31 - 1  # chỉ số đỉnh: `main` cộng gốc `u32`; path đứng riêng `base_vertex: i32`


def gradient_bytes(g):
    """`EncodedPaint::bytes` (`gpu/paint.rs:116-119`): `16 + 20·n` với n stop."""
    return 16 + 20 * GRADIENT_STOPS[g]


def multi_cost(v=COST_V, i=COST_I):
    """`frame_bytes` của `main` (`gpu/path.rs:69-74`): `12·V + 4·I + 32`."""
    return VERTEX_BYTES * v + INDEX_BYTES * i + RECORD_BYTES


def lone_cost(v=COST_V, i=COST_I, resident=False):
    """Byte khung của path đứng riêng (3.1 mục 3): `8·V + 4·I + 36`, thường trú `36`."""
    return LONE_RECORD if resident else 8 * v + INDEX_BYTES * i + LONE_RECORD


def flatten(prims, clip=None):
    """Thứ tự duyệt của bộ vẽ: (loại, clip, phần còn lại); nhóm clip rỗng bỏ cả nhóm."""
    for p in prims:
        if p[0] == "group":
            if p[1] is not None:
                yield from flatten(p[2], p[1])
        else:
            yield (p[0], clip if clip is not None else p[1], p[2:])


class Limits:
    """Mọi giới hạn số học của buffer path một lớp (fix9, review r9 chặn), tham số hoá để A.7 chạy với cận nhỏ:
    `buffer` = byte mỗi buffer path (`path_buffer_limit`); `vertex` = chỉ số đỉnh lớn nhất của lượt nhiều path (`u32`,
    gốc cộng vào chỉ số); `index` = bộ đếm chỉ số `BatchPlan.path_indices` (`u32`) và số chỉ số của một mục kho;
    `instance` = chỉ số bản ghi instance `k` của path đứng riêng (`u32`); `base` = `base_vertex + V` của path đứng riêng
    (`i32`). Giá trị thật: `HUGE` (hay L của device), `u32::MAX` ×3, `i32::MAX`."""

    def __init__(self, buffer=HUGE, vertex=U32_MAX, index=U32_MAX, instance=U32_MAX, base=I32_MAX):
        self.buffer, self.vertex, self.index, self.instance, self.base = buffer, vertex, index, instance, base

    def __repr__(self):
        return (f"L {'∞' if self.buffer == HUGE else self.buffer}, u32 đỉnh {self.vertex}, chỉ số {self.index}, "
                f"instance {self.instance}, i32 {self.base}")


class LimitOracle:
    """Oracle ĐỘC LẬP của mọi giới hạn số học (fix9). Chỉ đọc SỰ KIỆN THÔ của lớp (path đã ghi: clip, V, I, có vẽ từ mục
    kho không; primitive khác: loại lượt, clip): tự dựng lượt theo luật gộp (sự kiện `Path` liền nhau cùng clip là một
    lượt; sự kiện khác loại hay khác clip đóng lượt) và phân loại theo lượt (`main`: mọi path mã hoá nhiều path; HEAD:
    lượt có một path ⇒ đứng riêng, thường trú khi vẽ từ mục kho), rồi SAU MỖI primitive tính lại bố cục của lớp và kiểm:
    byte mỗi buffer (`v12`, `v8`, chỉ số, bản ghi) ≤ L; số đỉnh của `v12` ≤ cận `u32` đỉnh, của `v8` ≤ cận `i32`; số chỉ
    số của buffer chung (bằng giá trị bộ đếm `BatchPlan` phải có) ≤ cận bộ đếm; số bản ghi ≤ cận instance; mỗi path vẽ từ
    mục kho: `8·V`, `4·I` ≤ L và `I` ≤ cận chỉ số. Bộ đếm của mô hình chỉ được SO với số oracle tính (không dùng để
    tính). `main` không có phép chặn bộ đếm (lỗi có sẵn, 3.1 mục 1): vượt cận ở `main` ghi `main_overflow` (primitive
    đầu tiên), không phải lỗi của thiết kế."""

    def __init__(self, lim, main):
        self.lim, self.main = lim, main
        self.closed = [0, 0, 0, 0]  # lượt đã đóng: đỉnh v12, đỉnh v8, chỉ số buffer chung, bản ghi instance
        self.open, self.last = None, None  # lượt Path đang mở: [clip, số path, ΣV, ΣI, (V, I, mục kho) của path đầu]
        self.errors, self.count, self.main_overflow = [], 0, None  # vài lỗi đầu (để in) và tổng số lỗi

    def fail(self, what):
        self.count += 1
        if len(self.errors) < 3:
            self.errors.append(what)

    def part(self, batch):
        if batch is None:
            return 0, 0, 0, 0
        _, count, sv, si, (v, i, res) = batch
        if self.main or count >= 2:
            return sv, 0, si, 0
        return (0, 0, 0, 1) if res else (0, v, i, 1)

    def close(self):
        if self.open is not None:
            self.closed = [a + b for a, b in zip(self.closed, self.part(self.open))]
            self.open = None

    def event(self, event):
        lim = self.lim
        if event[0] == "path":
            _, clip, v, i, res = event
            if self.open is not None and self.last == ("Path", clip):
                self.open[1] += 1
                self.open[2] += v
                self.open[3] += i
            else:
                self.close()
                self.open = [clip, 1, v, i, (v, i, res)]
            if res and (8 * v > lim.buffer or INDEX_BYTES * i > lim.buffer or i > lim.index):
                self.fail(f"mục kho V = {v}, I = {i} vượt giới hạn ({lim})")
            self.last = ("Path", clip)
        else:
            if (event[1], event[2]) != self.last:
                self.close()
            self.last = (event[1], event[2])

    def check(self, n, counter):
        lim = self.lim
        v12, v8, idx, inst = (a + b for a, b in zip(self.closed, self.part(self.open)))
        bad = [what for what, over in (
            ("byte v12", VERTEX_BYTES * v12 > lim.buffer), ("byte v8", 8 * v8 > lim.buffer),
            ("byte chỉ số", INDEX_BYTES * idx > lim.buffer), ("byte bản ghi", INSTANCE_BYTES * inst > lim.buffer),
            ("đỉnh v12 > cận u32", v12 > lim.vertex), ("base_vertex + V > cận i32", v8 > lim.base),
            ("bản ghi > cận instance", inst > lim.instance),
            ("bộ đếm ≠ số chỉ số của buffer chung", counter is not None and counter != idx)) if over]
        if idx > lim.index:
            if self.main:
                self.main_overflow = n if self.main_overflow is None else self.main_overflow
            else:
                bad.append("số chỉ số của buffer chung > cận bộ đếm")
        for what in bad:
            self.fail(f"primitive {n}: {what}")


class Room:
    """Phép nhận chỗ của lớp trên phần giữ trừu tượng: `budget` = ngân sách GPU trừ phần giữ không thả được; `slot` =
    byte của một bậc ô rảnh của pool (thả được theo thang); `scene` = byte `R`; `cpu` = chỗ CPU của byte instance
    (mặc định không chạm). `room` là phép kiểm chỉ đọc (`instance_room`, `gpu/draw.rs:1758-1768`: phần giữ đã trừ mọi
    byte thả được, `R` thả được nên không tính). `used` = byte đã ghi vào buffer của lớp (`LayerBuild::used`).

    `fits` (fix10, review r10 mục 4) chép VÒNG LẶP của `Gpu::instance_fits` (`gpu/draw.rs:1730-1750`, vòng `:1735-1748`, `R` vắng) và của
    `Admit::reclaim` + `admit_with_scene` (`gpu/admit.rs:132-154`, `:220-251`, `R` sống): vừa (CPU và GPU) ⇒ nhận; chỉ
    thiếu CPU ⇒ từ chối, không thả gì; thiếu GPU ⇒ thả bậc ô rảnh kế rồi xét lại; hết bậc ⇒ thả `R` (nếu có) rồi xét
    lại; hết ⇒ từ chối. Thả là THẬT kể cả khi cuối cùng từ chối (tác dụng phụ còn lại: ô rảnh và `R` đã thả). Bản trước
    chỉ thả khi thả xong sẽ đủ chỗ. `released` = số bậc ô rảnh và `R` đã thả."""

    def __init__(self, budget, slot, cpu=None, scene=0, mutation=None):
        self.budget, self.used, self.scene, self.released = budget, 0, scene, 0
        self.cpu = HUGE if cpu is None else cpu
        self.pool = [slot] if slot else []
        self.tables, self.bad, self.mutation = STEP_ORDER, None, mutation

    def free(self):
        return self.budget - self.used - sum(self.pool) - self.scene

    def room(self, n):
        return self.used + n <= self.cpu and self.budget - self.used >= n

    def fits(self, n):
        """Bảng `room`. Đột biến `release_only_if_enough` = bản trước fix10: chỉ thả khi thả hết sẽ đủ chỗ."""
        return run_steps(self, "room", {"n": n})

    def room__fits(self, ctx):
        if self.used + ctx["n"] <= self.cpu and self.free() >= ctx["n"]:
            return True

    def room__gpu_short(self, ctx):
        if self.free() >= ctx["n"]:
            return False  # chỉ thiếu CPU: thả byte GPU không giúp, không thả gì

    def room__pool(self, ctx):
        if self.mutation == "release_only_if_enough" and self.free() + sum(self.pool) + self.scene < ctx["n"]:
            return None
        if self.pool:
            self.pool.pop(0)
            self.released += 1
            return AGAIN

    def room__scene(self, ctx):
        if self.mutation == "release_only_if_enough" and self.free() + self.scene < ctx["n"]:
            return None
        if self.scene:
            self.scene = 0
            self.released += 1
            return AGAIN

    def room__reject(self, ctx):
        return False

    def step_check(self, op, step):
        """Không có bất biến giữa bước (phần giữ trừu tượng)."""


class Layer:
    """Phần chung của hai cây (mã không đổi ở fix3): buffer paint (gradient dedupe trong lớp, bản ghi path), hình, hình
    gradient (lùi `Budget`/`FrameStopCap`), bóng (bỏ mọi bóng khi thiếu), glyph. `decisions` ghi (thứ tự, loại, hạng)
    cho mỗi quyết định: hạng 0 = bỏ, 1 = vẽ với hiệu ứng lùi (gradient về màu đặc), 2 = vẽ đủ; bóng: 0 bỏ, 2 giữ. Bộ
    đếm như `Diagnostics` của mã (`gpu/draw.rs`: `add_gradient_rect`, `add_shadowed_rect`, `place_path`): `effects`
    (`effects_skipped`: gradient lùi +1, bóng bỏ + số bóng), `rects_dropped`, `paths_dropped`, `over_budget`.

    `limit` = giới hạn byte của MỖI buffer path của lớp (`path_buffer_limit`, `gpu/draw.rs:2130-2138`: `max_buffer_size`,
    test hạ qua `Gpu::set_path_buffer_limit`). Path vượt bị loại TRƯỚC phép nhận chỗ (`LayerRoom::exceeds_limits`,
    `:240-254`), đếm `paths_dropped` và chỗ của lớp, không `over_budget`, không thả gì (`:2066-2070`): ở đây
    `limit_drops`. `limit_overrun` đếm lần một buffer đã ghi vượt `limit` (hay chỉ số đỉnh vượt cận): luôn là lỗi.

    Fix9 (review r9 chặn: phép kiểm tràn chỉ có ở những đường mô hình đã nghĩ tới): MỌI giới hạn số học là tham số của
    lớp (`lim`, `Limits`: byte mỗi buffer, cận `u32` của chỉ số đỉnh, của bộ đếm chỉ số `BatchPlan`, của chỉ số
    instance, cận `i32` của `base_vertex`), để A.7 chạy cùng mô hình với cận nhỏ (vét cạn và ngẫu nhiên) mà mọi đường
    chạm biên. Lớp phát SỰ KIỆN THÔ (`events`: path ghi được với clip, V, I, có dùng mục kho không; primitive khác với
    loại, clip) cho `LimitOracle`, oracle độc lập kiểm sau MỖI primitive (`oracle_errors`; chỉ đọc sự kiện)."""

    def __init__(self, budget, slot, cap, limit=HUGE, lim=None):
        self.room, self.cap = Room(budget, slot), cap
        self.lim = lim or Limits(limit)
        self.limit = self.lim.buffer
        self.grads, self.paint = set(), 0
        self.buf = {name: [] for name in ("v12", "v8", "idx", "inst", "rect", "prect", "shadow", "glyph")}
        self.tot = {name: 0 for name in self.buf}  # tổng byte mỗi buffer (giữ cùng `buf`; ca r8 có 140.346 primitive)
        self.over_budget, self.decisions, self.n = 0, [], 0
        self.effects = self.rects_dropped = self.paths_dropped = 0
        self.acct_errors = self.over_commit = self.room_drops = self.empty_admitted = 0
        self.limit_drops = self.limit_overrun = 0
        self.events, self.oracle = [], LimitOracle(self.lim, isinstance(self, MainLayer))

    def nbytes(self, name):
        return self.tot[name]

    def over_main(self, v, i):
        """Phép kiểm của `main` (`gpu/draw.rs:240-254`) cho một path ghi vào buffer đỉnh 12 B và buffer chỉ số."""
        v12, idx = self.nbytes("v12"), self.nbytes("idx")
        return (v12 + VERTEX_BYTES * v > self.limit or idx + INDEX_BYTES * i > self.limit
                or v12 // VERTEX_BYTES + v > self.lim.vertex)

    def write(self, name, owner, nbytes):
        self.buf[name].append((owner, nbytes))
        self.tot[name] += nbytes
        self.room.used += nbytes

    def unwrite(self, name, owner):
        """Cắt phần đuôi của buffer `name`; phần đuôi phải là của `owner` (đứng riêng tạm: không gì ghi sau nó)."""
        seg_owner, nbytes = self.buf[name].pop()
        assert seg_owner == owner, "phần đuôi không phải của path trước"
        self.tot[name] -= nbytes
        self.room.used -= nbytes

    def paint_write(self, nbytes):
        self.paint += nbytes
        self.room.used += nbytes

    def emit(self, event):
        """Sự kiện thô cho oracle: ("path", clip, V, I, dùng mục kho) hay ("khác", loại lượt, clip)."""
        self.events.append(event)
        self.oracle.event(event)

    def used_bytes(self):
        return sum(self.tot.values()) + self.paint

    def decide(self, kind, rank, shadows=0):
        self.decisions.append((self.n, kind, rank))
        self.effects += (rank == 1) + (shadows if kind == "bóng" and rank == 0 else 0)
        self.rects_dropped += kind in ("hình", "hình gradient") and rank == 0
        self.paths_dropped += kind == "path" and rank == 0

    def after(self):
        # Phần giữ có thể đã vượt ngân sách trước lần vẽ (`free < 0` khi chưa ghi gì); vượt do lớp này ghi mới là lỗi.
        if self.room.used > 0 and self.room.free() < 0:
            self.over_commit += 1
        if self.used_bytes() != self.room.used:
            self.acct_errors += 1
        if (any(self.nbytes(name) > self.limit for name in ("v12", "v8", "idx", "inst"))
                or self.nbytes("v12") // VERTEX_BYTES > self.lim.vertex or self.nbytes("v8") // 8 > self.lim.base):
            self.limit_overrun += 1
        self.oracle.check(self.n, getattr(self, "counter", None))

    def new_paint_bytes(self, grad):
        if grad is None or grad in self.grads:
            return 0
        nb = gradient_bytes(grad)
        return 0 if self.paint + nb > self.cap else nb

    def rect(self, clip, grad, outer, inner):
        count = outer + inner
        if count:
            demand = QUAD_BYTES + self.new_paint_bytes(grad) + SHADOW_BYTES * count
            keep = self.room.room(demand) and self.room.fits(demand)
            self.decide("bóng", 2 if keep else 0, count)
            if not keep:
                outer = inner = 0
        if outer:
            self.write("shadow", self.n, SHADOW_BYTES)
            self.push("Shadow", 1, clip)
        shape = self.rect_shape(clip, grad)
        if inner and shape:
            self.write("shadow", self.n, SHADOW_BYTES)
            self.push("Shadow", 1, clip)

    def rect_shape(self, clip, grad):
        if grad is not None:
            nb = 0 if grad in self.grads else gradient_bytes(grad)
            fallback = (self.paint + nb > self.cap
                        or not (self.room.room(QUAD_BYTES + nb) and self.room.fits(QUAD_BYTES + nb)))
            if fallback and not self.room.fits(QUAD_BYTES):
                self.over_budget += 1
                self.decide("hình gradient", 0)
                return 0
            if fallback:
                self.write("rect", self.n, QUAD_BYTES)
                self.push("Rect", 1, clip)
                self.decide("hình gradient", 1)
                return 1
            if nb:
                self.grads.add(grad)
                self.paint_write(nb)
            self.write("prect", self.n, QUAD_BYTES)
            self.push("PaintRect", 1, clip)
            self.decide("hình gradient", 2)
            return 2
        if not self.room.fits(QUAD_BYTES):
            self.over_budget += 1
            self.decide("hình", 0)
            return 0
        self.write("rect", self.n, QUAD_BYTES)
        self.push("Rect", 1, clip)
        self.decide("hình", 2)
        return 2

    def text(self, clip, glyphs):
        for _ in range(glyphs):
            if self.room.fits(GLYPH_BYTES):
                self.write("glyph", self.n, GLYPH_BYTES)
                self.push("Glyph", 1, clip)
                self.decide("glyph", 2)
            else:
                self.over_budget += 1
                self.decide("glyph", 0)

    def path_admit(self, grad, nbytes, over=False):
        """Bước 2–4 của `place_path` (`gpu/draw.rs:2031-2061`) và `LayerRoom::admit` (`:265-284`) cho `nbytes` byte
        khung. Trả (vừa, giữ gradient, byte gradient mới phải ghi), "room" khi bước 2 bỏ path, hay "limit" khi phép kiểm
        giới hạn buffer (`over`, tính bởi cây gọi theo bố cục của nó) loại path trước phép nhận chỗ."""
        if self.paint + RECORD_BYTES > self.cap:
            return "room"
        if over:
            return "limit"
        nb = gradient_bytes(grad) if grad is not None and grad not in self.grads else 0
        cap_fallback = grad is not None and self.paint + RECORD_BYTES + nb > self.cap
        pb = 0 if cap_fallback else nb
        if pb and self.room.room(nbytes + pb) and self.room.fits(nbytes + pb):
            return True, True, pb
        ok = self.room.fits(nbytes)
        return ok, ok and grad is not None and not cap_fallback and pb == 0, 0

    def run(self, prims):
        for kind, clip, rest in flatten(prims):
            self.n += 1
            if kind == "path":
                self.path(clip, *rest)
            elif kind == "rect":
                self.rect(clip, *rest)
            elif kind == "text":
                self.text(clip, rest[0])
            self.after()
        return self


def path_rank(ok, grad, keep):
    return 0 if not ok else (2 if grad is None or keep else 1)


class MainLayer(Layer):
    """`main`: mọi path `12·V + 4·I + 32` (+ byte gradient mới), một lượt theo `BatchPlan::push`."""

    def __init__(self, budget, slot, cap, limit=HUGE, lim=None):
        super().__init__(budget, slot, cap, limit, lim)
        self.batches = []  # [loại, clip, count, số path] — `BatchPlan::push` (`gpu/batch.rs:58-86`) cộng số path

    def push(self, kind, count, clip, paths=0):
        if count == 0:
            return
        if kind != "Path":
            self.emit(("khác", kind, clip))
        last = self.batches[-1] if self.batches else None
        if last and last[0] == kind and last[1] == clip:
            last[2] += count
            last[3] += paths
        else:
            self.batches.append([kind, clip, count, paths])

    def path(self, clip, state, v, i, grad, resident):
        if state in ("culled", "invalid"):
            return
        res = self.path_admit(grad, multi_cost(v, i), self.over_main(v, i))
        if res in ("room", "limit"):
            self.room_drops += res == "room"
            self.limit_drops += res == "limit"
            self.decide("path", 0)
            return
        ok, keep, pb = res
        self.decide("path", path_rank(ok, grad, keep))
        if not ok:
            self.over_budget += 1
            return
        if i == 0:  # lưới rỗng: đã nhận chỗ, không ghi (`gpu/draw.rs:2077-2079`)
            self.empty_admitted += 1
            return
        before = self.room.used
        self.write("v12", self.n, VERTEX_BYTES * v)
        self.write("idx", self.n, INDEX_BYTES * i)
        if pb:
            self.grads.add(grad)
        self.paint_write(pb + RECORD_BYTES)
        self.emit(("path", clip, v, i, False))
        self.push("Path", i, clip, 1)
        self.acct_errors += self.room.used - before != multi_cost(v, i) + pb

    def path_draw_calls(self):
        return sum(1 for b in self.batches if b[0] == "Path")


class Fix3Layer(Layer):
    """HEAD (fix3): path mở lượt mới đứng riêng tạm (đỉnh 8 B, chỉ số thô, chỉ số bản ghi là phần đuôi buffer lớp);
    path gộp vào lượt có đúng một path xin phần của nó cộng phần chuyển path trước, vừa thì cắt đuôi và ghi cả hai bằng
    `write_mesh`; lượt đóng ⇒ phân loại cuối; lưới rỗng xin chỗ như `main` (không ghi, không lượt).

    Giới hạn (3.1 mục 1; fix7 byte, fix8 bộ đếm, fix9 mọi đường): kiểm theo trạng thái SAU thao tác của bố cục mới, cùng
    chỗ và cùng kết cục như `main` (trước phép nhận chỗ, `limit_drops`), trên đúng các buffer path sẽ ghi theo phân loại
    tạm. `C` = bộ đếm chỉ số của `BatchPlan` (`counter`, = `idx/4`), `K` = chỗ của bản ghi instance (`inst/4`):
    - đứng riêng không thường trú: `v8 + 8·V`, `idx + 4·I`, `inst + 4` ≤ L; `v8/8 + V` ≤ cận `i32`; `C + I`, `K + 1` ≤
      cận `u32`;
    - đứng riêng thường trú: `inst + 4` ≤ L, `K + 1` ≤ cận `u32` (lượt vẽ `0..I` trong buffer của mục, không cộng `C`);
    - nâng lên (mục kho): `8·V`, `4·I` ≤ L và `I` ≤ cận `u32`, không thì path đi đường không thường trú;
    - gộp vào lượt nhiều path: như `main` trên `v12` (`v12 + 12·V`, `idx + 4·I` ≤ L, `v12/12 + V` ≤ cận `u32`) và
      `C + I` ≤ cận `u32` (`main` không có phép này);
    - chuyển (gộp vào lượt có đúng một path): MỘT phép kiểm trên trạng thái sau chuyển: `v12 + 12·(V' + V)`,
      `idx − r' + 4·(I' + I)` ≤ L, `v12/12 + V' + V` ≤ cận `u32`, và (fix9, review r9 chặn) `C − r'/4 + I' + I` ≤ cận
      `u32` (`r'` = chỉ số thô của path trước, 0 khi thường trú: chỉ số của path thường trú VÀO bộ đếm lúc chuyển);
    - lưới rỗng: như `main` (không ghi gì).
    `counter` mô hình `BatchPlan.path_indices` (`checked_add`: vượt cận là lỗi lập trình, `counter_overflow`).

    Đột biến: `no_conversion` (gộp không xin phần chuyển), `lone_empty` (lưới rỗng xin chỗ đứng riêng `8·V + 36`),
    `lone_never_merges` (lượt đứng riêng không nhận path gộp: quy tắc `LonePath` của r3), `no_buffer_limit` (bỏ kiểm
    giới hạn buffer), `limit_skips_conversion` (phép chuyển chỉ kiểm phần của path mới); bộ đếm: `no_count_check` (bỏ
    mọi phép kiểm bộ đếm), `resident_counts_indices` (lượt thường trú cộng `I` vào `C`, như `push` hôm nay),
    `fix8_count_rule` (phép chuyển kiểm `C + I`, quy tắc fix8 mà review r9 bác); theo đường (fix9, mỗi đột biến bỏ MỌI
    phép kiểm giới hạn của đúng một đường): `skip_lone`, `skip_resident`, `skip_merge`, `skip_convert`,
    `skip_promote`."""

    def __init__(self, budget, slot, cap, mutation=None, limit=HUGE, lim=None):
        super().__init__(budget, slot, cap, limit, lim)
        self.mutation = mutation
        self.batches = []  # {"kind", "clip", "count", "members": [[thứ tự, V, I, thường trú, byte đã tính]]}
        self.counter = 0  # `BatchPlan.path_indices`
        self.counter_overflow, self.first_overflow, self.paths_seen = 0, None, 0
        self.edges = {}  # đường → số lần chạm biên (path bị loại vì giới hạn; nâng lên bị từ chối vì giới hạn)
        self.i32_drops = set()  # primitive bị loại khi `base_vertex + V` vượt cận `i32` (ngoại lệ đã ghi, 3.1 mục 1)

    def push(self, kind, count, clip, member=None):
        if count == 0:
            return
        if kind != "Path":
            self.emit(("khác", kind, clip))
        last = self.batches[-1] if self.batches else None
        joinable = last is not None and last["kind"] == kind and last["clip"] == clip
        if joinable and not (self.mutation == "lone_never_merges" and kind == "Path" and len(last["members"]) == 1):
            last["count"] += count
            if member:
                last["members"].append(member)
        else:
            self.batches.append({"kind": kind, "clip": clip, "count": count, "members": [member] if member else []})

    def count(self, delta):
        """`BatchPlan::push` cộng `delta` chỉ số vào bộ đếm bằng `checked_add`; vượt cận là lỗi (đã phải chặn trước)."""
        self.counter += delta
        if self.counter > self.lim.index:
            self.counter_overflow += 1
            if self.first_overflow is None:
                self.first_overflow = self.paths_seen

    def path(self, clip, state, v, i, grad, resident):
        if state in ("culled", "invalid"):
            return
        self.paths_seen += 1
        mu, lim, L = self.mutation, self.lim, self.limit
        counted = mu != "no_count_check"
        last = self.batches[-1] if self.batches else None
        merging = last is not None and last["kind"] == "Path" and last["clip"] == clip
        if merging and mu == "lone_never_merges" and len(last["members"]) == 1:
            merging = False
        # Nâng lên (mục kho có sẵn hay vừa tạo) chỉ khi buffer riêng của mục vừa giới hạn và `I` vừa cận `u32`.
        promotable = 8 * v <= L and INDEX_BYTES * i <= L and (i <= lim.index or not counted)
        if resident and not promotable and i:
            self.edges["nâng lên bị từ chối"] = self.edges.get("nâng lên bị từ chối", 0) + 1
        resident = resident and (promotable or mu == "skip_promote")
        prev, conv, kind = None, 0, "lưới rỗng"
        v12, v8, idx, inst = (self.nbytes(name) for name in ("v12", "v8", "idx", "inst"))
        k_over = counted and inst // INSTANCE_BYTES + 1 > lim.instance
        if i == 0:
            need = lone_cost(v, i) if mu == "lone_empty" else multi_cost(v, i)
            over = self.over_main(v, i)
        elif merging and len(last["members"]) == 1:
            kind = "chuyển"
            prev = last["members"][0]
            conv = multi_cost(prev[1], prev[2]) - prev[4]
            need = multi_cost(v, i) + (0 if mu == "no_conversion" else conv)
            pv, pi = prev[1], prev[2]
            raw = 0 if prev[3] else pi
            if mu == "limit_skips_conversion":
                over = self.over_main(v, i)
            elif mu == "skip_convert":
                over = False
            else:
                over = (v12 + VERTEX_BYTES * (pv + v) > L or idx + INDEX_BYTES * (pi + i - raw) > L
                        or v12 // VERTEX_BYTES + pv + v > lim.vertex)
            if counted and mu not in ("limit_skips_conversion", "skip_convert"):
                after = self.counter + i if mu == "fix8_count_rule" else self.counter - raw + pi + i
                over = over or after > lim.index
        elif merging:
            kind = "gộp"
            need = multi_cost(v, i)
            over = mu != "skip_merge" and (self.over_main(v, i) or counted and self.counter + i > lim.index)
        elif resident:
            kind = "thường trú"
            need = lone_cost(v, i, True)
            over = mu != "skip_resident" and (inst + INSTANCE_BYTES > L or k_over)
        else:
            kind = "đứng riêng"
            need = lone_cost(v, i)
            over = mu != "skip_lone" and (
                inst + INSTANCE_BYTES > L or k_over or v8 + 8 * v > L or idx + INDEX_BYTES * i > L
                or v8 // 8 + v > lim.base or counted and self.counter + i > lim.index)
        res = self.path_admit(grad, need, over and mu != "no_buffer_limit")
        if res in ("room", "limit"):
            self.room_drops += res == "room"
            self.limit_drops += res == "limit"
            if res == "limit":
                self.edges[kind] = self.edges.get(kind, 0) + 1
                if kind == "đứng riêng" and v8 // 8 + v > lim.base:
                    self.i32_drops.add(self.n)
            self.decide("path", 0)
            return
        ok, keep, pb = res
        self.decide("path", path_rank(ok, grad, keep))
        if not ok:
            self.over_budget += 1
            return
        if i == 0:
            self.empty_admitted += 1
            return
        before = self.room.used
        if prev is not None:  # chuyển path trước sang mã hoá nhiều path: cắt phần đuôi, ghi lại bằng `write_mesh`
            owner, pv, pi, p_res = prev[0], prev[1], prev[2], prev[3]
            self.unwrite("inst", owner)
            if not p_res:
                self.unwrite("idx", owner)
                self.unwrite("v8", owner)
                self.counter -= pi  # cắt chỉ số thô của path trước khỏi bộ đếm (`first` của lượt đặt lại)
            self.write("v12", owner, VERTEX_BYTES * pv)
            self.write("idx", owner, INDEX_BYTES * pi)
            self.count(pi)
            prev[4] = multi_cost(pv, pi)
        if pb:
            self.grads.add(grad)
        if merging:
            self.write("v12", self.n, VERTEX_BYTES * v)
            self.write("idx", self.n, INDEX_BYTES * i)
            self.count(i)
            self.paint_write(pb + RECORD_BYTES)
            self.emit(("path", clip, v, i, False))
            self.push("Path", i, clip, [self.n, v, i, resident, multi_cost(v, i)])
        else:
            if not resident:
                self.write("v8", self.n, 8 * v)
                self.write("idx", self.n, INDEX_BYTES * i)
                self.count(i)
            elif mu == "resident_counts_indices":
                self.count(i)  # đột biến: `push` hôm nay cộng mọi lượt, kể cả lượt vẽ trong buffer của mục
            self.write("inst", self.n, INSTANCE_BYTES)
            self.paint_write(pb + RECORD_BYTES)
            self.emit(("path", clip, v, i, resident))
            self.push("Path", i, clip, [self.n, v, i, resident, lone_cost(v, i, resident)])
        self.acct_errors += self.room.used - before != need + pb

    def path_draw_calls(self):
        """Mỗi lượt `Path` đóng là đúng một `draw_indexed` (đứng riêng: `base_vertex`, `first_instance`; nhiều path: như
        `main`)."""
        return sum(1 for b in self.batches if b["kind"] == "Path")

    def lone_batches(self):
        return sum(1 for b in self.batches if b["kind"] == "Path" and len(b["members"]) == 1)

    def formula_bytes(self):
        """Byte path theo phân loại CUỐI: lượt một path ⇒ đứng riêng, còn lại nhiều path (3.1 mục 3, I-F2)."""
        total = 0
        for b in self.batches:
            if b["kind"] != "Path":
                continue
            if len(b["members"]) == 1:
                m = b["members"][0]
                total += lone_cost(m[1], m[2], m[3])
            else:
                total += sum(multi_cost(m[1], m[2]) for m in b["members"])
        return total

    def path_bytes(self):
        paths = sum(len(b["members"]) for b in self.batches if b["kind"] == "Path")
        return (sum(n for name in ("v12", "v8", "idx", "inst") for _, n in self.buf[name]) + RECORD_BYTES * paths)


def batch_shape(layer):
    """Chuỗi lượt (loại, clip, count) của một cây, đọc từ chính cấu trúc của cây đó."""
    if isinstance(layer, MainLayer):
        return [tuple(b[:3]) for b in layer.batches]
    return [(b["kind"], b["clip"], b["count"]) for b in layer.batches]


def classify_old(prims):
    """r3 (bị bác): đứng riêng ⇔ primitive liền trước và liền sau trong list (nhóm là một primitive ở vị trí của nó,
    tính cả primitive bị bỏ) không phải path cùng clip. `LonePath` không bao giờ gộp. Ngân sách đủ."""
    items = []

    def walk(ps, clip):
        for p in ps:
            if p[0] == "group":
                items.append(("group", p[1], None))
                if p[1] is not None:
                    walk(p[2], p[1])
            else:
                items.append((p[0], clip if clip is not None else p[1], p[2:]))

    walk(prims, None)
    seq = []
    for n, (kind, clip, rest) in enumerate(items):
        if kind == "path" and rest[0] == "draw":
            near = [items[m] for m in (n - 1, n + 1) if 0 <= m < len(items)]
            lone = not any(k == "path" and c == clip for k, c, _ in near)
            seq.append(("LonePath" if lone else "Path", clip))
        elif kind == "text":
            seq += [("Glyph", clip)] * rest[0]
        elif kind == "rect":
            grad, outer, inner = rest
            seq += [("Shadow", clip)] * outer + [("PaintRect" if grad else "Rect", clip)] + [("Shadow", clip)] * inner
    batches = []
    for kind, clip in seq:
        if batches and batches[-1][0] == kind and batches[-1][1] == clip and kind != "LonePath":
            batches[-1][2] += 1
        else:
            batches.append([kind, clip, 1])
    paths = [b for b in batches if b[0] in ("Path", "LonePath")]
    return len(batches), sum(1 for b in batches if b[0] == "LonePath"), len(paths)


def P(clip=1, state="draw", v=COST_V, i=COST_I, grad=None, resident=False):
    return ("path", clip, state, v, i, grad, resident)


BATCH_CASES = {  # mã ca → list; clip 1 là clip của lớp, clip 2 là một nhóm clip lồng
    "cull": [P(), P(state="culled"), P()],
    "cull_other_clip": [P(), ("group", 2, [P(2, "culled")]), P()],
    "empty_text": [P(), ("text", 1, 0), P()],
    "empty_mesh": [P(), P(state="empty", v=5, i=0), P()],
    "empty_group": [P(), ("group", None, [("rect", 3, None, 0, 0)]), P()],
    "invalid": [P(), P(state="invalid"), P()],
    "rect_between": [P(), ("rect", 1, None, 0, 0), P()],
    "two_paths": [P(), P()],
}

# Ca nhận chỗ sát ngân sách (I-F10): list, ngân sách instance (byte, sau phần giữ), mô tả.
QUAD_PATH = dict(v=4, i=6)  # hình chữ nhật tô: 4 đỉnh, 6 chỉ số
BUDGET_CASES = {
    # Gradient 4 stop (96 B) trên path nhỏ rồi một hình màu đặc: main lùi gradient (104 + 96 > 190) và vẽ hình
    # (104 + 64 ≤ 190); HEAD vừa gradient (92 + 96 ≤ 190) rồi bỏ hình (188 + 64 > 190). main `Ok`, HEAD `Err(Budget)`.
    "gradient_then_rect": ([P(grad=2, **QUAD_PATH), ("rect", 1, None, 0, 0)], 190),
    # Lưới rỗng (V = 0) ở ngân sách đúng bằng 32 B: main nhận (`12·0 + 4·0 + 32`); HEAD xin như main nên cũng nhận.
    "empty_mesh_at_32": ([P(state="empty", v=0, i=0)], 32),
    # Hai path cùng clip: ngân sách đúng bằng 2·(12·V + 4·I + 32) ⇒ gộp; thiếu 1 B ⇒ path sau bị bỏ ở cả hai cây.
    "merge_at_edge": ([P(), P()], 2 * multi_cost()),
    "merge_short_1": ([P(), P()], 2 * multi_cost() - 1),
    # Path đứng riêng ở ngân sách giữa hai mức: HEAD vẽ, main bỏ (I-F10 (a)).
    "lone_between": ([P()], lone_cost()),
}
# Q-F10 = A (chủ dự án 2026-12-21): ca hiệu ứng sát ngân sách và các biên đủ / thiếu 1 B. `e` = byte của hiệu ứng mà
# path đứng trước quyết định (gradient 4 stop: 96; bóng: quad 64 + bóng 96). Mức HEAD giữ hiệu ứng `keep = 8·V + 4·I + 36
# + e`; mức `main` giữ nó `mkeep = 12·V + 4·I + 32 + e`; mức HEAD vẽ đủ cả hình sau `all = keep + 64`. Ngân sách thử:
# `keep − 1`, `keep`, `keep + 2` (ca đăng ký của 6.2), `mkeep − 1`, `mkeep`, `all − 1`, `all`.
EFFECT_CASES = {
    "gradient_then_rect": ([P(grad=2, **QUAD_PATH), ("rect", 1, None, 0, 0)], gradient_bytes(2)),
    "shadow_then_rect": ([P(**QUAD_PATH), ("rect", 1, None, 1, 0), ("rect", 1, None, 0, 0)], QUAD_BYTES + SHADOW_BYTES),
}
SQ10_LEVELS = 128


def sq10_levels(need):
    """Mức ngân sách của S-Q10 (kế hoạch 8.2), tính sau phần giữ: ⌊k·need/127⌋, k = 0..127, bỏ mức trùng."""
    return sorted({k * need // (SQ10_LEVELS - 1) for k in range(SQ10_LEVELS)})


def sq10_forecast(prims):
    """Đếm theo thước S-Q10 cho một cảnh (hai ca hiệu ứng nằm ngoài tập cảnh, Q-F12) bằng mô hình nhận chỗ
    (issue #205 mục 3): một mức là hồi quy khi có primitive HEAD bỏ mà
    main vẽ, là lợi ích khi có primitive main bỏ mà HEAD vẽ; một mức có thể là cả hai (không bù trừ). Hiệu ứng (gradient
    lùi, bóng bỏ) không tính. Trả (nhu cầu đủ của main, N, R, B, mức vừa R vừa B, mức main `Ok` mà HEAD `Err`)."""
    def lost(layer):
        return {n for n, kind, rank in layer.decisions if rank == 0 and kind != "bóng"}
    need = MainLayer(HUGE, 0, HUGE).run(prims).used_bytes()
    levels = sq10_levels(need)
    worse = better = both = ok_err = 0
    for budget in levels:
        m, h = lost(MainLayer(budget, 0, HUGE).run(prims)), lost(Fix3Layer(budget, 0, HUGE).run(prims))
        worse, better, both = worse + bool(h - m), better + bool(m - h), both + bool(h - m and m - h)
        ok_err += not m and bool(h)
    return need, len(levels), worse, better, both, ok_err


BATCH_RANDOM_LISTS = 3_000
FIX3_MUTATIONS = ("no_conversion", "lone_empty", "lone_never_merges")
# Giới hạn buffer của lớp (review r7 mục 1): ca biên cho từng bố cục, path hình chữ nhật tô V = 4, I = 6, ngân sách đủ.
# Mỗi ca: list, các giới hạn L (byte) thử. Đứng riêng không thường trú cần `max(8·4, 4·6, 4)` = 32 B; `main` cần
# `max(12·4, 4·6)` = 48 B (ví dụ review r7: L = 40); thường trú cần mục kho `8·V`, `4·I` ≤ L; chuyển hai path sang lượt
# nhiều path cần `12·(4 + 4)` = 96 B; ba path cần 144 B. `lone_i32`: ngoại lệ chỉ số đỉnh `base_vertex: i32`.
LIMIT_CASES = {
    "lone": ([P(**QUAD_PATH)], (31, 32, 40, 47, 48)),
    "lone_resident": ([P(resident=True, **QUAD_PATH)], (31, 32)),
    "convert": ([P(**QUAD_PATH), P(**QUAD_PATH)], (95, 96)),
    "convert_resident": ([P(resident=True, **QUAD_PATH), P(**QUAD_PATH)], (95, 96)),
    "multi": ([P(**QUAD_PATH), P(**QUAD_PATH), P(**QUAD_PATH)], (143, 144)),
    "lone_i32": ([P(v=2**31, i=3)], (HUGE,)),
}
LIMIT_MUTATIONS = ("no_buffer_limit", "limit_skips_conversion")
# Bộ đếm của `BatchPlan` (fix8, review r8 mục 4; fix9: chạy trên chính `Fix3Layer`, review r9 mục 2: một mô hình). Mã
# hiện có: `path_indices: u32` (`gpu/batch.rs:49`), `push` cộng `*total += count` không kiểm (`:72`), `first = *total`
# (`:71`); `place_path` đẩy `indices as u32` (`gpu/draw.rs:2120`). Thiết kế: bộ đếm chỉ đếm chỉ số ghi vào buffer chỉ số
# chung của lớp (lượt nhiều path, chỉ số thô của path đứng riêng không thường trú); path đứng riêng thường trú vẽ `0..I`
# trong buffer riêng của mục, không cộng; mọi phép chặn tính trên trạng thái SAU thao tác (`Fix3Layer`). Ca với giới hạn
# thật (L không chạm): `r8` (H3 thường trú vẽ 70.173 lần xen hình chữ nhật, review r8), `index_u32` (hai path đứng riêng
# không thường trú 2^31 chỉ số xen hình chữ nhật), `index_u32_edge` (2^31 và 2^31 − 1), `convert_u32` (review r9 chặn:
# hai path cùng clip, path đầu thường trú, mỗi path 2^31 chỉ số: phép chuyển đưa 4.294.967.296 chỉ số vào buffer chung),
# `convert_u32_lone` (như trên, path đầu không thường trú), `convert_u32_edge` (thường trú 2^31 rồi 2^31 − 1: đúng cận).
R8_DRAWS = 70_173
RECT = ("rect", 1, None, 0, 0)
COUNTER_CASES = {
    "r8": [P(v=22_754, i=61_206, resident=True), RECT] * R8_DRAWS,
    "index_u32": [P(v=3, i=2**31), RECT, P(v=3, i=2**31)],
    "index_u32_edge": [P(v=3, i=2**31), RECT, P(v=3, i=2**31 - 1)],
    "convert_u32": [P(v=3, i=2**31, resident=True), P(v=3, i=2**31)],
    "convert_u32_lone": [P(v=3, i=2**31), P(v=3, i=2**31)],
    "convert_u32_edge": [P(v=3, i=2**31, resident=True), P(v=3, i=2**31 - 1)],
}
COUNTER_MUTATIONS = ("resident_counts_indices", "no_count_check", "fix8_count_rule")
# Fix9 (review r9 chặn; lớp lỗi "giới hạn chỉ kiểm ở đường đã nghĩ tới"): cùng mô hình với CẬN NHỎ, mỗi bộ cận làm một
# nhóm phép kiểm thành ràng buộc chặt: `L∞` chỉ các cận đếm (như L ≥ 16 GiB), `L8` byte bản ghi, `L36` (3 đỉnh 12 B)
# không gộp được, `L48`/`L96` byte và đếm xen nhau. Cận bản ghi 3 và `i32` 7 cố ý chặt hơn quan hệ thật (bằng cận
# `u32`, bằng nửa) để hai đường đó chạm biên trong list ngắn; vì vậy phần này kiểm "không vượt" và đột biến, còn "khác
# biệt đầu tiên HEAD không khắt khe hơn" kiểm ở phần ngẫu nhiên (quan hệ thật). Bảng chữ: path clip 1 (V, I) = (3, 6), (4, 9), thường trú hay không;
# path clip 2 (3, 9) không thường trú, (4, 6) thường trú, (5, 18) thường trú mà mục không vừa (8·5 > 36, 18 > 15: nâng
# lên bị từ chối); lưới rỗng; hình chữ nhật clip 1. Vét cạn mọi list dài ≤ `SMALL_DEPTH`.
SMALL_LIMITS = {
    "L∞": Limits(HUGE, 15, 15, 3, 7),
    "L8": Limits(8, 15, 15, 3, 7),
    "L36": Limits(36, 15, 15, 3, 7),
    "L48": Limits(48, 15, 15, 3, 7),
    "L96": Limits(96, 15, 15, 3, 7),
}
SMALL_ALPHABET = {
    "a": P(1, v=3, i=6), "b": P(1, v=4, i=9), "c": P(1, v=3, i=6, resident=True), "d": P(1, v=4, i=9, resident=True),
    "e": P(2, v=3, i=9), "f": P(2, v=4, i=6, resident=True), "g": P(2, v=5, i=18, resident=True),
    "z": P(1, state="empty", v=3, i=0), "r": RECT,
}
SMALL_DEPTH = 4
PATH_MUTATIONS = ("skip_lone", "skip_resident", "skip_merge", "skip_convert", "skip_promote")
ALL_LIMIT_MUTATIONS = LIMIT_MUTATIONS + COUNTER_MUTATIONS + PATH_MUTATIONS
EDGE_KINDS = ("đứng riêng", "thường trú", "gộp", "chuyển", "lưới rỗng", "nâng lên bị từ chối")


def counter_run(prims, mutation=None, lim=None):
    """Một lớp `Fix3Layer` (ngân sách đủ). Trả (path vẽ, path loại vì giới hạn, bộ đếm, bản ghi instance, path đầu tiên
    làm bộ đếm vượt cận hay None, số lỗi của oracle)."""
    h = Fix3Layer(HUGE, 0, HUGE, mutation, lim=lim).run(prims)
    drawn = sum(1 for d in h.decisions if d[1] == "path" and d[2] > 0)
    return drawn, h.limit_drops, h.counter, h.nbytes("inst") // INSTANCE_BYTES, h.first_overflow, h.oracle.count


def random_list(rng, depth=0):
    prims = []
    for _ in range(1 + rng.below(8)):
        pick = rng.below(12)
        clip = 1 + rng.below(2)
        if pick < 5:
            state = ("draw", "draw", "draw", "culled", "empty", "invalid")[rng.below(6)]
            v = 3 + rng.below(80)
            i = 3 * (1 + rng.below(60))
            if state == "empty":
                v, i = (0, 0) if rng.below(2) == 0 else (v, 0)
            prims.append(("path", clip, state, v, i, (None, None, 1, 2, 3)[rng.below(5)], rng.below(4) == 0))
        elif pick < 6:
            prims.append(("text", clip, rng.below(3)))
        elif pick < 9:
            prims.append(("rect", clip, (None, None, 1, 2, 3)[rng.below(5)], int(rng.below(4) == 0),
                          int(rng.below(4) == 0)))
        elif depth < 2:
            prims.append(("group", (None, 2, 3)[rng.below(3)], random_list(rng, depth + 1)))
    return prims


def compare(prims, budget, slot, cap, mutation=None, limit=HUGE, lim=None):
    """Chạy hai cây độc lập trên cùng (list, ngân sách, giới hạn); trả bảng kết quả so sánh. `bad` gồm lỗi của oracle
    giới hạn độc lập (`LimitOracle`) ở cả hai cây và lần bộ đếm `BatchPlan` của HEAD vượt cận. `main_overflow`: bộ đếm
    của `main` vượt cận (lỗi có sẵn, chỉ khi cận đếm chặt hơn L/4); khác biệt đầu tiên ở đúng primitive đó hay sau nó
    không tính là "HEAD khắt khe hơn" (`main` đã ghi sai)."""
    m = MainLayer(budget, slot, cap, limit, lim).run(prims)
    h = Fix3Layer(budget, slot, cap, mutation, limit, lim).run(prims)
    r = {"main": m, "head": h, "diverged": False, "wrong_first": False, "i32_first": False, "later_stricter": False,
         "first": None, "bad": (m.acct_errors + h.acct_errors + m.over_commit + h.over_commit + m.limit_overrun
                 + h.limit_overrun + m.oracle.count + h.oracle.count + h.counter_overflow),
         "main_overflow": m.oracle.main_overflow is not None}
    assert [d[:2] for d in m.decisions] == [d[:2] for d in h.decisions], "điểm quyết định phải trùng (cùng list)"
    diff = [n for n, (a, b) in enumerate(zip(m.decisions, h.decisions)) if a[2] != b[2]]
    if diff:
        r["diverged"] = True
        first = diff[0]
        r["first"] = (m.decisions[first][1], m.decisions[first][2], h.decisions[first][2])
        broken = m.oracle.main_overflow is not None and m.oracle.main_overflow <= m.decisions[first][0]
        stricter = h.decisions[first][2] < m.decisions[first][2] and not broken
        r["i32_first"] = stricter and h.decisions[first][0] in h.i32_drops  # ngoại lệ i32 (3.1 mục 1, ca lone_i32)
        r["wrong_first"] = stricter and not r["i32_first"]
        r["later_stricter"] = any(h.decisions[n][2] < m.decisions[n][2] for n in diff[1:])
    else:
        r["bad"] += batch_shape(m) != batch_shape(h)
        r["bad"] += m.path_draw_calls() != h.path_draw_calls()
        r["bad"] += h.path_bytes() != h.formula_bytes()
        r["bad"] += h.room.used > m.room.used
    return r


def part_a7(out, reg):
    out.append("## A.7 Path đứng riêng theo lượt thực tế và phép nhận chỗ (3.1 mục 0, I-F10, I-F11): main, fix3, r3 "
               "(bị bác)")
    for name, prims in BATCH_CASES.items():
        m, h = MainLayer(HUGE, 0, HUGE).run(prims), Fix3Layer(HUGE, 0, HUGE).run(prims)
        main_batches = len(m.batches)
        new = (len(h.batches), h.lone_batches(), h.path_draw_calls())
        reg[f"a7.case.{name}"] = (main_batches, new, classify_old(prims))
        out.append(f"- {name}: lượt main {main_batches}; fix3 (lượt, đứng riêng, lời gọi path) = {new}; r3 = "
                   f"{classify_old(prims)}")
    reg.update({"a7.grad.multi": multi_cost(**QUAD_PATH), "a7.grad.lone": lone_cost(**QUAD_PATH),
                "a7.grad.paint": gradient_bytes(2), "a7.grad.budget": BUDGET_CASES["gradient_then_rect"][1]})
    for name, (prims, budget) in BUDGET_CASES.items():
        m, h = MainLayer(budget, 0, HUGE).run(prims), Fix3Layer(budget, 0, HUGE).run(prims)
        mm = Fix3Layer(budget, 0, HUGE, "lone_empty").run(prims)
        got = (tuple(d[2] for d in m.decisions), m.over_budget, tuple(d[2] for d in h.decisions), h.over_budget,
               len(h.batches))
        reg[f"a7.budget.{name}"] = got
        line = (f"- ngân sách {name} ({budget:,} B): hạng main {got[0]}, over_budget {got[1]}; hạng fix3 {got[2]}, "
                f"over_budget {got[3]}, lượt fix3 {got[4]}")
        if name == "empty_mesh_at_32":
            reg["a7.budget.empty_mut"] = tuple(d[2] for d in mm.decisions)
            line += f"; đột biến lone_empty: hạng {reg['a7.budget.empty_mut']}"
        out.append(line)
    for name, (prims, effect) in EFFECT_CASES.items():
        rows = []
        keep, mkeep = lone_cost(**QUAD_PATH) + effect, multi_cost(**QUAD_PATH) + effect
        for budget in (keep - 1, keep, keep + 2, mkeep - 1, mkeep, keep + QUAD_BYTES - 1, keep + QUAD_BYTES):
            m, h = MainLayer(budget, 0, HUGE).run(prims), Fix3Layer(budget, 0, HUGE).run(prims)
            rows.append((budget, *((tuple(d[2] for d in x.decisions), x.over_budget, x.effects, x.rects_dropped,
                                    x.paths_dropped) for x in (m, h))))
        reg[f"a7.effect.{name}"] = tuple(rows)
        out.append(f"- Q-F10 = A, ca {name} (HEAD giữ hiệu ứng từ {keep:,} B, main từ {mkeep:,} B; HEAD vẽ đủ từ "
                   f"{keep + QUAD_BYTES:,} B); mỗi "
                   f"ngân sách: (hạng, over_budget, effects_skipped, rects_dropped, paths_dropped) của main / HEAD: "
                   + "; ".join(f"{b:,} B: {mm} / {hh}" for b, mm, hh in rows))
    for name, (prims, _) in EFFECT_CASES.items():
        need, n, worse, better, both, ok_err = reg[f"a7.sq10.{name}"] = sq10_forecast(prims)
        out.append(f"- dự báo S-Q10 (8.2, issue #205), cảnh {name}: nhu cầu đủ của main {need:,} B, N = {n} mức duy nhất, "
                   f"R = {worse}, B = {better} (vừa R vừa B: {both}, không bù trừ); mức main Ok mà HEAD Err(Budget): "
                   f"{ok_err}")
    rng = SplitMix(0xBA7C)
    lists = []
    for _ in range(BATCH_RANDOM_LISTS):
        prims = random_list(rng)
        budget = rng.below(6_000)
        slot = (0, 0, 256, 1_024)[rng.below(4)]
        cap = (HUGE, HUGE, 200 + rng.below(600))[rng.below(3)]
        lists.append((prims, budget, slot, cap))
    c = {k: 0 for k in ("old_bad", "full_bad", "full_diverged", "diverged", "wrong_first", "later_stricter",
                        "main_ok_head_err", "main_ok_head_err_not_effect", "main_err_head_ok", "bad",
                        "conversions", "fallbacks",
                        "shadows_skipped", "room_drops", "slot_released", "empty_admitted")}
    first_kinds = {}
    for prims, budget, slot, cap in lists:
        full = compare(prims, HUGE, 0, cap)  # ngân sách đủ: phạm vi I-F1
        c["full_diverged"] += full["diverged"]
        c["full_bad"] += full["bad"]
        c["old_bad"] += classify_old(prims)[0] != len(full["main"].batches) if cap == HUGE else 0
        r = compare(prims, budget, slot, cap)
        c["bad"] += r["bad"]
        if r["diverged"]:
            c["diverged"] += 1
            c["wrong_first"] += r["wrong_first"]
            c["later_stricter"] += r["later_stricter"]
            label = f"{r['first'][0]} {r['first'][1]}→{r['first'][2]}"
            first_kinds[label] = first_kinds.get(label, 0) + 1
        m, h = r["main"], r["head"]
        if m.over_budget == 0 and h.over_budget > 0:
            c["main_ok_head_err"] += 1
            # Khác biệt đầu tiên phải là hiệu ứng: gradient main lùi (hạng 1) mà HEAD giữ, hay bóng main bỏ mà HEAD giữ.
            c["main_ok_head_err_not_effect"] += not (r["first"][0] == "bóng" or r["first"][1] == 1)
        c["main_err_head_ok"] += m.over_budget > 0 and h.over_budget == 0
        c["conversions"] += sum(len(b["members"]) >= 2 for b in h.batches if b["kind"] == "Path")
        c["fallbacks"] += sum(d[2] == 1 for d in m.decisions)
        c["shadows_skipped"] += sum(d[1] == "bóng" and d[2] == 0 for d in m.decisions)
        c["room_drops"] += m.room_drops
        c["slot_released"] += m.room.released != h.room.released
        c["empty_admitted"] += m.empty_admitted
    for k, v in c.items():
        reg[f"a7.{k}"] = v
    reg["a7.random"] = BATCH_RANDOM_LISTS
    reg["a7.first_kinds"] = tuple(sorted(first_kinds.items()))
    out.append(f"- {BATCH_RANDOM_LISTS:,} list ngẫu nhiên (hạt giống 0xBA7C; path cull/rỗng/lỗi/gradient/thường trú, "
               f"chữ rỗng, hình gradient, bóng, nhóm clip rỗng, lồng; trần buffer paint ngẫu nhiên): ngân sách đủ: cây "
               f"khác quyết định {c['full_diverged']}, lệch lượt/lời gọi/byte {c['full_bad']}; r3 khác số lượt main "
               f"{c['old_bad']} (list không trần paint)")
    out.append(f"- cùng list, ngân sách ngẫu nhiên (cộng byte thả được theo thang 0/256/1.024 B): {c['diverged']:,} list "
               f"có quyết định khác nhau; khác biệt đầu tiên mà HEAD khắt khe hơn main: {c['wrong_first']}; theo loại "
               f"của khác biệt đầu tiên: {dict(sorted(first_kinds.items()))}; sau khác biệt đầu tiên có primitive HEAD "
               f"khắt khe hơn main: {c['later_stricter']:,} list; main không bỏ gì mà HEAD bỏ (offscreen: main `Ok`, "
               f"HEAD `Err(Budget)`): {c['main_ok_head_err']:,} list, trong đó khác biệt đầu tiên không phải hiệu ứng "
               f"lùi: {c['main_ok_head_err_not_effect']}; chiều ngược (main bỏ, HEAD không bỏ gì: lợi ích Q-F4): "
               f"{c['main_err_head_ok']:,} list")
    out.append(f"- list không khác quyết định: lệch lượt, lời gọi path, byte theo phân loại cuối, byte HEAD > main, hay "
               f"byte xin ≠ byte ghi, hay vượt ngân sách: {c['bad']}; nhánh đã chạy: lượt nhiều path {c['conversions']:,}, "
               f"hiệu ứng lùi ở main {c['fallbacks']:,}, bỏ bóng {c['shadows_skipped']:,}, path bỏ vì trần paint "
               f"{c['room_drops']:,}, list có thả theo thang khác nhau {c['slot_released']:,}, lưới rỗng được "
               f"nhận {c['empty_admitted']:,}")
    caught_all = []
    for mutation in FIX3_MUTATIONS:
        caught = 0
        for prims, budget, slot, cap in lists:
            r = compare(prims, budget, slot, cap, mutation)
            full = compare(prims, HUGE, 0, cap, mutation)
            caught += bool(r["bad"] or r["wrong_first"] or full["bad"] or full["diverged"])
        reg[f"a7.mut.{mutation}"] = caught
        caught_all.append(f"{mutation} {caught:,}")
    out.append(f"- đột biến của mô hình fix3 (số list bắt được trên {BATCH_RANDOM_LISTS:,}): {'; '.join(caught_all)}")
    # Giới hạn buffer của lớp (review r7 mục 1; 3.1 mục 1): ca biên theo bố cục, rồi cùng 3.000 list với L ngẫu nhiên.
    for name, (prims, limits) in LIMIT_CASES.items():
        rows = []
        for limit in limits:
            r = compare(prims, HUGE, 0, HUGE, limit=limit)
            m, h = r["main"], r["head"]
            caught = tuple(bool(compare(prims, HUGE, 0, HUGE, mu, limit)["bad"]) for mu in LIMIT_MUTATIONS)
            rows.append((limit, tuple(d[2] for d in m.decisions), m.limit_drops, tuple(d[2] for d in h.decisions),
                         h.limit_drops, tuple(len(b["members"]) for b in h.batches if b["kind"] == "Path"), r["bad"],
                         caught))
        reg[f"a7.limit.{name}"] = tuple(rows)
        out.append(f"- giới hạn buffer, ca {name} (V, I như list; ngân sách đủ): " + "; ".join(
            f"L = {'không giới hạn' if lim == HUGE else f'{lim:,} B'}: hạng main {mr} (loại vì giới hạn {md}), HEAD "
            f"{hr} ({hd}), số path mỗi lượt Path của HEAD {shape}, lỗi {bad}, đột biến "
            f"{'/'.join(mu for mu, c in zip(LIMIT_MUTATIONS, cs) if c) or 'không'} bị bắt"
            for lim, mr, md, hr, hd, shape, bad, cs in rows))
    # Fix9 (review r9): mọi giới hạn số học tham số hoá; cùng list với L và các cận đếm ngẫu nhiên, mọi đột biến giới hạn.
    lrng, crng = SplitMix(0x11B1), SplitMix(0xC0DE)
    lc = {k: 0 for k in ("runs", "diverged", "wrong_first", "i32_first", "later_stricter", "bad", "main_drops",
                         "head_drops", "main_more", "main_overflow")}
    lmut = {mu: 0 for mu in ALL_LIMIT_MUTATIONS}
    for prims, budget, slot, cap in lists:
        limit = 48 + lrng.below(4_000)
        cnt = 64 + crng.below(960)
        lim = Limits(limit, cnt, cnt, cnt, cnt // 2)  # quan hệ thật: ba cận `u32` bằng nhau, cận `i32` bằng nửa
        for b, s in ((HUGE, 0), (budget, slot)):
            r = compare(prims, b, s, cap, lim=lim)
            m, h = r["main"], r["head"]
            lc["runs"] += 1
            lc["diverged"] += r["diverged"]
            lc["wrong_first"] += r["wrong_first"]
            lc["i32_first"] += r["i32_first"]
            lc["later_stricter"] += r["later_stricter"]
            lc["bad"] += r["bad"]
            lc["main_drops"] += m.limit_drops > 0
            lc["head_drops"] += h.limit_drops > 0
            lc["main_more"] += m.limit_drops > h.limit_drops
            lc["main_overflow"] += r["main_overflow"]
        for mu in ALL_LIMIT_MUTATIONS:
            rm = compare(prims, HUGE, 0, cap, mu, lim=lim)
            lmut[mu] += bool(rm["bad"] or rm["wrong_first"])
    for k, v in lc.items():
        reg[f"a7.lim.{k}"] = v
    for mu, v in lmut.items():
        reg[f"a7.lim.mut.{mu}"] = v
    out.append(f"- cùng {BATCH_RANDOM_LISTS:,} list, giới hạn buffer L ngẫu nhiên 48..4,047 B (hạt giống 0x11B1) và cận đếm "
               f"ngẫu nhiên giữ quan hệ thật (hạt giống 0xC0DE: cận u32 của chỉ số đỉnh, bộ đếm chỉ số và bản ghi bằng nhau, "
               f"64..1.023; cận i32 của base_vertex bằng nửa), mỗi list hai lượt (ngân sách đủ; ngân sách và thang như trên): {lc['runs']:,} lượt; có path bị "
               f"loại vì giới hạn ở main {lc['main_drops']:,}, ở HEAD {lc['head_drops']:,}, main loại nhiều hơn HEAD "
               f"{lc['main_more']:,}; bộ đếm của main vượt cận (lỗi có sẵn) {lc['main_overflow']:,}; quyết định khác nhau "
               f"{lc['diverged']:,}; khác biệt đầu tiên mà HEAD khắt khe hơn: {lc['wrong_first']} (ngoại lệ i32 đã ghi, "
               f"base_vertex vượt cận khi main còn nhận: {lc['i32_first']:,}); sau đó HEAD khắt khe "
               f"hơn: {lc['later_stricter']:,}; vượt giới hạn (oracle độc lập), lệch byte hay bộ đếm tràn: {lc['bad']}; "
               f"đột biến (số list bắt được, ngân sách đủ): " + "; ".join(f"{mu} {v:,}" for mu, v in lmut.items()))
    # Fix9 (review r9 chặn): vét cạn với cận nhỏ; mọi đường phải chạm biên, mọi đột biến theo đường phải đỏ.
    import itertools
    seqs = [seq for n in range(1, SMALL_DEPTH + 1) for seq in itertools.product(SMALL_ALPHABET, repeat=n)]
    sc = {k: 0 for k in ("runs", "bad", "diverged", "main_overflow", "conversions")}
    edges = {k: 0 for k in EDGE_KINDS}
    for seq in seqs:
        prims = [SMALL_ALPHABET[c] for c in seq]
        for lim in SMALL_LIMITS.values():
            r = compare(prims, HUGE, 0, HUGE, lim=lim)
            h = r["head"]
            sc["runs"] += 1
            for k in ("bad", "diverged", "main_overflow"):
                sc[k] += r[k]
            sc["conversions"] += any(len(b["members"]) >= 2 for b in h.batches if b["kind"] == "Path")
            for k in h.edges:
                edges[k] += 1
    small_mut = {}
    for mu in ALL_LIMIT_MUTATIONS:
        small_mut[mu] = next((("".join(seq), name) for seq in seqs for name, lim in SMALL_LIMITS.items()
                              if compare([SMALL_ALPHABET[c] for c in seq], HUGE, 0, HUGE, mu, lim=lim)["bad"]), None)
    lsmall = SMALL_LIMITS["L∞"]
    reg.update({"a7.small.lists": len(seqs), "a7.small.edges": tuple(edges[k] for k in EDGE_KINDS),
                "a7.small.mut": tuple(small_mut[mu] for mu in ALL_LIMIT_MUTATIONS),
                "a7.small.r9": counter_run([SMALL_ALPHABET["d"], SMALL_ALPHABET["b"]], lim=lsmall),
                "a7.small.r9_edge": counter_run([SMALL_ALPHABET["c"], SMALL_ALPHABET["b"]], lim=lsmall),
                "a7.small.r9_fix8": counter_run([SMALL_ALPHABET["d"], SMALL_ALPHABET["b"]], "fix8_count_rule",
                                                lim=lsmall)})
    for k, v in sc.items():
        reg[f"a7.small.{k}"] = v
    out.append(f"- cận nhỏ (fix9, review r9), vét cạn mọi list dài ≤ {SMALL_DEPTH} trên bảng chữ "
               f"{''.join(SMALL_ALPHABET)} ({len(seqs):,} list) × {len(SMALL_LIMITS)} bộ cận ("
               + "; ".join(f"{n}: {lim!r}" for n, lim in SMALL_LIMITS.items())
               + f"): {sc['runs']:,} lượt; vượt giới hạn (oracle độc lập sau mỗi primitive), lệch byte hay bộ đếm tràn: "
               f"{sc['bad']}; quyết định khác nhau "
               f"{sc['diverged']:,}; bộ đếm của main vượt cận (lỗi có sẵn) {sc['main_overflow']:,}; lượt có phép chuyển "
               f"{sc['conversions']:,}; số lượt mà mỗi đường chạm biên: "
               + ", ".join(f"{k} {v:,}" for k, v in edges.items()))
    out.append("- cận nhỏ, đột biến (phản ví dụ ngắn nhất: list, bộ cận): "
               + "; ".join(f"{mu} {small_mut[mu][0]} ở {small_mut[mu][1]}" if small_mut[mu] else f"{mu} KHÔNG bắt"
                           for mu in ALL_LIMIT_MUTATIONS)
               + f". Ca review r9 thu nhỏ (cận đếm 15, path thường trú I = 9 rồi path cùng clip I = 9): (vẽ, loại vì "
               f"giới hạn, bộ đếm, bản ghi, tràn ở path, lỗi oracle) = {reg['a7.small.r9']}; quy tắc fix8 "
               f"{reg['a7.small.r9_fix8']}; biên I = 6 rồi 9 (tổng đúng 15) {reg['a7.small.r9_edge']}")
    # Bộ đếm của `BatchPlan` (fix8, review r8 mục 4; fix9: trên `Fix3Layer`, giới hạn thật, L không chạm).
    for name, prims in COUNTER_CASES.items():
        reg[f"a7.count.{name}"] = counter_run(prims)
        reg[f"a7.count.{name}.mut"] = tuple(counter_run(prims, mu)[4:] for mu in COUNTER_MUTATIONS)
    i_r8 = COUNTER_CASES["r8"][0][4]
    reg["a7.count.r8.sum"] = i_r8 * R8_DRAWS
    reg["a7.count.r8.frame"] = LONE_RECORD * R8_DRAWS
    reg["a7.count.r8.inst"] = INSTANCE_BYTES * R8_DRAWS
    out.append(f"- bộ đếm BatchPlan trên Fix3Layer (review r8 mục 4, r9; giới hạn thật, L không chạm; (vẽ, loại vì giới "
               f"hạn, bộ đếm, bản ghi instance, tràn ở path, lỗi oracle)): " + "; ".join(
                   f"ca {name}: {reg[f'a7.count.{name}']}; đột biến (tràn ở path, lỗi oracle) " + ", ".join(
                       f"{mu} {m}" for mu, m in zip(COUNTER_MUTATIONS, reg[f"a7.count.{name}.mut"]))
                   for name in COUNTER_CASES)
               + f"; ca r8: tổng chỉ số nếu cộng mọi lượt vào u32 = {reg['a7.count.r8.sum']:,} > {U32_MAX:,}, byte khung "
                 f"{reg['a7.count.r8.frame']:,} B, buffer chỉ số bản ghi {reg['a7.count.r8.inst']:,} B")

# --- A.8 bảng sinh "kịch bản × bất biến" (fix8, review r8: mâu thuẫn giữa các mục của chính kế hoạch) -------------------
# Mỗi hàng: (mã, nhãn, cảnh, tuỳ chọn của `simulate_scene`, khung đọc, mục kế hoạch dùng hàng này). Số của D1–D4, D2',
# I-F3 (a), bảng kỳ vọng 6.2 và ngân sách 7.2/7.3 ghim vào các ô của bảng này (`PINS`); bảng in nguyên văn ở 7.4.
A8_ROWS = (
    ("H1.1", "H1, khung 1", "H1", {}, 1, "D2"),
    ("H1.2", "H1, khung 2", "H1", {}, 2, "D3"),
    ("H1.3", "H1, khung 3", "H1", {}, 3, "D1"),
    ("H1t.2", "H1 sau một khung chỉ có path đầu, khung 2", "H1", {"lone_first": True}, 2, "3.1 mục 0"),
    ("H1t.3", "H1 sau một khung chỉ có path đầu, khung 3", "H1", {"lone_first": True}, 3, "D1"),
    ("H2.1", "H2, khung 1", "H2", {}, 1, "D2, D2'"),
    ("H2.2", "H2, khung 2", "H2", {}, 2, "D3"),
    ("H2.3", "H2, khung 3", "H2", {}, 3, "D1, T1"),
    ("H2.off", "H2, kho tắt", "H2", {"mode": "off"}, 3, "D2, D2', T1-f3"),
    ("H3.1", "H3, khung 1", "H3", {}, 1, "D2, D2'"),
    ("H3.2", "H3, khung 2", "H3", {}, 2, "D3"),
    ("H3.3", "H3, khung 3", "H3", {}, 3, "D1, T1"),
    ("S1", "S1 (H3 cuộn), khung 3", "H3", {"mode": "scroll"}, 3, "D4, T2"),
    ("H4.1", "H4, khung 1", "H4", {}, 1, "D2, D2'"),
    ("H4.2", "H4, khung 2", "H4", {}, 2, "D3"),
    ("H4.3", "H4, khung 3", "H4", {}, 3, "D1, T1'"),
    ("L0", "list không path, khung 3", "L0", {}, 3, "I-F3 (a), D8"),
)
A8_COLUMNS = ("tải lên path (B)", "Δ`instance_bytes` path (B)", "buffer path tạo", "mục kho sau khung",
              "byte kho sau khung (B)", "lời gọi vẽ path", "`main`: tải lên / buffer / lời gọi", "I-F3 (a)")
A8_FIELDS = ("upload", "instance", "buffers", "entries", "store", "calls")
A8_MUTATIONS = (("convert_keeps_history",), ("convert_keeps_entry",), ("convert_keeps_history", "convert_keeps_entry"))


def a8_rows(mutation=None):
    """Bảng: mã → (sáu số của HEAD, ba số của `main`, I-F3 (a) áp dụng). I-F3 (a) áp cho list không path trên bộ vẽ mà
    kho chưa từng có mục (sửa review r8 mục 3); trong phạm vi đó bộ đếm của HEAD phải bằng `main` (kiểm ở `main()`)."""
    table = {}
    for code, _, scene, opts, frame, _ in A8_ROWS:
        rows = simulate_scene(scene, frame, mutation=mutation, checked=mutation is None, **opts)
        r, m = rows[frame - 1], main_frame(scene)
        applies = SCENES[scene][0] == 0 and all(x["entries"] == 0 and x["store"] == 0 for x in rows)
        table[code] = tuple(r[k] for k in A8_FIELDS) + (m["upload"], m["buffers"], m["calls"], applies)
    return table


def a8_lines(table):
    """Bảng markdown (in ở phụ lục A và chép nguyên văn ở 7.4; `--check` so cả hai)."""
    lines = ["| Kịch bản (bộ vẽ offscreen, ngân sách đủ) | Mục | " + " | ".join(A8_COLUMNS) + " |",
             "|---|---|" + "---:|" * 7 + "---|"]
    for code, label, _, _, _, item in A8_ROWS:
        row = table[code]
        head = " | ".join(vi_int(x) for x in row[:6])
        lines.append(f"| {label} (`{code}`) | → {item} | {head} | {vi_int(row[6])} / {row[7]} / {row[8]} | "
                     f"{'có: bằng `main`' if row[9] else 'không (list có path)'} |")
    return lines


def part_a8(out, reg):
    out.append("## A.8 Bảng sinh kịch bản × bất biến (simulate_scene, cùng hàm với A.2 và A.6; chép ở 7.4)")
    table = a8_rows()
    for code, row in table.items():
        reg[f"a8.{code}"] = row
    out.extend(a8_lines(table))
    ab = {name: tuple(r["entries"] for r in simulate_scene(name, 5, ab=True)) for name in B9_HIT_SCENES}
    for name, seq in ab.items():
        reg[f"a8.ab.{name}"] = seq
    out.append("- resident_len khung 1..5 theo kịch bản 6.2 (khung 4 sau thu hồi mọi mục rảnh, khung 5 sau áp lực "
               "Hidden): " + "; ".join(f"{name} {', '.join(str(x) for x in seq)}" for name, seq in ab.items()))
    # Fix9 (review r9 mục nhỏ 4): H1 cuộn (lượt nhiều path, khoá đổi mỗi khung) chạy hết, cùng khoá cho vẽ và chuyển.
    scroll = tuple(tuple(r[k] for k in A8_FIELDS) for r in simulate_scene("H1", 3, mode="scroll"))
    reg["a8.H1.scroll"] = scroll
    out.append("- H1 cuộn (khoá đổi mỗi khung; ca hồi quy review r9), khung 1..3 (" + ", ".join(A8_FIELDS) + "): "
               + "; ".join("(" + ", ".join(vi_int(x) for x in r) + ")" for r in scroll))
    for mu in A8_MUTATIONS:
        bad = a8_rows(mu if len(mu) > 1 else mu[0])
        changed = [(code, A8_FIELDS[k], table[code][k], bad[code][k]) for code, _, _, _, _, _ in A8_ROWS
                   for k in range(len(A8_FIELDS)) if table[code][k] != bad[code][k]]
        name = "+".join(mu)
        reg[f"a8.mut.{name}"] = (len(changed), changed[0][:2] if changed else None)
        out.append(f"- đột biến {name}{' (luật fix7)' if len(mu) > 1 else ''}: đổi {len(changed)} ô: "
                   + "; ".join(f"{code} {field} {old:,} → {new:,}" for code, field, old, new in changed))


# --- A.9 trình tự bước (fix10, review r10; kế hoạch 4.1) -------------------------------------------------------------
# Mỗi ca dựng trạng thái bằng bảng bước ĐÚNG, rồi gắn bảng của lần chạy (đúng hay đột biến) và chạy MỘT thao tác; quan
# sát gồm kết cục và tài nguyên SAU thao tác (cả khi từ chối: tác dụng phụ còn lại), và vi phạm bất biến (`check`).
# Kỳ vọng viết tay theo mã thật / thiết kế ở bảng 4.1 (số nhỏ, byte).
A9_ENTRY = 100
A9_MUT = [None]  # đột biến có tên của lượt chạy ca (gắn vào mọi mô hình ca dựng)
A9_FLAG = [True]  # cờ vòng đời của `a9_verdict` (tắt chỉ để đo đột biến `budget_after_begin` bằng hành vi)
A9_ENTRY_POINT = "a9_begin_frame"


def a9_begin_frame(s, window=False, act=False, budget=None, cpu=None, pool=None, scene=None, rcpu=None, pend=None):
    """Lối DUY NHẤT để một ca A.9 mở lần thử (fix11, review r11 chặn: bản fix10 của `a9_store` gọi `begin` rồi mới gán
    ngân sách, nên bỏ qua thu hồi đầu khung của I-F4 (c)). Trình tự như mã thật: `set_budget` (và ô rảnh, `R` còn từ
    khung trước) xảy ra GIỮA hai khung, rồi `begin` thấy ngân sách mới và thu hồi theo I-F4 (c). `act`: qua `act_begin`
    (báo oracle). Kiểm tự động: `a9_lifecycle_offenders` (AST: không hàm `a9_*` nào khác, không ca nào gọi `begin`/
    `act_begin` hay gán `budget`/`cpu_budget`) và cờ `begun_with` (`a9_verdict`). Đột biến `budget_after_begin`: mở lần
    thử rồi mới gán (bản fix10)."""
    def assign():
        if budget is not None:
            s.budget = budget
        if cpu is not None:
            s.cpu_budget = cpu
        if pool is not None:
            s.pool = list(pool)
        if scene is not None:
            s.scene = scene
        if rcpu is not None:
            s.reserved_cpu = rcpu
        if pend is not None:
            s.pending_instance = pend
    late = A9_MUT[0] == "budget_after_begin"
    if not late:
        assign()
    if act:
        act_begin(s, window)
    else:
        StoreModel.begin(s, window)
    if late:
        assign()
    return s


def a9_store(entries=(), budget=HUGE, cap=None, pool=(), scene=0, cpu=None, done=True, rcpu=0, pend=0):
    """Kho offscreen có các mục `entries` (cỡ `A9_ENTRY`, tạo cùng một lần thử theo thứ tự khoá: LRU theo khoá), sau
    submit; `done`: đã `read_back` (GPU xong; không: mọi mục còn bay). Rồi ngân sách, CPU, pool, `R` cho trước được đặt
    giữa hai khung và một lần thử offscreen mới mở (`a9_begin_frame`: thu hồi đầu khung của I-F4 (c) nếu vượt).
    `rcpu`, `pend`: `reserved_cpu`, `pending_instance` của lần thử (fix11, review r11 mục 2)."""
    s = a9_begin_frame(StoreModel(PATH_GPU_BYTES if cap is None else cap, HUGE, A9_MUT[0], history=False))
    for k in entries:
        s.promote(k, A9_ENTRY)
    s.submit()
    if done:
        s.wait()
    return a9_begin_frame(s, budget=budget, cpu=cpu, pool=pool, scene=scene, rcpu=rcpu, pend=pend)


def a9_used(s, n):
    """Lớp đã nhận `n` B instance (`used_here`) trước thao tác của ca (phép nhận chỗ thường, bảng đúng)."""
    assert s.admit(n)
    return s


def a9_lifecycle_offenders(source=None):
    """Kiểm tĩnh (AST) của vòng đời ca A.9 (fix11): trong mọi hàm cấp đầu tên `a9_*` (trừ `a9_begin_frame`) và trong
    `A9_CASES`, không lời gọi `begin`/`act_begin` (thuộc tính hay tên) và không phép gán vào thuộc tính `budget`/
    `cpu_budget` (cả trong bộ, vd. `s.budget, s.pool = ...` của fix10). `source`: mã cần kiểm (mặc định: tệp này).
    Trả [(nơi, dòng, tên)]."""
    import ast
    tree = ast.parse(pathlib.Path(__file__).read_text(encoding="utf-8") if source is None else source)
    bad = []
    for node in tree.body:
        if isinstance(node, ast.FunctionDef) and node.name.startswith("a9_") and node.name != A9_ENTRY_POINT:
            scope = node.name
        elif isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == "A9_CASES" for t in node.targets):
            scope = "A9_CASES"
        else:
            continue
        for sub in ast.walk(node):
            if isinstance(sub, ast.Call):
                f = sub.func
                name = f.attr if isinstance(f, ast.Attribute) else f.id if isinstance(f, ast.Name) else None
                if name in ("begin", "act_begin"):
                    bad.append((scope, sub.lineno, name))
            targets = (sub.targets if isinstance(sub, ast.Assign)
                       else [sub.target] if isinstance(sub, (ast.AugAssign, ast.AnnAssign)) else [])
            for t in targets:
                for el in (t.elts if isinstance(t, ast.Tuple) else [t]):
                    if isinstance(el, ast.Attribute) and el.attr in ("budget", "cpu_budget"):
                        bad.append((scope, sub.lineno, el.attr))
    return bad


# Đột biến của phép kiểm tĩnh: mỗi đoạn thêm vào cuối mã phải làm `a9_lifecycle_offenders` báo lỗi.
A9_LIFECYCLE_MUTANTS = (
    "\n\ndef a9_mut_direct_begin(s):\n    s.begin(False)\n",
    "\n\ndef a9_mut_act_begin(s):\n    act_begin(s, True)\n",
    "\n\ndef a9_mut_fix10(s):\n    s.budget, s.pool, s.scene = 1, [], 0\n",
    "\n\ndef a9_mut_cpu(s):\n    s.cpu_budget = 1\n",
)


def a9_verdict(s, step, allocated=False):
    if A9_FLAG[0] and s.begun_with != s.budgets():
        return (f"ngân sách đổi sau begin: mở lần thử với {s.begun_with}, nay {s.budgets()} (cờ vòng đời "
                f"'ngân sách đặt trước begin')")
    s.report()
    try:
        s.check(step, "ca bước", allocated)
    except Violation as v:
        return str(v).split(": ", 1)[1]
    return None


def a9_draw(s, tables, key, size=A9_ENTRY):
    """Một lần vẽ path đứng riêng dưới bảng `tables`: (kết cục của mô hình, kết cục quan sát, mục, ghim, byte khung,
    `over_budget`, byte kho, vi phạm)."""
    s.tables = tables
    frame, had = s.frame, key in s.entries
    got = s.draw(key, size)
    seen = classify_draw(frame, had, s, key, size)
    s.oracle.observe(key, seen)
    return (got, seen, tuple(sorted(s.entries)), tuple(sorted(s.pinned)), s.frame, s.over_budget, s.ledger,
            a9_verdict(s, 0, seen in ALLOCATING))


def a9_admit(s, tables, n):
    s.tables = tables
    ok = s.admit(n)
    return ok, tuple(sorted(s.entries)), tuple(s.pool), s.scene, s.frame, s.over_budget, a9_verdict(s, 0, ok)


def a9_room(tables, calls, budget, slot, cpu=None, scene=0):
    r = Room(budget, slot, cpu, scene, A9_MUT[0])
    r.tables = tables
    got = tuple(r.fits(n) for n in calls)
    return got, tuple(r.pool), r.scene, r.released, r.bad


def a9_release(tables, done):
    """Mục A 100 B tạo và submit ở lần thử trước; `done`: GPU đã xong (`read_back`); rồi áp lực (thả bắt buộc)."""
    s = StoreModel(PATH_GPU_BYTES, HUGE, A9_MUT[0], history=False)
    a9_begin_frame(s)
    s.promote("A", A9_ENTRY)
    s.submit()
    if done:
        s.wait()
    s.tables = tables
    act_pressure(s)
    return (tuple(sorted(s.entries)), s.ledger, tuple(sorted(s.waves.items())), tuple(sorted(s.deferred)),
            a9_verdict(s, 0))


def a9_reclaim(tables, tex, convert=False):
    """Cửa sổ vẽ A (nâng lên) rồi submit; lần thử offscreen; `convert`: thay vào đó lần thử offscreen vừa nâng A rồi
    chuyển A sang lượt nhiều path (mục thả vào đợt `submitted + 1`, review r10 mục 3); `tex`: có texture chờ trả."""
    s = StoreModel(PATH_GPU_BYTES, HUGE, A9_MUT[0], history=False)
    if convert:
        a9_begin_frame(s, False, act=True)
        act_draw(s, "A", A9_ENTRY)
        act_convert(s, "A", 50)
    else:
        a9_begin_frame(s, True, act=True)
        act_draw(s, "A", A9_ENTRY)
        act_submit(s)
        a9_begin_frame(s, False, act=True)
    s.tex_pending = tex
    s.tables = tables
    got = s.reclaim_textures()
    return (got, s.completed, s.gpu_done, s.tex_pending, tuple(sorted(s.waves.items())), tuple(sorted(s.deferred)),
            a9_verdict(s, 0))


def a9_read_back(tables):
    """Offscreen: nâng A, submit, lỗi scope (A vào đợt chờ trả 1, GPU chưa xong), rồi `read_back`."""
    s = StoreModel(PATH_GPU_BYTES, HUGE, A9_MUT[0], history=False)
    a9_begin_frame(s, False, act=True)
    act_draw(s, "A", A9_ENTRY)
    act_submit(s)
    s.scope_error()
    s.tables = tables
    s.wait()
    return s.completed, s.gpu_done, tuple(sorted(s.waves.items())), tuple(s.deferred), s.ledger, a9_verdict(s, 0)


def a9_poll(tables):
    """Cửa sổ: nâng A, submit, áp lực (A vào đợt 1), GPU xong submit 1 (callback), rồi lần vẽ kế: `poll(Poll)`."""
    s = StoreModel(PATH_GPU_BYTES, HUGE, A9_MUT[0], history=False)
    a9_begin_frame(s, True, act=True)
    act_draw(s, "A", A9_ENTRY)
    act_submit(s)
    act_pressure(s)
    s.gpu_done = 1
    s.deferred = [(m, b) for m, b in s.deferred if m > s.gpu_done]
    s.tables = tables
    a9_begin_frame(s, True, act=True)
    return s.completed, tuple(sorted(s.waves.items())), s.ledger, a9_verdict(s, 0)


R36 = LONE_RECORD
A9_CASES = {
    # Dùng mục có sẵn (review r10 mục 1): A, B 100 B, GPU đã xong; vẽ A (36 B). Ca Codex r10: ngân sách 200 B.
    # Fix11 (review r11 chặn): ngân sách đặt giữa hai khung, trước `begin` (I-F4 (c)). Khi B trả ngay được, đầu khung
    # đã đưa byte giữ ≤ ngân sách, nên "thu hồi B (≥ 36 B) vẫn thiếu" không xảy ra với mục đã xong; ca fix10 (135 B) thành
    # ca Codex r11 (đầu khung thu hồi A theo LRU); "thang không thu hồi được, thiếu 1 B" dùng B còn bay.
    "use": (
        ("vừa, không thả", lambda tb: a9_draw(a9_store("AB", 236), tb, "A"),
         ("resident", "resident", ("A", "B"), ("A",), R36, 0, 200, None)),
        ("ca Codex r10: thang thu hồi B (ngân sách 200 B)", lambda tb: a9_draw(a9_store("AB", 200), tb, "A"),
         ("resident", "resident", ("A",), ("A",), R36, 0, 100, None)),
        ("ca Codex r11: ngân sách 135 B < byte giữ: đầu khung thu hồi A (LRU), A không thường trú, thang thu hồi B vẫn "
         "thiếu 1 B", lambda tb: a9_draw(a9_store("AB", 135), tb, "A"),
         ("rejected", "rejected", (), (), 0, 1, 0, None)),
        ("B còn bay: thang không thu hồi được, thiếu 1 B", lambda tb: a9_draw(
            a9_store("AB", 2 * A9_ENTRY + R36 - 1, done=False), tb, "A"),
         ("rejected", "rejected", ("A", "B"), (), 0, 1, 200, None)),
        ("GPU biên đủ (chỉ A)", lambda tb: a9_draw(a9_store("A", 136), tb, "A"),
         ("resident", "resident", ("A",), ("A",), R36, 0, 100, None)),
        ("GPU thiếu 1 B (chỉ A)", lambda tb: a9_draw(a9_store("A", 135), tb, "A"),
         ("rejected", "rejected", ("A",), (), 0, 1, 100, None)),
        ("CPU biên đủ", lambda tb: a9_draw(a9_store("AB", 236, cpu=R36), tb, "A"),
         ("resident", "resident", ("A", "B"), ("A",), R36, 0, 200, None)),
        ("CPU thiếu 1 B: không thả gì", lambda tb: a9_draw(a9_store("AB", 236, cpu=R36 - 1), tb, "A"),
         ("rejected", "rejected", ("A", "B"), (), 0, 1, 200, None))),
    # Nâng lên (I-F4 (b), review r10 mục 2): B 100 B chưa có mục.
    "promote": (
        ("trần: thu hồi A rồi nâng B; ngân sách chỉ đủ sau thu hồi", lambda tb: a9_draw(
            a9_store("A", 2 * A9_ENTRY + R36 - 1, cap=A9_ENTRY), tb, "B"),
         ("promoted", "promoted", ("B",), ("B",), R36, 0, 100, None)),
        ("GPU biên đủ", lambda tb: a9_draw(a9_store((), A9_ENTRY + R36), tb, "B"),
         ("promoted", "promoted", ("B",), ("B",), R36, 0, 100, None)),
        ("GPU thiếu 1 B", lambda tb: a9_draw(a9_store((), A9_ENTRY + R36 - 1), tb, "B"),
         ("rejected", "rejected", (), (), 0, 1, 0, None)),
        ("CPU biên đủ (36 B: lưới không tốn CPU)", lambda tb: a9_draw(a9_store((), 1_000, cpu=R36), tb, "B"),
         ("promoted", "promoted", ("B",), ("B",), R36, 0, 100, None)),
        ("CPU thiếu 1 B", lambda tb: a9_draw(a9_store((), 1_000, cpu=R36 - 1), tb, "B"),
         ("rejected", "rejected", (), (), 0, 1, 0, None))),
    # Phép nhận chỗ thường n B với kho: A 100 B, ô rảnh pool, `R`.
    "admit": (
        ("vừa", lambda tb: a9_admit(a9_store("A", 150), tb, 50), (True, ("A",), (), 0, 50, 0, None)),
        ("bậc ô rảnh trước kho", lambda tb: a9_admit(a9_store("A", 180, pool=(40,)), tb, 70),
         (True, ("A",), (), 0, 70, 0, None)),
        ("bậc kho trước R", lambda tb: a9_admit(a9_store("A", 150, scene=30), tb, 60),
         (True, (), (), 30, 60, 0, None)),
        ("bậc R", lambda tb: a9_admit(a9_store((), 100, scene=50), tb, 80), (True, (), (), 0, 80, 0, None)),
        # Fix11: ngân sách 150 → 170 B (= byte giữ): ở 150 B đầu khung đã thu hồi A (I-F4 (c)), ca không còn qua bậc kho.
        ("thả hết vẫn thiếu (tác dụng phụ)", lambda tb: a9_admit(a9_store("A", 170, pool=(40,), scene=30), tb, 200),
         (False, (), (), 0, 0, 1, None)),
        ("chỉ thiếu CPU: không thả gì", lambda tb: a9_admit(a9_store("A", 1_000, pool=(40,), scene=30, cpu=59), tb, 60),
         (False, ("A",), (40,), 30, 0, 1, None)),
        ("CPU biên đủ", lambda tb: a9_admit(a9_store("A", 1_000, pool=(40,), scene=30, cpu=60), tb, 60),
         (True, ("A",), (40,), 30, 60, 0, None)),
        ("GPU biên đủ", lambda tb: a9_admit(a9_store((), 60), tb, 60), (True, (), (), 0, 60, 0, None)),
        ("GPU thiếu 1 B", lambda tb: a9_admit(a9_store((), 59), tb, 60), (False, (), (), 0, 0, 1, None)),
        # Fix11 (review r11 mục 2): phía CPU có phần đã dùng KHÁC 0, mỗi thành phần của `totals` riêng (các thành phần
        # khác 0), biên đủ và thiếu 1 B, nhận 60 B, GPU dư (1.000 B): `reserved_cpu` 20, `pending_instance` 20,
        # `used_here` 20 (lớp đã nhận 20 B). `demand.instance`: ca "CPU biên đủ" / "chỉ thiếu CPU" ở trên.
        ("CPU: reserved_cpu 20 B, biên đủ", lambda tb: a9_admit(a9_store((), 1_000, cpu=80, rcpu=20), tb, 60),
         (True, (), (), 0, 60, 0, None)),
        ("CPU: reserved_cpu 20 B, thiếu 1 B", lambda tb: a9_admit(a9_store((), 1_000, cpu=79, rcpu=20), tb, 60),
         (False, (), (), 0, 0, 1, None)),
        ("CPU: pending_instance 20 B, biên đủ", lambda tb: a9_admit(a9_store((), 1_000, cpu=80, pend=20), tb, 60),
         (True, (), (), 0, 60, 0, None)),
        ("CPU: pending_instance 20 B, thiếu 1 B", lambda tb: a9_admit(a9_store((), 1_000, cpu=79, pend=20), tb, 60),
         (False, (), (), 0, 0, 1, None)),
        ("CPU: used_here 20 B, biên đủ", lambda tb: a9_admit(a9_used(a9_store((), 1_000, cpu=80), 20), tb, 60),
         (True, (), (), 0, 80, 0, None)),
        ("CPU: used_here 20 B, thiếu 1 B", lambda tb: a9_admit(a9_used(a9_store((), 1_000, cpu=79), 20), tb, 60),
         (False, (), (), 0, 20, 1, None)),
        # Issue #205 mục 1 (review r12): `pending_instance` cũng ở phía GPU (`live`), CPU dư.
        ("GPU: pending_instance 20 B, biên đủ", lambda tb: a9_admit(a9_store((), 80, pend=20), tb, 60),
         (True, (), (), 0, 60, 0, None)),
        ("GPU: pending_instance 20 B, thiếu 1 B", lambda tb: a9_admit(a9_store((), 79, pend=20), tb, 60),
         (False, (), (), 0, 0, 1, None))),
    # Room của A.7 (review r10 mục 4): ngân sách 100 B, bậc ô rảnh 40 B, `R`.
    "room": (
        ("vừa", lambda tb: a9_room(tb, (60,), 100, 40), ((True,), (40,), 0, 0, None)),
        ("thả một bậc", lambda tb: a9_room(tb, (80,), 100, 40), ((True,), (), 0, 1, None)),
        ("thả hết vẫn thiếu (tác dụng phụ)", lambda tb: a9_room(tb, (120,), 100, 40), ((False,), (), 0, 1, None)),
        ("thả hết vẫn thiếu, rồi phép sau", lambda tb: a9_room(tb, (120, 90), 100, 40),
         ((False, True), (), 0, 1, None)),
        ("chỉ thiếu CPU", lambda tb: a9_room(tb, (60,), 100, 40, cpu=55), ((False,), (40,), 0, 0, None)),
        ("bậc R", lambda tb: a9_room(tb, (90,), 100, 0, scene=30), ((True,), (), 0, 1, None)),
        ("bậc ô rảnh trước R", lambda tb: a9_room(tb, (60,), 100, 40, scene=30), ((True,), (), 30, 1, None)),
        ("thả cả R vẫn thiếu", lambda tb: a9_room(tb, (120,), 100, 40, scene=30), ((False,), (), 0, 2, None))),
    "release": (
        ("mục GPU đã xong: trả ngay", lambda tb: a9_release(tb, True), ((), 0, (), (), None)),
        ("mục còn bay: đợt chờ trả 1", lambda tb: a9_release(tb, False),
         ((), A9_ENTRY, (((0, 1), A9_ENTRY),), ((1, A9_ENTRY),), None))),
    "reclaim": (
        ("không texture chờ: Ok(false), không chờ", lambda tb: a9_reclaim(tb, False),
         (False, 0, 0, False, (), (), None)),
        ("có texture chờ: chờ, Ok(true)", lambda tb: a9_reclaim(tb, True), (True, 1, 1, False, (), (), None)),
        ("ca Codex r10: mục vừa nâng rồi chuyển (đợt submitted + 1)", lambda tb: a9_reclaim(tb, True, True),
         (True, 0, 0, False, (((0, 1), A9_ENTRY),), ((1, A9_ENTRY),), None))),
    "read_back": (
        ("đợt chờ trả 1 sau lỗi scope", lambda tb: a9_read_back(tb), (1, 1, (), (), 0, None)),),
    "poll": (
        ("cửa sổ: GPU xong submit 1", lambda tb: a9_poll(tb), (1, (), 0, None)),),
}
# Đột biến có tên (không phải đổi bảng): mỗi cái phải đỏ ở ít nhất một ca của thao tác ghi kèm.
A9_NAMED = (("no_cpu_limit", ("use", "promote", "admit")), ("no_gpu_limit", ("use", "promote", "admit")),
            ("wait_clears_deferred", ("reclaim",)), ("release_only_if_enough", ("room",)),
            ("budget_after_begin", ("use", "admit")), ("cpu_no_reserved", ("admit",)), ("cpu_no_pending", ("admit",)),
            ("cpu_no_used_here", ("admit",)), ("cpu_no_demand", ("use", "promote", "admit")),
            ("gpu_no_pending", ("admit",)))

# Issue #205 mục 1 (review r12): phép đối chiếu với chuỗi kho tắt (`StoreModel.reserve`, I-F3 (b) giao I-F10 (c)) khi
# `pending_instance` = 20 B. Quan sát: (kho nhận, mục còn, `over_budget`, trong phạm vi, khác biệt I-F10 (c), vi phạm).
RESERVE_CASES = (
    ("kho rỗng, biên đủ (20 + 80 = 100)", lambda: a9_reserve(a9_store((), 100, pend=20), 80),
     (True, (), 0, 1, 0, None)),
    ("kho rỗng, thiếu 1 B (20 + 80 > 99)", lambda: a9_reserve(a9_store((), 99, pend=20), 80),
     (False, (), 1, 1, 0, None)),
    ("ca Codex r12: kho rỗng, ngân sách 100 B, xin 90 B", lambda: a9_reserve(a9_store((), 100, pend=20), 90),
     (False, (), 1, 1, 0, None)),
    ("A 100 B còn bay, biên đủ (b-i: 100 + 20 + 60 = 180)", lambda: a9_reserve(a9_store("A", 180, done=False, pend=20), 60),
     (True, ("A",), 0, 1, 0, None)),
    ("A còn bay, thiếu 1 B (179 B): ngoài phạm vi, I-F10 (c)", lambda: a9_reserve(a9_store("A", 179, done=False, pend=20), 60),
     (False, ("A",), 1, 0, 1, None)),
    ("A đã xong, 179 B: thang thu hồi A (b-ii)", lambda: a9_reserve(a9_store("A", 179, pend=20), 60),
     (True, (), 0, 1, 0, None)),
)
RESERVE_MUTATIONS = ("store_off_no_pending", "scope_no_pending", "gpu_no_pending")

# `totals`/`within` so với số viết tay. Bốn hàng đầu là số của test Rust có sẵn (`resource/mod.rs`:
# `admission_subtracts_reserved_held_and_live`, `admission_uses_both_gpu_and_cpu_and_never_overflows`; `other` gộp
# `reserved_gpu` + `held`); hai hàng sau theo `viewport_demand_counts_the_blit_instance_on_both_sides` (`Demand::gpu` chỉ
# ở phía GPU); hai hàng cuối: `pending_instance` ở phía CPU. (ngân sách GPU, CPU, other, reserved_cpu, pending_instance,
# used_here, gpu, inst) → (tổng GPU, GPU vừa, CPU vừa).
TOTALS_CASES = (
    ((1_000, 1_000, 300, 0, 50, 30, 0, 620), (1_000, True, True)),
    ((1_000, 1_000, 300, 0, 50, 30, 0, 621), (1_001, False, True)),
    ((1_000, 100, 0, 90, 0, 0, 0, 10), (10, True, True)),
    ((1_000, 100, 0, 90, 0, 0, 0, 11), (11, True, False)),
    ((1_064, 64, 0, 0, 0, 0, 1_000, 64), (1_064, True, True)),
    ((1_064, 63, 0, 0, 0, 0, 1_001, 64), (1_065, False, False)),
    ((1_000, 80, 0, 0, 20, 0, 0, 60), (80, True, True)),
    ((1_000, 79, 0, 0, 20, 0, 0, 60), (80, True, False)),
)


def a9_reserve(s, n):
    ok = s.reserve(n)
    return (ok, tuple(sorted(s.entries)), s.over_budget, s.stats["path_free_in_scope"], s.stats["path_free_differs"],
            a9_verdict(s, 0, ok))


def reserve_first_red(mutation=None):
    A9_MUT[0] = mutation
    try:
        return next((name for name, run, want in RESERVE_CASES if run() != want), None)
    finally:
        A9_MUT[0] = None


def totals_case(case):
    budget, cpu, other, rcpu, pend, used, gpu, inst = case
    s = StoreModel(HUGE, budget)
    s.cpu_budget, s.other, s.reserved_cpu, s.pending_instance, s.frame = cpu, other, rcpu, pend, used
    return (s.totals(s.held(), gpu, inst)[0], *s.within(s.held(), gpu, inst))


# Nơi được ĐỌC từng thuộc tính ngân sách (kiểm tĩnh, issue #205 mục 1). `Room` (A.7) có ngân sách trừu tượng riêng,
# không phải bản chép của `Accounting`.
BUDGET_READERS = {
    "budget": {"StoreModel.within", "StoreModel.gpu_over_budget", "StoreModel.budgets", "Room.free", "Room.room"},
    "cpu_budget": {"StoreModel.totals", "StoreModel.budgets"},
    "pending_instance": {"StoreModel.totals", "StoreModel.signature"},
    "reserved_cpu": {"StoreModel.totals", "StoreModel.signature"},
}


def budget_offenders(source=None):
    """Kiểm tĩnh (AST): mọi phép so ngân sách của `StoreModel` đi qua `totals`. (i) `budget`, `cpu_budget`,
    `pending_instance`, `reserved_cpu` chỉ được đọc ở `BUDGET_READERS`; (ii) `within` gọi `totals`; (iii) `budgets()` chỉ
    được gọi ở `begin`, `signature`, `a9_verdict`. Trả [(nơi, dòng, tên)]."""
    import ast
    tree = ast.parse(pathlib.Path(__file__).read_text(encoding="utf-8") if source is None else source)
    bad = []

    def scan(node, scope):
        called = set()
        for sub in ast.walk(node):
            if isinstance(sub, ast.Attribute) and isinstance(sub.ctx, ast.Load):
                if sub.attr in BUDGET_READERS and scope not in BUDGET_READERS[sub.attr]:
                    bad.append((scope, sub.lineno, sub.attr))
                if sub.attr == "budgets" and scope not in ("StoreModel.begin", "StoreModel.signature", "a9_verdict"):
                    bad.append((scope, sub.lineno, sub.attr))
            if isinstance(sub, ast.Call) and isinstance(sub.func, ast.Attribute):
                called.add(sub.func.attr)
        if scope == "StoreModel.within" and "totals" not in called:
            bad.append((scope, node.lineno, "không gọi totals"))

    for node in tree.body:
        if isinstance(node, ast.ClassDef):
            for item in node.body:
                scan(item, f"{node.name}.{getattr(item, 'name', '')}")
        else:
            scan(node, getattr(node, "name", "cấp tệp"))
    return bad


# Đột biến của phép kiểm tĩnh (mỗi đoạn thêm vào cuối mã phải bị bắt): phép so tay của bản trước #205 trong `reserve`,
# phép so ở một hàm ngoài lớp, ngân sách qua biến cục bộ, `within` không qua `totals`, `budgets()` dùng để so.
BUDGET_MUTANTS = (
    "\n\nclass StoreModel:\n    def reserve(self, n):\n        return self.other + self.frame + n <= self.budget\n",
    "\n\ndef helper(s, n):\n    return s.reserved_cpu + n <= s.cpu_budget\n",
    "\n\nclass StoreModel:\n    def admit(self, n):\n        b = self.budget\n        return self.held() + n <= b\n",
    "\n\nclass StoreModel:\n    def within(self, held, n):\n        return held + n <= self.budget\n",
    "\n\ndef helper(s, n):\n    return s.held() + n <= s.budgets()[0]\n",
)


def step_mutants(op):
    """Mọi bảng đột biến của `op`: bỏ từng bước, đổi chỗ từng cặp bước kề nhau. Trả [(nhãn, bảng)]."""
    order = STEP_ORDER[op]
    out = [(f"bỏ {order[i]}", order[:i] + order[i + 1:]) for i in range(len(order))]
    out += [(f"đổi {order[i]}↔{order[i + 1]}", order[:i] + (order[i + 1], order[i]) + order[i + 2:])
            for i in range(len(order) - 1)]
    return out


def a9_first_red(op, tables, mutation=None):
    """Ca đầu tiên của `op` mà quan sát khác kỳ vọng dưới `tables` (và đột biến có tên `mutation`), hay None."""
    A9_MUT[0] = mutation
    try:
        for name, run, want in A9_CASES[op]:
            try:
                got = run(tables)
            except Exception as e:  # bảng đột biến làm mô hình hỏng giữa thao tác: cũng là đỏ
                got = ("lỗi", repr(e))
            if got != want:
                return name
        return None
    finally:
        A9_MUT[0] = None


def step_methods():
    """Tên bước của bảng khớp phương thức của mô hình: mỗi bước có `op__bước`, không phương thức `op__x` nào thừa."""
    bad = []
    for op, order in STEP_ORDER.items():
        cls = Room if op == "room" else StoreModel
        have = {m.split("__", 1)[1] for m in vars(cls) if m.startswith(f"{op}__")}
        if have != set(order):
            bad.append((op, tuple(sorted(set(order) - have)), tuple(sorted(have - set(order)))))
    return tuple(bad)


STEP_BEGIN, STEP_END = "<!-- bảng sinh trình tự bước (4.1): bắt đầu -->", "<!-- bảng sinh trình tự bước (4.1): hết -->"


def step_table():
    """Bảng 4.1 của kế hoạch, sinh từ `STEPS` (một hàng mỗi bước, theo thứ tự chạy)."""
    lines = [f"| Thao tác | # | Bước (phương thức) | Mã thật (`{REF}`) hay thiết kế | Việc làm |", "|---|---|---|---|---|"]
    for op, steps in STEPS.items():
        for n, (name, ref, what) in enumerate(steps, 1):
            lines.append(f"| `{op}` | {n} | `{name}` (`{op}__{name}`) | {ref} | {what} |")
    return lines


def step_table_mutations(body_lines):
    """Đột biến của bảng 4.1 chép trong kế hoạch: bỏ từng hàng bước, đổi chỗ từng cặp hàng kề nhau (bản sao trong bộ
    nhớ); mỗi bản phải khác bảng sinh. Trả (bắt, tổng)."""
    want, caught, total = step_table(), 0, 0
    rows = list(range(2, len(body_lines)))
    for i in rows:
        total += 1
        caught += body_lines[:i] + body_lines[i + 1:] != want
    for i in rows[:-1]:
        mutated = list(body_lines)
        mutated[i], mutated[i + 1] = mutated[i + 1], mutated[i]
        total += 1
        caught += mutated != want
    return caught, total


def part_a9(out, reg):
    out.append("## A.9 Trình tự bước của thao tác kho và phép nhận chỗ (4.1; fix10, review r10)")
    cases = design = mutants = red = 0
    for op, order in STEP_ORDER.items():
        ok = sum(run(STEP_ORDER) == want for _, run, want in A9_CASES[op])
        cases += len(A9_CASES[op])
        design += ok
        rows = []
        for label, table in step_mutants(op):
            first = a9_first_red(op, dict(STEP_ORDER, **{op: table}))
            mutants += 1
            red += first is not None
            rows.append(f"{label}: {first or 'KHÔNG đỏ'}")
        reg[f"a9.{op}"] = (len(order), len(A9_CASES[op]), ok, sum(not r.endswith("KHÔNG đỏ") for r in rows),
                           len(rows))
        out.append(f"- {op} ({len(order)} bước: {' → '.join(order)}): {len(A9_CASES[op])} ca, thiết kế đúng kỳ vọng "
                   f"{ok}/{len(A9_CASES[op])}; đột biến bước (ca đỏ đầu tiên): " + "; ".join(rows))
    named = []
    for mutation, ops in A9_NAMED:
        first = next(((op, r) for op in ops if (r := a9_first_red(op, STEP_ORDER, mutation))), None)
        named.append(first)
        out.append(f"- đột biến '{mutation}': ca đỏ đầu tiên {first[0] + ': ' + first[1] if first else 'KHÔNG đỏ'}")
    # Fix11 (review r11 chặn): vòng đời của ca. Tĩnh: không ca nào gọi `begin` hay gán ngân sách ngoài `a9_begin_frame`
    # (mỗi đoạn đột biến phải bị bắt); động: đột biến `budget_after_begin` đỏ cả khi tắt cờ (chỉ bằng hành vi).
    offenders = tuple(a9_lifecycle_offenders())
    source = pathlib.Path(__file__).read_text(encoding="utf-8")
    caught = sum(bool(a9_lifecycle_offenders(source + extra)) for extra in A9_LIFECYCLE_MUTANTS)
    A9_FLAG[0] = False
    try:
        behaviour = next(((op, r) for op in STEP_ORDER if (r := a9_first_red(op, STEP_ORDER, "budget_after_begin"))),
                         None)
    finally:
        A9_FLAG[0] = True
    reg["a9.lifecycle"] = (offenders, caught, len(A9_LIFECYCLE_MUTANTS), behaviour)
    out.append(f"- vòng đời ca (fix11): lời gọi begin/gán ngân sách ngoài {A9_ENTRY_POINT}: "
               f"{list(offenders) or 'không có'}; đột biến mã bị phép kiểm tĩnh bắt {caught}/{len(A9_LIFECYCLE_MUTANTS)}; "
               f"'budget_after_begin' khi tắt cờ (chỉ hành vi): ca đỏ đầu tiên "
               f"{behaviour[0] + ': ' + behaviour[1] if behaviour else 'KHÔNG đỏ'}")
    # Issue #205 mục 1 (review r12): `totals` duy nhất, phép đối chiếu với chuỗi kho tắt, kiểm tĩnh.
    exact = sum(totals_case(case) == want for case, want in TOTALS_CASES)
    held = sum(run() == want for _, run, want in RESERVE_CASES)
    reds = tuple(reserve_first_red(mu) for mu in RESERVE_MUTATIONS)
    strays = tuple(budget_offenders())
    stray_caught = sum(bool(set(budget_offenders(source + extra)) - set(strays)) for extra in BUDGET_MUTANTS)
    reg.update({"a9.totals": (exact, len(TOTALS_CASES)), "a9.reserve": (held, len(RESERVE_CASES)),
                "a9.reserve.mut": reds, "a9.budget_ast": (strays, stray_caught, len(BUDGET_MUTANTS))})
    out.append(f"- totals (issue #205): khớp số viết tay {exact}/{len(TOTALS_CASES)}; đọc ngân sách ngoài totals/within: "
               f"{list(strays) or 'không có'}; đột biến mã bị phép kiểm tĩnh bắt {stray_caught}/{len(BUDGET_MUTANTS)}")
    out.append(f"- đối chiếu với chuỗi kho tắt khi pending_instance 20 B: {held}/{len(RESERVE_CASES)} ca đúng kỳ vọng; "
               f"đột biến (ca đỏ đầu tiên): " + "; ".join(f"{mu}: {red or 'KHÔNG đỏ'}"
                                                         for mu, red in zip(RESERVE_MUTATIONS, reds)))
    methods = step_methods()
    reg.update({"a9.ops": len(STEP_ORDER), "a9.steps": sum(len(o) for o in STEP_ORDER.values()), "a9.cases": cases,
                "a9.design": design, "a9.mutants": mutants, "a9.red": red, "a9.named": tuple(named),
                "a9.methods": methods})
    out.append(f"- tổng: {len(STEP_ORDER)} thao tác, {reg['a9.steps']} bước, {cases} ca (thiết kế đúng {design}); "
               f"đột biến bước đỏ {red}/{mutants}; tên bước của bảng 4.1 khớp phương thức mô hình: "
               f"{'có' if not methods else methods}")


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
    part_a8(out, reg)
    part_a9(out, reg)
    return out, reg


# --- số đã đăng ký trong kế hoạch (một bảng; đổi số = sửa bảng này và kế hoạch cùng lúc, rồi `--check`) -------------
EXPECTED = {
    # Fix11 (review r11): `use` 7 → 8 ca (ca "thu hồi B vẫn thiếu 1 B" của fix10 không xảy ra khi ngân sách đặt trước
    # `begin`: thành ca Codex r11, thêm ca "B còn bay"), `admit` 9 → 15 ca (sáu ca CPU từng thành phần); năm đột biến có
    # tên mới; vòng đời ca: không vi phạm, 4/4 đoạn mã đột biến bị bắt, `budget_after_begin` đỏ bằng hành vi.
    "a7.sq10.gradient_then_rect": (264, 128, 12, 16, 6, 6), "a7.sq10.shadow_then_rect": (328, 128, 10, 18, 5, 5),
    "a9.ops": 8, "a9.steps": 26, "a9.cases": 45, "a9.design": 45, "a9.mutants": 44, "a9.red": 44,
    "a9.named": (("use", "CPU thiếu 1 B: không thả gì"), ("use", "ca Codex r10: thang thu hồi B (ngân sách 200 B)"),
                 ("reclaim", "ca Codex r10: mục vừa nâng rồi chuyển (đợt submitted + 1)"),
                 ("room", "thả hết vẫn thiếu (tác dụng phụ)"), ("use", "vừa, không thả"),
                 ("admit", "CPU: reserved_cpu 20 B, thiếu 1 B"), ("admit", "CPU: pending_instance 20 B, thiếu 1 B"),
                 ("admit", "CPU: used_here 20 B, thiếu 1 B"), ("use", "CPU thiếu 1 B: không thả gì"),
                 ("admit", "GPU: pending_instance 20 B, thiếu 1 B")),
    # Issue #205 mục 1: `admit` 15 → 17 ca (`pending_instance` ở phía GPU), `totals` duy nhất, đối chiếu kho tắt.
    "a9.totals": (8, 8), "a9.reserve": (6, 6), "a9.budget_ast": ((), 5, 5),
    "a9.reserve.mut": ("kho rỗng, thiếu 1 B (20 + 80 > 99)", "A còn bay, thiếu 1 B (179 B): ngoài phạm vi, I-F10 (c)",
                       "kho rỗng, thiếu 1 B (20 + 80 > 99)"),
    "a9.lifecycle": ((), 4, 4, ("use", "ca Codex r11: ngân sách 135 B < byte giữ: đầu khung thu hồi A (LRU), A không "
                                       "thường trú, thang thu hồi B vẫn thiếu 1 B")),
    "a9.methods": (), "a9.use": (3, 8, 8, 5, 5), "a9.promote": (3, 5, 5, 5, 5), "a9.admit": (6, 17, 17, 11, 11),
    "a9.room": (5, 8, 8, 9, 9), "a9.release": (2, 2, 2, 3, 3), "a9.reclaim": (3, 3, 3, 5, 5),
    "a9.read_back": (2, 1, 1, 3, 3), "a9.poll": (2, 1, 1, 3, 3),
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
    "a2.H1.p": 100, "a2.H1.v": 6_400, "a2.H1.i": 18_600, "a2.H2.p": 1, "a2.H2.v": 10_000, "a2.H2.i": 21_510,
    "a2.H3.p": 1, "a2.H3.v": 22_754, "a2.H3.i": 61_206, "a2.H4.p": 100, "a2.H4.v": 6_400, "a2.H4.i": 18_600,
    "a2.H2.frame_ratio": 0.00017, "a2.H3.frame_ratio": 0.00007, "a2.H4.frame_ratio": 0.02332,
    "a5.key": 72, "a5.history": 589_824, "a5.tri_mesh": 36, "a5.tri_total": 180_000, "a5.tri_first": 4_096,
    "a5.tri_rest": 904,
    "a4.fixtures": 11, "a4.round": 220, "a4.total": 440, "a4.s_min": 0.5, "a4.s_half": (0.5, 0.5),
    "a4.x4_gap_axis": (0.25, 0.25), "a4.x4_gap_max": ((1, 1), 0.3536),
    "a6.attach_failures": 397, "a6.attach_pending": 292, "a6.attaches": 763, "a6.device_losses": 1_689,
    "a6.discards": 2_504, "a6.drawn": 852, "a6.evict_then_promote": 605, "a6.evict_then_refused": 87,
    "a6.forced": 1_968, "a6.lost_attempts": 1_154, "a6.lost_to_discard": 263, "a6.lost_unsubmitted": 525,
    "a6.ops": 64_000, "a6.path_free_differs": 144, "a6.path_free_in_scope": 2_415, "a6.pending": 1_114,
    "a6.promoted": 5_611, "a6.reclaim_ok_false": 698, "a6.reclaim_waited": 82, "a6.refused": 4_387,
    "a6.rejected": 3_569, "a6.seeds": 32, "a6.submits": 11_554, "a6.voluntary": 1_791, "a6.waves_released": 598,
    "a6.h.attach_failures": 397, "a6.h.attach_pending": 63, "a6.h.attaches": 763, "a6.h.device_losses": 1_689,
    "a6.h.discards": 2_504, "a6.h.drawn": 7_063, "a6.h.evict_then_promote": 1, "a6.h.evict_then_refused": 0,
    "a6.h.forced": 316, "a6.h.lost_attempts": 1_154, "a6.h.lost_to_discard": 20, "a6.h.lost_unsubmitted": 58,
    "a6.h.path_free_differs": 14, "a6.h.path_free_in_scope": 2_610, "a6.h.pending": 169, "a6.h.promoted": 744,
    "a6.h.reclaim_ok_false": 698, "a6.h.reclaim_waited": 82, "a6.h.refused": 93, "a6.h.rejected": 3_136,
    "a6.h.submits": 11_554, "a6.h.voluntary": 148, "a6.h.waves_released": 117, "a6.mut.attach_fail_forgets_pending": 32,
    "a6.mut.cur_not_cleared": 32, "a6.mut.device_loss_keeps_unsubmitted": 32, "a6.mut.discard_swaps_history": 32,
    "a6.mut.ladder_skips_store": 32, "a6.mut.mark_on_ok_false": 32, "a6.mut.promote_first_frame": 32,
    "a6.mut.record_rejected": 32, "a6.mut.refund_without_drop": 32, "a6.mut.register_on_entries_only": 32,
    "a6.order.codex": (0, 4_194_304, True), "a6.order.mut_caught": 4, "a6.order.total": 12,
    "a6.path_free": ((True, True, 4_194_304), (False, True, 4_194_304), (True, True, 0), (True, True, 4_194_304),
                     (False, True, 4_194_304)),
    "a6.convert": (("chuyển ở khung 1", (("drawn",), ("drawn",), ("promoted",)),
                    (((), 0), ((), 0), (("A",), 4_194_304))),
                   ("chuyển ở khung 2", (("drawn",), ("promoted",), ("drawn",)), (((), 0), ((), 0), ((), 0))),
                   ("chuyển ở khung 1 và 2", (("drawn",), ("drawn",), ("drawn",)), (((), 0), ((), 0), ((), 0)))),
    "a6.convert.mut": (("thao tác 1 (khung 1, chuyển A)", None), (None, "thao tác 3 (khung 2, chuyển A)"),
                       ("thao tác 1 (khung 1, chuyển A)", None)),
    "a6.cap.case": (("drawn", "drawn", "drawn"), ("promoted", "promoted", "drawn")),
    "a6.convert.handle": (None, "thao tác 3 (khung 2, chuyển A)", None),
    "a6.enum.c.sequences": 576_273_081, "a6.enum.c.states": 28_170, "a6.enum.c.steps": 470_180, "a6.enum.c.violation": None,
    "a6.enum.c.mut.release_before_cut": ("bắt đầu (cửa sổ)", "vẽ A", "submit", "bắt đầu (cửa sổ)", "vẽ A", "chuyển"),
    "a6.enum.c.mut.loss_releases_before_abandon": ("bắt đầu (cửa sổ)", "vẽ A", "submit", "bắt đầu (cửa sổ)", "vẽ A",
                                                   "mất device"),
    "a6.enum.c.mut.convert_keeps_history": ("bắt đầu (cửa sổ)", "vẽ A", "chuyển"),
    "a6.enum.c.mut.convert_keeps_entry": ("bắt đầu (cửa sổ)", "vẽ A", "submit", "bắt đầu (cửa sổ)", "vẽ A", "chuyển"),
    "a6.enum.c.mut.no_candidate_cap": ("bắt đầu (cửa sổ)", "vẽ A", "vẽ B", "vẽ C"),
    "a6.mut.loss_releases_before_abandon": 32,
    "a6.cap.case_mut": "thao tác 2 (khung 1, vẽ C)", "a6.cap.mut": 32, "a6.cap.promoted": 730, "a6.cap.skipped": 161,
    "a6.r3.ledger_mut": 8_388_608,
    "a6.r3.ledger_ok": 8_388_608, "a6.r3.live_mut": 12_582_912, "a6.r3.live_ok": 8_388_608,
    "a6.reject_case": (("0 B", ("rejected", "drawn", "promoted"), ()),
                       ("thiếu 1 B", ("rejected", "drawn", "promoted"), ()),
                       ("đủ", ("drawn", "promoted", "resident"), ("A",))),
    "a6.reject_case.mut": (("thao tác 1 (khung 1, vẽ A)", "thao tác 4 (khung 2, vẽ A)"),
                           ("thao tác 1 (khung 1, vẽ A)", "thao tác 4 (khung 2, vẽ A)"), (None, None)),
    "a6.enum.depth": 10, "a6.enum.h.depth": 11, "a6.enum.h.sequences": 44_568_132_836, "a6.enum.h.states": 83_668,
    "a6.enum.h.steps": 1_472_500, "a6.enum.h.violation": None,
    "a6.enum.mut.attach_fail_forgets_pending": ("bắt đầu (cửa sổ)", "vẽ A", "submit", "gắn sổ lỗi"),
    "a6.enum.mut.cur_not_cleared": ("bắt đầu (cửa sổ)", "vẽ A", "submit"),
    "a6.enum.mut.device_loss_keeps_unsubmitted": ("bắt đầu (cửa sổ)", "vẽ A", "mất device"),
    "a6.enum.mut.discard_swaps_history": ("bắt đầu (offscreen)", "vẽ A", "lần thử bị bỏ"),
    "a6.enum.mut.ladder_skips_store": ("bắt đầu (offscreen)", "vẽ A", "vẽ C", "submit + đọc ngược", "ngân sách 6 MiB",
                                       "bắt đầu (cửa sổ)", "nhận chỗ 2 MiB"),
    "a6.enum.mut.mark_on_ok_false": ("bắt đầu (cửa sổ)", "submit", "bắt đầu (offscreen)", "reclaim_textures"),
    "a6.enum.mut.promote_first_frame": ("bắt đầu (cửa sổ)", "vẽ A"),
    "a6.enum.mut.record_rejected": ("ngân sách 6 MiB", "bắt đầu (cửa sổ)", "vẽ A", "vẽ B"),
    "a6.enum.mut.refund_without_drop": ("bắt đầu (offscreen)", "vẽ A", "vẽ B", "submit + đọc ngược", "bắt đầu (cửa sổ)",
                                        "vẽ C"),
    "a6.enum.mut.register_on_entries_only": ("bắt đầu (cửa sổ)", "vẽ A", "submit", "gắn sổ mới"),
    "a6.enum.sequences": 4_820_529_669, "a6.enum.states": 77_307, "a6.enum.steps": 1_227_080, "a6.enum.violation": None,
    "a7.case.cull": (1, (1, 0, 1), (1, 0, 1)), "a7.case.cull_other_clip": (1, (1, 0, 1), (2, 2, 2)),
    "a7.case.empty_text": (1, (1, 0, 1), (2, 2, 2)), "a7.case.empty_mesh": (1, (1, 0, 1), (1, 0, 1)),
    "a7.case.empty_group": (1, (1, 0, 1), (2, 2, 2)), "a7.case.invalid": (1, (1, 0, 1), (1, 0, 1)),
    "a7.case.rect_between": (3, (3, 2, 2), (3, 2, 2)), "a7.case.two_paths": (1, (1, 0, 1), (1, 0, 1)),
    "a7.budget.gradient_then_rect": ((1, 2), 0, (2, 0), 1, 1), "a7.budget.empty_mesh_at_32": ((2,), 0, (2,), 0, 0),
    "a7.budget.empty_mut": (0,), "a7.budget.merge_at_edge": ((2, 2), 0, (2, 2), 0, 1),
    "a7.budget.merge_short_1": ((2, 0), 1, (2, 0), 1, 1), "a7.budget.lone_between": ((0,), 1, (2,), 0, 1),
    "a7.random": 3_000, "a7.old_bad": 146, "a7.full_bad": 0, "a7.full_diverged": 0, "a7.diverged": 769,
    "a7.wrong_first": 0, "a7.later_stricter": 227, "a7.main_ok_head_err": 2, "a7.main_ok_head_err_not_effect": 0,
    "a7.bad": 0, "a7.conversions": 479, "a7.fallbacks": 698, "a7.shadows_skipped": 874, "a7.room_drops": 188,
    "a7.slot_released": 76, "a7.empty_admitted": 1_603,
    "a7.first_kinds": (("bóng 0→2", 74), ("glyph 0→2", 25), ("hình 0→2", 18), ("hình gradient 0→1", 9),
                       ("hình gradient 0→2", 16), ("hình gradient 1→2", 19), ("path 0→1", 74), ("path 0→2", 475),
                       ("path 1→2", 59)),
    "a7.grad.multi": 104, "a7.grad.lone": 92, "a7.grad.paint": 96, "a7.grad.budget": 190,
    "a7.mut.no_conversion": 827, "a7.mut.lone_empty": 5, "a7.mut.lone_never_merges": 830,
    "a7.effect.gradient_then_rect": ((187, ((1, 2), 0, 1, 0, 0), ((1, 2), 0, 1, 0, 0)),
                                     (188, ((1, 2), 0, 1, 0, 0), ((2, 0), 1, 0, 1, 0)),
                                     (190, ((1, 2), 0, 1, 0, 0), ((2, 0), 1, 0, 1, 0)),
                                     (199, ((1, 2), 0, 1, 0, 0), ((2, 0), 1, 0, 1, 0)),
                                     (200, ((2, 0), 1, 0, 1, 0), ((2, 0), 1, 0, 1, 0)),
                                     (251, ((2, 0), 1, 0, 1, 0), ((2, 0), 1, 0, 1, 0)),
                                     (252, ((2, 0), 1, 0, 1, 0), ((2, 2), 0, 0, 0, 0))),
    "a7.effect.shadow_then_rect": ((251, ((2, 0, 2, 2), 0, 1, 0, 0), ((2, 0, 2, 2), 0, 1, 0, 0)),
                                   (252, ((2, 0, 2, 2), 0, 1, 0, 0), ((2, 2, 2, 0), 1, 0, 1, 0)),
                                   (254, ((2, 0, 2, 2), 0, 1, 0, 0), ((2, 2, 2, 0), 1, 0, 1, 0)),
                                   (263, ((2, 0, 2, 2), 0, 1, 0, 0), ((2, 2, 2, 0), 1, 0, 1, 0)),
                                   (264, ((2, 2, 2, 0), 1, 0, 1, 0), ((2, 2, 2, 0), 1, 0, 1, 0)),
                                   (315, ((2, 2, 2, 0), 1, 0, 1, 0), ((2, 2, 2, 0), 1, 0, 1, 0)),
                                   (316, ((2, 2, 2, 0), 1, 0, 1, 0), ((2, 2, 2, 2), 0, 0, 0, 0))),
    "a7.main_err_head_ok": 175,
    "a7.limit.lone": ((31, (0,), 1, (0,), 1, (), 0, (True, False)), (32, (0,), 1, (2,), 0, (1,), 0, (False, False)),
                      (40, (0,), 1, (2,), 0, (1,), 0, (False, False)), (47, (0,), 1, (2,), 0, (1,), 0, (False, False)),
                      (48, (2,), 0, (2,), 0, (1,), 0, (False, False))),
    "a7.limit.lone_resident": ((31, (0,), 1, (0,), 1, (), 0, (True, False)),
                               (32, (0,), 1, (2,), 0, (1,), 0, (False, False))),
    "a7.limit.convert": ((95, (2, 0), 1, (2, 0), 1, (1,), 0, (True, True)),
                         (96, (2, 2), 0, (2, 2), 0, (2,), 0, (False, False))),
    "a7.limit.convert_resident": ((95, (2, 0), 1, (2, 0), 1, (1,), 0, (True, True)),
                                  (96, (2, 2), 0, (2, 2), 0, (2,), 0, (False, False))),
    "a7.limit.multi": ((143, (2, 2, 0), 1, (2, 2, 0), 1, (2,), 0, (True, False)),
                       (144, (2, 2, 2), 0, (2, 2, 2), 0, (3,), 0, (False, False))),
    "a7.limit.lone_i32": ((HUGE, (2,), 0, (0,), 1, (), 0, (True, False)),),
    "a7.lim.runs": 6_000, "a7.lim.diverged": 1_580, "a7.lim.wrong_first": 0, "a7.lim.i32_first": 66,
    "a7.lim.later_stricter": 393, "a7.lim.bad": 0, "a7.lim.main_drops": 1_619, "a7.lim.head_drops": 1_590,
    "a7.lim.main_more": 704, "a7.lim.main_overflow": 423,
    "a7.lim.mut.no_buffer_limit": 821, "a7.lim.mut.limit_skips_conversion": 172,
    "a7.lim.mut.resident_counts_indices": 840, "a7.lim.mut.no_count_check": 248, "a7.lim.mut.fix8_count_rule": 17,
    "a7.lim.mut.skip_lone": 655, "a7.lim.mut.skip_resident": 0, "a7.lim.mut.skip_merge": 46,
    "a7.lim.mut.skip_convert": 266, "a7.lim.mut.skip_promote": 150,
    # Fix9 (review r9 chặn): cận nhỏ, vét cạn; ca review r9 thu nhỏ.
    "a7.small.lists": 7_380, "a7.small.runs": 36_900, "a7.small.bad": 0, "a7.small.diverged": 19_706,
    "a7.small.main_overflow": 8_995, "a7.small.conversions": 6_070,
    "a7.small.edges": (20_549, 151, 2_276, 12_993, 3_075, 17_400),
    "a7.small.mut": (("a", "L8"), ("aa", "L48"), ("c", "L∞"), ("g", "L∞"), ("db", "L∞"), ("a", "L8"), ("aecf", "L∞"),
                     ("aaa", "L∞"), ("aa", "L36"), ("c", "L8")),
    "a7.small.r9": (1, 1, 0, 1, None, 0), "a7.small.r9_fix8": (2, 0, 18, 0, 2, 1), "a7.small.r9_edge": (2, 0, 15, 0, None, 0),
    # Fix8 (review r8 mục 4), fix9 (trên `Fix3Layer`): bộ đếm của `BatchPlan`. Mỗi ca: (vẽ, loại vì giới hạn, bộ đếm, bản
    # ghi, tràn ở path, lỗi oracle); `.mut`: (tràn ở path, lỗi oracle) của resident_counts_indices, no_count_check,
    # fix8_count_rule.
    "a7.count.r8": (70_173, 0, 0, 70_173, None, 0), "a7.count.r8.mut": ((70_173, 140_346), (None, 0), (None, 0)),
    "a7.count.r8.sum": 4_295_008_638, "a7.count.r8.frame": 2_526_228, "a7.count.r8.inst": 280_692,
    "a7.count.index_u32": (1, 1, 2**31, 1, None, 0), "a7.count.index_u32.mut": ((None, 0), (2, 1), (None, 0)),
    "a7.count.index_u32_edge": (2, 0, 2**32 - 1, 2, None, 0),
    "a7.count.index_u32_edge.mut": ((None, 0), (None, 0), (None, 0)),
    "a7.count.convert_u32": (1, 1, 0, 1, None, 0), "a7.count.convert_u32.mut": ((None, 2), (2, 1), (2, 1)),
    "a7.count.convert_u32_lone": (1, 1, 2**31, 1, None, 0),
    "a7.count.convert_u32_lone.mut": ((None, 0), (2, 1), (None, 0)),
    "a7.count.convert_u32_edge": (2, 0, 2**32 - 1, 0, None, 0),
    "a7.count.convert_u32_edge.mut": ((None, 2), (None, 0), (None, 0)),
    # Fix8 (review r8): bảng sinh A.8 = (tải lên, Δinstance, buffer, mục kho, byte kho, lời gọi; main: tải lên, buffer,
    # lời gọi; I-F3 (a) áp dụng).
    "a8.H1.1": (154_400, 154_400, 2, 0, 0, 1, 154_400, 2, 1, False),
    "a8.H1.2": (154_400, 154_400, 2, 0, 0, 1, 154_400, 2, 1, False),
    "a8.H1.3": (154_400, 154_400, 2, 0, 0, 1, 154_400, 2, 1, False),
    "a8.H1t.2": (155_656, 154_400, 4, 0, 0, 1, 154_400, 2, 1, False),
    "a8.H1t.3": (154_400, 154_400, 2, 0, 0, 1, 154_400, 2, 1, False),
    "a8.H2.1": (166_076, 166_076, 3, 0, 0, 1, 206_072, 2, 1, False),
    "a8.H2.2": (166_076, 36, 3, 1, 166_040, 1, 206_072, 2, 1, False),
    "a8.H2.3": (36, 36, 1, 1, 166_040, 1, 206_072, 2, 1, False),
    "a8.H2.off": (166_076, 166_076, 3, 0, 0, 1, 206_072, 2, 1, False),
    "a8.H3.1": (426_892, 426_892, 3, 0, 0, 1, 517_904, 2, 1, False),
    "a8.H3.2": (426_892, 36, 3, 1, 426_856, 1, 517_904, 2, 1, False),
    "a8.H3.3": (36, 36, 1, 1, 426_856, 1, 517_904, 2, 1, False),
    "a8.S1": (426_892, 426_892, 3, 0, 0, 1, 517_904, 2, 1, False),
    "a8.H4.1": (129_200, 129_200, 3, 0, 0, 100, 154_400, 2, 100, False),
    "a8.H4.2": (129_200, 3_600, 201, 100, 125_600, 100, 154_400, 2, 100, False),
    "a8.H4.3": (3_600, 3_600, 1, 100, 125_600, 100, 154_400, 2, 100, False),
    "a8.L0": (0, 0, 0, 0, 0, 0, 0, 0, 0, True),
    "a8.H1.scroll": ((154_400, 154_400, 2, 0, 0, 1),) * 3,
    "a8.ab.H1": (0, 0, 0, 0, 0), "a8.ab.H2": (0, 1, 1, 0, 0), "a8.ab.H3": (0, 1, 1, 0, 0), "a8.ab.H4": (0, 100, 100, 0, 0),
    "a8.mut.convert_keeps_history": (2, ("H1.2", "upload")), "a8.mut.convert_keeps_entry": (4, ("H1t.2", "entries")),
    "a8.mut.convert_keeps_history+convert_keeps_entry": (10, ("H1.2", "upload")),
}

def vi_int(n):
    return f"{n:,}".replace(",", ".")


def vi_dec(x, digits):
    return f"{x:.{digits}f}".replace(".", ",")


def vi_mega(n):
    return vi_dec(n / 1e6, 2) + " triệu"


def vi_mib(n):
    return vi_dec(n / 2**20, 2)


def vi_tenth_mega(n):
    return vi_dec(n / 1e6, 1) + " triệu"


I, M, MIBF = vi_int, vi_mega, vi_mib


def D(digits):
    return lambda x: vi_dec(x, digits)


def C(k):
    """Ô thứ `k` của một hàng bảng A.8, viết kiểu Việt."""
    return lambda row: vi_int(row[k])


def J(seq):
    return ", ".join(vi_int(x) for x in seq)


# Số ghim ở thân bài (ngoài phụ lục A), THEO HÀNG (sửa review r4 mục 4: bản trước chỉ kiểm chuỗi số có ở đâu đó trong
# thân bài, nên đổi H2 của D2 thành 999.999 vẫn qua). Mỗi mục: (neo, mẫu, trường). Neo là một chuỗi không chứa số ghim,
# xuất hiện ở ĐÚNG MỘT dòng của thân bài (hàng bảng hay dòng văn); mẫu, sau khi điền mỗi trường bằng cách viết tiếng Việt
# của giá trị `EXPECTED[khoá]`, phải là chuỗi con của chính dòng đó. Trường: tên → (khoá, cách viết). Một khoá có thể ghim ở
# nhiều hàng và nhiều lần trong một hàng (mỗi lần một tên trường).
PINS = (
    ("Số byte của mô hình (vd. H3", "H3 {today} → {frame} B/khung", {"today": ("a2.H3.today", I), "frame": ("a2.H3.frame", I)}),
    ("| H1 (100 đa giác 64 đỉnh", "| {p} | 1 | {v} | {i} | {today} | không áp dụng: lượt nhiều path mã hoá như `main` "
     "({layout}, 1,000×) |", {"p": ("a2.H1.p", I), "v": ("a2.H1.v", I), "i": ("a2.H1.i", I),
                             "today": ("a2.H1.today", I), "layout": ("a2.H1.layout", I)}),
    *[(f"| {n} ({label})", "| {p} | 1 | {v} | {i} | {today} | {layout} ({ratio}×) | {once} / {frame} |",
       {"p": (f"a2.{n}.p", I), "v": (f"a2.{n}.v", I), "i": (f"a2.{n}.i", I), "today": (f"a2.{n}.today", I),
        "layout": (f"a2.{n}.layout", I), "ratio": (f"a2.{n}.ratio", D(3)), "once": (f"a2.{n}.once", I),
        "frame": (f"a2.{n}.frame", I)})
      for n, label in (("H2", "một đa giác 10.000 đỉnh"), ("H3", "nét biểu đồ 10.000 đoạn"))],
    ("| H4 (H1 xen hình chữ nhật, phần path)", "| {p} | {p2} | {v} | {i} | {today} | {layout} ({ratio}×) | {once} / {frame} "
     "({fr}×) |", {"p": ("a2.H4.p", I), "p2": ("a2.H4.p", I), "v": ("a2.H4.v", I), "i": ("a2.H4.i", I),
                   "today": ("a2.H4.today", I), "layout": ("a2.H4.layout", I), "ratio": ("a2.H4.ratio", D(3)),
                   "once": ("a2.H4.once", I), "frame": ("a2.H4.frame", I), "fr": ("a2.H4.frame_ratio", D(4))}),
    ("600 khung tĩnh (10 s ở 60 Hz), H3: hôm nay", "H3: hôm nay {x} B tải lên", {"x": ("a2.H3.600.today", I)}),
    ("khung 2 nâng lên: lưới", "không thường trú {layout} B; khung 2 nâng lên: lưới {once} B vào buffer thường trú cộng "
     "{frame} B", {"layout": ("a2.H3.layout", I), "once": ("a2.H3.once", I), "frame": ("a2.H3.frame", I)}),
    ("tính từ kho đã thường trú (600 ×", "khung): {static} B; tính từ kho đã thường trú (600 × {frame} B): {warm} B. H2 và "
     "H3 thường trú cùng lúc: {held} B ({mib} MiB)", {"static": ("a2.H3.600.static", I), "frame": ("a2.H3.frame", I),
                                                      "warm": ("a2.H3.600.warm", I), "held": ("a2.held.H2H3", I),
                                                      "mib": ("a2.held.H2H3", MIBF)}),
    ("GPU; thêm H4:", "thêm H4: {x} B ({mib} MiB)", {"x": ("a2.held.H2H3H4", I), "mib": ("a2.held.H2H3H4", MIBF)}),
    ("khớp **đúng từng đơn vị** bộ đếm của probe b9", "**{a}**, khớp **đúng từng đơn vị** bộ đếm của probe b9; `7·A` = "
     "{seven} trong `u` = {u}.", {"a": ("a1.10000.a_y", I), "seven": ("a1.10000.a_y", lambda x: vi_tenth_mega(7 * x)),
                                   "u": ("a1.10000.u_y", vi_tenth_mega)}),
    ("probe 100.000: 1,24 tỉ", "(1.000 đoạn: {a1}; 10.000: {a10};", {"a1": ("a1.1000.a_y", I), "a10": ("a1.10000.a_y", M)}),
    ("- Cùng hình quét **ngang**", "`A` = **{ax}** (tuyến tính), `u` = {u1} với một lần đếm `A`, **{u2}** khi cộng cả",
     {"ax": ("a1.10000.a_x", I), "u1": ("a1.10000.u_x1", I), "u2": ("a1.10000.u_x2", I)}),
    ("lần đếm `A` dọc đã tiêu trước đó (quy tắc 3.3)", "phần đếm cặp {x} đơn vị", {"x": ("a1.10000.rest", I)}),
    ("- Không cứu được (A.1): tô Bézier", "(`segments` = {seg}, `steps` = {steps})",
     {"seg": ("a1.bez1k.segments", I), "steps": ("a1.bez1k.steps", I)}),
    ("`8.000 + 150·segments + 390·steps` =", "= {floor} > `U_PATH` (riêng `390·steps` = {so};",
     {"floor": ("a1.bez1k.floor", M), "so": ("a1.bez1k.steps_only", I)}),
    ("biểu đồ quét ngang (gồm hai lần đếm `A`) vượt", "đoạn ({best}:", {"best": ("a1.est.best", I)}),
    ("ước với phần đếm cặp tỉ lệ theo đoạn).", "{u22}; 23.000: {u23},",
     {"u22": ("a1.est.22000.u_x2", M), "u23": ("a1.est.23000.u_x2", M)}),
    ("nên phủ thừa = `h·τ/(R − τ)`", "phủ thừa ≤ {r} px khi `R` ≥", {"r": ("a3.R4.0", D(4))}),
    ("px khi `R` ≥ 2 px, ≤", "4 px, ≤ {r2} px khi `R` ≥ 2 px, ≤ {r1} px khi `R` ≥ 1 px, {r05} px khi `R` = 0,5 px.",
     {"r2": ("a3.R2.0", D(4)), "r1": ("a3.R1.0", D(4)), "r05": ("a3.R0.5", D(4))}),
    ("Bézier): `0,414·h` =", "`0,414·h` = {b} px.", {"b": ("a3.bound", D(3))}),
    ("quy tắc r3 lệch số lượt `main` ở", "trên {n} list ngẫu nhiên với ngân sách đủ, quy tắc r3 lệch số lượt `main` ở {old} "
     "list", {"n": ("a7.random", I), "old": ("a7.old_bad", I)}),
    ("gradient 4 stop", "gradient 4 stop {pb} B, rồi một hình; ngân sách {b} B: `main` lùi gradient vì `{m} + {pb2} > {b2}`",
     {"pb": ("a7.grad.paint", I), "b": ("a7.grad.budget", I), "m": ("a7.grad.multi", I), "pb2": ("a7.grad.paint", I),
      "b2": ("a7.grad.budget", I)}),
    ("HEAD giữ gradient vì `", "hình vì `{m} + 64 ≤ {b}`; HEAD giữ gradient vì `{lone} + {pb} ≤ {b2}`, bỏ hình vì `{s} + 64 > "
     "{b3}`)", {"m": ("a7.grad.multi", I), "b": ("a7.grad.budget", I), "lone": ("a7.grad.lone", I),
                "pb": ("a7.grad.paint", I), "b2": ("a7.grad.budget", I),
                "s": ("a7.grad.lone", lambda x: vi_int(x + EXPECTED["a7.grad.paint"])), "b3": ("a7.grad.budget", I)}),
    ("khác biệt đầu tiên mà HEAD khắt khe hơn:", "khắt khe hơn: {wf} trên {div} list có khác biệt",
     {"wf": ("a7.wrong_first", I), "div": ("a7.diverged", I)}),
    ("`main` không bỏ gì mà HEAD bỏ:", "sau đó: {ls} list; `main` không bỏ gì mà HEAD bỏ: {mo} list",
     {"ls": ("a7.later_stricter", I), "mo": ("a7.main_ok_head_err", I)}),
    ("HEAD `Ok` mà `main` `Err(Budget)`:", "HEAD `Ok` mà `main` `Err(Budget)`: {n} list", {"n": ("a7.main_err_head_ok", I)}),
    ("nhiều path + hiệu ứng, `all` = `keep` + 64): gradient", "gradient {b0} / {b1} / {b3} / {b4} / {b5} / {b6} B;",
     {f"b{k}": ("a7.effect.gradient_then_rect", lambda rows, k=k: vi_int(rows[k][0])) for k in (0, 1, 3, 4, 5, 6)}),
    ("    với bóng:", "với bóng: {b0} / {b1} / {b3} / {b4} / {b5} / {b6} B.",
     {f"b{k}": ("a7.effect.shadow_then_rect", lambda rows, k=k: vi_int(rows[k][0])) for k in (0, 1, 3, 4, 5, 6)}),
    ("+ 64 + 96 + 2 B (kỳ vọng phần giữ +", "(kỳ vọng phần giữ + {b} B; A.7)",
     {"b": ("a7.effect.shadow_then_rect", lambda rows: vi_int(rows[2][0]))}),
    ("với chi phí ≤ hôm nay (A.2:", "(A.2: {lo}–{hi}× byte)", {"lo": ("a2.H2.ratio", D(3)), "hi": ("a2.H4.ratio", D(3))}),
    ("Trần: `cur` giữ tối đa `MAX_PROMOTION_CANDIDATES`", "= {n} khoá", {"n": ("a5.tri_first", I)}),
    ("nên lịch sử ≤ 2 ×", "≤ 2 × {n} × {k} B = {h} B ({mib} MiB; A.5)",
     {"n": ("a5.tri_first", I), "k": ("a5.key", I), "h": ("a5.history", I), "mib": ("a5.history", MIBF)}),
    ("B chờ trả khi kho đã rỗng)", "{x} B chờ trả khi kho đã rỗng)", {"x": ("a6.order.codex", lambda c: vi_int(c[1]))}),
    ("mỗi thao tác: (i) ngẫu nhiên,", "(i) ngẫu nhiên, {ops} thao tác", {"ops": ("a6.ops", I)}),
    ("mọi chuỗi dài ≤", "mọi chuỗi dài ≤ {d} thao tác: {s} chuỗi",
     {"d": ("a6.enum.depth", I), "s": ("a6.enum.sequences", I)}),
    ("oracle không đọc `prev`/`cur` của kho", "chuỗi dài ≤ {d} thao tác: {s}",
     {"d": ("a6.enum.h.depth", I), "s": ("a6.enum.h.sequences", I)}),
    ("ví dụ review r3 cho", "ví dụ review r3 cho {x} B buffer", {"x": ("a6.r3.live_mut", I)}),
    ("khi sổ báo", "khi sổ báo {x} B ở đột biến", {"x": ("a6.r3.ledger_mut", I)}),
    ("- **Không giải quyết** (ghi tài liệu, không làm)", "biểu đồ > khoảng {best} đoạn", {"best": ("a1.est.best", I)}),
    ("11 cấu hình × bề rộng", "= **{r} lưới `Round/Round`**, cộng {r2} lưới",
     {"r": ("a4.round", I), "r2": ("a4.round", I)}),
    ("`Miter/Butt` đối chứng (cùng hình; không tính vào quy tắc D7)", "tổng {t} (tính, A.4)", {"t": ("a4.total", I)}),
    ("Mô hình M1 (A.3) dự đoán ≤", "dự đoán ≤ {r} px khi", {"r": ("a3.R1.0", D(4))}),
    ("hình chiếu tới", "khe giữa hình chiếu tới {g} px (pháp tuyến (1, 1), A.4)",
     {"g": ("a4.x4_gap_max", lambda x: vi_dec(x[1], 4))}),
    ("nên ở đó lệch tới", "nên ở đó lệch tới {g}", {"g": ("a4.x4_gap_max", lambda x: vi_dec(x[1], 4))}),
    ("mô hình A.6 kiểm cùng bất biến trên", "bất biến trên {ops}", {"ops": ("a6.ops", I)}),
    ("(offscreen: H2 ba khung ⇒ kho một mục", "kho một mục {x} B", {"x": ("a2.H2.once", I)}),
    ("Test: `shrinking_the_budget_evicts_the_store_on_the_next_frame` (offscreen", "H2 + H3 thường trú, {x} B",
     {"x": ("a2.held.H2H3", I)}),
    ("quyết định được gradient hay bóng; A.7:", "A.7: {mo} trên {n} list ngẫu nhiên",
     {"mo": ("a7.main_ok_head_err", I), "n": ("a7.random", I)}),
    ("tổng dưới trần 8 MiB: khung 2 nâng đúng", "{m} B mỗi lưới, tổng dưới trần 8 MiB: khung 2 nâng đúng {f} path đầu",
     {"m": ("a5.tri_mesh", I), "f": ("a5.tri_first", I)}),
    ("path còn lại);", "{r} path còn lại);", {"r": ("a5.tri_rest", I)}),
    # D1–D4 (fix8, review r8): mọi số ghim vào ô của bảng sinh A.8 (7.4), cùng nguồn với A.2 và A.6.
    ("| D1 |", "Δ`buffers_created` do path = {b} mỗi lớp (bản ghi instance; hôm nay {mb}); byte đỉnh/chỉ số path tải "
     "lên = {z}; Δ`instance_bytes` do path = 36·P: H2 {f2} B, H3 {f3} B, H4 {f4} B; kho H2 {e2} mục, H4 {e4} mục. H1 "
     "(lượt nhiều path): như `main`, {h1} B và {h1b} buffer mỗi khung, kho {h1e} mục",
     {"b": ("a8.H2.3", C(2)), "mb": ("a8.H2.3", C(7)), "z": ("a8.H2.3", lambda r: vi_int(r[0] - r[1])),
      "f2": ("a8.H2.3", C(1)), "f3": ("a8.H3.3", C(1)), "f4": ("a8.H4.3", C(1)), "e2": ("a8.H2.3", C(3)),
      "e4": ("a8.H4.3", C(3)), "h1": ("a8.H1.3", C(1)), "h1b": ("a8.H1.3", C(2)), "h1e": ("a8.H1t.3", C(3))}),
    ("| D2 | Khung không thường trú", "H2 {l2}, H3 {l3}, H4 {l4} B; {b} buffer path mỗi lớp (`main` {mb}); kho {e} "
     "mục. H1: {h1} B, {h1b} buffer, kho {h1e} mục",
     {"l2": ("a8.H2.1", C(1)), "l3": ("a8.H3.1", C(1)), "l4": ("a8.H4.1", C(1)), "b": ("a8.H2.1", C(2)),
      "mb": ("a8.H2.1", C(7)), "e": ("a8.H2.off", C(3)), "h1": ("a8.H1.1", C(1)), "h1b": ("a8.H1.1", C(2)),
      "h1e": ("a8.H1.1", C(3))}),
    ("| D3 |", "H2 {o2}, H3 {o3}, H4 {o4} B; +2 `buffers_created` mỗi path nâng lên (H4: {n}; buffer path của khung: "
     "H2 {b2}, H4 {b4}). H1: kho {h1e} mục, {h1} B, {h1b} buffer",
     {"o2": ("a8.H2.2", C(4)), "o3": ("a8.H3.2", C(4)), "o4": ("a8.H4.2", C(4)),
      "n": ("a2.H4.p", lambda x: vi_int(2 * x)), "b2": ("a8.H2.2", C(2)), "b4": ("a8.H4.2", C(2)),
      "h1e": ("a8.H1.2", C(3)), "h1": ("a8.H1.2", C(1)), "h1b": ("a8.H1.2", C(2))}),
    ("| D3 |", "khung chuyển nâng rồi thả một mục: {tu} B tải lên, {tb} buffer; khung sau {te} mục",
     {"tu": ("a8.H1t.2", C(0)), "tb": ("a8.H1t.2", C(2)), "te": ("a8.H1t.3", C(3))}),
    ("| D4 | Cảnh S1", "kho {e} mục, 0 buffer thường trú; Δ`instance_bytes` = {x} B mỗi khung, {b} buffer path",
     {"e": ("a8.S1", C(3)), "x": ("a8.S1", C(1)), "b": ("a8.S1", C(2))}),
    ("| D8 | List không path", "(bảng 7.4: {u} B, {b} buffer path, {e} mục kho, bằng `main`)",
     {"u": ("a8.L0", C(0)), "b": ("a8.L0", C(2)), "e": ("a8.L0", C(3))}),
    ("  - (a) **list không path** trên bộ vẽ mà kho chưa từng có mục",
     "khung 1 của H2 trên bộ vẽ đó tốn {l} B và {b} buffer path, `main` {ml} B và {mb} buffer",
     {"l": ("a8.H2.1", C(0)), "b": ("a8.H2.1", C(2)), "ml": ("a8.H2.1", C(6)), "mb": ("a8.H2.1", C(7))}),
    ("cảnh ngoài nhóm \"ngân sách\": 0, P', P', 0, 0", "(H1 {h1}; H2, H3 {h2}; H4 {h4}; A.8)",
     {"h1": ("a8.ab.H1", J), "h2": ("a8.ab.H2", J), "h4": ("a8.ab.H4", J)}),
    ("| D5 |", "công path = **{u}** đơn vị (bản sao `A_x` = {ax}, phần đếm cặp {rest})",
     {"u": ("a1.10000.u_x2", I), "ax": ("a1.10000.a_x", I), "rest": ("a1.10000.rest", I)}),
    ("| D7 | Nét UI", "= {r} lưới `Round/Round`; {r2} lưới `Miter/Butt` chỉ báo", {"r": ("a4.round", I), "r2": ("a4.round", I)}),
    ("| D9 |", "H1 1, H2 1, H3 1, H4 {p}, H5 1", {"p": ("a2.H4.p", I)}),
    ("| T1 | Δ`encode_ns` và Δ`upload_ns` (cảnh − nền)", "byte tải lên còn {f2}× / {f3}×", {"f2": ("a2.H2.frame_ratio", D(5)), "f3": ("a2.H3.frame_ratio", D(5))}),
    ("| T1' |", "byte path còn {fr}×", {"fr": ("a2.H4.frame_ratio", D(4))}),
    ("| T2 |", "A.2: byte {r}×", {"r": ("a2.H3.ratio", D(3))}),
    ("| D2' |", "(H2 {l2}, H3 {l3}, H4 {l4} B), {b} buffer path mỗi lớp",
     {"l2": ("a8.H2.off", C(1)), "l3": ("a2.H3.layout", I), "l4": ("a2.H4.layout", I), "b": ("a8.H2.off", C(2))}),
    ("| T1-f3 |", "(byte {r2}× / {r3}×, A.2;", {"r2": ("a2.H2.ratio", D(3)), "r3": ("a2.H3.ratio", D(3))}),
    ("| R-F8 |", "({r} lưới `Round/Round`; bản đầu đếm sai 180)", {"r": ("a4.round", I)}),
    ("**Q-F8** `PATH_GPU_BYTES` = 8 MiB", "H2 và H3 thường trú cùng lúc dùng {mib} MiB", {"mib": ("a2.held.H2H3", MIBF)}),
    # Fix7 (review r7).
    ("khác biệt đầu tiên HEAD rộng hơn: vẽ path mà `main` loại vì giới hạn", "`L` = {lim} B:",
     {"lim": ("a7.limit.lone", lambda rows: vi_int(rows[2][0]))}),
    ("chiều. A.7: ca biên theo bố cục và", "và {runs} lượt với `L` ngẫu nhiên (lượt có HEAD khắt khe hơn ở khác biệt đầu "
     "tiên: {wf};", {"runs": ("a7.lim.runs", I), "wf": ("a7.lim.wrong_first", I)}),
    ("nhỏ (khung 1, vẽ C) và ở", "và ở {n}/{s} hạt giống;", {"n": ("a6.cap.mut", I), "s": ("a6.seeds", I)}),
    # Fix8 (review r8 mục 4): bộ đếm của `BatchPlan`.
    ("**Bộ đếm của `BatchPlan` và chỉ số `u32`**", "H3 thường trú ({i} chỉ số) vẽ {d} lần trong một lớp: cộng mọi "
     "lượt vào bộ đếm `u32` như `push` hôm nay cho {s}", {"i": ("a2.H3.i", I), "d": ("a7.count.r8", C(0)),
                                                         "s": ("a7.count.r8.sum", I)}),
    ("A.7 ca `r8`:", "byte khung {f} B, buffer chỉ số bản ghi {b} B", {"f": ("a7.count.r8.frame", I),
                                                                  "b": ("a7.count.r8.inst", I)}),
)

# Số sai đã sửa, không được còn ở bất cứ đâu trong kế hoạch: tổng 600 khung thường trú cũ tính `một lần + mỗi khung · k`
# (bỏ khung 1 không thường trú; review Codex r2b).
STALE = ("448.456", "187.640", "2.285.600")

PLAN = pathlib.Path(__file__).resolve().parent.parent / "WP-PATH-PERF2.md"


def pin_text(template, fields, override=None):
    """Mẫu đã điền; `override` = (tên trường, cách viết thay) để dựng bản đột biến."""
    values = {name: fmt(EXPECTED[key]) for name, (key, fmt) in fields.items()}
    if override:
        values[override[0]] = override[1]
    return template.format(**values)


def check_pins(body):
    """Phép 4: mỗi mục của `PINS` khớp ĐÚNG hàng của nó. Trả danh sách lỗi."""
    errs = []
    lines = body.split("\n")
    for anchor, template, fields in PINS:
        rows = [line for line in lines if anchor in line]
        if len(rows) != 1:
            errs.append(f"neo {anchor!r}: {len(rows)} dòng (cần đúng 1)")
            continue
        want = pin_text(template, fields)
        if want not in rows[0]:
            errs.append(f"neo {anchor!r}: hàng không chứa {want!r}")
    return errs


def bump(text):
    """Đổi chữ số cuối của một cách viết số (đột biến nhỏ nhất, giữ dạng)."""
    for k in range(len(text) - 1, -1, -1):
        if text[k].isdigit():
            return text[:k] + str((int(text[k]) + 1) % 10) + text[k + 1:]
    raise ValueError(text)


def pin_mutations(body):
    """Đột biến chủ ý cho phép 4 (review r4 mục 4): với MỖI trường của MỖI mục `PINS`, đổi chữ số cuối của đúng số đó
    trong đúng hàng của nó (bản sao trong bộ nhớ), chạy lại `check_pins`; cộng ví dụ review r4: H2 của D2 thành 999.999.
    Trả (số đột biến bị bắt, tổng số, ví dụ r4 bị bắt)."""
    caught = total = 0
    lines = body.split("\n")
    for anchor, template, fields in PINS:
        row = next(n for n, line in enumerate(lines) if anchor in line)
        want = pin_text(template, fields)
        for name, (key, fmt) in fields.items():
            mutated = list(lines)
            mutated[row] = lines[row].replace(want, pin_text(template, fields, (name, bump(fmt(EXPECTED[key])))), 1)
            total += 1
            caught += mutated[row] != lines[row] and bool(check_pins("\n".join(mutated)))
    d2 = next(n for n, line in enumerate(lines) if "| D2 | Khung không thường trú" in line)
    mutated = list(lines)
    mutated[d2] = lines[d2].replace(f"H2 {vi_int(EXPECTED['a2.H2.layout'])}", "H2 999.999", 1)
    codex = mutated[d2] != lines[d2] and bool(check_pins("\n".join(mutated)))
    return caught, total, codex


A8_BEGIN, A8_END = "<!-- bảng sinh A.8: bắt đầu -->", "<!-- bảng sinh A.8: hết -->"


def a8_body(text):
    """Bảng chép ở 7.4 (giữa hai dấu); None khi thiếu dấu."""
    if A8_BEGIN not in text or A8_END not in text:
        return None
    return text[text.index(A8_BEGIN) + len(A8_BEGIN):text.index(A8_END)].strip("\n").split("\n")


def a8_table_mutations(body_lines, want):
    """Đột biến tự động của bảng 7.4 (review r8): đổi chữ số cuối của TỪNG số trong từng hàng (bản sao trong bộ nhớ);
    mỗi bản phải khác bảng sinh. Trả (bắt, tổng)."""
    import re
    caught = total = 0
    for n, line in enumerate(body_lines):
        for m in re.finditer(r"\d[\d.]*", line):
            mutated = list(body_lines)
            mutated[n] = line[:m.start()] + bump(m.group()) + line[m.end():]
            total += 1
            caught += mutated != want
    return caught, total


def step_body(text):
    """Bảng 4.1 chép trong kế hoạch (giữa hai dấu `STEP_BEGIN`/`STEP_END`); None khi thiếu dấu."""
    if STEP_BEGIN not in text or STEP_END not in text:
        return None
    return text[text.index(STEP_BEGIN) + len(STEP_BEGIN):text.index(STEP_END)].strip("\n").split("\n")


def plan_sections():
    text = PLAN.read_text(encoding="utf-8")
    start = text.index("## Phụ lục A")
    block_start = text.index("```text\n", start) + len("```text\n")
    block_end = text.index("```", block_start)
    return text, text[:start], text[block_start:block_end].rstrip("\n").split("\n")


def pin_line():
    """Dòng đầu ra của phép đột biến số ghim và của bảng 7.4 (chỉ khi `--check`: cần đọc kế hoạch)."""
    text, body, _ = plan_sections()
    caught, total, codex = pin_mutations(body)
    fields = sum(len(f) for _, _, f in PINS)
    want = a8_lines({code: EXPECTED[f"a8.{code}"] for code, *_ in A8_ROWS})
    t_caught, t_total = a8_table_mutations(a8_body(text) or [], want)
    s_caught, s_total = step_table_mutations(step_body(text) or [])
    return (f"- số ghim theo hàng: {len(PINS)} hàng, {fields} trường; đột biến chủ ý (đổi chữ số cuối của từng số trong "
            f"đúng hàng của nó, bản sao trong bộ nhớ): bắt {caught}/{total}; ví dụ review r4 (H2 của D2 thành 999.999): "
            f"bắt: {codex}; bảng 7.4 (bảng sinh A.8): đổi từng số, bắt {t_caught}/{t_total}; bảng 4.1 (bảng sinh trình "
            f"tự bước): bỏ từng hàng bước, đổi chỗ từng cặp hàng kề nhau, bắt {s_caught}/{s_total}"), (
        caught == total and codex and t_caught == t_total > 0 and s_caught == s_total > 0)


def check_plan(lines):
    """Phép 3 và 4 của docstring; trả danh sách lỗi (rỗng = đạt)."""
    errs = []
    text, body, block = plan_sections()
    if block != lines:
        diff = [(n, a, b) for n, (a, b) in enumerate(zip(block, lines)) if a != b][:3]
        errs.append(f"khối đầu ra của phụ lục A khác đầu ra mô hình ({len(block)} so {len(lines)} dòng; {diff})")
    errs += check_pins(body)
    a8 = a8_body(text)
    want = [line for line in lines if line.startswith("|")]
    if a8 != want:
        errs.append("bảng 7.4 khác bảng sinh A.8 (chép lại từ đầu ra mô hình)")
    if step_body(text) != step_table():
        errs.append("bảng 4.1 khác bảng sinh trình tự bước (chép lại từ `step_table()`: tên, thứ tự, chỗ trong mã)")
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
    # A.6: mô hình bắt đột biến ở MỌI hạt giống (phép thử của chính mô hình) và bằng phép vét cạn của bảng chữ tương ứng
    # (sổ: lịch sử trừu tượng hoá; lịch sử: prev/cur), và ví dụ r3 tái hiện đúng.
    for mutation in LEDGER_MUTATIONS + HISTORY_MUTATIONS:
        if reg[f"a6.mut.{mutation}"] != reg["a6.seeds"]:
            errs.append(f"mô hình kho không bắt đột biến {mutation} ở mọi hạt giống")
        if reg[f"a6.enum.mut.{mutation}"] is None:
            errs.append(f"duyệt vét cạn không bắt đột biến {mutation}")
    if reg["a6.enum.violation"] is not None or reg["a6.enum.h.violation"] is not None:
        errs.append("duyệt vét cạn tìm thấy vi phạm ở thiết kế")
    if reg["a6.enum.mut.device_loss_keeps_unsubmitted"][-1] != "mất device":
        errs.append("phản ví dụ ngắn nhất của đột biến mất device phải kết thúc ở thao tác mất device")
    if reg["a6.enum.mut.mark_on_ok_false"][-1] != "reclaim_textures":
        errs.append("phản ví dụ ngắn nhất của đột biến mark_on_ok_false phải kết thúc ở reclaim_textures")
    if reg["a6.enum.mut.promote_first_frame"] != ("bắt đầu (cửa sổ)", "vẽ A"):
        errs.append("đột biến promote_first_frame phải bị bắt ngay ở lần vẽ đầu")
    if reg["a6.enum.mut.discard_swaps_history"][0] != "bắt đầu (offscreen)":
        errs.append("lần thử bị bỏ chỉ có ở offscreen: phản ví dụ của discard_swaps_history phải mở lần thử offscreen")
    if not (reg["a6.enum.mut.attach_fail_forgets_pending"][-1] == "gắn sổ lỗi"
            and reg["a6.enum.mut.register_on_entries_only"][-1] == "gắn sổ mới"):
        errs.append("phản ví dụ của hai đột biến đổi sổ phải kết thúc ở thao tác đổi sổ tương ứng")
    if not reg["a6.enum.mut.record_rejected"][-1].startswith("vẽ "):
        errs.append("đột biến record_rejected phải bị bắt ở chính lần vẽ bị bỏ")
    rejected, missed = ("rejected", "drawn", "promoted"), ("drawn", "promoted", "resident")
    if reg["a6.reject_case"] != (("0 B", rejected, ()), ("thiếu 1 B", rejected, ()), ("đủ", missed, ("A",))):
        errs.append("ca path bị bỏ: ngân sách 0 B / thiếu 1 B phải bỏ A, prev rỗng, nâng ở khung 3; đủ thì nâng ở khung 2")
    if reg["a6.reject_case.mut"][2] != (None, None) or any(
            not (c and a and "khung 1" in c and "khung 2" in a) for c, a in reg["a6.reject_case.mut"][:2]):
        errs.append("đột biến record_rejected: phải bị bắt ở khung 1 (so lịch sử) và ở khung 2 khi chỉ còn luật nâng lên")
    if reg["a6.path_free"] != ((True, True, 4 * MIB), (False, True, 4 * MIB), (True, True, 0), (True, True, 4 * MIB),
                               (False, True, 4 * MIB)):
        errs.append("ca list không path: trong phạm vi phải như kho tắt, ngoài phạm vi (cửa sổ, hay offscreen sau "
                    "render Err không read_back, ngân sách sát) phải khác")
    # Fix8 (review r8 chặn): phép chuyển xoá khoá mà chính lần nhận chỗ đó ghi vào `cur` và thả mục vừa nâng hay đang
    # dùng; mỗi đột biến (giữ khoá, giữ mục) bị bắt ở chính phép chuyển của ca tương ứng.
    d, pr, none = ("drawn",), ("promoted",), ((), 0)
    want = {"chuyển ở khung 1": ((d, d, pr), (none, none, (("A",), 4 * MIB)),
                                 ("thao tác 1 (khung 1, chuyển A)", None)),
            "chuyển ở khung 2": ((d, pr, d), (none, none, none), (None, "thao tác 3 (khung 2, chuyển A)")),
            "chuyển ở khung 1 và 2": ((d, d, d), (none, none, none), ("thao tác 1 (khung 1, chuyển A)", None))}
    if tuple((n, o, a) for n, (o, a, _) in want.items()) != reg["a6.convert"] or tuple(
            m for _, _, m in want.values()) != reg["a6.convert.mut"]:
        errs.append("ca chuyển lượt: khoá rời cur và mục bị thả ở phép chuyển (H1 không bao giờ nâng); mỗi đột biến "
                    "convert_keeps_* phải bị bắt ở phép chuyển của ca tương ứng")
    # A.2 = A.6 = A.8 (review r8 mục 2): cùng `simulate_scene`; kiểm chéo với công thức độc lập của 3.1 (byte theo phân
    # loại cuối) và với D1–D3: lượt nhiều path (H1) 0 mục, byte và buffer như `main` ở mọi khung, kể cả sau khung chuyển.
    for name, (p, v, i, own) in B9_HIT_SCENES.items():
        rows = [reg[f"a8.{name}.{f}"] for f in (1, 2, 3)]
        if own:
            mesh = 8 * v + INDEX_BYTES * i
            want = ((mesh + LONE_RECORD * p, mesh + LONE_RECORD * p, 3, 0, 0, p),
                    (mesh + LONE_RECORD * p, LONE_RECORD * p, 1 + 2 * p, p, mesh, p),
                    (LONE_RECORD * p, LONE_RECORD * p, 1, p, mesh, p))
            if tuple(r[:6] for r in rows) != want or reg[f"a2.{name}.once"] != mesh:
                errs.append(f"{name}: bảng A.8 khác công thức 3.1 (8·V + 4·I + 36·P, rồi 36·P; +2 buffer mỗi mục)")
        elif any(r[:6] != (r[6], r[6], 2, 0, 0, 1) for r in rows + [reg["a8.H1t.3"]]):
            errs.append(f"{name}: lượt nhiều path phải như main và kho 0 mục ở mọi khung (D1–D3)")
    if any(r != reg["a8.H1.1"][:6] for r in reg["a8.H1.scroll"]):
        errs.append("H1 cuộn (review r9 mục nhỏ 4): phải chạy hết và như H1 tĩnh ở mọi khung (lượt nhiều path, 0 mục)")
    if reg["a8.H1t.2"][3:5] != (0, 0) or reg["a8.H1t.2"][2] != 4:
        errs.append("H1 sau khung đứng riêng: khung chuyển nâng rồi thả đúng một mục (+2 buffer), sau khung 0 mục")
    for code, row in ((c, reg[f"a8.{c}"]) for c, *_ in A8_ROWS):
        if row[9] and row[:6] != (row[6], row[6], row[7], 0, 0, row[8]):
            errs.append(f"I-F3 (a): hàng {code} trong phạm vi mà bộ đếm khác main")
        if row[9] != (code == "L0"):
            errs.append(f"I-F3 (a): phạm vi sai ở hàng {code} (chỉ list không path trên bộ vẽ chưa từng có mục kho)")
    if not (reg["a8.ab.H1"] == (0,) * 5 and all(reg[f"a8.ab.{n}"] == (0, p, p, 0, 0)
                                                for n, (p, _, _, own) in B9_HIT_SCENES.items() if own)):
        errs.append("6.2: resident_len khung 1..5 phải là 0, P', P', 0, 0 (H1: 0 mọi khung)")
    fix7 = reg["a8.mut.convert_keeps_history+convert_keeps_entry"]
    if not (all(reg[f"a8.mut.{'+'.join(mu)}"][0] > 0 for mu in A8_MUTATIONS) and fix7[1] == ("H1.2", "upload")):
        errs.append("A.8: mỗi đột biến của phép chuyển phải đổi ít nhất một ô; luật fix7 phải đổi hàng H1 khung 2 (D3)")
    # Review r8 mục 4, r9 (fix9): bộ đếm `BatchPlan` trên chính `Fix3Layer`. Ca r8 không tràn; resident_counts_indices
    # tràn đúng ở path 70.173; chặn loại path thứ hai ở `index_u32`, nhận đúng biên u32::MAX; ca review r9 (`convert_u32`:
    # chuyển đưa 2^32 chỉ số vào buffer chung) bị chặn ở chính phép chuyển, quy tắc fix8 tràn ở path 2; đúng biên nhận.
    cnt = {name: reg[f"a7.count.{name}"] for name in COUNTER_CASES}
    mut = {name: dict(zip(COUNTER_MUTATIONS, reg[f"a7.count.{name}.mut"])) for name in COUNTER_CASES}
    if not (cnt["r8"] == (R8_DRAWS, 0, 0, R8_DRAWS, None, 0)
            and mut["r8"]["resident_counts_indices"][0] == R8_DRAWS
            and reg["a7.count.r8.sum"] > U32_MAX >= COUNTER_CASES["r8"][0][4] * (R8_DRAWS - 1)
            and cnt["index_u32"] == (1, 1, 2**31, 1, None, 0) and mut["index_u32"]["no_count_check"][0] == 2
            and cnt["index_u32_edge"] == (2, 0, U32_MAX, 2, None, 0)
            and cnt["convert_u32"] == (1, 1, 0, 1, None, 0) and cnt["convert_u32_lone"] == (1, 1, 2**31, 1, None, 0)
            and mut["convert_u32"]["fix8_count_rule"][0] == 2 and mut["convert_u32"]["no_count_check"][0] == 2
            and cnt["convert_u32_edge"] == (2, 0, U32_MAX, 0, None, 0)
            and all(m[1] > 0 for m in (mut["r8"]["resident_counts_indices"], mut["convert_u32"]["fix8_count_rule"]))):
        errs.append("bộ đếm BatchPlan: ca r8 không được tràn; resident_counts_indices tràn đúng ở path 70.173; chặn "
                    "u32 loại path thứ hai ở index_u32 và ở phép chuyển của convert_u32 (review r9), nhận đúng biên "
                    "u32::MAX; quy tắc fix8 và no_count_check tràn")
    # Fix9: cận nhỏ. Không vượt giới hạn ở thiết kế; mọi đường chạm biên; mọi đột biến (theo đường, bộ đếm, byte) đỏ.
    if not (reg["a7.small.bad"] == 0 and all(e > 0 for e in reg["a7.small.edges"])
            and all(m is not None for m in reg["a7.small.mut"]) and reg["a7.small.conversions"] > 0
            and reg["a7.small.r9"] == (1, 1, 0, 1, None, 0) and reg["a7.small.r9_fix8"][4] == 2
            and reg["a7.small.r9_edge"] == (2, 0, 15, 0, None, 0)):
        errs.append("A.7 cận nhỏ: thiết kế vượt giới hạn, có đường không chạm biên, có đột biến không bị bắt, hay ca "
                    "review r9 thu nhỏ khác kỳ vọng")
    # Fix9 (review r9 mục 3): handle của PathDraw drop trước khi trả byte; bảng (C) có phép chuyển và trần ứng viên 2.
    if not (reg["a6.enum.c.violation"] is None and all(reg[f"a6.enum.c.mut.{mu}"] for mu in C_MUTATIONS)
            and reg["a6.enum.c.mut.release_before_cut"][-1] == "chuyển"
            and reg["a6.enum.c.mut.loss_releases_before_abandon"][-1] == "mất device"
            and reg["a6.convert.handle"][1] is not None and reg["a6.mut.loss_releases_before_abandon"] == reg["a6.seeds"]):
        errs.append("bảng (C) / handle PathDraw: thiết kế phải không vi phạm; mỗi đột biến phải bị bắt ở đúng thao tác "
                    "(chuyển, mất device) và ở mọi hạt giống")
    # Review r7 mục 4: trần ứng viên tham số hoá.
    if not (reg["a6.cap.case"] == (("drawn",) * 3, ("promoted", "promoted", "drawn"))
            and reg["a6.cap.case_mut"] == "thao tác 2 (khung 1, vẽ C)" and reg["a6.cap.skipped"] > 0
            and reg["a6.cap.mut"] == reg["a6.seeds"]):
        errs.append("trần ứng viên: khoá thứ ba không được ghi nên không nâng ở khung 2; đột biến no_candidate_cap phải "
                    "bị bắt ở ca nhỏ và ở mọi hạt giống")
    if not (reg["a6.order.total"] == 12 and 0 < reg["a6.order.mut_caught"] and reg["a6.order.codex"][0] == 0
            and reg["a6.order.codex"][1] > 0 and reg["a6.order.codex"][2]):
        errs.append("thứ tự nâng lên/bỏ/mất device: phải đủ 12 chuỗi, ví dụ r4 sổ 0 ở thiết kế, bị bắt ở đột biến")
    if not (reg["a6.r3.live_mut"] > reg["a6.r3.ledger_mut"] and reg["a6.r3.live_ok"] == reg["a6.r3.ledger_ok"]
            <= PATH_GPU_BYTES):
        errs.append("ví dụ r3: đột biến phải giữ nhiều byte hơn sổ, thiết kế fix3 phải khớp sổ và ≤ trần")
    for tag in ("", "h."):
        for k in ("promoted", "voluntary", "forced", "pending", "waves_released", "lost_to_discard",
                  "device_losses", "lost_attempts", "lost_unsubmitted", "reclaim_ok_false", "reclaim_waited",
                  "path_free_differs", "path_free_in_scope", "drawn", "rejected", "attach_failures",
                  "attach_pending"):
            if not reg[f"a6.{tag}{k}"] > 0:
                errs.append(f"mô hình kho ({tag or 'sổ'}) không chạy tới nhánh {k}")
    if not reg["a6.evict_then_promote"] > 0:
        errs.append("mô hình kho không chạy tới nhánh evict_then_promote")
    if not (reg["a4.x4_gap_axis"] == (0.25, 0.25) and reg["a4.x4_gap_max"][1] > 0.25):
        errs.append("khe mẫu X4: cạnh dọc/ngang phải đúng 0,25 px, và có hướng khe lớn hơn 0,25 px")
    # A.7: hai mô hình độc lập. Ngân sách đủ: cùng quyết định, cùng lượt; r3 lệch ít nhất một list; khác biệt đầu tiên
    # luôn là HEAD rộng hơn; có list HEAD khắt khe hơn sau đó (kể cả main `Ok`, HEAD `Err`) và chỉ qua hiệu ứng lùi.
    for name in BATCH_CASES:
        main_batches, new, _ = reg[f"a7.case.{name}"]
        if new[0] != main_batches or new[2] != main_batches - (name == "rect_between"):
            errs.append(f"ca {name}: fix3 khác số lượt hay số lời gọi path của main")
    if reg["a7.budget.gradient_then_rect"][:4] != ((1, 2), 0, (2, 0), 1):
        errs.append("ca gradient_then_rect: phải là main lùi gradient và vẽ hình, HEAD giữ gradient và bỏ hình")
    if reg["a7.budget.empty_mesh_at_32"][0] != reg["a7.budget.empty_mesh_at_32"][2] or reg["a7.budget.empty_mut"] != (0,):
        errs.append("ca empty_mesh_at_32: HEAD phải nhận như main; đột biến lone_empty phải bỏ")
    if not (reg["a7.full_diverged"] == 0 == reg["a7.full_bad"] and reg["a7.old_bad"] > 0 and reg["a7.bad"] == 0
            and reg["a7.wrong_first"] == 0 and reg["a7.later_stricter"] > 0 and reg["a7.main_ok_head_err"] > 0
            and reg["a7.main_ok_head_err_not_effect"] == 0):
        errs.append("A.7: ngân sách đủ phải trùng main; khác biệt đầu tiên phải là HEAD rộng hơn; HEAD khắt khe hơn "
                    "sau đó chỉ qua hiệu ứng lùi; list không khác quyết định phải đúng lượt, lời gọi, byte")
    # Q-F10 = A: ở `keep − 1` hai cây cùng kết cục `Ok` (một hiệu ứng lùi); ở `keep`, `keep + 2`, `mkeep − 1` main `Ok`
    # còn HEAD giữ hiệu ứng và bỏ đúng một hình (`over_budget` 1, `rects_dropped` 1, `effects_skipped` 0); ở `mkeep`,
    # `all − 1` hai cây cùng quyết định, cùng bỏ một hình; ở `all` HEAD vẽ đủ, main còn bỏ.
    for name in EFFECT_CASES:
        rows = reg[f"a7.effect.{name}"]
        same, tight, both, full = rows[0], rows[1:4], rows[4:6], rows[6]
        if not (same[1] == same[2] and same[1][1] == 0 and same[1][2] >= 1
                and all(m[1] == 0 and m[2] >= 1 and h[1:] == (1, 0, 1, 0) for _, m, h in tight)
                and all(m == h and m[1:4] == (1, 0, 1) for _, m, h in both)
                and full[2][1:] == (0, 0, 0, 0) and full[1][1] == 1):
            errs.append(f"ca Q-F10 {name}: kết cục ở các biên đủ / thiếu 1 B khác kỳ vọng của phương án A")
    if not reg["a7.main_err_head_ok"] > reg["a7.main_ok_head_err"]:
        errs.append("A.7: lợi ích Q-F4 (main bỏ, HEAD không) phải nhiều hơn hồi quy Q-F10 (main không bỏ, HEAD bỏ)")
    for k in ("conversions", "fallbacks", "shadows_skipped", "room_drops", "slot_released", "empty_admitted"):
        if not reg[f"a7.{k}"] > 0:
            errs.append(f"A.7 không chạy tới nhánh {k}")
    for mutation in FIX3_MUTATIONS:
        if not reg[f"a7.mut.{mutation}"] > 0:
            errs.append(f"A.7 không bắt đột biến {mutation}")
    # Review r7 mục 1: giới hạn buffer theo byte thực của bố cục mới. Ví dụ r7 (V = 4, I = 6, L = 40): main loại, HEAD vẽ.
    # Biên: đứng riêng (thường trú hay không) 32 / 31 B; main 48 / 47 B; chuyển hai path 96 / 95 B (cả hai cây như nhau);
    # ba path 144 / 143 B. Ngoại lệ chỉ số đỉnh `i32` của path đứng riêng. Mọi ca: không ghi vượt L; đột biến bị bắt.
    lim = {name: {row[0]: row for row in reg[f"a7.limit.{name}"]} for name in LIMIT_CASES}
    if not (lim["lone"][40][1:5] == ((0,), 1, (2,), 0) and lim["lone"][32][3] == (2,) and lim["lone"][31][3] == (0,)
            and lim["lone"][47][1] == (0,) and lim["lone"][48][1] == (2,)
            and lim["lone_resident"][32][3] == (2,) and lim["lone_resident"][31][3] == (0,)
            and all(lim[c][96][1] == lim[c][96][3] == (2, 2) and lim[c][96][5] == (2,)
                    and lim[c][95][1] == lim[c][95][3] == (2, 0) and lim[c][95][5] == (1,)
                    and lim[c][95][7] == (True, True) for c in ("convert", "convert_resident"))
            and lim["multi"][144][3] == (2, 2, 2) and lim["multi"][143][3] == (2, 2, 0)
            and lim["lone_i32"][HUGE][1:5] == ((2,), 0, (0,), 1)
            and all(row[6] == 0 for rows in lim.values() for row in rows.values())
            and all(rows[min(rows)][7][0] for rows in lim.values())):
        errs.append("A.7 giới hạn buffer: biên theo bố cục, ví dụ r7 hay ngoại lệ i32 khác kỳ vọng; hay đột biến bỏ kiểm "
                    "giới hạn không bị bắt ở biên dưới")
    if not (reg["a7.lim.bad"] == 0 == reg["a7.lim.wrong_first"] and reg["a7.lim.main_more"] > 0
            and reg["a7.lim.later_stricter"] > 0 and reg["a7.lim.main_overflow"] > 0
            and all(reg[f"a7.lim.mut.{mu}"] > 0 for mu in LIMIT_MUTATIONS + COUNTER_MUTATIONS)):
        errs.append("A.7 giới hạn buffer ngẫu nhiên: không ghi vượt L, khác biệt đầu tiên HEAD không khắt khe hơn, có "
                    "list main loại nhiều hơn, đột biến bị bắt")
    # Fix10 (review r10): trình tự bước (4.1, A.9). Thiết kế đúng kỳ vọng ở mọi ca; MỌI đột biến bước (bỏ một bước, đổi
    # chỗ hai bước kề nhau) và mọi đột biến có tên (bỏ phía CPU, bỏ phía GPU, `wait` xoá hết, Room bản trước) đỏ; tên
    # bước của bảng khớp phương thức của mô hình.
    if not (reg["a9.design"] == reg["a9.cases"] and reg["a9.red"] == reg["a9.mutants"] > 0
            and all(reg["a9.named"]) and reg["a9.methods"] == ()):
        errs.append("A.9 trình tự bước: thiết kế khác kỳ vọng, có đột biến bước hay đột biến có tên không đỏ, hay tên "
                    "bước không khớp phương thức")
    offenders, caught, total, behaviour = reg["a9.lifecycle"]
    if not (offenders == () and caught == total > 0 and behaviour is not None):
        errs.append("A.9 vòng đời ca (fix11): có ca gọi begin hay gán ngân sách ngoài a9_begin_frame, phép kiểm tĩnh bỏ "
                    "sót đột biến mã, hay đột biến budget_after_begin không đỏ bằng hành vi")
    # S-Q10 (issue #205 mục 3): hai ca "sát ngân sách" vượt 1 % ngay ở mô hình, và có mức vừa R vừa B. Đó là lý do Q-F12
    # (đã quyết 2026-12-24) bỏ chúng khỏi tập cảnh S-Q10; R/B/N của chúng báo riêng, không tính ngưỡng.
    if not all(100 * reg[f"a7.sq10.{k}"][2] > reg[f"a7.sq10.{k}"][1] and reg[f"a7.sq10.{k}"][4] > 0 for k in EFFECT_CASES):
        errs.append("A.7 dự báo S-Q10: ca sát ngân sách phải vượt 1 % và có mức vừa R vừa B (8.2, Q-F12)")
    strays, caught, total = reg["a9.budget_ast"]
    if not (strays == () and caught == total > 0 and all(reg["a9.reserve.mut"])
            and all(ok == n > 0 for ok, n in (reg["a9.totals"], reg["a9.reserve"]))):
        errs.append("A.9 ngân sách (issue #205): totals khác số viết tay, có phép so ngân sách ngoài totals/within, phép "
                    "đối chiếu với chuỗi kho tắt sai khi pending_instance > 0, hay một đột biến không bị bắt")
    if not errs:
        line, ok = pin_line()
        out.append(line)
        if not ok:
            errs.append("phép đột biến số ghim: có đột biến không bị bắt")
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
