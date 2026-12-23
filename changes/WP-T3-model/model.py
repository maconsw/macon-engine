# Mô hình tham chiếu của hợp đồng texture trong `Context` (changes/WP-T3.md mục 3, 6). Thuần CPU, không đọc mã Rust.
# Chạy: python3 -I -X utf8 changes/WP-T3-model/model.py [--check | --diag]
#
# Ba bên:
#  - `contract.py`: hậu điều kiện viết tay của từng ô (thao tác x trạng thái), nguồn của mọi bảng trong tài liệu;
#  - `Machine`: máy trạng thái tăng dần, cùng cấu trúc với thiết kế (thao tác chờ, hàng báo cáo, damage, mốc GPU);
#  - `Oracle`: chỉ giữ NHẬT KÝ các lời gọi và sự việc bên ngoài, tính mọi đại lượng bằng định nghĩa trên nhật ký. Nó tự
#    quyết kết quả của lời gọi, không nhận gì từ `Machine`.
# `--check`: hai bên khớp từng ô của hợp đồng, mỗi bên một lượt riêng; hai bên khớp nhau sau mỗi bước trên mọi chuỗi độ dài
# DEPTH của các thao tác trong `actions` tính từ máy rỗng, và trên RANDOM_RUNS chuỗi ngẫu nhiên; mọi ca viết tay đúng; mọi
# đột biến của `Machine` bị bắt bằng `Mismatch` (ngoại lệ khác là lỗi của bộ kiểm). Không dùng `assert`: `-O` bỏ nó.
import os
import random
import sys
from collections import Counter, deque, namedtuple
from concurrent.futures import ProcessPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import contract  # noqa: E402
from contract import BIG, CAP, DONE, FRAME, KILL, LOSE, NEW, SIZE, SMALL, TURN, UP  # noqa: E402

DEPTH = 4
RANDOM_RUNS = 500
WORKERS = 8
RANDOM_LEN = 40
SEED = 20261222
HOSTS = ('window', 'offscreen', 'headless')
STRIDE = 1000  # tay cầm = số bộ vẽ * STRIDE + ô; bộ vẽ số 0 có tay cầm bằng số ô
FOREIGN = STRIDE  # tay cầm ô 0 của bộ vẽ số 1
UPLOAD_CAP = 6 * SIZE  # MAX_PENDING_UPLOAD_BYTES thu nhỏ: 6 lần ghi; không ô nào của hợp đồng chạm tới
ATTEMPTS = ('frame', 'drop')  # lần thử vẽ có submit; lần thử bị bỏ trước submit
FAIL_TO_ERR = {'OutOfMemory': 'Budget', 'Validation': 'Device', 'DeviceLost': 'DeviceLost'}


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


class Reports:
    """Hàng báo cáo: huỷ để lại bia mộ, duyệt để bỏ khi bia mộ chiếm ít nhất nửa hàng. Mỗi báo cáo có số thứ tự: một lượt dừng
    theo số đó, không theo số phần tử, vì nén giữa lượt làm số phần tử đổi."""

    def __init__(self, lazy=False):
        self.items, self.dead, self.seq, self.lazy = deque(), set(), 0, lazy

    def push(self, i):
        self.seq += 1
        self.items.append((self.seq, i))

    def remove(self, i):
        self.dead.add(i)
        self.shrink()

    def shrink(self):
        if self.dead and not self.lazy and 2 * len(self.dead) >= len(self.items):
            self.items = deque((n, i) for n, i in self.items if i not in self.dead)
            self.dead = set()

    def pop(self, last):
        """Báo cáo đầu tiên có số thứ tự tới `last`, hoặc None."""
        while self.items and self.items[0][0] <= last:
            i = self.items.popleft()[1]
            if i in self.dead:
                self.dead.remove(i)
                continue
            self.shrink()
            return i
        return None

    def live(self):
        return [i for _n, i in self.items if i not in self.dead]


