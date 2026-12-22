# Mô hình tham chiếu của hợp đồng texture trong `Context` (changes/WP-T3.md mục 3, 6). Thuần CPU, không đọc mã Rust.
# Chạy: python3 -I -X utf8 changes/WP-T3-model/model.py [--check | --matrix | --diag]
#
# Hai bên độc lập:
#  - `Machine`: máy trạng thái tăng dần, cùng cấu trúc với thiết kế (thao tác chờ, hàng báo cáo, damage, mốc GPU);
#  - `Oracle`: chỉ giữ NHẬT KÝ (thao tác được nhận, huỷ, lần phân giải, khung, GPU xong, mất device) và tính lại mọi
#    đại lượng từ đầu, không có trạng thái nào của `Machine`.
# Ngoài hai bên đó, `HAND` và `WANT_POST` là kỳ vọng viết tay từ văn bản hợp đồng: hai bên cùng sai vẫn bị bắt.
# `--check`: mọi chuỗi độ dài DEPTH trên các thao tác của `actions`, tính từ máy rỗng, và RANDOM_RUNS chuỗi ngẫu nhiên
# phải khớp; mọi ca viết tay phải đúng; mọi đột biến phải bị bắt bằng `Mismatch` (ngoại lệ khác là lỗi của bộ kiểm).
import random
import sys
from concurrent.futures import ProcessPoolExecutor

DEPTH = 4
RANDOM_RUNS = 500
WORKERS = 8
RANDOM_LEN = 40
SEED = 20261222
CAP = 3  # MAX_OUTSTANDING_OPS thu nhỏ
SIZE = 4  # byte GPU mỗi texture
SMALL, BIG = 8, 12  # hai mức ngân sách: 2 hay 3 texture
STRIDE = 1000  # tay cầm = số bộ vẽ * STRIDE + ô; bộ vẽ số 0 có tay cầm bằng số ô
FAIL_TO_ERR = {'OutOfMemory': 'Budget', 'Validation': 'Device', 'DeviceLost': 'Device'}


class Tex:
    __slots__ = ('alive', 'out', 'fail', 'rev', 'queued', 'dmg', 'born')

    def __init__(self, born):
        self.alive, self.out, self.fail, self.rev = True, [], None, 0
        self.queued, self.dmg, self.born = False, 0, born

    def status(self):
        return 'Pending' if self.out else ('Failed(%s)' % self.fail if self.fail else 'Ready')


class Mismatch(Exception):
    pass


class DamageList:
    """Bản ghi damage: nén trì hoãn. `cut` đánh dấu mục cũ là thừa; chỉ duyệt khi mục bỏ đi chiếm ít nhất nửa danh sách.
    Mỗi mục bị bỏ đúng một lần và một lượt duyệt n mục bỏ ít nhất n/2, nên tổng số mục duyệt <= 2 lần số mục đã ghi."""

    def __init__(self, eager=False, lazy=False):
        self.items, self.floor, self.dead, self.waste = [], {}, set(), 0
        self.seq = self.visits = 0
        self.eager, self.lazy = eager, lazy

    def kept(self, item):
        return item[1] not in self.dead and item[0] >= self.floor.get(item[1], 0)

    def push(self, i):
        self.seq += 1
        self.items.append((self.seq, i))

    def cut(self, i, extra):
        """Chỉ giữ mục vừa ghi (của `i`); `extra` mục trước đó thành thừa."""
        self.floor[i] = self.seq
        self.shrink(extra)

    def remove(self, i, count):
        self.dead.add(i)
        self.shrink(count)

    def shrink(self, count):
        self.waste += count
        if self.waste and not self.lazy and (self.eager or 2 * self.waste >= len(self.items)):
            before, self.visits = len(self.items), self.visits + len(self.items)
            self.items = [x for x in self.items if self.kept(x)]
            if before - len(self.items) != self.waste:
                raise Mismatch('damage: đếm thừa %d, bỏ %d' % (self.waste, before - len(self.items)))
            self.floor, self.dead, self.waste = {}, set(), 0

    def live(self):
        return [i for n, i in self.items if self.kept((n, i))]

    def take(self):
        out = self.live()
        self.items, self.floor, self.dead, self.waste = [], {}, set(), 0
        return out


