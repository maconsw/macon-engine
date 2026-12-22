# Mô hình tham chiếu của hợp đồng texture trong `Context` (changes/WP-T3.md mục 3, 6). Thuần CPU, không đọc mã Rust.
# Chạy: python3 -I -X utf8 changes/WP-T3-model/model.py [--check | --matrix | --diag]
#
# Hai bên độc lập:
#  - `Machine`: máy trạng thái tăng dần, cùng cấu trúc với thiết kế (thao tác chờ, hàng báo cáo, damage, mốc GPU);
#  - `Oracle`: chỉ giữ NHẬT KÝ (thao tác được nhận, huỷ, lần phân giải, khung, GPU xong, mất device) và tính lại mọi
#    đại lượng từ đầu, không có trạng thái nào của `Machine`.
# `--check`: mọi chuỗi độ dài DEPTH và RANDOM_RUNS chuỗi ngẫu nhiên phải khớp; mọi đột biến phải bị bắt.
import random
import sys
from concurrent.futures import ProcessPoolExecutor

DEPTH = 4
RANDOM_RUNS = 500
WORKERS = 4
RANDOM_LEN = 40
SEED = 20261222
CAP = 3  # MAX_OUTSTANDING_OPS thu nhỏ
SIZE = 4  # byte GPU mỗi texture
SMALL, BIG = 8, 12  # hai mức ngân sách: 2 hay 3 texture
FAIL_TO_ERR = {'OutOfMemory': 'Budget', 'Validation': 'Device', 'DeviceLost': 'Device'}


class Tex:
    __slots__ = ('alive', 'out', 'fail', 'rev', 'queued', 'dmg', 'born')

    def __init__(self, born):
        self.alive, self.out, self.fail, self.rev = True, [], None, 0
        self.queued, self.dmg, self.born = False, 0, born

    def status(self):
        return 'Pending' if self.out else ('Failed(%s)' % self.fail if self.fail else 'Ready')