class Machine:
    def __init__(self, host='window', adapter=True, mut=None, rid=0):
        self.host, self.adapter, self.mut, self.rid = host, adapter, mut, rid
        self.renderer = host in ('window', 'offscreen')
        self.tex, self.queue, self.damage = [], Reports(mut == 'reports_never_compact'), DamageList(lazy=mut == 'damage_never_compacts')
        self.pending = []  # (byte, mốc) của texture đã huỷ
        self.uploads = []  # (byte, mốc) của lần ghi mà engine chưa biết GPU đã chép xong
        self.issued = self.done = self.frames = self.waits = 0
        self.lost = self.noted = False  # đã mất; engine đã ghi nhận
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
        """GPU xong mọi submit và callback của chúng đã chạy; engine CHƯA biết. Byte chỉ về ở `poll`."""
        self.done = self.issued
        if self.mut == 'done_is_processed':
            self.poll()

    def poll(self):
        """Engine đọc ô tiến độ rồi bảo trì sổ, không chờ (`TextureStore::drain_progress`)."""
        self.noted = self.noted or self.lost
        done = 10 ** 9 if self.lost else self.done
        if self.pending or self.mut != 'upload_only_with_release':
            self.uploads = [] if self.mut == 'upload_one_bucket' and done else [(b, m) for b, m in self.uploads if m > done]
        self.pending = [(b, m) for b, m in self.pending if m > done]

    def wait(self):
        self.issued += 1
        self.done = self.issued
        self.waits += 1
        self.poll()
        self.uploads = []

    def upload(self):
        """Trước một lần ghi: tổng sẽ vượt trần thì rút tiến độ, vẫn vượt mới chờ GPU. Lần ghi chờ submit KẾ TIẾP."""
        def over():
            waiting = sum(b for b, _ in self.uploads)
            return 0 < waiting and waiting + SIZE > UPLOAD_CAP
        if over() and self.mut != 'upload_waits_before_poll':
            self.poll()
        if over():
            self.wait()
        self.uploads.append((SIZE, self.issued + 1))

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
                self.queue.push(i)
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
            return 'DeviceLost' if self.mut == 'no_renderer_is_lost' else 'Device'
        if not self.renderer:
            if not creates and self.mut != 'query_creates':
                return 'InvalidHandle'
            if not self.adapter:
                return 'NoAdapter'
            self.renderer = True
        if self.lost and (writes or self.mut == 'read_notes_loss'):  # lần đầu thấy mất device thì sổ được báo và trả khoản chờ
            self.poll()
        return ('Device' if self.mut == 'lost_is_device' else 'DeviceLost') if self.lost else None

    # --- API; trả ('Ok', giá trị) hoặc ('Err', loại)
    def create(self, res=None):
        err = self.guard(True)
        if err:
            return ('Err', err)
        if self.mut == 'wait_before_poll' and self.used() + SIZE > self.budget and self.pending:
            self.wait()
        if self.used() + SIZE > self.budget:
            self.poll()
        back = sum(b for b, _ in self.pending)
        if self.used() + SIZE > self.budget and back and self.used() - back + SIZE <= self.budget:
            self.wait()
        if self.used() + SIZE > self.budget:
            if self.mut == 'refused_drops_renderer':
                self.renderer = self.host != 'headless' or len(self.tex) > 0
            return ('Err', 'Budget')
        self.upload()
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
        self.upload()
        self.tex[i].out.append(res)
        self.bump(i)
        self.lost = self.lost or res == 'DeviceLost'
        return ('Ok', None)

    def destroy(self, h):
        if self.host == 'none':
            return ('Err', 'Device')
        if self.mut == 'dead_destroy_notes_loss' and self.lost:
            self.poll()
        i = self.slot(h)
        if i is None:  # kiểm tay cầm trước: không ghi nhận mất device
            return ('Err', 'InvalidHandle')
        t = self.tex[i]
        t.alive = False
        if t.queued and self.mut not in ('destroy_keeps_report', 'event_after_destroy'):
            self.queue.remove(i)
        self.pending.append((SIZE, self.issued + (0 if self.mut == 'early_release' else 1)))
        if t.born == self.frames and self.mut != 'destroy_always_records':  # sinh sau lần lấy damage trước: bỏ hết mục
            self.damage.remove(i, t.dmg)
        else:
            self.bump(i)
            if self.mut == 'destroy_drops_waiting':
                self.damage.cut(i, t.dmg - 1)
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
        if fail == 'DeviceLost' and self.mut == 'blocking_lost_is_device':
            return ('Err', 'Device')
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

    def frame(self, submits=True):
        """Lần thử vẽ, ở mọi máy chủ: rút tiến độ, phân giải, RỒI MỚI lấy damage (D3), một submit có mốc. Báo cáo chờ lượt
        phát. Offscreen và headless còn chờ GPU; khung đầu của headless dựng bộ vẽ. `submits=False`: lần thử bị bỏ trước
        submit, không cấp mốc và không chờ GPU."""
        self.renderer = self.renderer or self.host == 'headless' and self.adapter
        if self.mut != 'frame_skips_drain':
            self.poll()
        early = self.damage.take() if self.mut == 'damage_before_settle' else None
        if self.host != 'window' or self.mut != 'window_skips_settle':
            self.resolve()
        if self.mut == 'frame_drops_reports':
            while (i := self.queue.pop(self.queue.seq)) is not None:
                self.tex[i].queued = False
        taken = self.damage.take() if early is None else early
        self.frames += 1
        for t in self.tex:
            t.dmg = 0
        if not self.lost and self.renderer and (submits or self.mut == 'drop_counts_as_submit'):
            self.issued += 1
            if self.host != 'window':
                self.done = self.issued
                self.poll()
        return set(taken)

    def turn(self, react=None):
        """Hết sự kiện: áp ngân sách, rút tiến độ, phân giải, phát báo cáo CÓ SẴN lúc bắt đầu lượt, với trạng thái LÚC PHÁT."""
        if self.next_budget is not None:
            self.budget, self.next_budget = self.next_budget, None
        self.poll()
        self.resolve()
        if self.mut == 'turn_takes_damage':
            self.damage.take()
        out, last = [], self.queue.seq
        stale = [t.status() for t in self.tex] if self.mut == 'event_status_is_stale' else None
        while (i := self.queue.pop(self.queue.seq if self.mut == 'drain_until_empty' else last)) is not None:
            t = self.tex[i]
            t.queued = False
            if (not t.alive and self.mut != 'event_after_destroy') or t.out:
                continue
            out.append((i, stale[i] if stale else t.status()))
            if react:
                react(*out[-1])
                if self.mut == 'drain_until_empty':
                    self.resolve()
        return out


Entry = namedtuple('Entry', 'kind i res acc short wait')  # texture, lỗi tiêm, được nhận, thiếu chỗ, phải chờ GPU
WRITES = ('create', 'create_blocking', 'update', 'update_blocking')
BLOCKING = ('create_blocking', 'update_blocking')


def fact(f):
    """Câu trả lời chỉ phụ thuộc nhật ký: nhớ lại tới lần ghi kế tiếp."""
    def ask(self, *args):
        key = f.__name__, args
        if key not in self.known:
            self.known[key] = f(self, *args)
        return self.known[key]
    return ask