class Machine:
    def __init__(self, host='window', adapter=True, mut=None, rid=0):
        self.host, self.adapter, self.mut, self.rid = host, adapter, mut, rid
        self.renderer = host in ('window', 'offscreen')
        self.tex, self.queue, self.damage = [], [], DamageList(lazy=mut == 'damage_never_compacts')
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
        self.damage.push(i)
        t.dmg += 1
        cap = CAP + 1 + (self.mut == 'damage_cap_plus_one')
        if t.alive and t.dmg > cap and self.mut != 'damage_uncapped':  # chỉ giữ mục mới nhất của texture này
            self.damage.cut(i, t.dmg - 1)
            t.dmg = 1

    def gpu_done(self):
        """GPU xong mọi submit; engine CHƯA biết. Byte chỉ về ở `poll`."""
        self.done = self.issued
        if self.mut == 'done_is_processed':
            self.poll()

    def poll(self):
        """Engine rút tiến độ GPU rồi bảo trì sổ, không chờ."""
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
                if self.lost and (res is None or self.mut == 'lost_overrides') and self.mut != 'lost_is_ready':
                    res = 'DeviceLost'
                t.fail = t.fail or res
            t.out = []
            if t.fail and self.mut != 'failed_keeps_revision' or self.mut == 'ready_bumps':
                self.bump(i)
            if not t.queued or self.mut == 'no_coalescing':
                self.queue.append(i)
                t.queued = True

    def slot(self, h):
        """Ô của tay cầm `h`, hoặc None: của bộ vẽ khác, ngoài bảng, đã huỷ."""
        rid, i = divmod(h, STRIDE)
        if rid != self.rid and self.mut != 'ignores_owner':
            return None
        return i if i < len(self.tex) and self.tex[i].alive else None

    def guard(self, creates=False, writes=True):
        """Lỗi trước mọi việc: không có bộ vẽ, headless chưa tạo bộ vẽ, mất device."""
        if self.host == 'none':
            return 'Device'
        if not self.renderer:
            if not creates and self.mut != 'query_creates':
                return 'InvalidHandle'
            if not self.adapter:
                return 'NoAdapter'
            self.renderer = True
        if self.lost and writes:  # lần đầu thấy mất device thì sổ được báo và trả khoản chờ
            self.poll()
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
        self.lost = self.lost or res == 'DeviceLost'  # mất device giữa lời gọi: thao tác vẫn được nhận
        if self.mut == 'resolve_at_call':
            self.resolve(i)
        return ('Ok', self.rid * STRIDE + i)

    def update(self, h, res=None):
        err = self.guard()
        if err:
            return ('Err', err)
        i = self.slot(h)
        if i is None or self.tex[i].status().startswith('Failed'):
            return ('Err', 'InvalidHandle')
        if len(self.tex[i].out) >= CAP:
            if self.mut == 'refused_bumps':
                self.bump(i)
            return ('Err', 'Budget')
        self.tex[i].out.append(res)
        self.bump(i)
        self.lost = self.lost or res == 'DeviceLost'
        return ('Ok', None)

    def destroy(self, h):
        if self.host == 'none':
            return ('Err', 'Device')
        i = self.slot(h)
        if i is None:
            return ('Err', 'InvalidHandle')
        t = self.tex[i]
        t.alive = False
        self.pending.append((SIZE, self.issued + (0 if self.mut == 'early_release' else 1)))
        if t.born == self.frames:  # chưa khung nào vẽ nó: không để lại damage
            self.damage.remove(i, t.dmg)
        else:
            self.bump(i)
        if self.lost:
            self.poll()
        return ('Ok', None)

    def status(self, h):
        err = self.guard(writes=False)
        if err:
            return ('Err', err)
        i = self.slot(h)
        return ('Err', 'InvalidHandle') if i is None else ('Ok', self.tex[i].status())

    def settle(self, h):
        i = self.slot(h)
        self.resolve(i)
        if self.lost:
            self.poll()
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

    def update_blocking(self, h, res=None):
        r = self.update(h, res)
        if r[0] == 'Err':
            return r
        err = self.settle(h)
        if err and self.mut == 'blocking_err_rolls_back':
            self.tex[self.slot(h)].rev -= 2
        return err or ('Ok', None)

    # --- máy chủ
    def set_budget(self, b):
        if self.mut == 'budget_now':
            self.budget = b
        self.next_budget = b

    def frame(self):
        """Lần thử vẽ: rút tiến độ, lấy damage, một submit có mốc. Offscreen còn phân giải và chờ GPU."""
        if self.mut != 'frame_skips_drain':
            self.poll()
        if self.host == 'offscreen':
            self.resolve()
        taken = self.damage.take()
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
            self.damage.take()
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

    def outcome(self, i, n):
        """(lúc phân giải, lỗi) của thao tác nhận ở `n`: nguyên nhân hỏng có mốc sớm nhất trước lúc phân giải. Lỗi
        của error scope có mốc là chính lời gọi; mất device có mốc của nó."""
        settled = min((r for r in self.resolves(i) if r > n), default=None)
        if settled is None:
            return None, None
        causes = [(n, self.log[n][2])] if self.log[n][2] else []
        causes += [(k, 'DeviceLost') for k in self.at('lost') if k < settled]
        return settled, min(causes)[1] if causes else None

    def failure(self, i):
        """Lỗi của thao tác hỏng đầu tiên theo thứ tự NHẬN."""
        return next((f for f in (self.outcome(i, n)[1] for n in self.at('acc', i)) if f), None)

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
        return next((r for r, f in (self.outcome(i, n) for n in self.at('acc', i)) if f), -1)

    def revision(self, i):
        return len(self.at('acc', i)) + len(self.at('des', i)) + (1 if self.failure(i) else 0)