class Machine:
    def __init__(self, host='window', adapter=True, mut=None):
        self.host, self.adapter, self.mut = host, adapter, mut
        self.renderer = host in ('window', 'offscreen')
        self.tex, self.queue, self.damage = [], [], []
        self.pending = []  # (byte, mốc) của texture đã huỷ
        self.issued = self.done = self.frames = self.waits = 0
        self.lost = False
        self.budget, self.next_budget = BIG, None

    # --- phần chung
    def used(self):
        return SIZE * sum(t.alive for t in self.tex) + sum(b for b, _ in self.pending)

    def bump(self, i):
        t = self.tex[i]
        t.rev += 1
        self.damage.append(i)
        t.dmg += 1
        if t.dmg > CAP + 1 and self.mut != 'damage_uncapped':  # gộp: chỉ giữ mục mới nhất của mỗi texture
            self.damage = [i for n, i in enumerate(self.damage) if i not in self.damage[n + 1:]]
            for x in self.tex:
                x.dmg = min(x.dmg, 1)

    def poll(self):
        """Rút tiến độ GPU, không chờ."""
        done = 10 ** 9 if self.lost else self.done
        self.pending = [(b, m) for b, m in self.pending if m > done]

    def wait(self):
        self.issued += 1
        self.done = self.issued
        self.waits += 1
        self.poll()

    def resolve(self, only=None):
        for i, t in enumerate(self.tex):
            if (only is not None and i != only) or not t.alive or not t.out:
                continue
            for res in (reversed(t.out) if self.mut == 'last_failure' else t.out):
                if self.lost and res is None and self.mut != 'lost_is_ready':
                    res = 'DeviceLost'
                t.fail = t.fail or res
            t.out = []
            if t.fail and self.mut != 'failed_keeps_revision' or self.mut == 'ready_bumps':
                self.bump(i)
            if not t.queued or self.mut == 'no_coalescing':
                self.queue.append(i)
                t.queued = True

    def gone(self, i):
        return not (0 <= i < len(self.tex)) or not self.tex[i].alive

    def guard(self, creates=False):
        """Lỗi trước mọi việc: không có bộ vẽ, headless chưa tạo bộ vẽ, mất device."""
        if self.host == 'none':
            return 'Device'
        if not self.renderer:
            if not creates and self.mut != 'query_creates':
                return 'InvalidHandle'
            if not self.adapter:
                return 'NoAdapter'
            self.renderer = True
        return 'Device' if self.lost else None

    # --- API; trả ('Ok', giá trị) hoặc ('Err', loại)
    def create(self, res=None):
        err = self.guard(True)
        if err:
            return ('Err', err)
        if self.used() + SIZE > self.budget:
            self.poll()
        back = sum(b for b, _ in self.pending)
        if self.used() + SIZE > self.budget and back and self.used() - back + SIZE <= self.budget:
            self.wait()
        if self.used() + SIZE > self.budget:
            return ('Err', 'Budget')
        self.tex.append(Tex(self.frames))
        i = len(self.tex) - 1
        self.tex[i].out.append(res)
        self.bump(i)
        if self.mut == 'resolve_at_call':
            self.resolve(i)
        return ('Ok', i)

    def update(self, i, res=None):
        err = self.guard()
        if err:
            return ('Err', err)
        if self.gone(i) or self.tex[i].status().startswith('Failed'):
            return ('Err', 'InvalidHandle')
        if len(self.tex[i].out) >= CAP:
            return ('Err', 'Budget')
        self.tex[i].out.append(res)
        self.bump(i)
        return ('Ok', None)

    def destroy(self, i):
        if self.host == 'none':
            return ('Err', 'Device')
        if self.gone(i):
            return ('Err', 'InvalidHandle')
        t = self.tex[i]
        t.alive = False
        self.pending.append((SIZE, self.issued + (0 if self.mut == 'early_release' else 1)))
        if t.born == self.frames:  # chưa khung nào vẽ nó: không để lại damage
            self.damage = [x for x in self.damage if x != i]
        else:
            self.bump(i)
        if self.lost:
            self.poll()
        return ('Ok', None)

    def status(self, i):
        err = self.guard()
        if err:
            return ('Err', err)
        return ('Err', 'InvalidHandle') if self.gone(i) else ('Ok', self.tex[i].status())

    def settle(self, i):
        self.resolve(i)
        fail = self.tex[i].fail
        return ('Err', FAIL_TO_ERR[fail]) if fail else None

    def create_blocking(self, res=None):
        r = self.create(res)
        if r[0] == 'Err':
            return r
        err = self.settle(r[1])
        if err and self.mut != 'blocking_leaks':
            self.destroy(r[1])
        return err or r

    def update_blocking(self, i, res=None):
        r = self.update(i, res)
        return r if r[0] == 'Err' else (self.settle(i) or ('Ok', None))

    # --- máy chủ
    def set_budget(self, b):
        if self.mut == 'budget_now':
            self.budget = b
        self.next_budget = b

    def frame(self):
        """Khung: lấy damage, một submit có mốc. Offscreen còn phân giải và chờ GPU."""
        if self.host == 'offscreen':
            self.resolve()
        taken, self.damage = self.damage, []
        self.frames += 1
        for t in self.tex:
            t.dmg = 0
        if not self.lost and self.renderer:
            self.issued += 1
            if self.host == 'offscreen':
                self.done = self.issued
                self.poll()
        return set(taken)

    def turn(self, react=None):
        """Hết sự kiện: áp ngân sách, rút tiến độ, phân giải, phát báo cáo CÓ SẴN lúc bắt đầu lượt."""
        if self.next_budget is not None:
            self.budget, self.next_budget = self.next_budget, None
        self.poll()
        self.resolve()
        if self.mut == 'turn_takes_damage':
            self.damage = []
        out, left = [], len(self.queue)
        while self.queue and (left > 0 or self.mut == 'drain_until_empty') and len(out) < 50:
            left -= 1
            i = self.queue.pop(0)
            t = self.tex[i]
            t.queued = False
            if (not t.alive and self.mut != 'event_after_destroy') or t.out:
                continue
            out.append((i, t.status()))
            if react:
                react(self, i)
                if self.mut == 'drain_until_empty':
                    self.resolve()
        return out


