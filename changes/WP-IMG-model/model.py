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
               'pending_skipped', 'create_failure_lost', 'late_create_known', 'extra_viewport_box')

    def __init__(self, mutant=None):
        self.m, self.tex, self.store, self.rec, self.shown = mutant, {}, [], None, set()

    def create(self, ok, late=False):
        h = len(self.tex)
        known = not late or self.m == 'late_create_known'
        self.tex[h] = {'ops': [(ok or self.m == 'create_failure_lost', known)], 'bad': False, 'failed': False, 'alive': True}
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
                damage |= set(prev['at'][h]) | ({old['vp'][0]} if self.m == 'extra_viewport_box' else set())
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

    def history(self, h, now):
        """Đời của h ngay trước lúc `now`: (tạo, huỷ, hỏng, có kết quả hỏng đã phân giải, việc còn chờ, các lần đổi).

        Ba mục đầu và "các lần đổi" là thời điểm trong nhật ký; việc còn chờ là (thành công, đã biết, thời điểm)."""
        born, dead, failed, bad, waiting, changes, n = None, None, None, False, [], [], 0
        for i, e in enumerate(self.log[:now]):
            if e[0] == 'create':
                if n == h:
                    born = i
                    waiting.append((e[1], len(e) < 3, i))
                    changes.append(i)
                n += 1
            elif born is None or dead is not None:
                continue
            elif e[0] == 'update' and e[1] == h and failed is None:
                waiting.append((e[2], len(e) < 4, i))
                changes.append(i)
            elif e[0] == 'destroy' and e[1] == h:
                dead = i
                changes.append(i)
            elif e[0] == 'arrive':
                waiting = [(ok, True, at) for ok, _known, at in waiting]
            elif e[0] in ('settle', 'draw'):
                bad |= any(known and not ok for ok, known, _at in waiting)
                waiting = [x for x in waiting if not x[1]]
                if bad and not waiting and failed is None:
                    failed = i
                    changes.append(i)
        return born, dead, failed, bad, waiting, changes

    def facts(self, h, now):
        """(h vẽ được không, thời điểm các lần nội dung đổi) ngay trước lúc `now`."""
        born, dead, failed, _bad, _waiting, changes = self.history(h, now)
        return born is not None and dead is None and failed is None, changes

    def status(self, h, now):
        """Hàng của bảng 2.1 mà h thuộc về ngay trước lúc `now`."""
        born, dead, failed, bad, waiting, _changes = self.history(h, now)
        if born is None:
            return 'X'
        if dead is not None:
            return 'D'
        if failed is not None:
            return 'F'
        if bad or any(known and not ok for ok, known, _at in waiting):
            return 'PE'
        if any(at == born for _ok, _known, at in waiting):
            return 'P'
        return 'PU' if waiting else 'R'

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


def need(ok, what):
    """Cổng của mọi phép kiểm. Không dùng câu lệnh `assert`: `python -O` bỏ nó."""
    if not ok:
        raise AssertionError(what)


def same(got, want, what):
    if got != want:
        raise AssertionError('%s: %r khác %r' % (what, got, want))


def step(m, o, e):
    """Đưa một việc vào cả hai bên rồi so. Trả kết quả của `Machine` nếu là lần vẽ thành công, đã so xong."""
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
        return got
    full = base is None or mode in ('atlas', 'tight') and (mode == 'atlas' or over > 0)
    if base is not None:
        full = full or o.frame(o.log[base][1], o.log[base][2], base + 1)[2] > 0
    same(got['damage'] == 'full', full, 'toàn khung')
    if full:
        return got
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
    return got


