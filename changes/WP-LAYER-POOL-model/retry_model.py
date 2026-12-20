# Mô hình lịch thử lại QĐ-15 đầy đủ theo TỪNG phần tử (bảng R-E của WP-LAYER-POOL, #178). Cục bộ, không ghi tệp.
# Chạy: python -I -X utf8 changes/WP-LAYER-POOL-model/retry_model.py (khoảng 4 phút; kết quả ghi ở WP-LAYER-POOL.md A.2).
# Thời gian ms nguyên, đồng hồ ảo. So với R-L (WP-LAYER 3.12, một lịch cho cả tập) ở ca một phần tử.
import random

T_MIN = 500
N_MAX = 6
SEEN_MAX = 64
OVERFLOW = 1 << 32  # nhóm chung cho phần tử vượt SEEN_MAX


def T(k):
    return min(500 * 2 ** (k - 1), 8000)


class RE:
    """Trạng thái: el[e] = [n, d, cost] mỗi phần tử; last (lần thử gần nhất); gs (thế hệ ngân sách đã xét)."""

    def __init__(self):
        self.el, self.last, self.gs = {}, None, 0

    def wake(self, g, headroom):
        """Hạn đánh thức: hạn của phần tử, kẹp dưới bởi last + T_MIN (thiếu kẹp ⇒ đánh thức lặp ở hạn đã qua)."""
        floor = None if self.last is None else self.last + T_MIN
        ds = [d if floor is None else max(d, floor) for n, d, c in self.el.values() if d is not None]
        if self.gen_ready(g, headroom) and floor is not None:
            ds.append(floor)
        return min(ds) if ds else None

    def gen_ready(self, g, headroom):
        return g != self.gs and any(c <= headroom for n, d, c in self.el.values())

    def plan(self, t, g, headroom, visible=True):
        """Pha P: trả (loại, tập thử, tập thử theo hạn). loại ∈ {'timed', 'gen', None}."""
        spaced = self.last is None or t >= self.last + T_MIN
        timed = {e for e, (n, d, c) in self.el.items() if visible and d is not None and t >= d}
        ready = self.gen_ready(g, headroom)
        fit = {e for e, (n, d, c) in self.el.items() if c <= headroom} if ready else set()
        if (timed or ready) and spaced:
            self.last, self.gs = t, g
            return ('timed' if timed else 'gen'), timed | fit, timed
        if not ready:
            self.gs = g  # thế hệ đã xét: không phần tử nào vừa headroom
        return None, set(), set()

    def result(self, t, kind, tried, timed, deficient, g):
        """Pha K: deficient = {e: cost} của khung (None: khung không kết quả ⇒ dùng tập cũ, E3)."""
        if deficient is None:
            deficient = {e: c for e, (n, d, c) in self.el.items()}
        keep = {}
        floor = None if self.last is None else self.last + T_MIN
        for e, cost in sorted(deficient.items()):
            if e not in self.el:
                tracked = sum(1 for x in keep if x != OVERFLOW) + sum(
                    1 for x in self.el if x != OVERFLOW and x not in keep and x in deficient)
                if tracked >= SEEN_MAX:
                    e = OVERFLOW
                    if e in self.el or e in keep:
                        keep.setdefault(e, list(self.el.get(e, [0, None, cost])))
                        continue
                d = t + T(1) if floor is None else max(t + T(1), floor)
                keep[e] = [0, d, cost]
                continue
            n, d, _ = self.el[e]
            if e in timed:
                n += 1
                d = t + T(n + 1) if n < N_MAX else None
            elif e in tried and d is not None:
                d = max(d, t + T_MIN)
            keep[e] = [n, d, cost]
        self.el = keep
        if not self.el:
            self.gs = g

    def device_lost(self):
        self.el = {}


def check(m, t, g, after_visible_frame):
    assert len(m.el) <= SEEN_MAX + 1
    for e, (n, d, c) in m.el.items():
        assert 0 <= n <= N_MAX
        assert d is None or n < N_MAX
    w = m.wake(g, 100)
    # Cửa sổ ẩn không thử theo hạn (QĐ-15): hạn đã qua chờ khung hiện.
    assert not after_visible_frame or w is None or w > t, ('đánh thức lặp', w, t)


def run(seed, events=60):
    rng = random.Random(seed)
    m = RE()
    t, g = 0, 0
    visible = True
    attempts = []
    per = {}
    ids = rng.choice([4, 8, 80])
    for _ in range(events):
        r = rng.random()
        if r < 0.08:
            g += 1
        elif r < 0.1:
            m.device_lost()
            per.clear()
        else:
            step = rng.choice([16, 17, 33, 1, 7, 30000])
            w = m.wake(g, headroom=100)
            if w is not None and rng.random() < 0.3:
                t = max(t + 1, w + rng.randint(-7, 7))
            else:
                t += step
            visible = rng.random() < 0.95
            kind, tried, timed = m.plan(t, g, headroom=100, visible=visible)
            if kind:
                if attempts:
                    assert t - attempts[-1] >= T_MIN, ('livelock', t, attempts[-1])
                attempts.append(t)
                for e in timed:
                    per[e] = per.get(e, 0) + 1
                    assert per[e] <= N_MAX, 'quá N_MAX lần thử theo hạn trong một đợt'
            if rng.random() < 0.05:
                defi = None
            else:
                defi = {e: rng.choice([50, 150]) for e in range(ids) if rng.random() < 0.3}
            m.result(t, kind, tried, timed, defi, g)
            for e in [e for e in per if e not in m.el]:
                del per[e]
        check(m, t, g, r >= 0.1 and visible)
    return len(attempts)


total = sum(run(s) for s in range(100000))
print('chuỗi 100000, lần thử', total)

# Ca tĩnh, lỗi kéo dài, một phần tử, khung chỉ ở hạn đánh thức: đúng N_MAX lần thử ở 500; 1.500; 3.500; 7.500;
# 15.500; 23.500 (khớp I-L10 của R-L), rồi không khung nào tới 120 s.
m = RE()
m.result(0, None, set(), set(), {0: 50}, 0)
seen = []
t = 0
while True:
    w = m.wake(0, 100)
    if w is None or w > 120000:
        break
    t = w
    kind, tried, timed = m.plan(t, 0, 100)
    if kind:
        seen.append(t)
    m.result(t, kind, tried, timed, {0: 50}, 0)
print('một phần tử', seen)
assert seen == [500, 1500, 3500, 7500, 15500, 23500]

# Hai phần tử lệch pha: A thiếu từ 0, B từ 1.200. Lịch riêng: B không đặt lại n của A.
m = RE()
log = []
for t in range(0, 30001, 100):
    kind, tried, timed = m.plan(t, 0, 100)
    if kind:
        log.append((t, sorted(timed)))
    defi = {0: 50}
    if t >= 1200:
        defi[1] = 50
    m.result(t, kind, tried, timed, defi, 0)
print('hai phần tử', log)