class Run:
    """Một chuỗi: đưa cùng thao tác cho hai bên, so sau mỗi bước."""

    def __init__(self, host, mut=None):
        self.m, self.o, self.polls, self.events = Machine(host, mut=mut), Oracle(host), [], 0

    def same(self, what, got, want):
        if got != want:
            raise Mismatch('%s: máy %r, oracle %r; %r' % (what, got, want, self.o.log))

    def note(self, *e):
        self.o.log.append(e)

    def polled(self):
        self.polls.append(len(self.o.log))

    def polled_if_lost(self):
        if self.o.at('lost'):
            self.polled()

    def accept(self, i, res):
        self.note('acc', i, res)
        if res == 'DeviceLost':
            self.note('lost')

    def frozen(self):
        """Mọi thứ một lời gọi bị từ chối không được đổi (byte chờ trả là ngoại lệ, so riêng)."""
        m = self.m
        return [(t.alive, list(t.out), t.fail, t.rev, t.queued) for t in m.tex], list(m.queue), m.damage.live(), m.frames

    def want_create(self):
        o = self.o
        if o.at('lost'):
            self.polled()
            return 'Device'
        room = o.budget() - SIZE
        if o.used(self.polls) > room:
            self.polled()
        if o.used(self.polls) > room:
            if SIZE * sum(not o.dead(i) for i in o.ids()) > room:
                return 'Budget'
            self.note('wait')
            self.polled()
        return None

    def want_update(self, i):
        o = self.o
        if o.at('lost'):
            self.polled()
            return 'Device'
        if o.dead(i) or o.status(i).startswith('Failed'):
            return 'InvalidHandle'
        return 'Budget' if o.waiting(i) >= CAP else None

    def step(self, a):
        """Một thao tác trên cả hai bên; trả kết quả của máy."""
        m, o, kind, got = self.m, self.o, a[0], None
        before, held, refused = self.frozen(), m.used(), False
        if kind in ('create', 'create_blocking'):
            want, new = self.want_create(), len(o.ids())
            refused = want is not None
            got = getattr(m, kind)(a[1])
            if not refused:
                self.accept(new, a[1])
                if kind == 'create_blocking':
                    self.note('res', new)
                    self.polled_if_lost()
                    f = o.failure(new)
                    if f:
                        want = FAIL_TO_ERR[f]
                        self.note('des', new)
                        self.polled_if_lost()
            self.same(kind, got, ('Err', want) if want else ('Ok', new))
        elif kind in ('update', 'update_blocking'):
            want = self.want_update(a[1])
            refused = want is not None
            got = getattr(m, kind)(a[1], a[2])
            if not refused:
                self.accept(a[1], a[2])
                if kind == 'update_blocking':
                    self.note('res', a[1])
                    self.polled_if_lost()
                    f = o.failure(a[1])
                    want = FAIL_TO_ERR[f] if f else None
            self.same(kind, got, ('Err', want) if want else ('Ok', None))
        elif kind == 'destroy':
            refused = o.dead(a[1])
            want, got = ('Err', 'InvalidHandle') if refused else ('Ok', None), m.destroy(a[1])
            self.same(kind, got, want)
            if not refused:
                self.note('des', a[1])
                self.polled_if_lost()
        elif kind == 'frame':
            self.polled()
            if m.host == 'offscreen':
                self.note('res', None)
            want, got = o.damage(), m.frame()
            self.same('damage', got, want)
            self.note('frame')
            if m.host == 'offscreen' and not o.at('lost'):
                self.polled()
        elif kind == 'gpu_done':
            m.gpu_done()
            self.note('done')
        elif kind == 'lose':
            m.lost = True
            self.note('lost')
        elif kind == 'budget':
            m.set_budget(a[1])
            self.note('set', a[1])
        elif kind == 'turn':
            got = self.turn(a[1])
        if refused:
            self.same('bị từ chối mà đổi trạng thái', self.frozen(), before)
            if m.used() > held:
                raise Mismatch('bị từ chối mà byte tăng')
        self.check()
        return got

    def turn(self, reaction):
        o = self.o
        self.note('turn')
        self.polled()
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
                    self.polled_if_lost()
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
        return out

    def check(self):
        m, o = self.m, self.o
        lost, records = bool(o.at('lost')), m.damage.live()
        self.same('số texture', len(m.tex), len(o.ids()))
        for i in o.ids():
            want = ('Err', 'Device') if lost else ('Err', 'InvalidHandle') if o.dead(i) else ('Ok', o.status(i))
            self.same('trạng thái %d' % i, m.status(i), want)
            if not o.dead(i) or o.at('des', i)[0] > max(o.at('frame'), default=-1) > o.at('acc', i)[0]:
                self.same('revision %d' % i, m.tex[i].rev, o.revision(i))
            # D2: lần tạo và mỗi thao tác chờ một mục; texture đã huỷ thêm đúng mục huỷ.
            if records.count(i) > CAP + 1 + (1 if o.dead(i) else 0):
                raise Mismatch('damage của texture %d vượt trần' % i)
        self.same('damage chờ', set(records), o.damage())
        if len(m.damage.items) > 2 * len(records):
            raise Mismatch('damage vật lý lớn hơn hai lần phần còn giữ')
        self.same('byte', m.used(), o.used(self.polls))
        if len(m.queue) > len(m.tex):
            raise Mismatch('hàng báo cáo lớn hơn số texture')


