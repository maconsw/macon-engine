# Mô hình lịch thử lại QĐ-15 đầy đủ theo TỪNG phần tử (bảng R-E của WP-LAYER-POOL 3.4.2, #178). Cục bộ, không ghi tệp.
# Chạy: python -I -B -X utf8 changes/WP-LAYER-POOL-model/retry_model.py [--fixed-only] [--chains N] [--jobs J]
# (kết quả in ra phải trùng từng dòng khối A.2 của WP-LAYER-POOL.md; check_plan.py kiểm điều đó). Thời gian ms nguyên,
# đồng hồ ảo. `--jobs` chỉ chia bộ ngẫu nhiên theo seed cho nhiều tiến trình; tổng (Counter cộng) không phụ thuộc số tiến
# trình. `--fixed-only` bỏ bộ ngẫu nhiên, chỉ chạy ca tất định (bộ đột biến của check_plan.py dùng chế độ này).
#
# Mỗi dòng của bảng R-E là MỘT nhánh mã có nhãn (P1..P3, K0, K0M, K1..K6, K2T, E1..E4); `hit` đếm số lần mỗi dòng chạy và
# bộ ngẫu nhiên `assert` mọi dòng đều chạy ít nhất một lần; check_plan.py còn kiểm tập nhãn ở đây trùng tập dòng của bảng
# R-E trong kế hoạch, để bảng và mô hình không lệch nhau mà không ai thấy.
#
# Khoá phần tử (K0): phần tử đang theo dõi giữ khoá của nó; phần tử mới lấy khoá riêng khi còn chỗ (< SEEN_MAX khoá
# riêng), không thì khoá chung OVERFLOW. Khoá được CHUẨN HOÁ cho cả khung TRƯỚC khi chuyển trạng thái (`keys_of`), rồi
# mỗi khoá chuyển đúng một lần: nhóm OVERFLOW đi qua K3 như mọi phần tử.
#
# Chuyển nhóm (K0M, quyết định PM 2026-12-21 theo review Codex r2): phần tử thuộc nhóm OVERFLOW ở kết quả khung trước mà
# khung này lấy khoá riêng KẾ THỪA trạng thái của nhóm (n, d, TooLarge; lấy max n với khoá riêng nếu đã có) và đi qua
# K3–K6 với tập thử của nhóm. Vì vậy số lần thử theo hạn có phần tử trong damage, trong một đợt của PHẦN TỬ, không bao
# giờ vượt N_MAX (I-R3), kể cả khi phần tử đổi khoá. Bản trước cho khoá riêng mới n = 0 (lỗi Codex r2: phần tử 64 nhận lại
# toàn bộ lượt sau khi đã tiêu hết lượt trong nhóm).
#
# E1 (thông báo bảo trì trả byte, Codex r6): `generation` trả một trong bốn quyết định: 'ngay' (đủ chỗ và `last = None`
# hoặc đủ `T_MIN`: xin đúng một khung), 'trùng' (đã xin, khung chưa lập: không xin lại), 'hẹn' (đủ chỗ nhưng chưa đủ
# `T_MIN`: không khung ngay, hạn đánh thức ≤ `last + T_MIN` qua P2), 'không' (không phần tử thiếu nào vừa `headroom`:
# không khung). `oracle_e1` tính độc lập từ trạng thái trước; `ledger_model.py` hỏi đúng máy này ở ca cửa sổ đứng yên.
import random
import sys
from collections import Counter