class Oracle:
    """Tính lại mọi thứ từ nhật ký `log`: ('acc', i, res) | ('des', i) | ('res', i hoặc None) | ('ev', i) |
    ('frame',) | ('done',) | ('lost',) | ('turn',) | ('set', b) | ('wait',)."""

    def __init__(self, host):
        self.host, self.log = host, []

    def at(self, kind, i=None):
        return [n for n, e in enumerate(self.log) if e[0] == kind and (i is None or e[1] == i)]

    def dead(self, i):
        return bool(self.at('des', i)) or not self.at('acc', i)

    def resolves(self, i):
        """Các lần phân giải chạm texture i; huỷ bỏ luôn kết quả chưa phân giải của nó."""
        end = min(self.at('des', i), default=len(self.log))
        return [n for n, e in enumerate(self.log[:end]) if e[0] == 'res' and e[1] in (None, i)]

    def last_resolve(self, i):
        return max(self.resolves(i), default=-1)

    def failure(self, i):
        lost = min(self.at('lost'), default=10 ** 9)
        resolves = self.resolves(i)
        for n in self.at('acc', i):
            settled = min([r for r in resolves if r > n], default=None)
            if settled is None:
                continue
            if self.log[n][2]:
                return self.log[n][2]
            if lost < settled:
                return 'DeviceLost'
        return None

    def waiting(self, i):
        return sum(n > self.last_resolve(i) for n in self.at('acc', i))

    def status(self, i):
        if self.waiting(i):
            return 'Pending'
        f = self.failure(i)
        return 'Failed(%s)' % f if f else 'Ready'

    def owes(self, i):
        """Có lần phân giải kết thúc một thao tác mà sự kiện gần nhất chưa báo."""
        told = max(self.at('ev', i), default=-1)
        return not self.dead(i) and not self.waiting(i) and any(
            min(r for r in self.resolves(i) if r > n) > told
            for n in self.at('acc', i))

    def ids(self):
        return sorted({e[1] for e in self.log if e[0] == 'acc'})

    def used(self, polled):
        """Byte: texture sống, cộng texture đã huỷ mà chưa có (submit sau lần huỷ, rồi GPU xong submit đó) trước lần
        rút tiến độ `polled`."""
        total = 0
        for i in self.ids():
            gone = self.at('des', i)
            if gone and self.freed(gone[0], polled):
                continue
            total += SIZE
        return total

    def freed(self, d, polled):
        p = max(polled, default=-1)  # mọi điều kiện dưới đây chỉ thêm theo thời gian: lần rút cuối là đủ
        if p < d:
            return False
        if any(n < p for n in self.at('lost')) or any(d < w < p for w in self.at('wait')):
            return True
        subs = [f for f in self.at('frame') if d < f < p]
        return bool(subs) and (self.host == 'offscreen' or any(subs[0] < g < p for g in self.at('done')))

    def budget(self):
        turns = self.at('turn')
        live = [e[1] for n, e in enumerate(self.log) if e[0] == 'set' and any(t > n for t in turns)]
        return live[-1] if live else BIG

    def damage(self):
        """Texture có nội dung đổi từ khung trước; texture sinh và huỷ giữa hai khung không tính."""
        last = max(self.at('frame'), default=-1)
        out = set()
        for i in self.ids():
            born, gone = self.at('acc', i)[0], self.at('des', i)
            if gone and (gone[0] < last or born > last):
                continue
            changed = [n for n in self.at('acc', i) + gone if n > last]
            f = self.failure(i)
            if f and self.fail_time(i) > last:
                changed.append(0)
            if changed:
                out.add(i)
        return out

    def fail_time(self, i):
        lost = min(self.at('lost'), default=10 ** 9)
        for n in self.at('acc', i):
            r = min((r for r in self.resolves(i) if r > n), default=None)
            if r is not None and (self.log[n][2] or lost < r):
                return r
        return -1

    def revision(self, i):
        return len(self.at('acc', i)) + len(self.at('des', i)) + (1 if self.failure(i) else 0)


class Mismatch(Exception):
    pass


