"""Ngưỡng và số đếm đăng ký của WP-PATH-PERF2 (`changes/WP-PATH-PERF2.md` mục 7), chép ở f0 TRƯỚC mọi lượt đo.

Không đổi ngưỡng sau khi đo. `test_parse.py` so từng số dưới đây với các bảng 7.1, 7.2, 7.3, 7.4 của kế hoạch: sửa một
bên mà quên bên kia thì đỏ. Tệp này chỉ chứa dữ liệu; phép kết luận ở `parse.py`.
"""
from collections import namedtuple
from fractions import Fraction


def Q(text):
    return Fraction(text)


# Một hàng thời gian (7.2): nhãn hàng, cảnh, nền trừ đi (None: không trừ), đại lượng, ngưỡng tỉ số A/B.
Row = namedtuple("Row", "rule key base what limit")


def rows_t1(rule, limit):
    return [Row(rule, f"hit:{s}", "hit:base", w, Q(limit)) for s in ("H2", "H3") for w in ("encode", "upload")]


# T1' tới T5: chung cho bộ đầy đủ (f4) và bộ dừng ở f3 (7.3: "T1', T2..T6 như 7.2").
COMMON = (
    [Row("T1'", "hit:H4", "hit:base4", w, Q("1.00")) for w in ("encode", "upload")]
    + [Row("T1'", "hit:H1", "hit:base", w, Q("1.02")) for w in ("encode", "upload")]
    + [Row("T2", "scroll:S1", "hit:base", "both", Q("1.02"))]
    + [Row("T3", f"miss:{n}", "miss:empty", "encode", Q("1.02")) for n in ("stroke1k", "stroke10k")]
    + [Row("T5", f"gpu:{s}", None, "gpu", Q("1.02")) for s in ("H1", "H2", "H3", "H4", "S1")]
)
TIMING = {
    "store": rows_t1("T1", "0.10") + COMMON,
    "lone": rows_t1("T1-f3", "1.00") + COMMON,
}
T4_LIMIT = Q("1.00")  # ns mỗi đơn vị công, chỉ cây A
T4_CASES = [f"chart-fill-{n}-s{s}" for n in ("10k", "20k") for s in (1, 2)]
T6_LIMIT = Q("1.02")  # bảy khoá `BOUND` của kit b9, đọc từ log b9
D5_UNITS = 7_240_282  # công của `chart-fill-10k-s1` khi được nhận (quét ngang)
D7_LIMIT_PX = Q("0.25")  # H-4, tập nét UI (mục 3.4): 11 mã, 220 lưới `Round/Round`
D7_FIXTURES = ["UI-C4", "UI-C8", "UI-C16", "UI-R2", "UI-R4", "UI-R8", "UI-K90", "UI-K60", "UI-V30", "UI-G200", "UI-S"]
D7_WIDTHS = [Q("1"), Q("1.5"), Q("2"), Q("3"), Q("4")]
D7_SCALES = [Q("1"), Q("1.25"), Q("1.5"), Q("2")]

# Δ(instance_bytes, buffers_created) do path của khung 1, 2, 3 (cảnh trừ nền), theo giai đoạn của cây (bảng 7.4).
MAIN = {"H1": (154_400, 2), "H2": (206_072, 2), "H3": (517_904, 2), "H4": (154_400, 2), "S1": (517_904, 2)}
LONE = {"H1": (154_400, 2), "H2": (166_076, 3), "H3": (426_892, 3), "H4": (129_200, 3), "S1": (426_892, 3)}
COUNTERS = {
    "base": {s: [v] * 3 for s, v in MAIN.items()},
    "lone": {s: [v] * 3 for s, v in LONE.items()},
    "store": {
        "H1": [(154_400, 2)] * 3,
        "H2": [LONE["H2"], (36, 3), (36, 1)],
        "H3": [LONE["H3"], (36, 3), (36, 1)],
        "H4": [LONE["H4"], (3_600, 201), (3_600, 1)],
        "S1": [LONE["S1"]] * 3,
    },
}
# Số lượt vẽ của path (D9), như nhau ở mọi giai đoạn.
PATH_BATCHES = {"H1": 1, "H2": 1, "H3": 1, "H4": 100, "S1": 1}

NOISE = Q("0.03")  # hai lần chạy cùng nhãn trong một vòng lệch quá mức này ⇒ vòng nhiễm (WP-MSAA 7.3)
LOAD = Q("1.0")  # `tải_ngoài` (lõi) từ mức này ⇒ vòng nhiễm
ROUNDS, PROBE_ROUNDS, FRAMES = 24, 5, 60
MIN_CLEAN = 8  # số vòng sạch tối thiểu mỗi lượt, kế thừa WP-MSAA 7.3 (kế hoạch dẫn "ABBA WP-MSAA 7.3")
MIN_CLEAN_PROBE = 3  # như chế độ `path` của kit b9