def actions(run):
    n = len(run.m.tex)
    out = [('frame',), ('gpu_done',), ('lose',), ('turn', None), ('turn', 'destroy_other'), ('turn', 'update_self'),
           ('budget', SMALL), ('budget', BIG)]
    if n < 4:
        out += [('create', r) for r in (None, 'OutOfMemory', 'DeviceLost')]
        out += [('create_blocking', r) for r in (None, 'Validation', 'DeviceLost')]
    for i in range(n):
        out += [('update', i, None), ('update', i, 'Validation'), ('destroy', i)]
        out += [('update_blocking', i, r) for r in (None, 'OutOfMemory', 'DeviceLost')]
    return out


def replay(host, seq, mut=None):
    run = Run(host, mut)
    for a in seq:
        run.step(a)
    return run


def exhaustive(host, root, depth):
    """Mọi chuỗi độ dài `depth` có thao tác đầu là `actions(rỗng)[root]`; trả (số chuỗi, số sự kiện)."""
    total = events = 0
    stack = [[actions(Run(host))[root]]]
    while stack:
        seq = stack.pop()
        run = replay(host, seq)
        if len(seq) == depth:
            total += 1
            events += run.events
            continue
        stack += [seq + [a] for a in actions(run)]
    return total, events


def fuzz(host, runs, mut=None):
    """Trả (số sự kiện, chuỗi lệch đầu tiên hoặc None)."""
    rng, events = random.Random(SEED), 0
    for _ in range(runs):
        run, seq = Run(host, mut), []
        for _ in range(RANDOM_LEN):
            loses = rng.random() < 0.1
            seq.append(rng.choice([a for a in actions(run) if loses or not {'lose', 'DeviceLost'} & set(a)]))
            try:
                run.step(seq[-1])
            except Mismatch:
                if mut is None:
                    raise
                return events, seq
        events += run.events
    return events, None