T_MIN = 500
N_MAX = 6
SEEN_MAX = 64
HEADROOM = 100  # headroom mặc định; bộ ngẫu nhiên và ca headroom đổi nó (tăng, giảm, đúng biên cost_full; Codex r5)
HEADROOMS = (49, 50, 51, 100, 149, 150, 151, 200)  # quanh hai mức chi phí 50/150: thấp hơn 1, bằng, cao hơn 1
OVERFLOW = 1 << 32  # khoá chung cho phần tử vượt SEEN_MAX
# Bảng R-E (WP-LAYER-POOL 3.4.2) là bảng SINH từ hằng này (Codex r6: so toàn văn từng dòng, nhãn duy nhất): mỗi dòng
# (nhãn, sự kiện, điều kiện, chuyển) là một nhánh có nhãn trong `RE` dưới đây. Sửa bảng thì sửa ở đây và nhánh tương ứng.
RE_TABLE = (
    ('P1', 'Lập khung tại `t`, thế hệ `g`, `headroom`',
     '(`H ≠ ∅` hoặc `A ≠ ∅`) và (`last = None` hoặc `t ≥ last + T_MIN`); với `H = {e : d_e ≠ None, d_e ≤ t}` khi cửa sổ '
     'hiện, `H = ∅` khi ẩn (E4); `A = {e : cost_e ≤ headroom}` khi `g ≠ gs`, `A = ∅` khi `g = gs`; `A` xét **từng phần '
     'tử**, kể cả thành viên nhóm `OVERFLOW` (Q-P8-PM)',
     'khung `QualityRetry`: damage ∪= biên của `H ∪ A` (chỉ phần tử đến hạn, QĐ-15); `last = t`, `gs = g`'),
    ('P2', '〃', 'không P1; `A ≠ ∅` (nên `t < last + T_MIN`)', 'khung thường; `gs` giữ (chờ tới `last + T_MIN`)'),
    ('P3', '〃', 'không P1, P2', 'khung thường; `gs = g` (thế hệ đã xét)'),
    ('K0', 'Kết quả khung (hoặc tập của E2), **trước** K1–K6', '—',
     'chuẩn hoá khoá cho cả khung: phần tử đang theo dõi giữ khoá; phần tử mới lấy khoá riêng khi số khoá riêng '
     '`< SEEN_MAX`, không thì khoá `OVERFLOW`; khoá `OVERFLOW` không có `cost` chung (P1 xét `cost_e` của từng thành '
     'viên, Q-P8-PM), nguyên nhân `TooLarge` chỉ khi mọi phần tử của nhóm là `TooLarge`; dựng lại tập thành viên '
     '`OVERFLOW`. Mỗi khoá qua K1–K6 **đúng một lần**'),
    ('K0M', '〃', 'khoá riêng mới của phần tử thuộc nhóm `OVERFLOW` ở kết quả khung trước (Q-P6-PM)',
     'khoá kế thừa `(n, d, TooLarge)` của nhóm **trước** khung này (`n` lớn hơn nếu khoá riêng đã có), coi như thuộc `H` '
     'khi nhóm thuộc `H`, thuộc `A` khi chính phần tử vừa `headroom` và nhóm thuộc `A`, rồi qua K3–K6 như khoá đang theo '
     'dõi (không K2/K2T)'),
    ('K1', '〃', 'khoá `Full` hoặc không còn trong list', 'xoá khoá'),
    ('K2', '〃', 'khoá thiếu, chưa theo dõi, không K0M, nguyên nhân khác `TooLarge`',
     '`n = 0`, `d = max(t + T(1), last + T_MIN)` (bỏ vế sau khi `last = None`)'),
    ('K2T', '〃', 'khoá thiếu, chưa theo dõi, không K0M, nguyên nhân `TooLarge`', '`n = 0`, `d = None`'),
    ('K3', '〃', 'khoá thiếu, thuộc `H`', '`n += 1`; `d = t + T(n + 1)` nếu `n < N_RETRY_MAX`, `None` nếu bằng'),
    ('K4', '〃', 'khoá thiếu, thuộc `A ∖ H`, `d ≠ None`', '`n` giữ; `d = max(d, t + T_MIN)`'),
    ('K5', '〃', 'khoá thiếu, không thử, hoặc thử (a) khi `d = None`', 'giữ'),
    ('K6', '〃, **sau** K3–K5',
     'khoá thiếu, nguyên nhân khung này `TooLarge`; hoặc khoá đang `TooLarge` mà nguyên nhân khung này khác và '
     '`n < N_RETRY_MAX`',
     '`TooLarge`: `d = None`, `n` giữ; rời `TooLarge`: `d = max(t + T(n + 1), last + T_MIN)`'),
    ('E1', 'Thế hệ tăng lúc `t` tới `g`: `set_budget`, `R` về/đi, đổi cỡ, **bảo trì trả byte** (byte trả của một lượt '
     'rút ô tiến độ > 0: `note_completed` từng báo rồi **một** `maintain`, 3.3.3), `B_eff` **không** tính (`0019:832`)',
     '`A` như P1 với `g` và `headroom` lúc sự kiện; `xin` = E1 đã xin một khung mà chưa khung nào được lập từ đó (mỗi '
     'lần lập khung, P1–P3, xoá `xin`)',
     'máy (`n`, `d`, `last`, `gs`) không đổi; vòng lặp: (i) `A = ∅` ⇒ **không** xin khung, không thêm hạn (ADR 0015 '
     'QĐ-15: không đủ chỗ thì không yêu cầu khung); (ii) `A ≠ ∅` và (`last = None` hoặc `t ≥ last + T_MIN`) ⇒ xin '
     '**một** khung `QualityRetry` ngay, trừ khi `xin` (không xin trùng); (iii) `A ≠ ∅`, `last ≠ None` và '
     '`t < last + T_MIN` ⇒ không khung ngay, hạn đánh thức `last + T_MIN` (vế P2)'),
    ('E2', 'Khung không kết quả (validation, bỏ trước submit)', '—', 'như K với tập của khung trước (R-L E3)'),
    ('E3', 'Mất device', '—', 'xoá mọi phần tử (và thành viên `OVERFLOW`), `last` giữ'),
    ('E4', 'Cửa sổ ẩn/thu nhỏ', '—', 'không thử theo hạn (QĐ-15); `H` không vào hạn đánh thức'),
)
ROWS = tuple(row[0] for row in RE_TABLE)
assert len(set(ROWS)) == len(ROWS), ('[R-E nhãn trùng]', ROWS)
E1_ACTS = ('ngay', 'trùng', 'hẹn', 'không')  # việc của vòng lặp sau E1 (`RE.generation`)
INHERIT = True  # K0M; bộ đột biến của check_plan.py đặt False (hành vi bản trước) và đòi ca tất định đỏ.
# Điều kiện (a) "chi phí Full vừa headroom" (ADR 0015 QĐ-15, docs/adr/0015-gpu-resource-contract.md:446) xét theo TỪNG
# thành viên của nhóm OVERFLOW (quyết định PM 2026-12-21 theo Codex r3). Đột biến đặt False: xét chi phí LỚN NHẤT của
# nhóm (hành vi bản trước), ca 64/65 phải đỏ.
FIT_PER_MEMBER = True
MAX_STEPS = 10000  # trần số khung của một ca tĩnh: hồi quy lặp hạn đánh thức phải đỏ, không treo công cụ QC.


def T(k):
    return min(500 * 2 ** (k - 1), 8000)