class Run:
    """Một chuỗi: đưa cùng thao tác cho hai bên, so sau mỗi bước."""

    def __init__(self, host, mut=None):
        self.m, self.o, self.polls, self.events = Machine(host, mut=mut), Oracle(host), [], 0

    def same(self, what, got, want):
        if got != want:
            raise Mismatch('%s: máy %r, oracle %r; %r' % (what, got, want, self.o.log))

    def note(self, *e):
        self.o.log.append(e)

    def want_create(self):
        o = self.o
        if o.at('lost'):
            return 'Device'
        room = o.budget() - SIZE
        if o.used(self.polls) > room:
            self.polls.append(len(o.log))
        if o.used(self.polls) > room:
            if SIZE * sum(not o.dead(i) for i in o.ids()) > room:
                return 'Budget'
            self.note('wait')
            self.polls.append(len(o.log))
        return None

    def want_update(self, i):
        o = self.o
        if o.at('lost'):
            return 'Device'
        if o.dead(i) or o.status(i).startswith('Failed'):
            return 'InvalidHandle'
        return 'Budget' if o.waiting(i) >= CAP else None

    def step(self, a):
        m, o, kind = self.m, self.o, a[0]
        if kind in ('create', 'create_blocking'):
            want, new = self.want_create(), len(o.ids())
            got = getattr(m, kind)(a[1])
            if want is None:
                self.note('acc', new, a[1])
                if kind == 'create_blocking':
                    self.note('res', new)
                    f = o.failure(new)
                    if f:
                        want = FAIL_TO_ERR[f]
                        self.note('des', new)
            self.same(kind, got, ('Err', want) if want else ('Ok', new))
        elif kind in ('update', 'update_blocking'):
            want = self.want_update(a[1])
            got = getattr(m, kind)(a[1], a[2])
            if want is None:
                self.note('acc', a[1], a[2])
                if kind == 'update_blocking':
                    self.note('res', a[1])
                    f = o.failure(a[1])
                    want = FAIL_TO_ERR[f] if f else None
            self.same(kind, got, ('Err', want) if want else ('Ok', None))
        elif kind == 'destroy':
            want = ('Err', 'InvalidHandle') if o.dead(a[1]) else ('Ok', None)
            self.same(kind, m.destroy(a[1]), want)
            if want[0] == 'Ok':
                self.note('des', a[1])
                if o.at('lost'):
                    self.polls.append(len(o.log))
        elif kind == 'frame':
            if self.m.host == 'offscreen':
                self.note('res', None)
            want = o.damage()
            self.same('damage', m.frame(), want)
            self.note('frame')
            if self.m.host == 'offscreen' and not o.at('lost'):
                self.polls.append(len(o.log))
        elif kind == 'gpu_done':
            m.done = m.issued
            self.note('done')
        elif kind == 'lose':
            m.lost = True
            self.note('lost')
        elif kind == 'budget':
            m.set_budget(a[1])
            self.note('set', a[1])
        elif kind == 'turn':
            self.turn(a[1])
        self.check()

    def turn(self, reaction):
        o = self.o
        self.note('turn')
        self.polls.append(len(o.log))
        self.note('res', None)
        owed = {i for i in o.ids() if o.owes(i)}
        seen = []

        def react(m, i):
            self.same('sự kiện %d' % i, i in owed and o.owes(i), True)
            seen.append(i)
            self.note('ev', i)
            j = i ^ 1 if reaction == 'destroy_other' else i
            if reaction == 'destroy_other':
                want = ('Err', 'InvalidHandle') if o.dead(j) else ('Ok', None)
                self.same('phản ứng', m.destroy(j), want)
                if want[0] == 'Ok':
                    self.note('des', j)
                    if o.at('lost'):
                        self.polls.append(len(o.log))
            elif reaction == 'update_self':
                want = self.want_update(j)
                self.same('phản ứng', m.update(j, None), ('Err', want) if want else ('Ok', None))
                if want is None:
                    self.note('acc', j, None)

        expect = {i: o.status(i) for i in owed}
        out = self.m.turn(react)
        self.events += len(out)
        self.same('số sự kiện', len(out), len(seen))
        self.same('trạng thái sự kiện', out, [(i, expect[i]) for i in seen])
        self.same('sự kiện sót', [i for i in owed if i not in seen and o.owes(i)], [])

    def check(self):
        m, o = self.m, self.o
        lost = bool(o.at('lost'))
        self.same('số texture', len(m.tex), len(o.ids()))
        for i in o.ids():
            want = ('Err', 'Device') if lost else ('Err', 'InvalidHandle') if o.dead(i) else ('Ok', o.status(i))
            self.same('trạng thái %d' % i, m.status(i), want)
            if not o.dead(i) or o.at('des', i)[0] > max(o.at('frame'), default=-1) > o.at('acc', i)[0]:
                self.same('revision %d' % i, m.tex[i].rev, o.revision(i))
            if m.damage.count(i) > CAP + 1 + 1:
                raise Mismatch('damage của texture %d không có trần' % i)
        self.same('damage chờ', set(m.damage), o.damage())
        self.same('byte', m.used(), o.used(self.polls))
        if len(m.queue) > len(m.tex):
            raise Mismatch('hàng báo cáo lớn hơn số texture')