def mismatch(host, seq, mut):
    try:
        replay(host, seq, mut)
    except Mismatch as e:
        return str(e).split(':')[0]
    return None


def shrink(host, seq, mut):
    """Bỏ dần từng thao tác khi chuỗi còn lại vẫn lệch."""
    n = 0
    while n < len(seq):
        rest = seq[:n] + seq[n + 1:]
        if mismatch(host, rest, mut):
            seq, n = rest, 0
        else:
            n += 1
    return seq


# Ca viết tay: (tên, máy chủ, [(thao tác, kỳ vọng)]). Kỳ vọng: (kết quả, trạng thái texture 0, revision, byte sống,
# byte chờ); None = không xét. Kết quả của `turn` là danh sách sự kiện. Viết từ L1, S3, B1, mục 4.6 và bảng của WP-T4.
OK, DEV = ('Ok', None), ('Err', 'Device')
GONE, TURN, DONE, FRAME, LOSE = ('Err', 'InvalidHandle'), ('turn', None), ('gpu_done',), ('frame',), ('lose',)
NEW, KILL, UP = ('create', None), ('destroy', 0), ('update', 0, None)


def lost_case(res, told):
    return ('%s rồi mất device' % (res or 'thành công'), 'window', [
        (('create', res), (('Ok', 0), 'Pending', 1, 4, 0)), (LOSE, (None, DEV, 1, 4, 0)),
        (TURN, ([(0, 'Failed(%s)' % told)], DEV, 2, 4, 0)), (TURN, ([], DEV, 2, 4, 0))])