class RE:
    """Trạng thái: el[khoá] = [n, d, cost, too_large]; members = phần tử thuộc nhóm OVERFLOW ở kết quả khung trước;
    prev = tập thiếu của kết quả khung trước (E2); last (lần thử gần nhất); gs (thế hệ ngân sách đã xét)."""

    def __init__(self):
        self.el, self.members, self.prev, self.last, self.gs = {}, set(), {}, None, 0
        self.mcost = {}  # chi phí Full của từng thành viên OVERFLOW (kết quả khung trước)
        self.damage, self.damage_log = set(), []  # phần tử trong damage của lần thử vừa lập; nhật ký (t, damage)
        self.hit = Counter()
        self.requested = False  # E1 đã xin một khung mà khung đó chưa lập (chống xin trùng)

    def generation(self, t, g, headroom=HEADROOM):
        """E1 (bảng R-E, Codex r6): thế hệ ngân sách tăng tới `g` lúc `t` (vd. bảo trì trả byte > 0). Máy không đổi; trả
        việc của vòng lặp: 'ngay' (xin MỘT khung `QualityRetry` ngay), 'trùng' (đã có khung xin chưa lập: không xin
        thêm), 'hẹn' (`last ≠ None`, chưa đủ `T_MIN`: hạn đánh thức `last + T_MIN`, vế P2 của `wake`), 'không' (không
        phần tử nào vừa headroom: không xin khung, không thêm hạn; ADR 0015 QĐ-15)."""
        self.hit['E1'] += 1
        if not self.gen_ready(g, headroom):
            return 'không'
        if self.last is None or t >= self.last + T_MIN:
            if self.requested:
                return 'trùng'
            self.requested = True
            return 'ngay'
        return 'hẹn'

    def floor(self):
        return None if self.last is None else self.last + T_MIN

    def wake(self, g, visible=True, headroom=HEADROOM):
        """Hạn đánh thức: hạn của phần tử (chỉ khi cửa sổ hiện, E4), kẹp dưới bởi last + T_MIN; cộng last + T_MIN khi
        P2 đang chờ (với headroom hiện tại)."""
        f = self.floor()
        ds = []
        if visible:
            ds = [d if f is None else max(d, f) for n, d, c, tl in self.el.values() if d is not None]
        if self.gen_ready(g, headroom) and f is not None:
            ds.append(f)
        return min(ds) if ds else None

    def fit_members(self, k, headroom):
        """Phần tử của khoá k có chi phí Full vừa `headroom` (điều kiện (a) theo phần tử; vừa = `cost ≤ headroom`, gồm
        đúng biên). Khoá riêng: chính nó hoặc rỗng. Khoá OVERFLOW: các thành viên vừa headroom; nhóm thuộc A khi tập này
        khác rỗng, và damage của lần thử (a) chỉ gồm các thành viên đó."""
        if k != OVERFLOW:
            return {k} if self.el[k][2] <= headroom else set()
        if FIT_PER_MEMBER:
            return {e for e in self.members if self.mcost[e] <= headroom}
        return set(self.members) if self.el[k][2] <= headroom else set()

    def gen_ready(self, g, headroom):
        return g != self.gs and any(self.fit_members(k, headroom) for k in self.el)

    def plan(self, t, g, visible=True, headroom=HEADROOM):
        """Pha P (P1..P3) với `headroom` đọc lúc lập khung (không nhớ headroom của lúc thế hệ đổi: P2 đang chờ xét lại A
        với headroom mới). Trả (loại, tập thử H ∪ A, tập thử theo hạn H). loại ∈ {'timed', 'gen', None}."""
        hr = headroom  # headroom của khung này
        self.requested = False  # khung xin của E1 (nếu có) là khung này hoặc đã được khung này thay
        if not visible:
            self.hit['E4'] += 1
        spaced = self.last is None or t >= self.last + T_MIN
        due = {e for e, (n, d, c, tl) in self.el.items() if visible and d is not None and t >= d}
        ready = self.gen_ready(g, hr)
        fit = {e for e in self.el if self.fit_members(e, hr)} if ready else set()
        self.damage = set()
        if (due or ready) and spaced:
            self.hit['P1'] += 1
            self.last, self.gs = t, g
            # I-R7: damage = phần tử đến hạn (mọi thành viên nếu khoá OVERFLOW đến hạn) ∪ phần tử vừa headroom.
            self.damage = self.attempted(due).union(*[self.fit_members(k, hr) for k in fit])
            return ('timed' if due else 'gen'), due | fit, due
        if ready:
            self.hit['P2'] += 1  # gs giữ: chờ tới last + T_MIN
        else:
            self.hit['P3'] += 1
            self.gs = g
        return None, set(), set()

    def attempted(self, due):
        """Phần tử có trong damage của một lần thử theo hạn với tập khoá `due`: khoá riêng đến hạn, cộng mọi thành viên
        nhóm OVERFLOW (biên của khoá OVERFLOW = hợp biên thành viên) nếu khoá đó đến hạn."""
        out = {k for k in due if k != OVERFLOW}
        if OVERFLOW in due:
            out |= self.members
        return out

    def keys_of(self, deficient):
        """K0, chuẩn hoá: {phần tử: (cost, too_large)} → ({khoá: (cost, too_large)}, thành viên OVERFLOW, khoá chuyển
        nhóm). Khoá OVERFLOW gộp nhiều phần tử: cost = lớn nhất, too_large chỉ khi MỌI phần tử của nhóm là TooLarge (một
        phần tử thiếu vì ngân sách đủ để thử theo hạn). Khoá chuyển nhóm: phần tử thuộc `members` lấy khoá riêng."""
        self.hit['K0'] += 1
        own = sum(1 for e in deficient if e in self.el and e != OVERFLOW)
        out, members, moved = {}, set(), set()
        self.next_mcost = {}
        for e, (cost, tl) in sorted(deficient.items()):
            if e in self.el:
                k = e
            elif own < SEEN_MAX:
                k = e
                own += 1
                if e in self.members:
                    moved.add(e)
            else:
                k = OVERFLOW
                members.add(e)
                self.next_mcost[e] = cost
            if k in out:
                c0, tl0 = out[k]
                out[k] = (max(c0, cost), tl0 and tl)
            else:
                out[k] = (cost, tl)
        return out, members, moved

    def result(self, t, tried, due, deficient, g):
        """Pha K (K0..K6). deficient = {phần tử: (cost, too_large)} của khung; None: khung không kết quả (E2) ⇒ tập của
        kết quả khung trước."""
        if deficient is None:
            self.hit['E2'] += 1
            deficient = dict(self.prev)
        groups, members, moved = self.keys_of(deficient)
        f = self.floor()
        self.hit['K1'] += sum(1 for e in self.el if e not in groups)
        keep = {}
        for k, (cost, tl) in groups.items():
            in_due, in_tried = k in due, k in tried
            if k in moved:
                assert OVERFLOW in self.el, ('[I-R1 thành viên] thành viên OVERFLOW mà nhóm không còn',)
                if INHERIT:
                    self.hit['K0M'] += 1
                    gn, gd, _, gtl = self.el[OVERFLOW]  # trạng thái nhóm TRƯỚC khung này
                    if k in self.el:  # khoá riêng đã có (không xảy ra với luật K0 hiện tại; giữ cho đúng chữ PM)
                        on, od, _, otl = self.el[k]
                        gn, gd, gtl = max(gn, on), (gd if gn >= on else od), (gtl if gn >= on else otl)
                    state = (gn, gd, gtl)
                    # Lần thử của nhóm trong khung chuyển: theo hạn thì mọi thành viên có trong damage; (a) chỉ thành
                    # viên vừa headroom (I-R7), nên "đã thử" xét theo chính phần tử.
                    in_due, in_tried = OVERFLOW in due, OVERFLOW in tried and k in self.damage
                else:
                    state = None  # hành vi bản trước: khoá mới, n = 0
            elif k in self.el:
                n, d, _, was_tl = self.el[k]
                state = (n, d, was_tl)
            else:
                state = None
            if state is None:
                if tl:
                    self.hit['K2T'] += 1
                    keep[k] = [0, None, cost, True]
                else:
                    self.hit['K2'] += 1
                    keep[k] = [0, t + T(1) if f is None else max(t + T(1), f), cost, False]
                continue
            n, d, was_tl = state
            if in_due:
                self.hit['K3'] += 1
                n += 1
                d = t + T(n + 1) if n < N_MAX else None
            elif in_tried and d is not None:
                self.hit['K4'] += 1
                d = max(d, t + T_MIN)
            else:
                self.hit['K5'] += 1
            # K6: nguyên nhân TooLarge không thử theo hạn; rời TooLarge (còn lượt) thì vào lại lịch theo hạn.
            if tl:
                if d is not None:
                    self.hit['K6'] += 1
                d = None
            elif was_tl and n < N_MAX:
                self.hit['K6'] += 1
                d = t + T(n + 1) if f is None else max(t + T(n + 1), f)
            keep[k] = [n, d, cost, tl]
        self.el, self.members, self.prev, self.mcost = keep, members, deficient, self.next_mcost
        self.damage = set()
        if not self.el:
            self.gs = g

    def device_lost(self):
        self.hit['E3'] += 1
        self.el, self.members, self.prev, self.mcost = {}, set(), {}, {}