class Oracle:
    """Định nghĩa trên nhật ký, không có trạng thái dồn. Mỗi hàm trả lời một câu về lịch sử; `n` là vị trí trong nhật ký."""

    def __init__(self, host='window', adapter=True):
        self.host, self.adapter, self.log, self.known = host, adapter, [], {}

    def add(self, kind, i=None, res=None, acc=True, short=False, wait=False):
        self.known = {}
        self.log.append(Entry(kind, i, res, acc, short, wait))

    def where(self, *kinds):
        return [n for n, e in enumerate(self.log) if e.kind in kinds]

    @fact
    def drawn(self):
        """Có bộ vẽ (H1): headless có từ lời gọi tạo hay khung đầu tiên, kể cả khi lời gọi đó rồi bị từ chối."""
        if self.host == 'headless':
            return self.adapter and bool(self.where('create', 'create_blocking', *ATTEMPTS))
        return self.host != 'none'

    # --- mất device
    @fact
    def loss(self):
        """Lúc mất: sự việc bên ngoài, hoặc giữa một lời gọi đã được nhận."""
        return next((n for n, e in enumerate(self.log) if e.kind == 'lose' or e.acc and e.res == 'DeviceLost'), None)

    @fact
    def notes(self):
        """Các lúc engine ghi nhận mất device (L3)."""
        lost = self.loss()
        if lost is None:
            return []
        seen = [n for n in self.where('turn', *ATTEMPTS, *WRITES) if n > lost or n == lost and self.log[n].kind in BLOCKING]
        return seen + [n for n in self.where('destroy') if n > lost and self.log[n].acc]

    # --- texture
    @fact
    def ids(self):
        return range(sum(e.acc for e in self.log if e.kind in ('create', 'create_blocking')))

    @fact
    def ops(self, i):
        return [n for n, e in enumerate(self.log) if e.kind in WRITES and e.i == i and e.acc]

    @fact
    def death(self, i):
        """Ứng dụng huỷ, hoặc bản tạo blocking hỏng tự huỷ."""
        return next((n for n, e in enumerate(self.log) if e.i == i and e.acc and (
            e.kind == 'destroy' or e.kind == 'create_blocking' and e.res)), None)

    @fact
    def settled(self, i, n):
        """Lúc thao tác nhận ở `n` được phân giải: chính lời gọi nếu blocking, hoặc lần phân giải đầu tiên sau đó."""
        if self.log[n].kind in BLOCKING:
            return n
        dead = self.death(i)
        for k in range(n + 1, len(self.log) if dead is None else dead):
            e = self.log[k]
            if e.kind in ('turn', *ATTEMPTS) or e.kind == 'update_blocking' and e.i == i and e.acc:
                return k
        return None

    def error(self, i, n):
        """L2: lỗi tới trước. Lỗi của error scope tới cùng lời gọi; mất device chỉ tính khi tới trước lúc phân giải."""
        if self.log[n].res:
            return self.log[n].res
        lost = self.loss()
        return 'DeviceLost' if lost is not None and lost <= self.settled(i, n) else None

    @fact
    def waiting(self, i):
        return [n for n in self.ops(i) if self.settled(i, n) is None]

    @fact
    def failure(self, i):
        """(lúc phân giải, lỗi) của thao tác hỏng đầu tiên theo thứ tự NHẬN."""
        done = ((self.settled(i, n), self.error(i, n)) for n in self.ops(i) if self.settled(i, n) is not None)
        return next((x for x in done if x[1]), (None, None))

    def content(self, i):
        fail = self.failure(i)[1]
        return 'Pending' if self.waiting(i) else 'Failed(%s)' % fail if fail else 'Ready'

    def revision(self, i):
        return len(self.ops(i)) + (self.failure(i)[1] is not None) + (self.death(i) is not None)

    def owes(self, i):
        """Có thao tác phân giải xong sau sự kiện gần nhất của texture còn sống, và không còn thao tác nào chờ."""
        told = max((n for n in self.where('told') if self.log[n].i == i), default=-1)
        return self.death(i) is None and not self.waiting(i) and any(self.settled(i, n) > told for n in self.ops(i))

    # --- damage
    def records(self, i, since, until):
        """Số lần revision đổi mà lần vẽ ở `since` chưa lấy, tính tới `until`; 0 nếu cả đời texture nằm trong khoảng đó."""
        dead, failed = self.death(i), self.failure(i)[0]
        if self.ops(i)[0] > since and dead is not None and dead <= until:
            return 0
        return sum(since < n <= until for n in self.ops(i) + [k for k in (dead, failed) if k is not None])

    def damage(self):
        """Số mục còn giữ của mỗi texture (D2): mục thứ CAP + 2 chỉ để lại chính nó, rồi đếm tiếp; mục huỷ luôn được thêm."""
        since, out = max(self.where(*ATTEMPTS), default=-1), {}
        for i in self.ids():
            if total := self.records(i, since, len(self.log)):
                dead = self.death(i)
                last = dead is not None and dead > since
                out[i] = (total - last - 1) % (CAP + 1) + 1 + last if total > last else 1
        return out

    def taken(self):
        """Damage mà lần vẽ cuối đã lấy."""
        since, until = ([-1] + self.where(*ATTEMPTS))[-2:]
        return {i for i in self.ids() if self.records(i, since, until)}

    # --- byte
    @fact
    def returned(self, at):
        """B1, U1: sau việc ở `at` (huỷ hay ghi) có một submit, GPU xong nó, rồi engine rút tiến độ; hoặc engine chờ GPU; hoặc
        ghi nhận mất device. Lần thử vẽ bị bỏ trước submit không phải submit."""
        lost = self.loss()
        if any(n >= at for n in self.notes()) or any(e.wait for e in self.log[at + 1:]):
            return True
        submit = next((n for n in self.where('frame') if n > at and (lost is None or n < lost)), None)
        if submit is None or self.host != 'window':
            return submit is not None
        done = next((n for n in self.where('gpu_done') if n > submit), None)
        return done is not None and any(e.kind in ('turn', *ATTEMPTS) or e.short for e in self.log[done + 1:])

    def uploading(self):
        """Byte upload chờ: mọi lần ghi được nhận, kể cả của texture đã huỷ."""
        return SIZE * sum(e.acc and not self.returned(n) for n, e in enumerate(self.log) if e.kind in WRITES)

    def live(self):
        return SIZE * sum(self.death(i) is None for i in self.ids())

    def pending(self):
        return SIZE * sum(self.death(i) is not None and not self.returned(self.death(i)) for i in self.ids())

    def budget(self):
        last = max(self.where('turn'), default=-1)
        return next((e.i for e in reversed(self.log[:last + 1]) if e.kind == 'budget'), BIG)

    # --- lời gọi: tự quyết kết quả rồi ghi nhật ký
    def refusal(self, kind, i):
        """Lý do từ chối, theo thứ tự ưu tiên của mục 3; None là được nhận."""
        drawn = self.drawn()
        dead = i is None or i not in self.ids() or self.death(i) is not None
        checks = [(self.host == 'none', 'Device')]
        if kind in ('create', 'create_blocking'):
            checks += [(not drawn and not self.adapter, 'NoAdapter'), (self.loss() is not None, 'DeviceLost'),
                       (self.live() + SIZE > self.budget(), 'Budget')]
        else:
            checks += [(not drawn, 'InvalidHandle'), (kind != 'destroy' and self.loss() is not None, 'DeviceLost'),
                       (dead, 'InvalidHandle')]
            if kind in ('update', 'update_blocking') and not dead:
                checks += [(self.failure(i)[1] is not None, 'InvalidHandle'), (len(self.waiting(i)) >= CAP, 'Budget')]
        return next((err for bad, err in checks if bad), None)

    def during(self, ask, short, wait):
        """Câu trả lời của `ask` giữa lời gọi, sau lần rút tiến độ (`short`) hay lần chờ GPU (`wait`) nằm trong nó."""
        self.add('drain', short=short, wait=wait)
        got = ask()
        self.log.pop()
        self.known = {}
        return got

    def crowded(self, short, wait):
        """Còn byte upload chờ và thêm một lần ghi thì vượt trần."""
        waiting = self.during(self.uploading, short, wait)
        return 0 < waiting and waiting + SIZE > UPLOAD_CAP

    def call(self, kind, *args):
        """Cùng chữ ký và dạng kết quả với `Machine`: ('Ok', giá trị) hoặc ('Err', loại)."""
        i, res = (None, *args) if kind.startswith('create') else (*args, None)[:2]
        why = self.refusal(kind, i)
        if kind == 'status':
            return ('Err', why) if why else ('Ok', self.content(i))
        short = wait = False
        if kind in ('create', 'create_blocking'):
            i = len(self.ids())
            if why in (None, 'Budget'):
                room = self.budget() - self.live() - SIZE
                short = self.pending() > room
                wait = why is None and self.during(self.pending, short, False) > room
        if why is None and kind in WRITES and self.crowded(short, wait):
            short, wait = True, wait or self.crowded(True, wait)
        self.add(kind, i, res, why is None, short, wait)
        if why:
            return ('Err', why)
        fail = self.failure(i)[1] if kind in BLOCKING else None
        return ('Err', FAIL_TO_ERR[fail]) if fail else ('Ok', i if kind.startswith('create') else None)