HAND = [
    lost_case(None, 'DeviceLost'), lost_case('OutOfMemory', 'OutOfMemory'), lost_case('Validation', 'Validation'),
    ('mất device giữa lời gọi', 'window', [
        (('create', 'DeviceLost'), (('Ok', 0), DEV, 1, 4, 0)), (TURN, ([(0, 'Failed(DeviceLost)')], DEV, 2, 4, 0))]),
    ('lỗi đầu tiên theo thứ tự nhận', 'window', [
        (NEW, None), (('update', 0, 'Validation'), (OK, 'Pending', 2, 4, 0)), (LOSE, None),
        (TURN, ([(0, 'Failed(DeviceLost)')], DEV, 3, 4, 0))]),
    ('lỗi cập nhật rồi mất device', 'window', [
        (NEW, None), (TURN, ([(0, 'Ready')], 'Ready', 1, 4, 0)), (('update', 0, 'Validation'), None), (LOSE, None),
        (TURN, ([(0, 'Failed(Validation)')], DEV, 3, 4, 0))]),
    ('đã báo trước khi mất device', 'window', [
        (('create', 'OutOfMemory'), None), (TURN, ([(0, 'Failed(OutOfMemory)')], 'Failed(OutOfMemory)', 2, 4, 0)),
        (LOSE, None), (TURN, ([], DEV, 2, 4, 0))]),
    ('offscreen: render phân giải lỗi, rồi mất device', 'offscreen', [
        (('create', 'Validation'), None), (FRAME, (None, 'Failed(Validation)', 2, 4, 0)), (LOSE, None),
        (TURN, ([(0, 'Failed(Validation)')], DEV, 2, 4, 0))]),
    ('vòng đời byte, cửa sổ', 'window', [
        (NEW, (('Ok', 0), 'Pending', 1, 4, 0)), (TURN, ([(0, 'Ready')], 'Ready', 1, 4, 0)),
        (KILL, (OK, GONE, None, 0, 4)), (DONE, (None, GONE, None, 0, 4)), (FRAME, (None, GONE, None, 0, 4)),
        (DONE, (None, GONE, None, 0, 4)), (TURN, ([], GONE, None, 0, 0))]),
    ('khung kế tiếp rút tiến độ', 'window', [
        (NEW, None), (KILL, None), (FRAME, (None, GONE, None, 0, 4)), (DONE, (None, GONE, None, 0, 4)),
        (FRAME, (None, GONE, None, 0, 0))]),
    ('khung kế tiếp khi GPU chưa xong', 'window', [
        (NEW, None), (KILL, None), (FRAME, None), (FRAME, (None, GONE, None, 0, 4))]),
    ('tạo thiếu chỗ rút tiến độ', 'window', [
        (NEW, None), (NEW, None), (NEW, (None, 'Pending', 1, 12, 0)), (KILL, (OK, GONE, None, 8, 4)), (FRAME, None),
        (DONE, (None, GONE, None, 8, 4)), (NEW, (('Ok', 3), GONE, None, 12, 0))]),
    ('offscreen: render chờ GPU nên byte về ngay', 'offscreen', [
        (NEW, None), (KILL, (OK, GONE, None, 0, 4)), (FRAME, (None, GONE, None, 0, 0))]),
    ('huỷ rồi mất device', 'window', [
        (NEW, None), (KILL, (OK, GONE, None, 0, 4)), (LOSE, (None, DEV, None, 0, 4)), (TURN, ([], DEV, None, 0, 0))]),
    ('lời gọi bị từ chối ghi nhận mất device', 'window', [
        (NEW, None), (KILL, None), (LOSE, (None, DEV, None, 0, 4)), (NEW, (DEV, DEV, None, 0, 0))]),
    ('mất device rồi huỷ', 'window', [
        (NEW, None), (TURN, None), (LOSE, (None, DEV, 1, 4, 0)), (KILL, (OK, DEV, None, 0, 0))]),
    ('V10: số sự kiện mỗi bước', 'window', [
        (NEW, None), (TURN, ([(0, 'Ready')], 'Ready', 1, 4, 0)), (UP, None), (TURN, ([(0, 'Ready')], 'Ready', 2, 4, 0)),
        (UP, None), (UP, None), (UP, None), (TURN, ([(0, 'Ready')], 'Ready', 5, 4, 0)),
        (KILL, None), (TURN, ([], GONE, None, 0, 4)), (NEW, None), (('destroy', 1), None),
        (TURN, ([], GONE, None, 0, 8))]),
]


def hand_cases(mut=None):
    for name, host, steps in HAND:
        run = Run(host, mut)
        for n, (a, want) in enumerate(steps):
            got = run.step(a)
            if want is None:
                continue
            m = run.m
            kind, value = m.status(0)
            live, waiting = SIZE * sum(t.alive for t in m.tex), sum(b for b, _ in m.pending)
            seen = (got if a[0] != 'frame' else None, value if kind == 'Ok' else (kind, value), m.tex[0].rev, live, waiting)
            for g, w in zip(seen, want):
                if w is not None and g != w:
                    raise Mismatch('ca viết tay "%s", bước %d: có %r, cần %r' % (name, n + 1, seen, want))
    foreign_case(mut)
    m = Machine('headless', adapter=False, mut=mut)
    if m.status(0) != GONE:
        raise Mismatch('ca viết tay "truy vấn không tạo bộ vẽ"')


def foreign_case(mut=None):
    """Hai bộ vẽ, cùng ô 0 sống ở cả hai: đưa chéo tay cầm không được chạm texture nào."""
    a, b = Machine(mut=mut), Machine(mut=mut, rid=1)
    ha, hb = a.create()[1], b.create()[1]
    a.turn(), b.turn()
    for m, own, other in ((a, ha, hb), (b, hb, ha)):
        got = [m.update(other), m.update_blocking(other), m.status(other), m.destroy(other)]
        if got != [GONE] * 4 or m.status(own) != ('Ok', 'Ready') or m.tex[0].rev != 1:
            raise Mismatch('ca viết tay "tay cầm của bộ vẽ khác": %r' % got)