class PerElement:
    """Số lần thử theo hạn có phần tử trong damage, trong đợt hiện tại của PHẦN TỬ (từ lúc thiếu tới khi không còn
    thiếu ở một kết quả khung, hoặc E3). I-R3 theo phần tử: luôn ≤ N_MAX."""

    def __init__(self):
        self.cur, self.max = Counter(), Counter()

    def attempt(self, elems):
        for e in elems:
            self.cur[e] += 1
            self.max[e] = max(self.max[e], self.cur[e])
            assert self.cur[e] <= N_MAX, ('[I-R3 phần tử] quá N_MAX lần thử theo hạn trong một đợt', e, self.cur[e])

    def after_result(self, deficient):
        for e in [e for e in self.cur if e not in deficient]:
            del self.cur[e]

    def clear(self):
        self.cur.clear()


def snapshot(m):
    """Trạng thái TRƯỚC khung, sao chép thô các trường (không gọi phương thức nào của mô hình): khoá ⇒ (n, d, cost,
    TooLarge), tập thiếu thô của kết quả khung trước, thế hệ đã xét, lần thử gần nhất."""
    return {k: tuple(v) for k, v in m.el.items()}, dict(m.prev), m.gs, m.last


def oracle_p1(pre, t, g, visible, headroom):
    """Oracle ĐỘC LẬP của P1 và I-R7 (Codex r4: bản trước gọi `m.attempted(due)` y như mô hình), viết thẳng từ bảng R-E
    trên trạng thái trước khung `pre`: H = khoá có `d ≠ None`, `d ≤ t` (cửa sổ hiện); thành viên `OVERFLOW` = phần tử
    của tập thiếu thô khung trước không có khoá riêng; A = phần tử của tập thiếu thô có `cost ≤ headroom` khi `g ≠ gs`;
    có lần thử khi (H ∪ A ≠ ∅) và (`last = None` hoặc `t ≥ last + T_MIN`); damage = phần tử của H (khoá `OVERFLOW` ⇒
    mọi thành viên) ∪ A. Trả (có thử, khoá của H, phần tử trong damage, phần tử thử theo hạn)."""
    el, prev, gs, last = pre
    due_keys = {k for k, (n, d, c, tl) in el.items() if visible and d is not None and d <= t}
    own = {k for k in el if k != OVERFLOW}
    members = {e for e in prev if e not in own}
    due_elems = {k for k in due_keys if k != OVERFLOW} | (members if OVERFLOW in due_keys else set())
    fit = {e for e, (c, tl) in prev.items() if c <= headroom} if g != gs else set()
    attempt = bool(due_keys or fit) and (last is None or t >= last + T_MIN)
    return attempt, due_keys, (due_elems | fit) if attempt else set(), due_elems if attempt else set()


def oracle_e1(pre, t, g, headroom, requested):
    """Oracle ĐỘC LẬP của E1 (Codex r6), viết thẳng từ dòng E1 của bảng R-E trên trạng thái trước sự kiện `pre` (không
    gọi hàm của mô hình): A = phần tử của tập thiếu thô có `cost ≤ headroom` khi `g ≠ gs`; A rỗng ⇒ 'không'; đủ khoảng
    cách (`last = None` hoặc `t ≥ last + T_MIN`) ⇒ 'trùng' nếu đã có khung xin chưa lập, không thì 'ngay'; còn lại 'hẹn'."""
    el, prev, gs, last = pre
    fit = {e for e, (c, tl) in prev.items() if c <= headroom} if g != gs else set()
    if not fit:
        return 'không'
    if last is None or t >= last + T_MIN:
        return 'trùng' if requested else 'ngay'
    return 'hẹn'


def e1_event(m, t, g, headroom):
    """E1 qua máy thật, so với oracle độc lập; trả việc của vòng lặp ('ngay' | 'trùng' | 'hẹn' | 'không')."""
    pre, req = snapshot(m), m.requested
    act = m.generation(t, g, headroom)
    want = oracle_e1(pre, t, g, headroom, req)
    assert act == want, ('[E1 quyết định]', t, g, headroom, act, want)
    if act == 'hẹn':
        w = m.wake(g, headroom=headroom)
        assert w is not None and w <= m.last + T_MIN, ('[E1 hẹn]', t, w, m.last)
    return act