REACTIONS = {'destroy_other': ('destroy', 1), 'update_self': ('update', 0, None), 'block_other': ('update_blocking', 1, None),
             'fail_other': ('update_blocking', 1, 'OutOfMemory')}


class Run:
    """Một chuỗi: đưa cùng thao tác cho hai bên, so sau mỗi bước."""

    def __init__(self, host, mut=None):
        self.m, self.o, self.events = Machine(host, mut=mut), Oracle(host), 0

    def same(self, what, got, want):
        if got != want:
            raise Mismatch('%s: máy %r, oracle %r; %r' % (what, got, want, [tuple(e[:4]) for e in self.o.log]))

    def frozen(self):
        """Mọi thứ một lời gọi bị từ chối không được đổi (R1; byte chờ trả là ngoại lệ, so riêng)."""
        m = self.m
        return [(t.alive, list(t.out), t.fail, t.rev, t.queued) for t in m.tex], m.queue.live(), m.damage.live(), m.frames

    def call(self, kind, *args):
        before, held, notes = self.frozen(), self.m.used(), len(self.o.log)
        got, want = getattr(self.m, kind)(*args), self.o.call(kind, *args)
        self.same(kind, got, want)
        if not self.o.log[notes].acc:
            self.same('bị từ chối mà đổi trạng thái', self.frozen(), before)
            if self.m.used() > held:
                raise Mismatch('bị từ chối mà byte tăng')
        return got

    def step(self, a, check=True):
        """Một thao tác trên cả hai bên; trả kết quả của máy."""
        m, o, kind, got = self.m, self.o, a[0], None
        if kind == 'turn':
            got = self.turn(a[1])
        elif kind in ATTEMPTS:
            got = m.frame(submits=kind == 'frame')
            o.add(kind)
            self.same('damage', got, o.taken())
        elif kind == 'gpu_done':
            m.gpu_done()
            o.add(kind)
        elif kind == 'lose':
            m.lost = True
            o.add(kind)
        elif kind == 'budget':
            m.set_budget(a[1])
            o.add(kind, a[1])
        else:
            got = self.call(*a)
        if check:
            self.check()
        return got

    def turn(self, reaction):
        """Thứ tự giữa các texture trong một lượt không thuộc hợp đồng: oracle chỉ kiểm tập sự kiện và trạng thái lúc phát."""
        o, seen = self.o, []
        o.add('turn')
        owed = {i for i in o.ids() if o.owes(i)}

        def react(i, status):
            self.same('sự kiện', i in owed and i not in seen and o.owes(i), True)
            self.same('trạng thái sự kiện', status, o.content(i))
            seen.append(i)
            o.add('told', i)
            if reaction:
                kind, other, *res = REACTIONS[reaction]
                self.call(kind, i ^ other, *res)

        out = self.m.turn(react)
        self.events += len(out)
        self.same('số sự kiện', len(out), len(seen))
        self.same('sự kiện sót', [i for i in owed if i not in seen and o.owes(i)], [])
        return out

    def check(self):
        m, o = self.m, self.o
        lost, records, damage = o.loss() is not None, m.damage.live(), o.damage()
        self.same('số texture', len(m.tex), len(o.ids()))
        self.same('có bộ vẽ', m.renderer, o.drawn())
        last = max(o.where(*ATTEMPTS), default=-1)
        for i in o.ids():
            dead = o.death(i) is not None
            self.same('trạng thái', m.status(i), o.call('status', i))
            if not dead or o.death(i) > last > o.ops(i)[0]:
                self.same('revision', m.tex[i].rev, o.revision(i))
            # D2: lần tạo và mỗi thao tác chờ một mục; huỷ sau khi đã qua khung thêm đúng một mục.
            if records.count(i) > CAP + 1 + (1 if dead else 0):
                raise Mismatch('damage của texture vượt trần: %d' % i)
        self.same('damage chờ', dict(Counter(records)), damage)
        if len(m.damage.items) > 2 * len(records):
            raise Mismatch('damage vật lý lớn hơn hai lần phần còn giữ')
        self.same('byte', (SIZE * sum(t.alive for t in m.tex), sum(b for b, _ in m.pending)), (o.live(), o.pending()))
        self.same('byte upload', sum(b for b, _ in m.uploads), o.uploading())
        self.same('ghi nhận mất device', m.noted, lost and bool(o.notes()))
        self.same('số lần chờ GPU', m.waits, sum(e.wait for e in o.log))
        reports = m.queue.live()
        if len(set(reports)) != len(reports) or any(o.death(i) is not None for i in reports):
            raise Mismatch('báo cáo trùng hoặc của texture đã huỷ')  # vậy số báo cáo <= số texture CÒN SỐNG
        if len(m.queue.items) > 2 * len(reports):
            raise Mismatch('hàng báo cáo vật lý lớn hơn hai lần phần còn giữ')


