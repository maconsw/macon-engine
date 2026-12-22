# Mô hình tham chiếu của WP-IMG (changes/WP-IMG.md mục 6): bỏ hay vẽ, damage theo texture, xin khung, gộp lượt, lấy mẫu.
# `Machine` theo thiết kế, tăng dần. `Oracle` chỉ giữ nhật ký và tính lại từ đầu. Chạy: python3 -I -X utf8 model.py
import itertools
import math
import random
import struct
import sys
from fractions import Fraction as Q

FOREIGN = 99
A, B, V, VA, VB = (0, 0, 3, 3), (4, 0, 7, 3), (0, 4, 8, 8), (1, 5, 3, 7), (5, 5, 7, 7)
# Ảnh: (handle, hộp, vùng nguồn còn lại sau kẹp?, nhìn thấy?). Cảnh: gốc, segment (số hiệu Arc, ảnh), viewport (hộp, ảnh).
SCENES = {
    'A': {'root': ((0, A, True, True),), 'seg': (1, ((1, B, True, True), (0, B, True, False))),
          'vp': (V, ((0, VA, True, True), (1, VB, True, True)))},
    'B': {'root': (), 'seg': (2, ((0, B, True, True), (FOREIGN, A, True, True), (1, A, False, True))),
          'vp': (V, ((1, VA, True, True),))},
    'C': {'root': ((1, B, True, True),), 'seg': (1, ((1, B, True, True), (0, B, True, False))),
          'vp': (V, ((1, VB, True, True),))},
}


def images(scene):
    """(chỗ, hộp damage, ảnh) theo thứ tự vẽ; ảnh trong viewport làm hỏng cả viewport."""
    s = SCENES[scene]
    return ([('root', i[1], i) for i in s['root']] + [('seg', i[1], i) for i in s['seg'][1]]
            + [('vp', s['vp'][0], i) for i in s['vp'][1]])