def check_r7(m, pre, t, g, visible, kind, headroom=HEADROOM):
    """I-R7: khung có thử đúng khi oracle nói có, và damage của lần thử = oracle. Trả (khoá H, phần tử thử theo hạn)
    của ORACLE (I-R3 đếm trên tập này, không trên tập của mô hình)."""
    attempt, due_keys, want, due_elems = oracle_p1(pre, t, g, visible, headroom)
    assert (kind is not None) == attempt and m.damage == want, (
        '[I-R7 damage]', t, kind, attempt, sorted(m.damage), sorted(want))
    return (due_keys if attempt else set()), due_elems


def check(m, t, g, frame, headroom=HEADROOM):
    """frame: None (sự kiện không phải khung: E1, E3), 'visible' hoặc 'hidden'."""
    assert len(m.el) <= SEEN_MAX + 1, ('[I-R1 số khoá]', len(m.el))
    assert not m.members or OVERFLOW in m.el, ('[I-R1 thành viên]',)
    for e, (n, d, c, tl) in m.el.items():
        assert 0 <= n <= N_MAX, ('[I-R1 n]', e, n)
        # I-R1: d = None đúng khi hết lượt hoặc TooLarge (I-R8).
        assert (d is None) == (n == N_MAX or tl), ('[I-R1 d]', e, n, d, tl)
    if frame is not None:
        # I-R4 sau mọi khung, hiện hay ẩn (hạn đánh thức khi ẩn chỉ gồm vế P2, E4).
        w = m.wake(g, visible=frame == 'visible', headroom=headroom)
        assert w is None or w > t, ('[I-R4 đánh thức lặp]', frame, w, t)


def run(seed, hit, e1, events=60):
    rng = random.Random(seed)
    m = RE()
    t, g = 0, 0
    attempts = []
    per = {}
    pe = PerElement()
    frame = None
    ids, p = rng.choice([(4, 0.3), (8, 0.3), (80, 0.3), (80, 0.9)])
    too_large = {e for e in range(ids) if rng.random() < 0.1}
    hr = HEADROOM

    def frame_at(t, visible, asked):
        # Oracle độc lập của P1/I-R7 (`oracle_p1`, trạng thái trước khung, không gọi hàm của mô hình).
        pre = snapshot(m)
        kind, tried, due = m.plan(t, g, visible=visible, headroom=hr)
        due_keys, due_elems = check_r7(m, pre, t, g, visible, kind, hr)
        # Khung E1 xin ngay (cùng t, cùng headroom): P1 phải đúng, vì A ≠ ∅ và đủ khoảng cách.
        assert not asked or kind is not None, ('[E1 khung xin]', t, kind)
        if kind:
            if attempts:
                assert t - attempts[-1] >= T_MIN, ('[I-R2 livelock]', t, attempts[-1])
            attempts.append(t)
            for e in due_keys:
                assert not pre[0][e][3], ('[I-R8 TooLarge thử theo hạn]', e)
                per[e] = per.get(e, 0) + 1
                assert per[e] <= N_MAX, ('[I-R3 khoá] quá N_MAX lần thử theo hạn trong một đợt', e)
            pe.attempt(due_elems)
        if rng.random() < 0.05:
            defi = None
        else:
            defi = {e: (rng.choice([50, 150]), e in too_large) for e in range(ids) if rng.random() < p}
        m.result(t, tried, due, defi, g)
        pe.after_result(m.prev)
        for e in [e for e in per if e not in m.el]:
            del per[e]

    for _ in range(events):
        r = rng.random()
        frame = None
        if r < 0.08:
            g += 1
            too_large = {e for e in range(ids) if rng.random() < 0.1}  # đổi cỡ/scale: tập TooLarge đổi
            hr = rng.choice(HEADROOMS)  # đổi ngân sách: headroom tăng, giảm, hoặc đúng biên cost_full
            act = e1_event(m, t, g, hr)  # E1 qua máy thật, so oracle độc lập (Codex r6)
            e1[act] += 1
            # Khung xin thường chạy ngay; đôi khi chưa (E1 kế tiếp tới trước khung: ca 'trùng').
            if act == 'ngay' and rng.random() < 0.7:
                frame = 'visible' if rng.random() < 0.95 else 'hidden'
                frame_at(t, frame == 'visible', True)
        elif r < 0.1:
            m.device_lost()
            per.clear()
            pe.clear()
        else:
            step = rng.choice([16, 17, 33, 1, 7, 30000])
            if rng.random() < 0.05:
                hr = rng.choice(HEADROOMS)  # nội dung khác đổi phần đang giữ: headroom đổi mà thế hệ KHÔNG đổi
            w = m.wake(g, headroom=hr)
            if w is not None and rng.random() < 0.3:
                t = max(t + 1, w + rng.randint(-7, 7))
            else:
                t += step
            frame = 'visible' if rng.random() < 0.95 else 'hidden'
            frame_at(t, frame == 'visible', False)
        check(m, t, g, frame, hr)
    hit.update(m.hit)
    return len(attempts)


def run_range(bounds):
    lo, hi = bounds
    hit, e1 = Counter(), Counter()
    total = sum(run(s, hit, e1) for s in range(lo, hi))
    return total, hit, e1