def actions(run):
    n = len(run.m.tex)
    out = [('frame',), ('drop',), ('gpu_done',), ('lose',), ('turn', None), ('turn', 'destroy_other'), ('turn', 'update_self'),
           ('turn', 'block_other'), ('budget', 0), ('budget', SMALL), ('budget', BIG)]
    if not run.o.drawn():  # chưa có bộ vẽ thì chưa có device để mất hay việc để xong
        out = [a for a in out if a[0] not in ('lose', 'gpu_done')]
    if n < 4:
        out += [('create', r) for r in (None, 'OutOfMemory', 'DeviceLost')]
        out += [('create_blocking', r) for r in (None, 'Validation', 'DeviceLost')]
    for i in range(n):
        out += [('update', i, None), ('update', i, 'Validation'), ('destroy', i)]
        out += [('update_blocking', i, r) for r in (None, 'OutOfMemory', 'DeviceLost')]
    return out


def replay(host, seq, mut=None, known=0):
    """`known`: số bước đầu đã được kiểm ở lượt trước, chỉ chạy lại."""
    run = Run(host, mut)
    for n, a in enumerate(seq):
        run.step(a, n >= known)
    return run


def exhaustive(host, root, depth):
    """Mọi chuỗi độ dài `depth` có thao tác đầu là `actions(rỗng)[root]`; trả (số chuỗi, số sự kiện)."""
    total = events = 0
    stack = [[actions(Run(host))[root]]]
    while stack:
        seq = stack.pop()
        run = replay(host, seq, known=len(seq) - 1)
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
DROP = ('drop',)
OK, LOST, GONE = ('Ok', None), ('Err', 'DeviceLost'), ('Err', 'InvalidHandle')


def lost_case(res, told):
    return ('%s rồi mất device' % (res or 'thành công'), 'window', [
        (('create', res), (('Ok', 0), 'Pending', 1, 4, 0)), (LOSE, (None, LOST, 1, 4, 0)),
        (TURN, ([(0, 'Failed(%s)' % told)], LOST, 2, 4, 0)), (TURN, ([], LOST, 2, 4, 0))])