class Machine:
    MUTANTS = ('no_settle', 'dirty_lost', 'viewport_own_box', 'reuse_forgets', 'failed_silent', 'destroy_silent',
               'ready_damages', 'dead_over_budget', 'dead_is_drop', 'empty_source_silent', 'draw_failed',
               'hidden_counted', 'shown_needs_profiler', 'shown_accumulates', 'redraw_counts_twice', 'budget_no_drop',
               'pending_skipped')

    def __init__(self, mutant=None):
        self.m, self.tex, self.store, self.rec, self.shown = mutant, {}, [], None, set()

    def create(self, ok, late=False):
        h = len(self.tex)
        self.tex[h] = {'ops': [(ok, not late)], 'bad': False, 'failed': False, 'alive': True}
        self.store.append(h)

    def update(self, h, ok, late=False):
        t = self.tex.get(h)
        if t and t['alive'] and not t['failed']:
            t['ops'].append((ok, not late))
            self.store.append(h)

    def destroy(self, h):
        t = self.tex.get(h)
        if t and t['alive']:
            t['alive'], t['ops'] = False, []
            if self.m != 'destroy_silent':
                self.store.append(h)

    def arrive(self):
        """Mọi kết quả tới muộn nay đã biết (chỉ có ở web; native biết ngay khi lời gọi trả về)."""
        for t in self.tex.values():
            t['ops'] = [(ok, True) for ok, _known in t['ops']]

    def settle(self):
        """Phân giải mọi kết quả đã biết; trả True nếu phải xin một khung."""
        ask = False
        for h, t in self.tex.items():
            if any(known for _ok, known in t['ops']):
                t['bad'] |= any(known and not ok for ok, known in t['ops'])
                t['ops'] = [x for x in t['ops'] if not x[1]]
                if t['ops']:
                    continue
                bad = t['bad']
                if bad:
                    t['failed'] = True
                    ask |= h in self.shown
                if (bad and self.m != 'failed_silent') or (not bad and self.m == 'ready_damages'):
                    self.store.append(h)
        return ask

    def verdict(self, img, tight):
        """Thứ tự kiểm: nhìn thấy, tay cầm, vùng nguồn, ngân sách."""
        h, _box, source, visible = img
        if not visible:
            return 'dead' if self.m == 'hidden_counted' else 'hidden'
        t = self.tex.get(h)
        if t is None or not t['alive'] or (t['failed'] and self.m != 'draw_failed'):
            return 'dead'
        if t['ops'] and self.m == 'pending_skipped':
            return 'dead'
        if not source:
            return 'hidden' if self.m == 'empty_source_silent' else 'empty'
        return 'budget' if tight else 'drawn'

    def draw(self, scene, mode):
        if self.m != 'no_settle':
            self.settle()
        changed, self.store = self.store, []
        if self.rec:
            self.rec['dirty'] |= {h for h in changed if h in self.rec['at']}
        if mode == 'early':
            if self.m == 'dirty_lost' and self.rec:
                self.rec['dirty'] = set()
            return None
        out = self.build(scene, mode)
        if mode == 'atlas':
            again = self.build(scene, 'normal')
            again['damage'] = 'full'
            if self.m == 'redraw_counts_twice':
                again['skipped'] += out['skipped']
            out = again
        return out

    def build(self, scene, mode):
        prev, s = self.rec, SCENES[scene]
        reused = prev is not None and SCENES[prev['scene']]['seg'][0] == s['seg'][0] and not prev['dropped']
        at, drawn, skipped, over, names = {}, [], 0, 0, set()
        for place, box, img in images(scene):
            v = self.verdict(img, mode == 'tight')
            skipped += v in ('dead', 'empty', 'budget')
            over += v == 'budget' or (v == 'dead' and self.m == 'dead_over_budget')
            if v == 'drawn':
                drawn.append(img[:2])
                names.add(img[0])
                if not (self.m == 'reuse_forgets' and place == 'seg' and reused):
                    at.setdefault(img[0], []).append(img[1] if self.m == 'viewport_own_box' else box)
        dropped = (over > 0 and self.m != 'budget_no_drop') or (skipped > 0 and self.m == 'dead_is_drop')
        if prev is None or dropped or prev['dropped']:
            damage = 'full'
        else:
            old, damage = SCENES[prev['scene']], set()
            for h in prev['dirty']:
                damage |= set(prev['at'][h])
            if old['root'] != s['root']:
                damage |= {i[1] for i in old['root'] + s['root']}
            if old['seg'][0] != s['seg'][0]:
                damage |= {i[1] for i in old['seg'][1] + s['seg'][1]}
            if old['vp'] != s['vp']:
                damage |= {old['vp'][0], s['vp'][0]}
        if mode == 'off':
            self.rec = None
            damage = 'none recorded'
        else:
            self.rec = {'at': at, 'dirty': set(), 'scene': scene, 'dropped': dropped}
        if not (mode == 'off' and self.m == 'shown_needs_profiler'):
            self.shown = names | (self.shown if self.m == 'shown_accumulates' else set())
        return {'damage': damage, 'drawn': drawn, 'skipped': skipped, 'over': over}


class Oracle:
    """Nhật ký (thời điểm, việc). Mọi câu trả lời tính lại từ nhật ký."""

    def __init__(self):
        self.log = []

    def facts(self, h, now):
        """(tay cầm vẽ được, số lần nội dung đổi, thời điểm các lần đổi) của h ngay trước lúc `now`."""
        born, dead, failed, bad, waiting, changes, n = None, None, None, False, [], [], 0
        for i, e in enumerate(self.log[:now]):
            if e[0] == 'create':
                if n == h:
                    born = i
                    waiting.append((e[1], len(e) < 3))
                    changes.append(i)
                n += 1
            elif born is None or dead is not None:
                continue
            elif e[0] == 'update' and e[1] == h and failed is None:
                waiting.append((e[2], len(e) < 4))
                changes.append(i)
            elif e[0] == 'destroy' and e[1] == h:
                dead = i
                changes.append(i)
            elif e[0] == 'arrive':
                waiting = [(ok, True) for ok, _known in waiting]
            elif e[0] in ('settle', 'draw'):
                bad |= (False, True) in waiting
                waiting = [x for x in waiting if not x[1]]
                if bad and not waiting and failed is None:
                    failed = i
                    changes.append(i)
        return born is not None and dead is None and failed is None, changes

    def frame(self, scene, mode, now):
        drawn, skipped, over = [], 0, 0
        for _place, _box, (h, box, source, visible) in images(scene):
            if not visible:
                continue
            ok = self.facts(h, now)[0] and source
            if ok and mode != 'tight':
                drawn.append((h, box))
            else:
                skipped += 1
                over += ok
        return drawn, skipped, over

    def last(self, now, recorded):
        """Lần vẽ thành công gần nhất trước `now`; `recorded`: None nếu lần đó không ghi damage."""
        for i in range(now - 1, -1, -1):
            e = self.log[i]
            if e[0] == 'draw' and e[2] != 'early':
                return None if recorded and e[2] == 'off' else i
        return None

    def cells(self, scene, mode, now):
        grid = {}
        for h, (x0, y0, x1, y1) in self.frame(scene, mode, now)[0]:
            for c in itertools.product(range(x0, x1), range(y0, y1)):
                grid[c] = (h, len(self.facts(h, now)[1]))
        return grid


