# Mô hình lịch thử lại QĐ-15 đầy đủ theo TỪNG phần tử (bảng R-E của WP-LAYER-POOL 3.4.2, #178). Cục bộ, không ghi tệp.
# Chạy: python -I -X utf8 changes/WP-LAYER-POOL-model/retry_model.py (kết quả in ra phải trùng từng dòng khối A.2 của
# WP-LAYER-POOL.md; check_plan.py kiểm điều đó). Thời gian ms nguyên, đồng hồ ảo.
#
# Mỗi dòng của bảng R-E là MỘT nhánh mã có nhãn (P1..P3, K1..K6, E1..E4); `hit` đếm số lần mỗi dòng chạy và bộ ngẫu nhiên
# `assert` mọi dòng đều chạy ít nhất một lần, để bảng và mô hình không lệch nhau mà không ai thấy.
#
# Khoá phần tử: phần tử đang theo dõi giữ khoá của nó; phần tử mới lấy khoá riêng khi còn chỗ (< SEEN_MAX khoá riêng),
# không thì khoá chung OVERFLOW. Khoá được CHUẨN HOÁ cho cả khung TRƯỚC khi chuyển trạng thái (`keys_of`), rồi mỗi khoá
# chuyển đúng một lần: nhóm OVERFLOW đi qua K3 như mọi phần tử (lỗi của bản trước: nhóm OVERFLOW bỏ qua `n += 1`).
import random
from collections import Counter

T_MIN = 500
N_MAX = 6
SEEN_MAX = 64
HEADROOM = 100
OVERFLOW = 1 << 32  # khoá chung cho phần tử vượt SEEN_MAX
ROWS = ('P1', 'P2', 'P3', 'K1', 'K2', 'K2T', 'K3', 'K4', 'K5', 'K6', 'E1', 'E2', 'E3', 'E4')


def T(k):
    return min(500 * 2 ** (k - 1), 8000)


class RE:
    """Trạng thái: el[khoá] = [n, d, cost, too_large]; last (lần thử gần nhất); gs (thế hệ ngân sách đã xét)."""

    def __init__(self):
        self.el, self.last, self.gs = {}, None, 0
        self.hit = Counter()

    def floor(self):
        return None if self.last is None else self.last + T_MIN

    def wake(self, g, visible=True):
        """Hạn đánh thức: hạn của phần tử (chỉ khi cửa sổ hiện, E4), kẹp dưới bởi last + T_MIN; cộng last + T_MIN khi
        P2 đang chờ."""
        f = self.floor()
        ds = []
        if visible:
            ds = [d if f is None else max(d, f) for n, d, c, tl in self.el.values() if d is not None]
        if self.gen_ready(g) and f is not None:
            ds.append(f)
        return min(ds) if ds else None

    def gen_ready(self, g):
        return g != self.gs and any(c <= HEADROOM for n, d, c, tl in self.el.values())

    def plan(self, t, g, visible=True):
        """Pha P (P1..P3). Trả (loại, tập thử H ∪ A, tập thử theo hạn H). loại ∈ {'timed', 'gen', None}."""
        if not visible:
            self.hit['E4'] += 1
        spaced = self.last is None or t >= self.last + T_MIN
        due = {e for e, (n, d, c, tl) in self.el.items() if visible and d is not None and t >= d}
        ready = self.gen_ready(g)
        fit = {e for e, (n, d, c, tl) in self.el.items() if c <= HEADROOM} if ready else set()
        if (due or ready) and spaced:
            self.hit['P1'] += 1
            self.last, self.gs = t, g
            return ('timed' if due else 'gen'), due | fit, due
        if ready:
            self.hit['P2'] += 1  # gs giữ: chờ tới last + T_MIN
        else:
            self.hit['P3'] += 1
            self.gs = g
        return None, set(), set()

    def keys_of(self, deficient):
        """Chuẩn hoá: {phần tử: (cost, too_large)} → {khoá: (cost, too_large)}. Khoá OVERFLOW gộp nhiều phần tử: cost =
        lớn nhất, too_large chỉ khi MỌI phần tử của nhóm là TooLarge (một phần tử thiếu vì ngân sách đủ để thử theo hạn)."""
        own = sum(1 for e in deficient if e in self.el and e != OVERFLOW)
        out = {}
        for e, (cost, tl) in sorted(deficient.items()):
            if e in self.el or e == OVERFLOW:
                k = e
            elif own < SEEN_MAX:
                k = e
                own += 1
            else:
                k = OVERFLOW
            if k in out:
                c0, tl0 = out[k]
                out[k] = (max(c0, cost), tl0 and tl)
            else:
                out[k] = (cost, tl)
        return out

    def result(self, t, tried, due, deficient, g):
        """Pha K (K1..K6). deficient = {phần tử: (cost, too_large)} của khung; None: khung không kết quả (E2) ⇒ tập cũ."""
        if deficient is None:
            self.hit['E2'] += 1
            deficient = {e: (c, tl) for e, (n, d, c, tl) in self.el.items()}
        groups = self.keys_of(deficient)
        f = self.floor()
        self.hit['K1'] += sum(1 for e in self.el if e not in groups)
        keep = {}
        for k, (cost, tl) in groups.items():
            if k not in self.el:
                if tl:
                    self.hit['K2T'] += 1
                    keep[k] = [0, None, cost, True]
                else:
                    self.hit['K2'] += 1
                    keep[k] = [0, t + T(1) if f is None else max(t + T(1), f), cost, False]
                continue
            n, d, _, was_tl = self.el[k]
            if k in due:
                self.hit['K3'] += 1
                n += 1
                d = t + T(n + 1) if n < N_MAX else None
            elif k in tried and d is not None:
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
        self.el = keep
        if not self.el:
            self.gs = g

    def device_lost(self):
        self.hit['E3'] += 1
        self.el = {}