HAND = [
    lost_case(None, 'DeviceLost'), lost_case('OutOfMemory', 'OutOfMemory'), lost_case('Validation', 'Validation'),
    ('mất device giữa lời gọi', 'window', [
        (('create', 'DeviceLost'), (('Ok', 0), LOST, 1, 4, 0)), (TURN, ([(0, 'Failed(DeviceLost)')], LOST, 2, 4, 0))]),
    ('lỗi đầu tiên theo thứ tự nhận', 'window', [
        (NEW, None), (('update', 0, 'Validation'), (OK, 'Pending', 2, 4, 0)), (LOSE, None),
        (TURN, ([(0, 'Failed(DeviceLost)')], LOST, 3, 4, 0))]),
    ('lỗi cập nhật rồi mất device', 'window', [
        (NEW, None), (TURN, ([(0, 'Ready')], 'Ready', 1, 4, 0)), (('update', 0, 'Validation'), None), (LOSE, None),
        (TURN, ([(0, 'Failed(Validation)')], LOST, 3, 4, 0))]),
    ('đã báo trước khi mất device', 'window', [
        (('create', 'OutOfMemory'), None), (TURN, ([(0, 'Failed(OutOfMemory)')], 'Failed(OutOfMemory)', 2, 4, 0)),
        (LOSE, None), (TURN, ([], LOST, 2, 4, 0))]),
    ('offscreen: render phân giải lỗi, rồi mất device', 'offscreen', [
        (('create', 'Validation'), None), (FRAME, (None, 'Failed(Validation)', 2, 4, 0)), (LOSE, None),
        (TURN, ([(0, 'Failed(Validation)')], LOST, 2, 4, 0))]),
    ('cửa sổ: khung phân giải lần tạo hỏng, sự kiện ở lượt phát', 'window', [  # S1, I13 của WP-IMG
        (('create', 'Validation'), None), (FRAME, (None, 'Failed(Validation)', 2, 4, 0)),
        (TURN, ([(0, 'Failed(Validation)')], 'Failed(Validation)', 2, 4, 0)), (TURN, ([], 'Failed(Validation)', 2, 4, 0))]),
    ('cửa sổ: lần thử bị bỏ trước submit cũng phân giải', 'window', [
        (NEW, (('Ok', 0), 'Pending', 1, 4, 0)), (DROP, (None, 'Ready', 1, 4, 0)), (TURN, ([(0, 'Ready')], 'Ready', 1, 4, 0))]),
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
    ('lần thử vẽ bị bỏ trước submit không trả byte', 'window', [  # Codex r4
        (NEW, None), (KILL, None), (DROP, None), (DONE, None), (TURN, ([], GONE, None, 0, 4)), (FRAME, None), (DONE, None),
        (TURN, ([], GONE, None, 0, 0))]),
    ('offscreen: render lỗi trước submit không trả byte', 'offscreen', [
        (NEW, None), (KILL, None), (DROP, (None, GONE, None, 0, 4)), (DONE, None), (TURN, ([], GONE, None, 0, 4)),
        (FRAME, (None, GONE, None, 0, 0))]),
    ('offscreen: render chờ GPU nên byte về ngay', 'offscreen', [
        (NEW, None), (KILL, (OK, GONE, None, 0, 4)), (FRAME, (None, GONE, None, 0, 0))]),
    ('huỷ rồi mất device', 'window', [
        (NEW, None), (KILL, (OK, GONE, None, 0, 4)), (LOSE, (None, LOST, None, 0, 4)), (TURN, ([], LOST, None, 0, 0))]),
    ('lời gọi bị từ chối ghi nhận mất device', 'window', [
        (NEW, None), (KILL, None), (LOSE, (None, LOST, None, 0, 4)), (NEW, (LOST, LOST, None, 0, 0))]),
    ('mất device rồi huỷ', 'window', [
        (NEW, None), (TURN, None), (LOSE, (None, LOST, 1, 4, 0)), (KILL, (OK, LOST, None, 0, 0))]),
    ('huỷ tay cầm chết không ghi nhận mất device', 'window', [
        (NEW, None), (KILL, (OK, GONE, None, 0, 4)), (LOSE, (None, LOST, None, 0, 4)), (KILL, (GONE, LOST, None, 0, 4)),
        (('update', 0, None), (LOST, LOST, None, 0, 0))]),
    ('E4: cập nhật blocking texture đang chờ phát', 'window', [  # B phát ngay lượt này, trạng thái mới; phản ứng của B lên A để lượt sau
        (('create', 'Validation'), None), (NEW, None),
        (('turn', 'block_other'), ([(0, 'Failed(Validation)'), (1, 'Ready')], 'Failed(Validation)', 2, 8, 0)),
        (TURN, ([], 'Failed(Validation)', 2, 8, 0))]),
    ('E4: trạng thái lúc phát và báo cáo để lượt sau', 'window', [
        (NEW, None), (NEW, None), (('turn', 'fail_other'), ([(0, 'Ready'), (1, 'Failed(OutOfMemory)')], 'Failed(OutOfMemory)', 3, 8, 0)),
        (TURN, ([(0, 'Failed(OutOfMemory)')], 'Failed(OutOfMemory)', 3, 8, 0)), (TURN, ([], 'Failed(OutOfMemory)', 3, 8, 0))]),
    ('V10: số sự kiện mỗi bước', 'window', [
        (NEW, None), (TURN, ([(0, 'Ready')], 'Ready', 1, 4, 0)), (UP, None), (TURN, ([(0, 'Ready')], 'Ready', 2, 4, 0)),
        (UP, None), (UP, None), (UP, None), (TURN, ([(0, 'Ready')], 'Ready', 5, 4, 0)),
        (KILL, None), (TURN, ([], GONE, None, 0, 4)), (NEW, None), (('destroy', 1), None),
        (TURN, ([], GONE, None, 0, 8))]),
    ('headless: tạo bị từ chối vẫn để lại bộ vẽ', 'headless', [  # Codex r3
        (('budget', 0), (None, GONE)), (TURN, ([], GONE)), (NEW, (('Err', 'Budget'), GONE, None, 0, 0)),
        (LOSE, (None, LOST, None, 0, 0)), (('update', 0, None), (LOST, LOST)), (NEW, (LOST, LOST, None, 0, 0))]),
    ('headless: khung đầu dựng bộ vẽ', 'headless', [
        (FRAME, (None, GONE)), (LOSE, (None, LOST)), (NEW, (LOST, LOST, None, 0, 0))]),
]
CHURN = 40