def same(got, want, what):
    if got != want:
        raise AssertionError('%s: %r khác %r' % (what, got, want))


def step(m, o, e):
    now = len(o.log)
    o.log.append(e)
    if e[0] == 'create':
        return m.create(*e[1:])
    if e[0] == 'update':
        return m.update(*e[1:])
    if e[0] == 'destroy':
        return m.destroy(e[1])
    if e[0] == 'arrive':
        return m.arrive()
    before = o.last(now, False)
    if e[0] == 'settle':
        shown = {h for h, _b in o.frame(o.log[before][1], o.log[before][2], before + 1)[0]} if before is not None else ()
        want = any(o.facts(h, now)[0] and not o.facts(h, now + 1)[0] for h in shown)
        return same(m.settle(), want, 'xin khung')
    _d, scene, mode = e
    got = m.draw(scene, mode)
    if mode == 'early':
        return None
    drawn, skipped, over = o.frame(scene, mode, now + 1)
    same((got['drawn'], got['skipped'], got['over']), (drawn, skipped, over), 'vẽ, bỏ, vượt ngân sách')
    base = o.last(now, True)
    if mode == 'off':
        return None
    full = base is None or mode in ('atlas', 'tight') and (mode == 'atlas' or over > 0)
    if base is not None:
        full = full or o.frame(o.log[base][1], o.log[base][2], base + 1)[2] > 0
    same(got['damage'] == 'full', full, 'toàn khung')
    if full:
        return None
    old = o.log[base]
    was, now_px = o.cells(old[1], old[2], base + 1), o.cells(scene, mode, now + 1)
    for c in set(was) | set(now_px):
        if was.get(c) != now_px.get(c) and not any(
                x0 <= c[0] < x1 and y0 <= c[1] < y1 for x0, y0, x1, y1 in got['damage']):
            raise AssertionError('pixel %r đổi ngoài damage %r' % (c, got['damage']))
    if old[1] == scene:
        want = set()
        for place, box, (h, own, _s, _v) in images(scene):
            if (h, own) in o.frame(old[1], old[2], base + 1)[0] and _v and _s:
                want |= {box} if any(base < i <= now for i in o.facts(h, now + 1)[1]) else set()
        same(got['damage'], want, 'damage của danh sách không đổi')
    return None


OPS = [('create', False), ('update', 0, True, 'late'), ('update', 0, False, 'late'), ('arrive',),
       ('update', 0, True), ('update', 0, False), ('update', 1, False), ('destroy', 0), ('settle',),
       ('draw', 'A', 'normal'), ('draw', 'B', 'normal'), ('draw', 'C', 'normal'), ('draw', 'A', 'early'),
       ('draw', 'A', 'off'), ('draw', 'A', 'atlas'), ('draw', 'A', 'tight')]
START = [('create', True), ('create', True), ('draw', 'A', 'normal')]


def run(seq, mutant=None):
    m, o = Machine(mutant), Oracle()
    for e in seq:
        step(m, o, e)


def sequences(length, count, size, seed):
    for tail in itertools.product(OPS, repeat=length):
        yield START + list(tail)
    rng = random.Random(seed)
    for _ in range(count):                              # chuỗi dài: texture thường chết sớm, nên cần cả chuỗi vừa
        yield START + [rng.choice(OPS) for _ in range(size)]
    for _ in range(count * 20):
        yield START + [rng.choice(OPS) for _ in range(8)]


# ---- Gộp lượt: khoá (loại, texture, lấy mẫu, scissor), chỉ gộp với lượt cuối.
KEYS = [('image', t, s, c) for t in (0, 1) for s in 'LN' for c in (0, 1)] + [('rect', None, None, 0), ('viewport', None, None, 0)]
BATCH_MUTANTS = ('ignore_texture', 'ignore_sampling', 'ignore_scissor', 'merge_across', 'merge_viewports', 'no_merge')