def static(deficient_at, until=120000, gen_at=None, frames_at=(), headroom_at=lambda t: HEADROOM):
    """Nội dung tĩnh: khung chỉ ở hạn đánh thức, ở gen_at (thế hệ tăng) và ở frames_at (nội dung đổi, vd. một phần tử
    hết thiếu). deficient_at(t) trả tập thiếu. Trả [(t, số khoá thử theo hạn)], số lần thử theo hạn mỗi khoá, máy, và
    số lần thử theo hạn lớn nhất mỗi phần tử trong một đợt. Tối đa MAX_STEPS khung; t phải tăng hẳn mỗi khung (hồi quy
    lặp hạn đánh thức ⇒ assert, không treo)."""
    m = RE()
    m.result(0, set(), set(), deficient_at(0), 0)
    log, per, pe = [], Counter(), PerElement()
    pe.after_result(m.prev)
    t, g = 0, 0
    pending = sorted(frames_at)
    for _ in range(MAX_STEPS):
        w = m.wake(g, headroom=headroom_at(t))
        nxt = pending[0] if pending else None
        if gen_at is not None and g == 0 and (w is None or w > gen_at) and (nxt is None or nxt >= gen_at):
            t1, g = gen_at, 1
        elif nxt is not None and (w is None or nxt <= w) and nxt <= until:
            t1 = nxt
        elif w is None or w > until:
            break
        else:
            t1 = w
        while pending and pending[0] <= t1:
            pending.pop(0)
        assert t1 > t or (t1 == 0 and t == 0 and not log), ('[I-R4 hạn không tiến]', t, t1)
        t = t1
        pre = snapshot(m)
        kind, tried, due = m.plan(t, g, headroom=headroom_at(t))
        due_keys, due_elems = check_r7(m, pre, t, g, True, kind, headroom_at(t))
        if kind:
            log.append((t, len(due_keys)))
            m.damage_log.append((t, sorted(m.damage)))
            per.update(due_keys)
            pe.attempt(due_elems)
        m.result(t, tried, due, deficient_at(t), g)
        pe.after_result(m.prev)
        check(m, t, g, 'visible', headroom_at(t))
    else:
        raise AssertionError('[I-R4 vượt MAX_STEPS] ca tĩnh vượt MAX_STEPS khung: hạn đánh thức lặp?')
    return log, per, m, pe.max