def hand_cases(mut=None):
    for name, host, steps in HAND:
        run = Run(host, mut)
        for n, (a, want) in enumerate(steps):
            got = run.step(a)
            if want is None:
                continue
            m = run.m
            kind, value = m.status(0)
            run.same('trạng thái', (kind, value), run.o.call('status', 0))
            live, waiting = SIZE * sum(t.alive for t in m.tex), sum(b for b, _ in m.pending)
            seen = (got if a[0] not in ATTEMPTS else None, value if kind == 'Ok' else (kind, value), m.tex[0].rev if m.tex else None, live,
                    waiting)
            for g, w in zip(seen, want):
                if w is not None and g != w:
                    raise Mismatch('ca viết tay "%s", bước %d: có %r, cần %r' % (name, n + 1, seen, want))
    foreign_case(mut)
    churn_case(mut)
    upload_case(mut)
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


def churn_case(mut=None):
    """Codex r3: tạo blocking rồi huỷ, không lượt phát nào. Hàng báo cáo theo texture còn sống, không theo lịch sử."""
    for host in HOSTS:
        run = Run(host, mut)
        run.step(('create_blocking', None))  # texture 0 sống suốt: hàng luôn còn một báo cáo thật
        for i in range(1, CHURN + 1):
            run.step(('create_blocking', None))
            run.step(('destroy', i))
            if len(run.m.queue.items) > 2:
                raise Mismatch('ca viết tay "tạo rồi huỷ": %d báo cáo sau %d vòng' % (len(run.m.queue.items), i))
        if run.step(TURN) != [(0, 'Ready')]:
            raise Mismatch('ca viết tay "tạo rồi huỷ": sự kiện')