def batches(keys, mutant=None):
    out, totals = [], {}
    for k in keys:
        first = totals.get(k[0], 0)
        totals[k[0]] = first + 1
        drop = {'ignore_texture': 1, 'ignore_sampling': 2, 'ignore_scissor': 3}.get(mutant)

        def key(x):
            return tuple(v for i, v in enumerate(x) if i != drop)
        pool = out if mutant == 'merge_across' else out[-1:]
        hit = next((b for b in reversed(pool) if key(b[0]) == key(k)), None)
        if hit and mutant != 'no_merge' and (k[0] != 'viewport' or mutant == 'merge_viewports'):
            hit[2] += 1
        else:
            out.append([k, first, 1])
    return out


def check_batches(keys, mutant=None):
    got = batches(keys, mutant)
    seen, order = {}, []
    for k in keys:                                      # instance thứ mấy của loại nó, theo thứ tự danh sách
        order.append((k, seen.get(k[0], 0)))
        seen[k[0]] = seen.get(k[0], 0) + 1
    same([(k, i) for k, first, n in got for i in range(first, first + n)], order, 'thứ tự vẽ')
    runs = sum(1 if k[0] != 'viewport' else len(list(g)) for k, g in itertools.groupby(keys))
    same(len(got), runs, 'số lượt')


# ---- Lấy mẫu: phép tính f32 của shader so với phân số đúng.
BIAS = 1 / 256


def f32(x):
    return struct.unpack('f', struct.pack('f', x))[0]


def texel(sx, sw, x0, w, cx0, p, bias=BIAS):
    """(toạ độ texel f32, toạ độ đúng) ở pixel p; quad đã cắt bắt đầu ở cx0, `t0` tính bằng f64 trên CPU."""
    t0, unit = f32(sx + (cx0 - x0) * sw / w), f32(sw / w)
    t = f32(t0 + f32(f32(p + 0.5 - cx0) * unit))
    return t, sx + Q(2 * (p - x0) + 1, 2) * Q(sw, w)


def nearest(sx, sw, t, bias=BIAS):
    return min(max(math.floor(f32(t + bias)), sx), sx + sw - 1)