def check(m, t, g, frame):
    """frame: None (sự kiện không phải khung: E1, E3), 'visible' hoặc 'hidden'."""
    assert len(m.el) <= SEEN_MAX + 1
    for e, (n, d, c, tl) in m.el.items():
        assert 0 <= n <= N_MAX
        # I-R1: d = None đúng khi hết lượt hoặc TooLarge (I-R8).
        assert (d is None) == (n == N_MAX or tl), (e, n, d, tl)
    if frame is not None:
        # I-R4 sau mọi khung, hiện hay ẩn (hạn đánh thức khi ẩn chỉ gồm vế P2, E4).
        w = m.wake(g, visible=frame == 'visible')
        assert w is None or w > t, ('đánh thức lặp', frame, w, t)


def run(seed, hit, events=60):
    rng = random.Random(seed)
    m = RE()
    t, g = 0, 0
    attempts = []
    per = {}
    frame = None
    ids, p = rng.choice([(4, 0.3), (8, 0.3), (80, 0.3), (80, 0.9)])
    too_large = {e for e in range(ids) if rng.random() < 0.1}
    for _ in range(events):
        r = rng.random()
        frame = None
        if r < 0.08:
            m.hit['E1'] += 1
            g += 1
            too_large = {e for e in range(ids) if rng.random() < 0.1}  # đổi cỡ/scale: tập TooLarge đổi
        elif r < 0.1:
            m.device_lost()
            per.clear()
        else:
            step = rng.choice([16, 17, 33, 1, 7, 30000])
            w = m.wake(g)
            if w is not None and rng.random() < 0.3:
                t = max(t + 1, w + rng.randint(-7, 7))
            else:
                t += step
            visible = rng.random() < 0.95
            frame = 'visible' if visible else 'hidden'
            kind, tried, due = m.plan(t, g, visible=visible)
            if kind:
                if attempts:
                    assert t - attempts[-1] >= T_MIN, ('livelock', t, attempts[-1])
                attempts.append(t)
                for e in due:
                    assert not m.el[e][3], 'TooLarge thử theo hạn'
                    per[e] = per.get(e, 0) + 1
                    assert per[e] <= N_MAX, 'quá N_MAX lần thử theo hạn trong một đợt'
            if rng.random() < 0.05:
                defi = None
            else:
                defi = {e: (rng.choice([50, 150]), e in too_large) for e in range(ids) if rng.random() < p}
            m.result(t, tried, due, defi, g)
            for e in [e for e in per if e not in m.el]:
                del per[e]
        check(m, t, g, frame)
    hit.update(m.hit)
    return len(attempts)