def upload_case(mut=None):
    """Codex r4: chỉ ghi, không huỷ texture nào. Có khung và GPU kịp thì không lần nào chờ, dù tổng ghi vượt trần nhiều lần."""
    def run_all(steps):
        run = Run('window', mut)
        run.step(NEW)
        for a in steps:
            run.step(a)
        return run.m.waits, sum(b for b, _ in run.m.uploads)
    rounds = 4 * UPLOAD_CAP // SIZE
    for what, steps, want in (
            ('mỗi khung một lần ghi', [UP, TURN, FRAME, DONE] * rounds + [TURN], (0, 0)),
            ('submit cũ không trả lần ghi mới', [FRAME, UP, DONE, TURN], (0, SIZE)),
            ('ghi mà không có khung', [UP, TURN] * (UPLOAD_CAP // SIZE), (1, SIZE)),
            ('lần thử bị bỏ không trả', [DROP, DONE, TURN], (0, SIZE))):
        got = run_all(steps)
        if got != want:
            raise Mismatch('ca viết tay "upload, %s": có %r, cần %r' % (what, got, want))


class MachineSide:
    """Một ô của hợp đồng nhìn từ `Machine`."""

    def __init__(self, host, mut=None):
        self.m = Machine(host, mut=mut)

    def act(self, a):
        m, kind = self.m, a[0]
        if kind in ('turn', 'frame', 'gpu_done'):
            return getattr(m, kind)()
        if kind == 'lose':
            m.lost = True
        elif kind == 'budget':
            m.set_budget(a[1])
        else:
            return getattr(m, kind)(*a[1:])

    def alive(self, i):
        return i is not None and i < len(self.m.tex) and self.m.tex[i].alive

    def revision(self, i):
        return self.m.tex[i].rev

    def totals(self):
        m = self.m
        return len(m.damage.live()), SIZE * sum(t.alive for t in m.tex), sum(b for b, _ in m.pending), m.waits

    def noted(self):
        return self.m.noted if self.m.lost else None


class OracleSide:
    """Cùng ô đó nhìn từ `Oracle`; không dùng `Machine`."""

    def __init__(self, host, mut=None):
        self.o = Oracle(host)

    def act(self, a):
        o, kind = self.o, a[0]
        if kind == 'turn':
            o.add('turn')
            told = [(i, o.content(i)) for i in o.ids() if o.owes(i)]
            for i, _s in told:
                o.add('told', i)
            return told
        if kind in ('frame', 'gpu_done', 'lose'):
            o.add(kind)
        elif kind == 'budget':
            o.add('budget', a[1])
        else:
            return o.call(*a)

    def alive(self, i):
        return i is not None and i in self.o.ids() and self.o.death(i) is None

    def revision(self, i):
        return self.o.revision(i)

    def totals(self):
        o = self.o
        return sum(o.damage().values()), o.live(), o.pending(), sum(e.wait for e in o.log)

    def noted(self):
        return bool(self.o.notes()) if self.o.loss() is not None else None


def shown(r):
    return r[1] if r[0] == 'Ok' and r[1] is not None else 'Ok' if r[0] == 'Ok' else 'Err(%s)' % r[1]


def cell(side, op, fault, state, mut=None):
    """`contract.Out` của một ô, tính bằng một bên."""
    host, setup, _why = contract.STATES[state]
    s = side(host, mut)
    for a in setup:
        s.act(a)
    creates, h = op.startswith('create'), FOREIGN if state == 'X' else 0
    was = s.revision(h) if s.alive(h) and not creates else 0
    before = s.totals()
    args = {'create': (fault,), 'create_blocking': (fault,), 'update': (h, fault), 'update_blocking': (h, fault), 'destroy': (h,),
            'read': (h,)}.get(op, ())
    got = s.act(('status' if op == 'read' else op,) + args)
    if creates:
        h = got[1] if got[0] == 'Ok' else None
    result = None if op in contract.ENGINE_OPS + ('turn',) else 'Ok' if creates and got[0] == 'Ok' else shown(got)
    gain = [b - a for a, b in zip(before, s.totals())]
    noted = s.noted()
    status = None if h is None else shown(s.act(('status', h)))
    rev = s.revision(h) - was if s.alive(h) else None
    told = got if op == 'turn' else s.act(TURN)
    return contract.Out(result, status, rev, gain[0], gain[1], gain[2], noted, dict(told).get(h), gain[3])


def contract_cells(mut=None, sides=(MachineSide, OracleSide)):
    """Từng ô của hợp đồng trên từng bên; trả số ô."""
    bad = contract.coverage_problems()
    if bad:
        raise Mismatch('; '.join(bad))
    for op, fault, state, row in contract.cells():
        for side in sides:
            got = cell(side, op, fault, state, mut)
            if got != row.out:
                raise Mismatch('ô %s × %s (%s): %s có %r, hợp đồng %r' % (state, op, fault, side.__name__, got, row.out))
    return len(contract.cells())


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


MUTANTS = ['no_coalescing', 'event_after_destroy', 'drain_until_empty', 'event_status_is_stale', 'turn_takes_damage',
           'damage_uncapped', 'damage_cap_plus_one', 'damage_never_compacts', 'destroy_always_records', 'early_release',
           'done_is_processed', 'frame_skips_drain', 'wait_before_poll', 'read_notes_loss', 'dead_destroy_notes_loss',
           'ready_bumps', 'failed_keeps_revision', 'last_failure', 'lost_is_ready', 'lost_overrides', 'resolve_at_call',
           'blocking_leaks', 'blocking_err_rolls_back', 'refused_bumps', 'budget_now', 'query_creates', 'ignores_owner',
           'destroy_keeps_report', 'reports_never_compact', 'refused_drops_renderer', 'destroy_drops_waiting',
           'drop_counts_as_submit', 'upload_only_with_release', 'upload_one_bucket', 'upload_waits_before_poll',
           'lost_is_device', 'blocking_lost_is_device', 'no_renderer_is_lost',
           'window_skips_settle', 'damage_before_settle', 'frame_drops_reports']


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
    for host in HOSTS:
        seq = fuzz(host, 400, mut)[1]
        if seq:
            seq = shrink(host, seq, mut)
            return '%s: %s' % (host, ' → '.join(map(show, seq))), mismatch(host, seq, mut)
    for name, cases in (('ca viết tay', hand_cases), ('ô hợp đồng', contract_cells)):
        try:
            cases(mut)
        except Mismatch as e:
            return name, str(e).split(':')[0]
    return None


def diag():
    """Gỡ lỗi: nhật ký ngắn nhất của mỗi loại lệch, thay vì dừng ở lệch đầu tiên."""
    rng, seen = random.Random(1), {}
    for n in range(1500):
        run = Run(HOSTS[n % 3])
        try:
            for _ in range(12):
                run.step(rng.choice(actions(run)))
        except Mismatch as e:
            key = run.m.host, str(e).split(':')[0].rstrip('0123456789 ')
            if key not in seen or len(str(e)) < len(seen[key]):
                seen[key] = str(e)
    return ['%s %s' % kv for kv in seen.items()] or ['diag: 0 lệch']


def need(ok, what):
    if not ok:
        raise Mismatch(what)


def check():
    """Các dòng kết quả; `Mismatch` khi có gì sai."""
    lines = []
    lines.append('hợp đồng: %d ô, Machine và Oracle khớp riêng từng ô' % contract_cells())
    with ProcessPoolExecutor(WORKERS) as pool:
        full = [[pool.submit(exhaustive, h, n, DEPTH) for n in range(len(actions(Run(h))))] for h in HOSTS]
        rand = [pool.submit(fuzz, h, RANDOM_RUNS) for h in HOSTS]
        dead = dict(zip(MUTANTS, pool.map(killed, MUTANTS)))
    for host, f, r in zip(HOSTS, full, rand):
        total, events = (sum(x) for x in zip(*(g.result() for g in f)))
        lines.append('%s: %d chuỗi độ dài %d từ máy rỗng, %d sự kiện, 0 lệch' % (host, total, DEPTH, events))
        lines.append('%s: %d chuỗi ngẫu nhiên độ dài %d, %d sự kiện, 0 lệch' % (
            host, RANDOM_RUNS, RANDOM_LEN, r.result()[0]))
    hand_cases()
    lines.append('ca viết tay: %d chuỗi, 2 ca tay cầm, 4 ca upload, %d vòng tạo rồi huỷ, đều đúng' % (len(HAND), CHURN))
    budgets = budget_cases()
    for (label, mut), rows in budgets.items():
        if mut is None:
            need(all(r == WANT_BUDGET for r in rows), 'ngân sách %s: %r' % (label, rows))
            lines.append('ngân sách, %s: hai thứ tự gọi cùng cho %s' % (label, ', '.join(WANT_BUDGET)))
    need(any(r != WANT_BUDGET for k, v in budgets.items() if k[1] for r in v), 'budget_now sống ở bốn ca')
    lazy, eager = damage_cost(20000, 80000), damage_cost(20000, 80000, eager=True)
    need(lazy <= 2 < eager, 'chi phí nén damage: %r' % ((lazy, eager),))
    lines.append('damage, 20000 texture và 80000 cập nhật một texture: duyệt %.2f mục mỗi mục ghi (nén ngay: %.2f)' % (
        lazy, eager))
    KILLS.update((m, why) for m, why in dead.items() if why)
    lines.append('đột biến: %d/%d bị bắt' % (len(KILLS), len(MUTANTS)))
    need(len(KILLS) == len(MUTANTS), 'đột biến sống: %s' % [m for m in MUTANTS if m not in KILLS])
    return lines


KILLS = {}  # điền bởi `check`: đột biến -> (chuỗi phản ví dụ, sai lệch)


if __name__ == '__main__':
    if '--diag' in sys.argv:
        print('\n'.join(diag()))
    else:
        print('\n'.join(check()))
        for name, why in KILLS.items():
            print('%s | %s | %s' % (name, *why))