# Hậu điều kiện của `Err` (mục 4.6), viết tay. Khoá: (nhãn, chuẩn bị, lời gọi). Giá trị: lỗi; trạng thái texture đích;
# revision thêm; damage có thêm mục; byte sống thêm; byte chờ thêm; sự kiện ở lượt phát kế tiếp.
READY = [NEW, TURN, FRAME]
WANT_POST = [
    ('`update_blocking`, `OutOfMemory`', READY, ('update_blocking', 0, 'OutOfMemory'),
     ('Budget', 'Failed(OutOfMemory)', 2, True, 0, 0, ['Failed(OutOfMemory)'])),
    ('`update_blocking`, `Validation`', READY, ('update_blocking', 0, 'Validation'),
     ('Device', 'Failed(Validation)', 2, True, 0, 0, ['Failed(Validation)'])),
    ('`update_blocking`, mất device giữa lời gọi', READY, ('update_blocking', 0, 'DeviceLost'),
     ('Device', 'Err(Device)', 2, True, 0, 0, ['Failed(DeviceLost)'])),
    ('`update_blocking` thành công, cập nhật chờ trước đó hỏng `Validation`', READY + [('update', 0, 'Validation')],
     ('update_blocking', 0, None), ('Device', 'Failed(Validation)', 2, True, 0, 0, ['Failed(Validation)'])),
    ('`create_blocking`, `OutOfMemory`', [], ('create_blocking', 'OutOfMemory'),
     ('Budget', 'không có tay cầm', None, False, 0, 4, [])),
    ('`create_blocking`, `Validation`', [], ('create_blocking', 'Validation'),
     ('Device', 'không có tay cầm', None, False, 0, 4, [])),
    ('`create_blocking`, mất device giữa lời gọi', [], ('create_blocking', 'DeviceLost'),
     ('Device', 'không có tay cầm', None, False, 0, 0, [])),
    ('Từ chối: `update_blocking` khi đã `Failed`', [('create', 'Validation'), TURN, FRAME], ('update_blocking', 0, None),
     ('InvalidHandle', 'Failed(Validation)', 0, False, 0, 0, [])),
    ('Từ chối: `update_blocking` khi đủ trần thao tác chờ', READY + [UP] * CAP + [FRAME], ('update_blocking', 0, None),
     ('Budget', 'Pending', 0, False, 0, 0, ['Ready'])),
    ('Từ chối: `create_blocking` vượt ngân sách', [NEW] * 3 + [TURN, FRAME], ('create_blocking', None),
     ('Budget', 'không có tay cầm', None, False, 0, 0, [])),
    ('Từ chối: `update_blocking` sau khi mất device', READY + [LOSE], ('update_blocking', 0, None),
     ('Device', 'Err(Device)', 0, False, 0, 0, [])),
]


def post_case(setup, call, mut=None):
    run = replay('window', setup, mut)
    m = run.m

    def now():
        return (m.tex[0].rev if m.tex else 0, len(m.damage.live()), SIZE * sum(t.alive for t in m.tex),
                sum(b for b, _ in m.pending))
    before, (_kind, err) = now(), run.step(call)
    diff = [b - a for a, b in zip(before, now())]
    kind, value = m.status(0)
    own = call[0] == 'update_blocking'
    status = (value if kind == 'Ok' else 'Err(%s)' % value) if own else 'không có tay cầm'
    return (err, status, diff[0] if own else None, diff[1] > 0, diff[2], diff[3], [s for _i, s in run.step(TURN)])


def post_cases(mut=None):
    out = []
    for label, setup, call, want in WANT_POST:
        got = post_case(setup, call, mut)
        if got != want:
            raise Mismatch('hậu điều kiện %s: có %r, cần %r' % (label, got, want))
        out.append((label, got))
    return out


def damage_cost(textures, updates, cap=1024, eager=False):
    """Số mục duyệt trên mỗi mục ghi khi một texture được cập nhật liên tục cạnh `textures` texture đứng yên."""
    d, count = DamageList(eager=eager), 1
    for i in range(textures):
        d.push(i)
    for _ in range(updates):
        d.push(0)
        count += 1
        if count > cap + 1:
            d.cut(0, count - 1)
            count = 1
    return d.visits / d.seq