def sampling():
    rng, ties, near, worst = random.Random(7), 0, 0, 0.0
    cases = [(sx, sw, x0, w) for sx in (0, 5, 4096, 8000) for sw in (1, 2, 7, 13, 64, 191) for x0 in (0, 13, -40)
             for w in (1, 3, 7, 13, 39, 64, 96, 191, 286, 1000)]
    cases += [(sx, sw, x0, w) for sx in (0, 5, 4096) for sw in (2, 4, 6, 8, 10) for x0 in (0, 13, -40)
              for w in (37, 41, 47, 55, 61, 83)]
    cases += [(s, rng.randint(1, 8192 - s), rng.randint(-9999, 999), rng.randint(1, 20000))
              for s in (rng.randint(0, 8000) for _ in range(1500))]
    no_bias = 0
    for sx, sw, x0, w in cases:
        lo, hi = max(x0, 0), min(x0 + w, 1920)
        for cx0 in {lo, min(lo + 17, hi - 1)} if hi > lo else ():
            for p in {cx0, hi - 1, (cx0 + hi) // 2} | {rng.randrange(cx0, hi) for _ in range(12)}:
                t, exact = texel(sx, sw, x0, w, cx0, p)
                worst = max(worst, abs(float(Q(t) - exact)))
                got, want = nearest(sx, sw, t), min(max(math.floor(exact), sx), sx + sw - 1)
                if exact.denominator == 1:
                    ties += 1
                    no_bias += nearest(sx, sw, t, 0.0) != want
                    same(got, want, 'hoà ở %r' % ((sx, sw, x0, w, p),))
                elif got != want:
                    assert got == want + 1 and exact - math.floor(exact) >= 1 - Q(1, 128), (sx, sw, x0, w, p)
                    near += 1
    leak = 0.0
    for size in list(range(2, 600)) + [rng.randint(600, 8192) for _ in range(4000)] + [8191, 8192]:
        edge = rng.randint(1, size - 1)                 # mép phải của sprite [0, edge): kẹp ở edge - 0,5
        u = f32(f32(edge - 0.5) / size)
        leak = max(leak, abs(float(Q(u) * size - (Q(edge) - Q(1, 2)))))
    code = 255 * (12.92 * leak if leak <= 0.0031308 else 1.055 * leak ** (1 / 2.4) - 0.055)
    assert worst < BIAS / 2, worst
    assert no_bias, 'độ dời không cần thiết: không ca hoà nào lệch khi bỏ nó'
    one = all(texel(sx, 64, x0, 64, max(x0, 0), p)[0] == sx + p - x0 + 0.5
              for sx in (0, 5, 8000) for x0 in (-9, 0, 700) for p in range(max(x0, 0), x0 + 64))
    assert one, 'ảnh 1:1 không rơi đúng tâm texel'
    return worst, ties, no_bias, near, leak, code


def caught(run_all):
    try:
        run_all()
    except AssertionError:
        return True
    return False


def cell(state, how):
    """Một ô của bảng kiểm kê: trạng thái x cách vẽ, do Machine tính và Oracle đối chiếu."""
    seq = {'P': [('update', 0, True, 'late')], 'PU': [('settle',), ('update', 0, True, 'late')], 'R': [('settle',)], 'PE': [('update', 0, False)],
           'F': [('update', 0, False), ('settle',)], 'D': [('destroy', 0)], 'X': []}[state]
    m, o = Machine(), Oracle()
    for e in [('create', True)] + seq:
        step(m, o, e)
    m.settle()
    img = (FOREIGN if state == 'X' else 0, A, how != 'source', how != 'hidden')
    v = m.verdict(img, how == 'tight')
    return {'drawn': 'vẽ', 'hidden': 'không vẽ, không đếm', 'dead': 'bỏ, đếm', 'empty': 'bỏ, đếm',
            'budget': 'bỏ, đếm, `over_budget`'}[v]


def change(event, place):
    """Damage của khung sau khi danh sách không đổi và chỉ có `event` xảy ra với texture ở `place`."""
    h = 1 if place == 'seg' else 0
    seq = {'none': [], 'ready': [('update', h, True, 'late'), ('draw', 'A', 'normal'), ('arrive',), ('settle',)], 'update': [('update', h, True)], 'failed': [('update', h, False, 'late'), ('draw', 'A', 'normal'), ('arrive',), ('settle',)],
           'destroy': [('destroy', h)], 'early': [('update', h, True), ('draw', 'A', 'early')]}[event]
    m, o = Machine(), Oracle()
    for e in START + seq:
        step(m, o, e)
    o.log.append(('draw', 'A', 'normal'))
    got = m.draw('A', 'normal')['damage']
    return 'hộp của khối' if place == 'vp' and V in got else 'hộp ảnh' if {'root': A, 'seg': B, 'vp': V}[place] in got else 'rỗng'


def check():
    lines, n = [], 0
    for seq in sequences(3, 300, 40, 1):
        run(seq)
        n += 1
    lines.append('khung và damage: %d chuỗi (mọi chuỗi 3 việc, 300 chuỗi ngẫu nhiên 40 việc, 6000 chuỗi 8 việc), 0 lệch' % n)
    dead = [x for x in Machine.MUTANTS if not caught(lambda: [run(s, x) for s in sequences(3, 300, 40, 1)])]
    lines.append('đột biến khung và damage: %d/%d bị bắt' % (len(Machine.MUTANTS) - len(dead), len(Machine.MUTANTS)))
    keys = [k for r in range(5) for k in itertools.product(KEYS, repeat=r)]
    for k in keys:
        check_batches(k)
    lines.append('gộp lượt: %d dãy tới 4 lệnh, 0 lệch' % len(keys))
    alive = [x for x in BATCH_MUTANTS if not caught(lambda: [check_batches(k, x) for k in keys])]
    lines.append('đột biến gộp lượt: %d/%d bị bắt' % (len(BATCH_MUTANTS) - len(alive), len(BATCH_MUTANTS)))
    worst, ties, no_bias, near, leak, code = sampling()
    lines.append('toạ độ texel: sai số f32 lớn nhất %.6f texel, dưới nửa độ dời %.6f' % (worst, BIAS / 2))
    lines.append('Nearest: %d ca hoà đều chọn texel bên phải; bỏ độ dời thì %d ca chọn sai' % (ties, no_bias))
    lines.append('Linear: rò tối đa %.6f trọng số ở texture tới 8192, tức %.2f/255 trên nền đen' % (leak, code))
    if dead or alive:
        raise SystemExit('đột biến sống: %s' % (dead + alive))
    return lines


if __name__ == '__main__':
    print('\n'.join(check()))
    sys.exit(0)