def fixed():
    # Ca tĩnh, lỗi kéo dài, một phần tử: đúng N_MAX lần thử ở 500; 1.500; 3.500; 7.500; 15.500; 23.500 (khớp I-L10 của
    # R-L), rồi không khung nào tới 120 s.
    one = [t for t, _ in static(lambda t: {0: (50, False)})[0]]
    print('một phần tử', one)
    assert one == [500, 1500, 3500, 7500, 15500, 23500], ('[I-R5 một phần tử]', one)

    # Nhóm OVERFLOW: 65 và 80 phần tử thiếu liên tục từ 0. 64 khoá riêng + OVERFLOW; mỗi khoá và mỗi phần tử đúng N_MAX
    # lần thử theo hạn, cùng lịch một phần tử.
    for count in (65, 80):
        log, per, m, pe = static(lambda t, c=count: {e: (50, False) for e in range(c)})
        times = [t for t, _ in log]
        assert times == one, ('[I-R3 nhóm OVERFLOW] lịch', count, times)
        assert len(per) == SEEN_MAX + 1 and set(per.values()) == {N_MAX}, ('[I-R3 nhóm OVERFLOW] mỗi khoá', count, per)
        assert set(pe) == set(range(count)) and set(pe.values()) == {N_MAX}, ('[I-R3 nhóm OVERFLOW] mỗi phần tử', count, pe)
        assert OVERFLOW in m.el and m.el[OVERFLOW][0] == N_MAX and m.el[OVERFLOW][1] is None, ('[I-R3 nhóm OVERFLOW] hết lượt',)
        print('%d phần tử: khoá %d, lần thử %s, mỗi khoá %d lần thử theo hạn' % (count, len(per), times, N_MAX))

    # Chuyển nhóm (K0M, I-R3 theo phần tử). Ca (a) 65 phần tử: phần tử 0 hết thiếu ở 24.000 (SAU khi mọi khoá hết lượt);
    # phần tử 64 rời OVERFLOW sang khoá riêng mà không nhận thêm lượt nào. Ca (b) 80 phần tử, 0..7 hết thiếu ở 24.000:
    # 64..71 chuyển, 72..79 ở lại OVERFLOW. Ca (c) 80 phần tử, 0..15 hết thiếu ở 3.500 (khung thử thứ 3, giữa đợt): 64..79
    # chuyển trong chính khung thử đó (lần thử của nhóm tính cho khoá mới), nhóm OVERFLOW biến mất, khoá mới tiếp lịch của
    # nhóm. Hành vi bản trước (khoá mới n = 0) làm cả ba ca đỏ.
    for count, gone, at in ((65, 1, 24000), (80, 8, 24000), (80, 16, 3500)):
        def defi(t, c=count, k=gone, a=at):
            return {e: (50, False) for e in range(k if t >= a else 0, c)}
        log, per, m, pe = static(defi, frames_at=[at])
        times = [t for t, _ in log]
        moved = m.hit['K0M']
        assert times == one, ('[K0M chuyển nhóm] lịch', count, gone, at, times)
        assert moved == count - SEEN_MAX if count - gone <= SEEN_MAX else moved == gone, ('[K0M chuyển nhóm] số khoá', count, gone, moved)
        assert max(pe.values()) == N_MAX and all(pe[e] == N_MAX for e in range(gone, count)), ('[K0M chuyển nhóm] mỗi phần tử', count, gone, pe)
        assert all(m.el[e][0] == N_MAX and m.el[e][1] is None for e in range(SEEN_MAX, SEEN_MAX + moved)), ('[K0M chuyển nhóm] kế thừa',)
        print('%d phần tử, %d hết thiếu ở %d ms: chuyển nhóm %d, lần thử %s, mỗi phần tử tối đa %d lần thử theo hạn'
              % (count, gone, at, moved, times, max(pe.values())))

    # TooLarge: không thử theo hạn; thế hệ tăng ở 10.000 (cost vừa headroom) ⇒ một lần thử (a); kết quả không còn
    # TooLarge (thiếu vì ngân sách) ⇒ K6 đưa phần tử vào lại lịch theo hạn.
    log, per, m, pe = static(lambda t: {0: (50, t < 10000)}, gen_at=10000)
    print('TooLarge', [t for t, _ in log], 'theo hạn', dict(per))
    assert [t for t, _ in log] == [10000, 10500, 11500, 13500, 17500, 25500, 33500] and per[0] == N_MAX, ('[I-R8 TooLarge]', log)
    log, per, m, pe = static(lambda t: {0: (50, True)})
    assert log == [] and m.el[0][1] is None, ('[I-R8 TooLarge] không thử theo hạn', log)

    # Kẹp hạn đánh thức (I-R4, PP-13): A (cost 50) và B (cost 150, không vừa headroom) thiếu từ 0; thế hệ tăng ở 1.200
    # ⇒ lần thử (a) chỉ gồm A; hạn của B (1.500) nằm trước last + T_MIN (1.700), nên hạn đánh thức phải là 1.700. Bỏ kẹp
    # ⇒ đánh thức ở 1.500, P1 sai, hạn không đổi: đánh thức lặp (assert I-R4 / "hạn đánh thức không tiến").
    log, per, m, pe = static(lambda t: {0: (50, False), 1: (150, False)}, gen_at=1200)
    print('kẹp hạn đánh thức', [t for t, _ in log])
    assert [t for t, _ in log][:3] == [500, 1200, 1700] and set(per.values()) == {N_MAX}, ('[I-R4 kẹp]', log)

    # Nhóm OVERFLOW, (a) theo thành viên (Codex r3, ADR 0015:446): 66 phần tử thiếu từ 0; 0..63 (khoá riêng) và 65 có
    # chi phí 150, phần tử 64 chi phí 50, headroom 100. Thế hệ tăng ở 1.200 ⇒ một lần thử (a) mà damage chỉ gồm 64 (đủ
    # ngân sách), không gồm 65. Xét chi phí lớn nhất của nhóm (150) ⇒ không thử gì ở 1.200: đỏ.
    def defi64(t):
        out = {e: (150, False) for e in range(66)}
        out[64] = (50, False)
        return out
    log, per, m, pe = static(defi64, gen_at=1200)
    gen = [(t, es) for t, es in m.damage_log if t == 1200]
    print('OVERFLOW theo thành viên: thử (a) %s' % gen)
    assert gen == [(1200, [64])], ('[I-R7 OVERFLOW theo thành viên]', gen)
    # Lần thử theo hạn kế tiếp (hạn 1.500) bị kẹp tới last + T_MIN = 1.700 (I-R2), như ca kẹp hạn đánh thức.
    assert [t for t, _ in log][:3] == [500, 1200, 1700], ('[I-R7 OVERFLOW theo thành viên] lịch', log)

    # headroom đổi (Codex r5): kỳ vọng viết thẳng từ bảng R-E (P1: A = {e : cost_e ≤ headroom} với headroom LÚC LẬP KHUNG;
    # P2 chờ tới last + T_MIN rồi xét lại A với headroom khi đó), không lấy từ mô hình.
    # (h1) tăng tới ĐÚNG biên: phần tử 1 (chi phí 150) thiếu từ 0; headroom 100, từ 1.200 là 150 cùng thế hệ mới ⇒ (a) ở
    # 1.200 gồm phần tử 1 (150 ≤ 150). So `<` thay `≤` ⇒ không thử: đỏ.
    log, per, m, pe = static(lambda t: {1: (150, False)}, gen_at=1200, headroom_at=lambda t: 150 if t >= 1200 else 100)
    h1 = [(t, es) for t, es in m.damage_log if t == 1200]
    assert h1 == [(1200, [1])] and [t for t, _ in log][:3] == [500, 1200, 1700], ('[I-R7 headroom] tăng tới biên', log, h1)
    # (h2) giảm dưới cost_full: phần tử 0 (chi phí 50), từ 1.200 headroom 49 cùng thế hệ mới ⇒ không thử (a); lịch theo hạn
    # giữ nguyên lịch một phần tử. Dùng headroom cố định 100 ⇒ thử ở 1.200: đỏ.
    log, per, m, pe = static(lambda t: {0: (50, False)}, gen_at=1200, headroom_at=lambda t: 49 if t >= 1200 else 100)
    h2 = [t for t, _ in log]
    assert h2 == one, ('[I-R7 headroom] giảm dưới cost_full', h2)
    # (h3) P2 đang chờ, headroom giảm trước hạn: phần tử 0 (50) thử theo hạn ở 500; thế hệ đổi ở 700 với headroom 100 ⇒ P2
    # (700 < 500 + T_MIN); từ 900 headroom 49 ⇒ ở 1.000 A rỗng, không thử (P3); lịch theo hạn giữ nguyên.
    log, per, m, pe = static(lambda t: {0: (50, False)}, gen_at=700, headroom_at=lambda t: 49 if t >= 900 else 100)
    h3 = [t for t, _ in log]
    assert h3 == one, ('[I-R7 headroom] P2 chờ, headroom giảm', h3)
    # (h4) P2 đang chờ, headroom tăng tới biên: phần tử 0 (50) và 1 (150) thử theo hạn ở 500; thế hệ đổi ở 700 với headroom
    # 100 ⇒ P2; từ 800 headroom 150 ⇒ ở 1.000 thử (a) với damage {0, 1}.
    log, per, m, pe = static(lambda t: {0: (50, False), 1: (150, False)}, gen_at=700,
                             headroom_at=lambda t: 150 if t >= 800 else 100)
    h4 = [(t, es) for t, es in m.damage_log if t == 1000]
    assert h4 == [(1000, [0, 1])], ('[I-R7 headroom] P2 chờ, headroom tăng', log, h4)
    # (h5) biên theo thành viên OVERFLOW: ca 66 phần tử dưới đây (0..63 và 65 chi phí 150, 64 chi phí 50), từ 1.200 headroom
    # 50 cùng thế hệ mới ⇒ (a) chỉ gồm thành viên 64 (50 ≤ 50); khoá riêng 150 > 50 không thử.
    def defi64h(t):
        out = {e: (150, False) for e in range(66)}
        out[64] = (50, False)
        return out
    log, per, m, pe = static(defi64h, gen_at=1200, headroom_at=lambda t: 50 if t >= 1200 else 100)
    h5 = [(t, es) for t, es in m.damage_log if t == 1200]
    assert h5 == [(1200, [64])], ('[I-R7 headroom] biên thành viên OVERFLOW', h5)
    print('headroom: tăng tới đúng biên cost_full ⇒ thử (a) %s; giảm dưới cost_full ⇒ lần thử %s; P2 chờ, headroom giảm '
          '⇒ lần thử %s; P2 chờ, headroom tăng tới biên ⇒ thử (a) %s; thành viên OVERFLOW đúng biên ⇒ thử (a) %s'
          % (h1, h2, h3, h4, h5))

    # Hai phần tử lệch pha: A thiếu từ 0, B từ 1.200. Lịch riêng: B không đặt lại n của A (I-R6). Kỳ vọng viết thẳng từ
    # bảng R-E (K2: d = max(t + T(1), last + T_MIN); K3: d = t + T(n + 1); P1 cách lần trước ≥ T_MIN), không lấy từ mô
    # hình: A ở 500, 1.500, 3.500, 7.500, 15.500, 23.500 (lịch một phần tử); B thiếu ở 1.200 ⇒ d = max(1.700, 2.000) =
    # 2.000, rồi 2.000 + T(2) = 3.000, 3.000 + T(3) = 5.000, 9.000, 17.000, 25.000.
    expect = [(500, [0]), (1500, [0]), (2000, [1]), (3000, [1]), (3500, [0]), (5000, [1]), (7500, [0]), (9000, [1]),
              (15500, [0]), (17000, [1]), (23500, [0]), (25000, [1])]
    m = RE()
    log = []
    for t in range(0, 30001, 100):
        pre = snapshot(m)
        kind, tried, due = m.plan(t, 0)
        check_r7(m, pre, t, 0, True, kind)
        if kind:
            log.append((t, sorted(m.damage)))
        defi = {0: (50, False)}
        if t >= 1200:
            defi[1] = (50, False)
        m.result(t, tried, due, defi, 0)
    assert len(log) == 12 and log == expect, ('[I-R6 hai phần tử]', log)
    print('hai phần tử: %d sự kiện %s' % (len(log), log))
    print('E1 (ca tất định): %s' % e1_fixed())