# `create` ở đây tạo texture không cảnh nào vẽ: hỏng cũng không được sinh damage hay khung. Texture được vẽ là 0 và 1, do
# STARTS tạo: có đủ thành công, hỏng ngay, hỏng tới muộn và thành công tới muộn.
OPS = [('create', False), ('update', 0, True, 'late'), ('update', 0, False, 'late'), ('arrive',),
       ('update', 0, True), ('update', 0, False), ('update', 1, False), ('destroy', 0), ('settle',),
       ('draw', 'A', 'normal'), ('draw', 'B', 'normal'), ('draw', 'C', 'normal'), ('draw', 'A', 'early'),
       ('draw', 'A', 'off'), ('draw', 'A', 'atlas'), ('draw', 'A', 'tight')]
STARTS = [[first, second, ('draw', 'A', 'normal')] for first, second in (
    (('create', True), ('create', True)), (('create', False), ('create', True)),
    (('create', False, 'late'), ('create', True)), (('create', True, 'late'), ('create', False, 'late')))]


def run(seq, mutant=None):
    m, o = Machine(mutant), Oracle()
    for e in seq:
        step(m, o, e)


def sequences(length, count, size, seed):
    for start in STARTS:
        for tail in itertools.product(OPS, repeat=length):
            yield start + list(tail)
    rng = random.Random(seed)
    for n, times in ((size, count), (8, count * 20)):    # chuỗi dài: texture thường chết sớm, nên cần cả chuỗi vừa
        for i in range(times):
            yield STARTS[i % len(STARTS)] + [rng.choice(OPS) for _ in range(n)]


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


SAMPLING_MUTANTS = ('no_bias', 'cut_keeps_start', 'cut_rounds_start', 'cut_shifts_step')
BAND = Q(1, 1024)                                       # quanh ngưỡng của `floor`: chỉ trong dải này cắt quad mới được đổi texel


def texel(sx, sw, x0, w, cx0, p, mutant=None):
    """(toạ độ texel f32, toạ độ đúng) ở pixel p; quad đã cắt bắt đầu ở cx0, `t0` tính bằng f64 trên CPU."""
    t0, unit = f32(sx + (cx0 - x0) * sw / w), f32(sw / w)
    if mutant == 'cut_keeps_start':
        t0 = f32(sx)
    if mutant == 'cut_rounds_start':
        t0 = f32(math.ceil(t0 * 800) / 800)
    if mutant == 'cut_shifts_step':
        unit = f32(sw / (w + (cx0 != max(x0, 0))))
    t = f32(t0 + f32(f32(p + 0.5 - cx0) * unit))
    return t, sx + Q(2 * (p - x0) + 1, 2) * Q(sw, w)


def nearest(sx, sw, t, bias=BIAS):
    return min(max(math.floor(f32(t + bias)), sx), sx + sw - 1)


def sampling_cases():
    """(sx, sw, x0, w, các pixel phải thử)."""
    rng = random.Random(7)
    plain = [(sx, sw, x0, w) for sx in (0, 5, 4096, 8000) for sw in (1, 2, 7, 13, 64, 191) for x0 in (0, 13, -40)
             for w in (1, 3, 7, 13, 39, 64, 96, 191, 286, 1000)]
    plain += [(sx, sw, x0, w) for sx in (0, 5, 4096) for sw in (2, 4, 6, 8, 10) for x0 in (0, 13, -40)
              for w in (37, 41, 47, 55, 61, 83)]
    plain += [(s, rng.randint(1, 8192 - s), rng.randint(-9999, 999), rng.randint(1, 20000))
              for s in (rng.randint(0, 8000) for _ in range(1500))]
    for sx, sw, x0, w in plain:
        yield sx, sw, x0, w, ()
    for i in range(6000):                               # tâm pixel sát ngưỡng của `floor`; đích tới 10^8 pixel
        sx = rng.randint(0, 8000)
        sw, w = rng.randint(1, 8192 - sx), rng.randint(10 ** 3, 10 ** rng.randint(4, 8))
        j = min(max(round((rng.randint(1, sw) - BIAS) * w / sw - 0.5), 0), w - 1)
        p = rng.randint(0, 1919)
        yield sx, sw, p - j, w, (p,)