def actions(run):
    n = len(run.m.tex)
    out = [('frame',), ('gpu_done',), ('lose',), ('turn', None), ('turn', 'destroy_other'), ('turn', 'update_self'),
           ('budget', SMALL), ('budget', BIG)]
    if n < 4:
        out += [('create', None), ('create', 'OutOfMemory'), ('create_blocking', None), ('create_blocking', 'Validation')]
    for i in range(n):
        out += [('update', i, None), ('update', i, 'Validation'), ('update_blocking', i, None), ('destroy', i)]
    return out


def replay(host, seq, mut=None):
    run = Run(host, mut)
    for a in seq:
        run.step(a)
    return run


def exhaustive(host, depth, mut=None):
    """Mọi chuỗi độ dài `depth` bắt đầu bằng một lần tạo; trả (số chuỗi, số sự kiện)."""
    total = events = 0
    stack = [[('create', None)], [('create', 'OutOfMemory')]]
    while stack:
        seq = stack.pop()
        run = replay(host, seq, mut)
        if len(seq) == depth:
            total += 1
            events += run.events
            continue
        stack += [seq + [a] for a in actions(run)]
    return total, events


def fuzz(host, runs, mut=None):
    rng, events = random.Random(SEED), 0
    for _ in range(runs):
        run = Run(host, mut)
        for _ in range(RANDOM_LEN):
            acts = [a for a in actions(run) if a[0] != 'lose' or rng.random() < 0.1]
            run.step(rng.choice(acts))
        events += run.events
    return events


MUTANTS = ['no_coalescing', 'event_after_destroy', 'drain_until_empty', 'turn_takes_damage', 'damage_uncapped',
           'early_release', 'ready_bumps', 'failed_keeps_revision', 'last_failure', 'lost_is_ready', 'resolve_at_call',
           'blocking_leaks', 'budget_now', 'query_creates']


def budget_cases():
    """ADR 0014 5.3 (a)..(d), kỳ vọng viết tay từ văn bản ADR. Trả nhãn -> kết quả."""
    out = {}

    def fill(host, mut, start):
        m = Machine(host, mut=mut)
        m.set_budget(start)
        m.turn()
        return m

    def ev(m, order, b):
        r = None
        for x in order:
            if x == 'set':
                m.set_budget(b)
            else:
                r = m.create()
        m.turn()
        return r[1] if r[0] == 'Err' else r[0]

    for host, label in (('window', 'cửa sổ'), ('headless', 'headless, chưa có bộ vẽ')):
        for mut in (None, 'budget_now'):
            rows = []
            for order in (('set', 'new'), ('new', 'set')):
                up = fill(host, mut, 0)
                down = fill(host, mut, SIZE)
                rows.append((ev(up, order, SIZE), ev(up, ('new',), 0), ev(down, order, 0), ev(down, ('new',), 0)))
            out[label, mut] = rows
    return out


WANT_BUDGET = ('Budget', 'Ok', 'Ok', 'Budget')  # nâng cùng sự kiện, sự kiện sau, hạ cùng sự kiện, sự kiện sau


def killed(mut):
    if mut == 'query_creates':  # máy chủ headless: truy vấn không được tạo bộ vẽ
        m = Machine('headless', adapter=False, mut=mut)
        return m.status(0) != ('Err', 'InvalidHandle')
    if mut == 'budget_now' and any(r != WANT_BUDGET for k, v in budget_cases().items() if k[1] for r in v):
        return True
    try:
        fuzz('window', 400, mut)
    except (Mismatch, IndexError):
        return True
    return False