def static(deficient_at, until=120000, gen_at=None):
    """Nội dung tĩnh, khung chỉ ở hạn đánh thức (và ở gen_at nếu có, thế hệ tăng). deficient_at(t) trả tập thiếu.
    Trả [(t, số khoá thử theo hạn)] và số lần thử theo hạn mỗi khoá."""
    m = RE()
    m.result(0, set(), set(), deficient_at(0), 0)
    log, per = [], Counter()
    t, g = 0, 0
    while True:
        w = m.wake(g)
        if gen_at is not None and g == 0 and (w is None or w > gen_at):
            t, g = gen_at, 1
        elif w is None or w > until:
            break
        else:
            t = w
        kind, tried, due = m.plan(t, g)
        if kind:
            log.append((t, len(due)))
            per.update(due)
        m.result(t, tried, due, deficient_at(t), g)
    return log, per, m


hit = Counter()
total = sum(run(s, hit) for s in range(100000))
missing = [r for r in ROWS if hit[r] == 0]
assert not missing, ('dòng R-E không chạy', missing)
print('chuỗi 100000, lần thử', total)
print('phủ dòng R-E', ' '.join('%s %d' % (r, hit[r]) for r in ROWS))

# Ca tĩnh, lỗi kéo dài, một phần tử: đúng N_MAX lần thử ở 500; 1.500; 3.500; 7.500; 15.500; 23.500 (khớp I-L10 của
# R-L), rồi không khung nào tới 120 s.
one = [t for t, _ in static(lambda t: {0: (50, False)})[0]]
print('một phần tử', one)
assert one == [500, 1500, 3500, 7500, 15500, 23500]

# Nhóm OVERFLOW: 65 và 80 phần tử thiếu liên tục từ 0. 64 khoá riêng + OVERFLOW; mỗi khoá đúng N_MAX lần thử theo hạn,
# cùng lịch một phần tử.
for count in (65, 80):
    log, per, m = static(lambda t, c=count: {e: (50, False) for e in range(c)})
    times = [t for t, _ in log]
    assert times == one, (count, times)
    assert len(per) == SEEN_MAX + 1 and set(per.values()) == {N_MAX}, (count, per)
    assert OVERFLOW in m.el and m.el[OVERFLOW][0] == N_MAX and m.el[OVERFLOW][1] is None
    print('%d phần tử: khoá %d, lần thử %s, mỗi khoá %d lần thử theo hạn' % (count, len(per), times, N_MAX))

# TooLarge: không thử theo hạn; thế hệ tăng ở 10.000 (cost vừa headroom) ⇒ một lần thử (a); kết quả không còn TooLarge
# (thiếu vì ngân sách) ⇒ K6 đưa phần tử vào lại lịch theo hạn.
log, per, m = static(lambda t: {0: (50, t < 10000)}, gen_at=10000)
print('TooLarge', [t for t, _ in log], 'theo hạn', dict(per))
assert [t for t, _ in log] == [10000, 10500, 11500, 13500, 17500, 25500, 33500] and per[0] == N_MAX
log, per, m = static(lambda t: {0: (50, True)})
assert log == [] and m.el[0][1] is None

# Hai phần tử lệch pha: A thiếu từ 0, B từ 1.200. Lịch riêng: B không đặt lại n của A (I-R6).
m = RE()
log = []
for t in range(0, 30001, 100):
    kind, tried, due = m.plan(t, 0)
    if kind:
        log.append((t, sorted(due)))
    defi = {0: (50, False)}
    if t >= 1200:
        defi[1] = (50, False)
    m.result(t, tried, due, defi, 0)
print('hai phần tử', log)