def sampling(mutant=None):
    rng, ties, near, worst = random.Random(8), 0, 0, 0.0
    no_bias, cuts, flips, shift = 0, 0, 0, 0.0
    bias = 0.0 if mutant == 'no_bias' else BIAS
    for sx, sw, x0, w, extra in sampling_cases():
        lo, hi = max(x0, 0), min(x0 + w, 1920)
        if hi <= lo:
            continue
        for p in sorted({lo, hi - 1, (lo + hi) // 2, *extra} | {rng.randrange(lo, hi) for _ in range(12)}):
            whole = None                                # quad chỉ cắt theo đích; các lần sau cắt thêm theo clip
            for cx0 in [lo] + sorted({min(lo + 17, p), rng.randint(lo, p), p} - {lo}):
                t, exact = texel(sx, sw, x0, w, cx0, p, mutant)
                worst = max(worst, abs(float(Q(t) - exact)))
                got, want = nearest(sx, sw, t, bias), min(max(math.floor(exact), sx), sx + sw - 1)
                if exact.denominator == 1:
                    ties += 1
                    no_bias += nearest(sx, sw, t, 0.0) != want
                    same(got, want, 'hoà ở %r' % ((sx, sw, x0, w, cx0, p),))
                elif got != want:
                    need(got == want + 1 and exact - math.floor(exact) >= 1 - Q(1, 128),
                         'sai texel ở %r' % ((sx, sw, x0, w, cx0, p),))
                    near += 1
                if whole is None:
                    whole = t, got
                    continue
                cuts += 1
                shift = max(shift, abs(t - whole[0]))
                if got != whole[1]:
                    edge = exact + Q(1, 256)
                    need(abs(got - whole[1]) == 1 and abs(edge - round(edge)) <= BAND,
                         'cắt quad đổi texel ngoài dải ở %r' % ((sx, sw, x0, w, cx0, p),))
                    flips += 1
    leak = 0.0
    for size in list(range(2, 600)) + [rng.randint(600, 8192) for _ in range(4000)] + [8191, 8192]:
        edge = rng.randint(1, size - 1)                 # mép phải của sprite [0, edge): kẹp ở edge - 0,5
        u = f32(f32(edge - 0.5) / size)
        leak = max(leak, abs(float(Q(u) * size - (Q(edge) - Q(1, 2)))))
    code = 255 * (12.92 * leak if leak <= 0.0031308 else 1.055 * leak ** (1 / 2.4) - 0.055)
    need(worst < BIAS / 2, 'sai số %r texel quá nửa độ dời' % worst)
    need(shift < BIAS / 2, 'cắt quad dời toạ độ %r texel, quá nửa độ dời' % shift)
    need(no_bias, 'độ dời không cần thiết: không ca hoà nào lệch khi bỏ nó')
    need(flips, 'không ca nào chạm dải sai số: phép so trước và sau khi cắt không thử được biên')
    need(all(texel(sx, 64, x0, 64, cx0, p, mutant)[0] == sx + p - x0 + 0.5
             for sx in (0, 5, 8000) for x0 in (-9, 0, 700) for p in range(max(x0, 0), x0 + 64)
             for cx0 in {max(x0, 0), p}), 'ảnh 1:1 không rơi đúng tâm texel')
    return {'worst': worst, 'ties': ties, 'no_bias': no_bias, 'near': near, 'leak': leak, 'code': code,
            'cuts': cuts, 'flips': flips, 'shift': shift}


def caught(run_all):
    try:
        run_all()
    except AssertionError:
        return True
    return False


# ---- Hai bảng của mục 2. Mỗi ô là một lần vẽ đi qua `step`, nên `Oracle` đã so xong trước khi ô có nhãn.
PLACES = {'root': (A, A), 'seg': (B, B), 'vp': (V, VA)}  # chỗ đặt: (hộp damage, hộp ảnh)
MADE = [('create', True), ('settle',)]
# Mỗi trạng thái: các cách đi tới nó, và trạng thái sau khi lần vẽ đã phân giải kết quả.
WAYS = {
    'P': [([('create', True, 'late')], 'P'), ([('create', False, 'late')], 'P'), ([('create', True)], 'R')],
    'PU': [(MADE + [('update', 0, True, 'late')], 'PU'), (MADE + [('update', 0, False, 'late')], 'PU')],
    'R': [(MADE, 'R'), ([('create', True, 'late'), ('arrive',), ('settle',)], 'R')],
    'PE': [([('create', False)], 'F'), (MADE + [('update', 0, False)], 'F')],
    'F': [([('create', False), ('settle',)], 'F'), (MADE + [('update', 0, False), ('settle',)], 'F')],
    'D': [(MADE + [('destroy', 0)], 'D'), ([('create', True, 'late'), ('destroy', 0)], 'D'),
          ([('create', False), ('settle',), ('destroy', 0)], 'D')],
    'X': [(MADE, 'X')],
}
SHOWN = ('draw', 'một ảnh', 'normal')
LATE = [SHOWN, ('arrive',), ('settle',)]
CHANGES = {
    'none': [MADE + [SHOWN]],
    'ready': [MADE + [SHOWN, ('update', 0, True, 'late')] + LATE, [('create', True, 'late')] + LATE],
    'update': [MADE + [SHOWN, ('update', 0, True)], MADE + [SHOWN, ('update', 0, True, 'late')]],
    'failed': [MADE + [SHOWN, ('update', 0, False, 'late')] + LATE, [('create', False, 'late')] + LATE],
    'destroy': [MADE + [SHOWN, ('destroy', 0)]],
    'early': [MADE + [SHOWN, ('update', 0, True), ('draw', 'một ảnh', 'early')]],
}


def one_image(place, h, source=True, visible=True):
    """Cảnh chỉ có một ảnh, nên damage của nó phải là đúng một hộp."""
    img = ((h, PLACES[place][1], source, visible),)
    SCENES['một ảnh'] = {'root': img if place == 'root' else (), 'seg': (3, img if place == 'seg' else ()),
                         'vp': (V, img if place == 'vp' else ())}


def cell(state, how, mutant=None):
    """Một ô của bảng 2.1: mọi cách tới trạng thái x mọi chỗ đặt phải cho cùng kết quả."""
    h, labels = FOREIGN if state == 'X' else 0, set()
    for (seq, after), place in itertools.product(WAYS[state], PLACES):
        one_image(place, h, how != 'source', how != 'hidden')
        m, o = Machine(mutant), Oracle()
        for e in seq:
            step(m, o, e)
        same(o.status(h, len(o.log)), state, 'trạng thái trước khi vẽ, sau %r' % (seq,))
        got = step(m, o, ('draw', 'một ảnh', 'tight' if how == 'tight' else 'normal'))
        same(o.status(h, len(o.log)), after, 'trạng thái sau khi vẽ, sau %r' % (seq,))
        labels.add((len(got['drawn']), got['skipped'], got['over']))
    same(len(labels), 1, 'ô %s/%s có nhiều kết quả %r' % (state, how, labels))
    return {(1, 0, 0): 'vẽ', (0, 0, 0): 'không vẽ, không đếm', (0, 1, 0): 'bỏ, đếm',
            (0, 1, 1): 'bỏ, đếm, `over_budget`'}[labels.pop()]


def change(event, place, mutant=None):
    """Một ô của bảng 2.2: damage của khung sau, khi danh sách không đổi và chỉ có `event` xảy ra."""
    one_image(place, 0)
    seen = []
    for seq in CHANGES[event]:
        m, o = Machine(mutant), Oracle()
        for e in seq + [SHOWN]:
            got = step(m, o, e)
        seen.append(got['damage'])
    box = PLACES[place][0]
    need(all(d == seen[0] for d in seen) and seen[0] in (set(), {box}), 'ô %s/%s: damage %r' % (event, place, seen))
    return 'rỗng' if not seen[0] else 'hộp của khối' if place == 'vp' else 'hộp ảnh'


HOWS = ('fits', 'source', 'tight', 'hidden')
# Đột biến mà riêng hai bảng phải bắt được, không cần các chuỗi của `sequences`.
TABLE_MUTANTS = ('no_settle', 'dirty_lost', 'viewport_own_box', 'reuse_forgets', 'failed_silent', 'destroy_silent',
                 'ready_damages', 'dead_over_budget', 'dead_is_drop', 'empty_source_silent', 'draw_failed', 'hidden_counted',
                 'pending_skipped', 'create_failure_lost', 'late_create_known', 'extra_viewport_box')


def tables(mutant=None):
    return ([cell(s, h, mutant) for s in WAYS for h in HOWS], [change(e, p, mutant) for e in CHANGES for p in PLACES])


def check():
    lines, n = [], 0
    for seq in sequences(3, 300, 40, 1):
        run(seq)
        n += 1
    lines.append('khung và damage: %d chuỗi (4 cách tạo texture x mọi chuỗi 3 việc, 300 chuỗi ngẫu nhiên 40 việc, 6000 chuỗi 8 việc), 0 lệch' % n)
    dead = [x for x in Machine.MUTANTS if not caught(lambda: [run(s, x) for s in sequences(3, 300, 40, 1)])]
    lines.append('đột biến khung và damage: %d/%d bị bắt' % (len(Machine.MUTANTS) - len(dead), len(Machine.MUTANTS)))
    keys = [k for r in range(5) for k in itertools.product(KEYS, repeat=r)]
    for k in keys:
        check_batches(k)
    lines.append('gộp lượt: %d dãy tới 4 lệnh, 0 lệch' % len(keys))
    alive = [x for x in BATCH_MUTANTS if not caught(lambda: [check_batches(k, x) for k in keys])]
    lines.append('đột biến gộp lượt: %d/%d bị bắt' % (len(BATCH_MUTANTS) - len(alive), len(BATCH_MUTANTS)))
    draws, changes = tables()
    lines.append('bảng 2.1: %d ô, bảng 2.2: %d ô, mỗi ô đối chiếu với Oracle, 0 lệch' % (len(draws), len(changes)))
    blind = [x for x in TABLE_MUTANTS if not caught(lambda: tables(x))]
    lines.append('đột biến khung và damage mà riêng hai bảng bắt: %d/%d' % (len(TABLE_MUTANTS) - len(blind), len(TABLE_MUTANTS)))
    got = sampling()
    lines.append('toạ độ texel: sai số f32 lớn nhất %.6f texel, dưới nửa độ dời %.6f' % (got['worst'], BIAS / 2))
    lines.append('Nearest: %d ca hoà đều chọn texel bên phải; bỏ độ dời thì %d ca chọn sai' % (got['ties'], got['no_bias']))
    lines.append('cắt quad: %d cặp trước và sau khi cắt; %d cặp đổi sang texel kề, đều cách ngưỡng không quá 1/1024 texel'
                 % (got['cuts'], got['flips']))
    lines.append('cắt quad: toạ độ dời tối đa %.6f texel' % got['shift'])
    lines.append('Linear: rò tối đa %.6f trọng số ở texture tới 8192, tức %.2f/255 trên nền đen' % (got['leak'], got['code']))
    missed = [x for x in SAMPLING_MUTANTS if not caught(lambda: sampling(x))]
    lines.append('đột biến lấy mẫu: %d/%d bị bắt' % (len(SAMPLING_MUTANTS) - len(missed), len(SAMPLING_MUTANTS)))
    if dead or alive or blind or missed:
        raise SystemExit('đột biến sống: %s' % (dead + alive + blind + missed))
    return lines


if __name__ == '__main__':
    print('\n'.join(check()))
    sys.exit(0)