STATES = ['N', 'H0', 'P', 'PU', 'R', 'F', 'D', 'X', 'L', 'LP', 'LD']
OPS = ['create', 'create_blocking', 'update', 'update_blocking', 'destroy', 'texture_status', 'turn']


def prepare(state):
    """(máy, tay cầm) ở trạng thái `state` của mục 3."""
    if state == 'N':
        return Machine('none'), 0
    if state == 'H0':
        return Machine('headless'), 0
    m = Machine('window')
    m.create('Validation' if state == 'F' else None)
    if state not in ('P', 'LP'):
        m.turn()
    if state == 'PU':
        m.update(0)
    if state in ('D', 'LD'):
        m.destroy(0)
    if state in ('L', 'LP', 'LD'):
        m.lost = True
    return m, (7 if state == 'X' else 0)


def cell(op, state):
    m, h = prepare(state)
    rev = m.tex[0].rev if m.tex else 0
    if op == 'turn':
        ev = m.turn()
        return 'sự kiện `%s`' % ev[0][1] if ev else 'không sự kiện'
    args = {'create': (None,), 'create_blocking': (None,), 'texture_status': (h,), 'destroy': (h,)}.get(op, (h, None))
    r = getattr(m, 'status' if op == 'texture_status' else op)(*args)
    if r[0] == 'Err':
        return '`Err(%s)`' % r[1]
    if op == 'texture_status':
        return '`%s`' % r[1]
    if op == 'destroy':
        return '`Ok`, tay cầm chết'
    i = r[1] if op.startswith('create') else h
    return '`Ok`, `%s`, revision +%d' % (m.tex[i].status(), m.tex[i].rev - (0 if op.startswith('create') else rev))


def matrix():
    return {(op, s): cell(op, s) for op in OPS for s in STATES}


def diag():
    """Gỡ lỗi: nhật ký ngắn nhất của mỗi loại lệch, thay vì dừng ở lệch đầu tiên."""
    rng, seen = random.Random(1), {}
    for n in range(1500):
        run = Run(('window', 'offscreen')[n % 2])
        try:
            for _ in range(12):
                run.step(rng.choice(actions(run)))
        except Mismatch as e:
            key = run.m.host, str(e).split(':')[0].rstrip('0123456789 ')
            if key not in seen or len(str(e)) < len(seen[key]):
                seen[key] = str(e)
    return ['%s %s' % kv for kv in seen.items()] or ['diag: 0 lệch']


def check():
    lines, hosts = [], ('window', 'offscreen')
    with ProcessPoolExecutor(WORKERS) as pool:
        full = [pool.submit(exhaustive, h, DEPTH) for h in hosts]
        rand = [pool.submit(fuzz, h, RANDOM_RUNS) for h in hosts]
        dead = list(pool.map(killed, MUTANTS))
    for host, f, r in zip(hosts, full, rand):
        lines.append('%s: %d chuỗi độ dài %d, %d sự kiện, 0 lệch' % (host, f.result()[0], DEPTH, f.result()[1]))
        lines.append('%s: %d chuỗi ngẫu nhiên độ dài %d, %d sự kiện, 0 lệch' % (
            host, RANDOM_RUNS, RANDOM_LEN, r.result()))
    for (label, mut), rows in budget_cases().items():
        if mut is None:
            assert all(r == WANT_BUDGET for r in rows), (label, rows)
            lines.append('ngân sách, %s: hai thứ tự gọi cùng cho %s' % (label, ', '.join(WANT_BUDGET)))
    alive = [m for m, k in zip(MUTANTS, dead) if not k]
    assert not alive, 'đột biến sống: %s' % alive
    lines.append('đột biến: %d/%d bị bắt' % (len(MUTANTS), len(MUTANTS)))
    return lines


if __name__ == '__main__':
    if '--diag' in sys.argv:
        print('\n'.join(diag()))
    elif '--matrix' in sys.argv:
        for key, value in matrix().items():
            print(key, value)
    else:
        print('\n'.join(check()))