MUTANTS = ['no_coalescing', 'event_after_destroy', 'drain_until_empty', 'turn_takes_damage', 'damage_uncapped',
           'damage_cap_plus_one', 'damage_never_compacts', 'early_release', 'done_is_processed', 'frame_skips_drain',
           'ready_bumps', 'failed_keeps_revision', 'last_failure', 'lost_is_ready', 'lost_overrides', 'resolve_at_call',
           'blocking_leaks', 'blocking_err_rolls_back', 'refused_bumps', 'budget_now', 'query_creates', 'ignores_owner']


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


def show(a):
    return a[0] if len(a) == 1 or a[1:] == (None,) else '%s(%s)' % (a[0], ', '.join(str(x) for x in a[1:] if x is not None))


def killed(mut):
    """Phản ví dụ của đột biến: (chuỗi, sai lệch), hoặc None nếu nó sống. Chỉ `Mismatch` được tính."""
    for host in ('window', 'offscreen'):
        seq = fuzz(host, 400, mut)[1]
        if seq:
            seq = shrink(host, seq, mut)
            return '%s: %s' % (host, ' → '.join(map(show, seq))), mismatch(host, seq, mut)
    try:
        hand_cases(mut)
    except Mismatch as e:
        return 'ca viết tay', str(e).split(':')[0]
    return None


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
    if state == 'X':  # tay cầm hợp lệ của bộ vẽ khác, trùng số ô với texture sống của máy này
        return m, Machine('window', rid=1).create()[1]
    return m, 0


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
    i = m.slot(r[1] if op.startswith('create') else h)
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
    """Các dòng kết quả; `AssertionError` hoặc `Mismatch` khi có gì sai."""
    lines, hosts = [], ('window', 'offscreen')
    roots = len(actions(Run('window')))
    with ProcessPoolExecutor(WORKERS) as pool:
        full = [[pool.submit(exhaustive, h, n, DEPTH) for n in range(roots)] for h in hosts]
        rand = [pool.submit(fuzz, h, RANDOM_RUNS) for h in hosts]
        dead = list(pool.map(killed, MUTANTS))
    for host, f, r in zip(hosts, full, rand):
        total, events = (sum(x) for x in zip(*(g.result() for g in f)))
        lines.append('%s: %d chuỗi độ dài %d từ máy rỗng, %d sự kiện, 0 lệch' % (host, total, DEPTH, events))
        lines.append('%s: %d chuỗi ngẫu nhiên độ dài %d, %d sự kiện, 0 lệch' % (
            host, RANDOM_RUNS, RANDOM_LEN, r.result()[0]))
    hand_cases()
    lines.append('ca viết tay: %d chuỗi, %d hậu điều kiện của Err, 2 ca tay cầm, đều đúng' % (len(HAND), len(post_cases())))
    for (label, mut), rows in budget_cases().items():
        if mut is None:
            assert all(r == WANT_BUDGET for r in rows), (label, rows)
            lines.append('ngân sách, %s: hai thứ tự gọi cùng cho %s' % (label, ', '.join(WANT_BUDGET)))
    assert any(r != WANT_BUDGET for k, v in budget_cases().items() if k[1] for r in v), 'budget_now sống ở bốn ca'
    lazy, eager = damage_cost(20000, 80000), damage_cost(20000, 80000, eager=True)
    assert lazy <= 2 < eager, (lazy, eager)
    lines.append('damage, 20000 texture và 80000 cập nhật một texture: duyệt %.2f mục mỗi mục ghi (nén ngay: %.2f)' % (
        lazy, eager))
    alive = [m for m, k in zip(MUTANTS, dead) if not k]
    assert not alive, 'đột biến sống: %s' % alive
    lines.append('đột biến: %d/%d bị bắt' % (len(MUTANTS), len(MUTANTS)))
    KILLS.update(zip(MUTANTS, dead))
    return lines


KILLS = {}  # điền bởi `check`: đột biến -> (chuỗi phản ví dụ, sai lệch)


if __name__ == '__main__':
    if '--diag' in sys.argv:
        print('\n'.join(diag()))
    elif '--matrix' in sys.argv:
        for key, value in matrix().items():
            print(key, value)
    else:
        print('\n'.join(check()))
        for name, why in KILLS.items():
            print('%s | %s | %s' % (name, *why))