def frame_fixed(m, t, g, defi, headroom=HEADROOM):
    """Một khung (hiện) của ca tất định: oracle P1/I-R7, kết quả `defi`, kiểm I-R1/I-R4. Trả damage của lần thử hoặc None."""
    pre = snapshot(m)
    kind, tried, due = m.plan(t, g, headroom=headroom)
    check_r7(m, pre, t, g, True, kind, headroom)
    dmg = sorted(m.damage) if kind else None
    m.result(t, tried, due, defi, g)
    check(m, t, g, 'visible', headroom)
    return dmg


def e1_fixed():
    """E1 qua máy thật (Codex r6), ba trường hợp của dòng E1 và chống xin trùng; kỳ vọng viết thẳng từ bảng R-E, không
    lấy từ mô hình. Phần tử 0 chi phí 50: `TooLarge` ở 0 (K2T, `d = None`, chưa có lần thử nào: `last = None`).
    100: thế hệ 1, headroom 100 ⇒ (ii) `last = None` ⇒ 'ngay'. 110: thế hệ 2 trước khung xin ⇒ 'trùng'. Khung 110: thử (a)
    {0}; kết quả thiếu vì ngân sách ⇒ K6 `d = max(110 + T(1), 110 + T_MIN)` = 610. 300: thế hệ 3 ⇒ (iii) 300 < 610 ⇒ 'hẹn'
    ở 610. 400: thế hệ 4, headroom 49 < 50 ⇒ (i) 'không' (hạn đánh thức vẫn là hạn 610 của phần tử). Khung 610: thử theo hạn
    {0}, K3 ⇒ d = 1.610. 1.200: thế hệ 5, headroom 100, 1.200 ≥ 610 + T_MIN ⇒ 'ngay'; khung 1.200 thử (a) {0}."""
    m = RE()
    m.result(0, set(), set(), {0: (50, True)}, 0)
    log = []
    for t, g, hr, frame in ((100, 1, 100, False), (110, 2, 100, False), (110, 2, 100, True), (300, 3, 100, False),
                            (400, 4, 49, False), (610, 4, 49, True), (1200, 5, 100, False), (1200, 5, 100, True)):
        if frame:
            log.append(('khung', t, frame_fixed(m, t, g, {0: (50, False)}, hr)))
            continue
        act = e1_event(m, t, g, hr)
        log.append((act, t) if act in ('ngay', 'trùng') else (act, t, m.wake(g, headroom=hr)))
    expect = [('ngay', 100), ('trùng', 110), ('khung', 110, [0]), ('hẹn', 300, 610), ('không', 400, 610),
              ('khung', 610, [0]), ('ngay', 1200), ('khung', 1200, [0])]
    assert log == expect, ('[E1 ca tất định]', log)
    return log


def main(argv):
    chains, jobs, fixed_only = 100000, 8, False
    i = 0
    while i < len(argv):
        if argv[i] == '--fixed-only':
            fixed_only = True
        elif argv[i] == '--chains':
            i += 1
            chains = int(argv[i])
        elif argv[i] == '--jobs':
            i += 1
            jobs = int(argv[i])
        else:
            sys.exit('đối số lạ: %r' % argv[i])
        i += 1
    if not fixed_only:
        step = 1000
        parts = [(lo, min(lo + step, chains)) for lo in range(0, chains, step)]
        if jobs > 1:
            import multiprocessing
            with multiprocessing.Pool(jobs) as pool:
                res = pool.map(run_range, parts)
        else:
            res = [run_range(b) for b in parts]
        total = sum(r[0] for r in res)
        hit, e1 = Counter(), Counter()
        for r in res:
            hit.update(r[1])
            e1.update(r[2])
        missing = [r for r in ROWS if hit[r] == 0]
        assert not missing, ('dòng R-E không chạy', missing)
        assert set(hit) <= set(ROWS), ('nhãn ngoài ROWS', set(hit) - set(ROWS))
        assert all(e1[a] > 0 for a in E1_ACTS) and set(e1) <= set(E1_ACTS), ('[E1 phủ]', e1)
        print('chuỗi %d, lần thử %d' % (chains, total))
        print('phủ dòng R-E', ' '.join('%s %d' % (r, hit[r]) for r in ROWS))
        print('E1 (bộ ngẫu nhiên):', ', '.join('%s %d' % (a, e1[a]) for a in E1_ACTS))
    fixed()


if __name__ == '__main__':
    main(sys.argv[1:])
