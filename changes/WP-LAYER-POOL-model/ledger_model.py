# Mô hình sổ của pool ở pb2 (WP-LAYER-POOL 3.3.4, #179): MỌI nơi đọc byte pool / ngân sách (bảng B2) đọc qua một hàm
# `accounted()`; byte ô đã thả nằm ở `pending_release` tới khi GPU xong submit cuối của ô (Q-P5). Cục bộ, không ghi tệp,
# seed cố định. Chạy: python -I -B -X utf8 changes/WP-LAYER-POOL-model/ledger_model.py (kết quả in ra phải trùng từng dòng
# khối A.4 của WP-LAYER-POOL.md; check_plan.py kiểm điều đó và chạy các đột biến ở cuối tệp này).
#
# Hai phía độc lập:
#  - "cài đặt": `Pool` giữ bộ đếm sổ CỘNG DỒN theo thao tác (held, reserved, pending, phần `R`), như `ResourceLedger`;
#    mỗi nơi đọc của bảng B2 là một hàm `r_*` viết theo công thức MỚI của kế hoạch (đột biến: công thức cũ).
#  - "oracle": tính lại từ mảng ô (`Slot`) sau MỌI thao tác, không qua bộ đếm: tổng, phần `R` sống (gồm `R` đang
#    `Pending(HeldGrant)`), phần còn lại, và byte thực sự rời sổ khi thả (thả thử trên bản sao rồi đọc lại). Oracle
#    KHÔNG gọi hàm số học của cài đặt (`sat_*`, `chk_sub`, `admission`): kết quả `u64` bão hoà viết bằng `max(0, ...)`
#    trên số nguyên Python, cộng một bảng ca viết tay (`TEXTURE_BUDGET_CASES`) đọc từ mã Rust.
# Đẳng thức `total == scene + others` và mọi nơi đọc được kiểm ở mọi trạng thái của bộ ngẫu nhiên, kể cả giữa các lần
# kiểm của một lần thử, giữa evict_idle và commit, khi có ô Pending(HeldGrant) và khi `R` vừa tạo chưa commit. Nơi đọc
# phụ thuộc ngân sách (`texture_budget`, `hard_fits`) được kiểm ở MỖI trạng thái với nhiều mức ngân sách, gồm mức BẰNG và
# THẤP HƠN phần đang giữ (Codex r4: `texture_budget` phải ra 0, không âm).
#
# Phép số học theo đúng mã Rust (bảng B2 của kế hoạch ghi tệp:dòng): `u64::saturating_add`/`saturating_sub` ⇒ `sat_add`/
# `sat_sub`, `checked_sub` ⇒ `chk_sub` (None khi âm). Python không tràn số nên `sat_add` chỉ khác `+` ở trần `u64`.
#
# Mỗi `assert` mang nhãn của nơi đọc (vd. `[B2 hard_fits]`); check_plan.py đòi mỗi đột biến bị đúng nhãn đó bắt.
#
# E1 "bảo trì trả byte" (Codex r6): byte trả của một lượt rút ô tiến độ là kết quả của MỘT `maintain` sau mọi
# `note_completed` của lượt (`drain`), và việc vòng lặp làm với E1 (xin khung, hẹn, không, trùng) do máy trạng thái retry
# THẬT của `retry_model.py` (bảng R-E, A.2) quyết định, không do ca kiểm tự đếm.
import copy
import os
import random
import sys

# `-I` không đưa thư mục của tệp vào sys.path; đột biến chạy qua stdin với cwd = thư mục này (check_plan.py).
sys.path.insert(0, os.path.dirname(os.path.abspath(globals().get('__file__', 'ledger_model.py'))))
sys.dont_write_bytecode = True  # không sinh `__pycache__` khi nhập `retry_model`, kể cả khi chạy thiếu `-B` (Codex r8)
import retry_model as rm  # noqa: E402

R_BYTES = 1920 * 1080 * 4  # `R` 1920 × 1080, 4 byte/px
T_BYTES = 600 * 450 * 4  # target lớp 600 × 450
OUTSIDE = 1_000_000  # phần giữ ngoài pool (cố định + texture ứng dụng), không đổi trong mô hình
FIXED = 600_000  # phần cố định (trong OUTSIDE)
MAX = 40_000_000
U64_MAX = 2 ** 64 - 1


def sat_add(a, b):
    """`u64::saturating_add`."""
    return min(a + b, U64_MAX)


def sat_sub(a, b):
    """`u64::saturating_sub`: 0 khi `b > a` (Codex r4: bản trước trừ thường, `texture_budget` ra số âm)."""
    return a - b if a >= b else 0


def chk_sub(a, b):
    """`u64::checked_sub`: None khi `b > a`."""
    return a - b if a >= b else None


def admission(held, scene, demand):
    """`Accounting::admission` (`resource/mod.rs:337-356`, `totals` `:394-405`) với `reserved_gpu` = 0, không instance,
    CPU vừa: `gpu = held ⊕ demand`; Fits khi `gpu ≤ max` và `gpu ⊕ scene ≤ max`, FitsAfterShed khi chỉ vế đầu."""
    gpu = sat_add(held, demand)
    if gpu > MAX:
        return 'NoFit'
    return 'Fits' if sat_add(gpu, scene) <= MAX else 'FitsAfterShed'


class Slot:
    def __init__(self, sid, size, owner, epoch):
        self.sid, self.size, self.owner = sid, size, owner  # owner: 'scene' (R) hoặc 'transient'
        self.epoch = epoch  # thế hệ device lúc cấp chỗ (`LiveEntry::epoch`, `Parts.epoch` của `State::reserve`)
        self.state = 'grant'  # 'grant' = Pending(HeldGrant) (byte ở reserved), 'live' = Committed, 'releasing'
        self.use = 'inuse'  # 'inuse' | 'idle' (chỉ ô tạm)
        self.pinned = True
        self.last_submit = None  # submit lớn nhất đã dùng ô; None: chưa submit lần nào
        self.release_at = None  # submit mà GPU phải xong để byte rời sổ


class Pool:
    """Pool + sổ của pool (pb2). Bộ đếm sổ cộng dồn; mọi nơi đọc đi qua `accounted()`."""

    def __init__(self):
        self.slots, self.next_id = {}, 0
        self.held = self.reserved = self.pending = 0
        self.scene_reserved = self.scene_held = 0  # phần của mục `SceneTarget` còn sống
        self.scene_id = None
        # Tiến độ GPU như `GpuProgress` (`resource/ledger.rs:497`): thế hệ device hiện tại và submit cuối đã xong CỦA thế hệ
        # đó; `submits` đếm submit của device hiện tại (device mới bắt đầu lại từ 0, nên chỉ số trùng chỉ số device cũ).
        self.epoch = self.submits = self.completed = 0
        # Nhật ký dữ kiện cho oracle (không phải trạng thái quyết định): mỗi ô vào releasing (sid, thế hệ, submit cuối, cỡ)
        # và mỗi báo hoàn tất nhận được (thế hệ, submit).
        self.release_log, self.callbacks = [], []
        # Đường callback → sổ (3.3.3, Codex r5): wgpu chỉ chạy callback `on_submitted_work_done` trong `submit`/`poll` của
        # luồng gọi (`wgpu-core-31.0.1/src/device/queue.rs:1890`: `submit` gọi `device.maintain(PollType::Poll)`), nên
        # việc GPU đã xong (`fired`, chưa chạy callback) khác việc callback đã chạy (`mailbox`: callback chỉ ghi vào ô tiến
        # độ dùng chung, không chạm sổ), khác nữa việc chủ sổ đã rút ô đó vào sổ (`drain`, ở mốc bảo trì).
        self.fired, self.mailbox = [], []
        # "Sự thật GPU" cho bộ kiểm hẹn bảo trì (`check_mt`, Q-P16): submit lớn nhất GPU thật sự đã xong, theo thế hệ. Chỉ
        # `gpu_finish` ghi; không thao tác nào của sổ đọc nó (sổ chỉ biết báo hoàn tất đã rút).
        self.truth = {}
        # Mất device (Codex r7): `health` là `GpuHealth` dùng chung với callback (chỉ ca hẹn bảo trì đặt); `lost_queued` =
        # số callback mất device chờ `poll` kế tiếp của chủ sổ (native); `lost_calls` đếm `device_lost` của sổ (bộ kiểm).
        self.health, self.lost_queued, self.lost_calls = None, 0, 0

    # ---- thao tác của pool (mỗi thao tác sổ ở đúng một chỗ, 3.3.3) ----
    def create(self, size, owner):
        s = Slot(self.next_id, size, owner, self.epoch)
        self.next_id += 1
        self.slots[s.sid] = s
        self.reserved += size  # try_reserve ⇒ Pending(HeldGrant)
        if owner == 'scene':
            self.scene_reserved += size
            self.scene_id = s.sid
        return s.sid

    def acquire(self, size):
        for s in self.slots.values():
            if (s.owner == 'transient' and s.use == 'idle' and s.state != 'releasing' and s.size == size
                    and s.epoch == self.epoch):  # texture của device đã mất không được dùng lại
                s.use, s.pinned = 'inuse', True
                return s.sid
        return self.create(size, 'transient')

    def ensure_scene(self):
        if self.scene_id is None:
            return self.create(R_BYTES, 'scene')
        self.slots[self.scene_id].pinned = True
        return self.scene_id

    def gpu_finish(self, k):
        """GPU (device hiện tại) xong tới submit `k`; callback của các submit đó chờ `poll`/`submit` kế tiếp."""
        self.fired.append((self.epoch, min(k, self.submits)))
        self.truth[self.epoch] = max(self.truth.get(self.epoch, 0), min(k, self.submits))

    def poll(self):
        """`device.poll(PollType::Poll)` không chặn (hoặc phần triage trong `queue.submit`): callback đã đến hạn chạy,
        mỗi callback chỉ ghi (thế hệ, submit) vào ô tiến độ dùng chung; callback mất device đến hạn chỉ đặt cờ
        (`GpuHealth::record_lost`), không chạm sổ."""
        if self.health is not None:
            self.health.trace.append(('poll', self.health.flag))  # nhật ký cho bộ kiểm: cờ đã bật TRƯỚC lần `poll` này?
        self.mailbox += self.fired
        self.fired = []
        for _ in range(self.lost_queued):
            self.health.record_lost()
        self.lost_queued = 0

    def drain(self):
        """Chủ sổ (luồng của bộ vẽ) rút ô tiến độ ở mốc bảo trì (3.3.3, Codex r6): `ResourceLedger::note_completed(thế hệ,
        submit)` cho TỪNG báo (`resource/ledger.rs:1146`: chỉ ghi, không trả byte), rồi MỘT lần `ResourceLedger::maintain()`
        (`:1158`, `State::maintain` `:975`, hàm duy nhất trả byte). Trả byte của lần bảo trì đó = mọi byte mà các báo vừa
        rút làm rời sổ (> 0 ⇒ E1). Không gọi `complete_up_to` (`:1151` = ghi + bảo trì, trả byte của RIÊNG lần bảo trì
        đó) từng báo rồi giữ kết quả lần cuối: lần bảo trì có byte có thể là lần giữa, các lần sau trả 0 (đột biến PP-50)."""
        for epoch, k in self.mailbox:
            self.note_completed(epoch, k)
        self.mailbox = []
        return self.maintain()

    def submit(self):
        self.poll()  # `queue.submit` triage callback của submit trước (wgpu-core `queue.rs:1890`)
        self.submits += 1
        for s in self.slots.values():
            if s.pinned and s.state != 'releasing':
                s.last_submit = self.submits

    def commit_all(self):
        for s in self.slots.values():
            if s.state == 'grant':
                s.state = 'live'
                self.reserved -= s.size
                self.held += s.size
                if s.owner == 'scene':
                    self.scene_reserved -= s.size
                    self.scene_held += s.size

    def unpin_all(self):
        """Pin của khung hết hiệu lực (`PoolBook::end_frame`, `gpu/targets/book.rs:688`: `drop(pins)` TRƯỚC mọi việc giữ
        hay thả ô)."""
        for s in self.slots.values():
            s.pinned = False

    def end_frame(self):
        self.unpin_all()
        for s in self.slots.values():
            if s.owner == 'transient' and s.state != 'releasing':
                s.use = 'idle'

    def release(self, sid):
        """begin_release(last_submit) + confirm_released + maintain không chặn (3.3.3, 3.3.4)."""
        s = self.slots[sid]
        assert not s.pinned, ('[I-L4] thả ô bị pin', sid)  # I-L4: không thao tác sổ nào thả ô bị pin
        if s.state == 'grant':
            self.reserved -= s.size
            if s.owner == 'scene':
                self.scene_reserved -= s.size
        else:
            self.held -= s.size
            if s.owner == 'scene':
                self.scene_held -= s.size
        if s.owner == 'scene':
            self.scene_id = None
        self.pending += s.size
        s.state = 'releasing'
        s.release_at = self.submits if s.last_submit is None else s.last_submit
        self.release_log.append((sid, s.epoch, s.release_at, s.size))
        self.maintain()

    def gpu_done(self, epoch, at):
        """`GpuProgress::done` (`resource/ledger.rs:505`): GPU không còn chạm mục có submit cuối `at` của thế hệ `epoch`:
        device đó đã mất, hoặc submit đã xong."""
        return epoch != self.epoch or at <= self.completed

    def maintain(self):
        """`State::maintain` (`resource/ledger.rs:975`): nơi duy nhất trả byte ô đã thả, khi `gpu_done`. Trả byte đã trả."""
        freed = 0
        for sid in [sid for sid, s in self.slots.items() if s.state == 'releasing' and self.gpu_done(s.epoch, s.release_at)]:
            freed += self.slots[sid].size
            self.pending -= self.slots[sid].size
            del self.slots[sid]
        return freed

    def note_completed(self, epoch, k):
        """`State::note_completed` (`resource/ledger.rs:555`): báo của thế hệ khác (callback muộn của device cũ) bị bỏ."""
        self.callbacks.append((epoch, k))
        if epoch == self.epoch:
            self.completed = max(self.completed, k)

    def complete_up_to_at(self, epoch, k):
        """`ResourceLedger::complete_up_to(epoch, submit)` (`resource/ledger.rs:1151`): `note_completed` rồi `maintain`;
        trả byte của RIÊNG lần bảo trì này."""
        self.note_completed(epoch, k)
        return self.maintain()

    def complete_up_to(self, k):
        """`complete_up_to` của device hiện tại (ca kiểm gọi thẳng, không qua ô tiến độ)."""
        return self.complete_up_to_at(self.epoch, min(k, self.submits))

    def device_lost(self):
        """`ResourceLedger::device_lost` (`resource/ledger.rs:1198`): thế hệ mới, tiến độ "chưa xong submit nào", rồi bảo
        trì: khoản chờ của device cũ trả hết; ô SỐNG của device cũ vẫn sống, nhưng khi thả sau đó thì rời sổ ngay ở lần
        bảo trì kế tiếp (thế hệ khác, Codex r5). Device mới đếm submit lại từ 0."""
        self.lost_calls += 1
        self.epoch += 1
        self.completed = self.submits = 0
        return self.maintain()

    def idle_unpinned(self):
        return [s.sid for s in self.slots.values()
                if s.owner == 'transient' and s.use == 'idle' and not s.pinned and s.state != 'releasing']

    def evict_idle(self):
        """`release_idle` (thang thả ô rảnh, `SceneRoom::evict_idle`)."""
        for sid in self.idle_unpinned():
            self.release(sid)

    def shed_scene(self):
        if self.scene_id is not None and not self.slots[self.scene_id].pinned:
            self.release(self.scene_id)

    def abandon(self):
        """Lần thử bị bỏ trước khi có kết quả scope (lỗi validation, unwind). Thứ tự theo mã thật (`PoolBook::end_frame`,
        `gpu/targets/book.rs:688`, đi cả đường "bỏ encoder"): pin của lần thử hết hiệu lực TRƯỚC, rồi mới thả mọi ô Pending
        (`held.begin_release(last_submit)`). Bản r4 thả khi ô còn pin (`releasing, pinned`, vi phạm I-L4, Codex r5).
        `end_frame` (đánh dấu ô rảnh) là thao tác riêng sau đó, nên trạng thái ngay sau `abandon` được kiểm."""
        self.unpin_all()  # nhả pin TRƯỚC khi thả grant
        for sid in [sid for sid, s in self.slots.items() if s.state == 'grant']:
            self.release(sid)

    # ---- hàm đọc duy nhất (B2) ----
    def accounted(self):
        """PoolBytes { total, scene }: total = held + reserved + pending_release của sổ pool; scene = phần dành trước
        hoặc đã commit của mục `SceneTarget` CÒN SỐNG (gồm `R` đang Pending(HeldGrant), Codex r3)."""
        return self.held + self.reserved + self.pending, self.scene_held + self.scene_reserved

    def release_gain(self, sids):
        """Byte rời sổ NGAY khi thả các ô `sids`: chỉ ô mà GPU đã xong submit cuối (hoặc chưa submit lần nào và mọi submit
        đã xong); phần còn lại sang pending_release và vẫn được tính (Q-P5)."""
        gain = 0
        for sid in sids:
            s = self.slots[sid]
            at = self.submits if s.last_submit is None else s.last_submit
            if self.gpu_done(s.epoch, at):
                gain += s.size
        return gain

    def bytes_live(self):
        """`targets.bytes()` hôm nay (Σ ô sống của sổ pool), chỉ còn cho phép đối chiếu I-L1."""
        return sum(s.size for s in self.slots.values() if s.state != 'releasing')

    def bytes_transient(self):
        """`targets.bytes_transient()` hôm nay (ô tạm sống), chỉ còn cho phép đối chiếu I-L1."""
        return sum(s.size for s in self.slots.values() if s.state != 'releasing' and s.owner == 'transient')


# ---- các nơi đọc của bảng B2 (công thức mới; đột biến thay bằng công thức cũ) ----
def r_gpu_bytes_held(p):
    """B2-1 (`gpu/context.rs:706-710`: `saturating_add` `:708`, `:709`)."""
    total, scene = p.accounted()
    return sat_add(sat_add(FIXED, total), OUTSIDE - FIXED)


def r_held_without_scene(p):
    """B2-2 (`:714-717`: `saturating_add` `:716`); `total ⊖ scene` (I-L6: không bao giờ âm)."""
    total, scene = p.accounted()
    return sat_add(OUTSIDE, sat_sub(total, scene))


def r_texture_budget(p):
    """B2-3 (`:734-742`: `max_gpu_bytes.saturating_sub(fixed_bytes().saturating_add(..))` `:739`)."""
    total, scene = p.accounted()
    return sat_sub(MAX, sat_add(FIXED, total))


def r_rest(p):
    """`rest` của `choose_path`: phần giữ ngoài pool (`held_outside_pool`)."""
    return OUTSIDE


def r_hard_fits(p, rest, size):
    """`SceneRoom::hard_fits` (`gpu/draw.rs:479-489`: `saturating_add` `:483`, rồi `admission(held, 0, ..) == Fits`):
    đọc lại `accounted()` ở MỖI lần gọi (sau mỗi evict_idle / drop_texture)."""
    total, scene = p.accounted()
    return admission(sat_add(rest, sat_sub(total, scene)), 0, size) == 'Fits'


def r_branch_held_after_idle(p):
    """`samples::branch`: phần giữ (không `R`) sau khi thả ô rảnh (nhánh ReleaseIdle; `checked_sub`
    `gpu/samples.rs:119`, None ⇒ không nhánh nào)."""
    return chk_sub(r_held_without_scene(p), p.release_gain(p.idle_unpinned()))


def r_instance_room_held(p):
    """`Gpu::instance_room`: phần giữ đã trừ phần mà thang thả ô rảnh sẽ trả NGAY (`saturating_sub` `gpu/draw.rs:1759`)."""
    return sat_sub(r_held_without_scene(p), p.release_gain(p.idle_unpinned()))


def r_admit_reclaim(p):
    """`Admit::reclaim`: thả ô rảnh từng bậc; phần giữ của phiên trừ byte rời sổ thật (release_gain), không trừ cỡ ô
    (`saturating_sub` `gpu/admit.rs:145`)."""
    held = r_held_without_scene(p)
    for sid in p.idle_unpinned():
        gain = p.release_gain([sid])
        p.release(sid)
        held = sat_sub(held, gain)
    return held


def r_scene_gain(p):
    """Phần `R` mà thả `R` trả NGAY (vế `scene` của `Accounting::admission`, FitsAfterShed; Q-P15)."""
    if p.scene_id is None or p.slots[p.scene_id].pinned:
        return 0
    return p.release_gain([p.scene_id])


# ---- oracle (từ mảng ô, không qua bộ đếm) ----
def oracle(p):
    total = sum(s.size for s in p.slots.values())
    scene = sum(s.size for s in p.slots.values() if s.owner == 'scene' and s.state in ('grant', 'live'))
    others = sum(s.size for s in p.slots.values() if not (s.owner == 'scene' and s.state in ('grant', 'live')))
    return total, scene, others


def budgets(total, others):
    """Mức ngân sách kiểm ở mỗi trạng thái: ngân sách hiện hành, và quanh hai ngưỡng tính từ oracle: phần cố định +
    pool (`texture_budget`: lớn hơn 1 B, BẰNG, THẤP HƠN 1 B) và phần giữ không `R` + một target (`hard_fits`), cùng 0."""
    out = [MAX, FIXED + total + 1, FIXED + total, FIXED + total - 1, 0]
    for size in (T_BYTES, R_BYTES):
        out += [OUTSIDE + others + size, OUTSIDE + others + size - 1]
    return out


def check_budget_readers(p, total, others, stats):
    """`texture_budget` và `hard_fits` ở mọi mức của `budgets`. Kỳ vọng tính độc lập trên số nguyên Python (không gọi
    `sat_*`/`admission`): `u64` bão hoà ⇒ `max(0, ...)`."""
    global MAX
    saved = MAX
    try:
        for b in budgets(total, others):
            MAX = b
            want = max(0, b - FIXED - total)
            assert r_texture_budget(p) == want, ('[B2 texture_budget]', b, r_texture_budget(p), want)
            if b <= FIXED + total:
                stats['budget_le_held'] += 1
            for size in (T_BYTES, R_BYTES):
                fits = OUTSIDE + others + size <= b
                assert r_hard_fits(p, r_rest(p), size) == fits, ('[B2 hard_fits]', b, size, fits)
    finally:
        MAX = saved


def oracle_pending(p):
    """I-L3 tính độc lập từ dữ kiện (nhật ký ô vào releasing, báo hoàn tất đã nhận, thế hệ hiện tại), không qua
    `gpu_done`/`completed` của mô hình: ô của thế hệ cũ không còn chờ; ô của thế hệ hiện tại chờ khi submit cuối của nó
    lớn hơn mọi báo hoàn tất CÙNG thế hệ đã nhận. Đúng sau mọi thao tác của mô hình, vì mọi thao tác đổi tiến độ đều bảo trì."""
    done = max([k for e, k in p.callbacks if e == p.epoch] + [0])
    return {sid: size for sid, e, at, size in p.release_log if e == p.epoch and at > done}


def check_all(p, stats):
    # I-L4 (oracle, từ mảng ô): không ô nào vừa bị pin vừa ở Releasing, sau MỌI thao tác (không chỉ cuối khung).
    bad = [sid for sid, s in p.slots.items() if s.pinned and s.state == 'releasing']
    assert not bad, ('[I-L4]', bad)
    want = oracle_pending(p)
    have = {sid: s.size for sid, s in p.slots.items() if s.state == 'releasing'}
    assert have == want and p.pending == sum(want.values()), ('[I-L3]', sorted(have), sorted(want), p.pending)
    total, scene, others = oracle(p)
    acc = p.accounted()
    assert acc == (total, scene) and acc[0] == acc[1] + others, ('[B2 đẳng thức]', acc, total, scene, others)
    assert r_gpu_bytes_held(p) == OUTSIDE + total, ('[B2 gpu_bytes_held]', r_gpu_bytes_held(p), OUTSIDE + total)
    assert r_held_without_scene(p) == OUTSIDE + others, ('[B2 held_without_scene]',)
    check_budget_readers(p, total, others, stats)
    idle = p.idle_unpinned()
    if idle:
        q = copy.deepcopy(p)
        q.evict_idle()
        after = OUTSIDE + oracle(q)[2]
        assert r_branch_held_after_idle(p) == after, ('[B2 samples::branch]', r_branch_held_after_idle(p), after)
        assert r_instance_room_held(p) == after, ('[B2 instance_room]', r_instance_room_held(p), after)
        q = copy.deepcopy(p)
        assert r_admit_reclaim(q) == OUTSIDE + oracle(q)[2], ('[B2 Admit::reclaim]',)
        stats['idle'] += 1
        if p.release_gain(idle) < sum(p.slots[s].size for s in idle):
            stats['idle_gpu_busy'] += 1
    if p.scene_id is not None and not p.slots[p.scene_id].pinned:
        q = copy.deepcopy(p)
        before = oracle(q)[0]
        q.shed_scene()
        assert r_scene_gain(p) == before - oracle(q)[0], ('[B2 shed R]', r_scene_gain(p), before - oracle(q)[0])
    stats['states'] += 1
    if any(s.state == 'grant' for s in p.slots.values()):
        stats['grant'] += 1
    if p.scene_id is not None and p.slots[p.scene_id].state == 'grant':
        stats['scene_grant'] += 1
    if p.pending > 0:
        stats['pending'] += 1
    if any(e != p.epoch for _, e, _, _ in p.release_log[stats.get('_log', 0):]):
        stats['old_epoch_release'] += 1
    stats['_log'] = len(p.release_log)


def random_suite(sequences=3000, ops=60, seed=20261221):
    stats = stats0()
    rng = random.Random(seed)
    for _ in range(sequences):
        p = Pool()
        for _ in range(ops):
            r = rng.random()
            if r < 0.25:
                p.acquire(rng.choice([T_BYTES, T_BYTES, 256 * 256 * 4]))
            elif r < 0.32:
                p.ensure_scene()
            elif r < 0.42:
                if any(s.state == 'grant' for s in p.slots.values()) and p.idle_unpinned():
                    stats['evict_before_commit'] += 1
                p.evict_idle()  # giữa các lần kiểm, có thể trước commit
            elif r < 0.47:
                p.shed_scene()
            elif r < 0.67:  # kết thúc lần thử: submit, commit, end_frame (kiểm sau TỪNG bước)
                p.submit()
                check_all(p, stats)
                p.commit_all()
                check_all(p, stats)
                p.end_frame()
            elif r < 0.72:  # lần thử bị bỏ trước kết quả scope; kiểm NGAY sau abandon, rồi end_frame là thao tác riêng
                stats['abandon'] += 1
                p.abandon()
                check_all(p, stats)
                p.end_frame()
            elif r < 0.86:
                p.complete_up_to(p.completed + rng.choice([0, 1, 2]))
            elif r < 0.9:  # đường callback: GPU xong, poll, chủ sổ rút ô tiến độ (mỗi bước một thao tác)
                op = rng.randrange(3)
                if op == 0:
                    p.gpu_finish(p.submits - rng.choice([0, 1]))
                elif op == 1:
                    p.poll()
                else:
                    drain_checked(p, stats)
            elif r < 0.92:
                p.device_lost()
            elif r < 0.94 and p.epoch > 0:
                # Callback muộn của device cũ (`on_submitted_work_done` của device đã mất), số submit tuỳ ý: bị bỏ.
                stats['late_callback'] += 1
                p.note_completed(rng.randrange(p.epoch), rng.randint(0, 12))
                p.maintain()
            else:
                p.maintain()
            check_all(p, stats)
    for k, v in stats.items():
        assert v > 0 or k == '_log', ('[B2 phủ trạng thái]', k)
    return stats


# Codex r4 (1): `texture_budget` ở ngân sách LỚN HƠN, BẰNG và THẤP HƠN phần cố định + pool. Kỳ vọng viết tay từ mã Rust
# `gpu/context.rs:739` (`max_gpu_bytes.saturating_sub(fixed_bytes().saturating_add(targets.bytes()))`, trong pb2
# `total` thay `targets.bytes()`): trạng thái = ô lớp 1.080.000 B đã thả, GPU chưa xong (pending_release) + `R`
# 8.294.400 B, cố định 600.000 B ⇒ cố định + pool = 9.974.400 B. Không tính từ công thức của cài đặt.
TEXTURE_BUDGET_CASES = (
    (40_000_000, 30_025_600),
    (9_974_401, 1),
    (9_974_400, 0),
    (9_974_399, 0),
    (600_000, 0),
    (0, 0),
)


def texture_budget_cases(st):
    global MAX
    p = Pool()
    p.acquire(T_BYTES)
    p.ensure_scene()
    p.submit()
    p.commit_all()
    p.end_frame()
    p.evict_idle()  # ô lớp sang pending_release (GPU chưa xong submit 1)
    held = FIXED + oracle(p)[0]
    assert held == 9_974_400 and p.pending == T_BYTES, ('[B2 texture_budget] trạng thái ca', held, p.pending)
    saved = MAX
    try:
        for budget, want in TEXTURE_BUDGET_CASES:
            MAX = budget
            check_all(p, st)  # đẳng thức trước: đột biến của `accounted()` bị đúng nhãn `[B2 đẳng thức]` bắt
            got = r_texture_budget(p)
            assert got == want, ('[B2 texture_budget] ca ngân sách', budget, got, want)
            rel = 'lớn hơn' if budget > held else 'bằng' if budget == held else 'thấp hơn'
            print('texture_budget: ngân sách %d, cố định + pool %d (%s) ⇒ %d' % (budget, held, rel, got))
    finally:
        MAX = saved


def stats0():
    """Bộ đếm phủ trạng thái cho một nhóm ca (ca tất định dùng bộ riêng, không cộng vào bộ ngẫu nhiên)."""
    return {k: 0 for k in ('states', 'grant', 'scene_grant', 'pending', 'idle', 'idle_gpu_busy', 'evict_before_commit',
                           'budget_le_held', 'old_epoch_release', 'late_callback', 'abandon', 'drain_multi')}


def drain_checked(p, stats=None):
    """Một lượt rút ô tiến độ; byte trả so với oracle (Codex r6): Σ cỡ các ô Releasing rời sổ trong lượt, tính từ mảng ô
    trước và sau (không qua `maintain`). `drain_multi` đếm lượt có nhiều báo mà có byte trả."""
    before = {sid: s.size for sid, s in p.slots.items() if s.state == 'releasing'}
    reports = len(p.mailbox)
    freed = p.drain()
    want = sum(size for sid, size in before.items() if sid not in p.slots)
    assert freed == want, ('[E1 byte trả] byte trả của lượt rút khác byte rời sổ', freed, want, reports)
    if stats is not None and reports > 1 and want > 0:
        stats['drain_multi'] += 1
    return freed


def fixed_cases():
    # Codex r3 (1): cấp `R` sau khi đuổi ô rảnh mà GPU chưa xong submit cuối của ô. Ngân sách vừa đúng phần ngoài pool
    # + `R`; ô tạm 1.080.000 B rảnh từ khung trước (submit 1, GPU chưa xong).
    global MAX
    st = stats0()
    texture_budget_cases(st)
    saved, MAX = MAX, OUTSIDE + R_BYTES
    try:
        p = Pool()
        p.acquire(T_BYTES)
        p.submit()
        p.commit_all()
        p.end_frame()
        check_all(p, st)
        p.evict_idle()  # SceneRoom::evict_idle: ô sang pending_release
        check_all(p, st)  # đẳng thức và mọi nơi đọc, giữa evict_idle và lần kiểm kế tiếp
        busy = r_hard_fits(p, r_rest(p), R_BYTES)
        old = r_rest(p) + p.bytes_transient() + R_BYTES <= MAX  # công thức hôm nay: rest + bytes_transient
        p.complete_up_to(1)
        done = r_hard_fits(p, r_rest(p), R_BYTES)
        assert (busy, old, done) == (False, True, True), ('[B2 hard_fits] ca Codex r3', busy, old, done)
        print('cấp R sau đuổi ô rảnh, GPU chưa xong: hard_fits %s (công thức hôm nay %s); sau complete_up_to: %s'
              % (busy, old, done))
    finally:
        MAX = saved
    # Codex r3 (2): `R` vừa tạo (Pending(HeldGrant), chỉ commit cuối lần thử): `scene` gồm phần dành trước của `R`, nên
    # phần giữ không `R` không đổi trước và sau commit.
    p = Pool()
    p.acquire(T_BYTES)
    p.ensure_scene()
    check_all(p, st)
    before = (p.accounted(), r_held_without_scene(p))
    p.submit()
    p.commit_all()
    after = (p.accounted(), r_held_without_scene(p))
    check_all(p, st)
    assert before == after and before[0][1] == R_BYTES, ('[B2 đẳng thức] R Pending', before, after)
    print('R Pending(HeldGrant): total %d scene %d trước commit, total %d scene %d sau commit; held_without_scene %d cả hai'
          % (before[0][0], before[0][1], after[0][0], after[0][1], before[1]))


# ---- Q-P15 = (a) (chủ dự án 2026-12-21): thả `R` để nhận chỗ CHỈ khi việc thả tạo đủ chỗ NGAY ----
# Dự đoán bằng `release_gain(R)` (B2-9): byte `R` khi GPU đã xong submit cuối của `R`, 0 khi chưa; không trừ sớm
# `pending_release`, không chờ GPU. Bốn ca viết tay (kỳ vọng không lấy từ mô hình): GPU chưa xong / đã xong × ngân sách
# ĐÚNG BẰNG phần cần khi `R` đã trả (phần ngoài pool + một target lớp) / THIẾU 1 B. Chỉ "đã xong, đúng bằng" thả `R` và
# nhận lớp; ba ca còn lại giữ `R`, từ chối lớp (không thả vô ích). Ca thứ năm: `R` bỏ theo đường khác (hạn mức tụt,
# `SceneEvent::QuotaBelow`: thả vô điều kiện, byte `R` sang `pending_release`) ⇒ lớp bị từ chối tới khi GPU xong; bảo trì
# trả byte (> 0, E1) ⇒ nhận lớp.
Q_P15_CASES = (
    (False, 0, ('f', False)),
    (False, 1, ('f', False)),
    (True, 0, ('F', True)),
    (True, 1, ('f', False)),
)


def q_p15_cases(st):
    global MAX
    saved = MAX
    try:
        for done, short, want in Q_P15_CASES:
            p = Pool()
            p.ensure_scene()
            p.submit()
            p.commit_all()
            p.end_frame()
            if done:
                p.complete_up_to(p.submits)
            MAX = OUTSIDE + T_BYTES - short
            check_all(p, st)  # I-L6 và B2-9 (`release_gain(R)` = byte rời sổ khi thả thật) trước quyết định
            gain = r_scene_gain(p)
            assert gain == (R_BYTES if done else 0), ('[Q-P15 (a)] B2-9', done, gain)
            got = admit_layer(p)
            check_all(p, st)
            assert got == want and (p.scene_id is None) == got[1], ('[Q-P15 (a)]', done, short, got, want)
            print('Q-P15 (a) thả R: GPU xong %s, ngân sách %d (%s) ⇒ thả R %s, lớp %s'
                  % (done, MAX, 'thiếu 1 B' if short else 'đúng bằng', got[1], got[0]))
        p = Pool()
        p.ensure_scene()
        p.submit()
        p.commit_all()
        p.end_frame()
        MAX = OUTSIDE + T_BYTES
        p.release(p.scene_id)  # `SceneEvent::QuotaBelow`: thả vô điều kiện; GPU chưa xong ⇒ byte `R` chờ GPU
        check_all(p, st)
        before = admit_layer(p)
        freed = p.complete_up_to(p.submits)  # bảo trì trả byte `R` (> 0 ⇒ E1)
        after = admit_layer(p)
        check_all(p, st)
        assert (before, freed, after) == (('f', False), R_BYTES, ('F', False)), ('[Q-P15 (a)] sau bảo trì', before, freed,
                                                                                after)
        print('Q-P15 (a) R bỏ vì hạn mức (QuotaBelow), GPU chưa xong: lớp %s; bảo trì trả %d ⇒ lớp %s'
              % (before[0], freed, after[0]))
    finally:
        MAX = saved


# ---- QC nhiều khung sát ngưỡng (yêu cầu chủ dự án 2026-12-21 kèm Q-P13 (a); kế hoạch 6.8) ----
# Đường retained (bộ vẽ có `R`): `R` là ô `SceneTarget` THẬT của pool (`ensure_scene`, sổ, pin khi khung đọc/ghi `R`), nên
# byte của `R` nằm trong mọi nơi đọc (Codex r4: bản trước dùng `r_img` giả, không `ensure_scene`, ngân sách thiếu vế `R`).
# Một dải 8 ô màn hình; phần tử lớp phủ ô 2..4, cần một target T_BYTES. Ngân sách ĐÚNG ngưỡng của đường retained: lớp chỉ
# vừa khi pool không giữ gì khác ngoài `R` (MAX = phần ngoài pool + R_BYTES + T_BYTES). Mỗi khung:
#  1. nhận chỗ của lớp lúc dựng (`R` chưa pin): ô rảnh cùng khoá ⇒ dùng lại; `R` sống ⇒ `admission(held, scene = R, T)`
#     (B2-2, B2-9): Fits ⇒ cấp; FitsAfterShed/NoFit ⇒ luật thả `R` của Q-P15 = (a) (chủ dự án 2026-12-21): thả `R` chỉ
#     khi thả tạo chỗ NGAY (`release_gain(R)`, B2-9), không thì từ chối, giữ `R`. Phương án (b) (thả `R` như `main` rồi
#     xét lại bằng sổ) đã loại theo quyết định, không chạy; `R` vắng ⇒ nhánh "R vắng" (`held + T ≤ max`);
#  2. chọn đường (`choose_path`): `R` sống ⇒ P (vẽ trong damage, `LoadOp::Load`) hoặc C (damage rỗng, `R` không đổi);
#     `R` vắng ⇒ `hard_fits(R)` (B2-4) ⇒ tạo `R` (`ensure_scene`), đường F (vẽ đủ vào `R`), không vừa ⇒ D (vẽ thẳng,
#     không `R`);
#  3. oracle = ảnh dựng đầy đủ của khung; kiểm (1) damage phủ mọi ô có ảnh đổi so với khung trước (kể cả ô chỉ đổi vì
#     fallback vào/ra), (2) `R` sau khung (nếu còn) bằng oracle, (3) sau mỗi lần cấp, byte tính (oracle, từ mảng ô)
#     không vượt trần (QĐ-4, Q-P5: pending_release vẫn tính);
#  4. submit, commit, end_frame; thu hồi ô rảnh (EVICT) và tiến độ GPU (COMPLETE) theo dãy cố định làm pending_release
#     (Q-P5) đẩy lớp vào fallback rồi ra lại.
CELLS = 8
ELEM = set(range(2, 5))
EVICT = [1, 0, 0, 1, 0, 0, 1, 0]
COMPLETE = [0, 1, 1, 0, 0, 1, 1, 1]
APP_DAMAGE = [set(range(CELLS)), set(), set(), {0}, set(), {6}, set(), set()]
EXPAND_ON_FALLBACK = True  # đột biến False: damage không mở rộng khi fallback đổi
WRITE_R_ON_FALLBACK = True  # đột biến False: khung chỉ đổi fallback đi đường C, `R` không đổi
SCENE_IN_ADMISSION = True  # đột biến False: phép nhận chỗ của lớp bỏ vế `R` (ngưỡng của bản trước, Codex r4)


def cells(s):
    """Tập ô ⇒ chữ gọn: '∅', '0–7', '2–4', '0, 2–4'."""
    s, out = sorted(s), []
    while s:
        a = b = s.pop(0)
        while s and s[0] == b + 1:
            b = s.pop(0)
        out.append(str(a) if a == b else '%d–%d' % (a, b))
    return ', '.join(out) or '∅'


def cap_ok(p, k, what):
    """Trần cứng sau một lần cấp: byte tính (oracle, Σ mảng ô gồm pending_release) + phần ngoài pool ≤ ngân sách."""
    total = oracle(p)[0]
    assert OUTSIDE + total <= MAX, ('[QC trần cứng]', k, what, OUTSIDE + total, MAX)


def admit_layer(p):
    """Nhận chỗ của lớp lúc dựng, luật thả `R` của Q-P15 = (a). Trả (chất lượng, đã thả `R`)."""
    if any(p.slots[sid].size == T_BYTES for sid in p.idle_unpinned()):
        p.acquire(T_BYTES)  # ô rảnh cùng khoá: không thêm byte
        return 'F', False
    held = r_held_without_scene(p)
    if p.scene_id is None:
        if admission(held, 0, T_BYTES) == 'Fits':
            p.acquire(T_BYTES)
            return 'F', False
        return 'f', False
    scene = R_BYTES if SCENE_IN_ADMISSION else 0
    verdict = admission(held, scene, T_BYTES)
    if verdict == 'Fits':
        p.acquire(T_BYTES)
        return 'F', False
    # Q-P15 (a): byte `R` chưa rời sổ khi thả (GPU chưa xong) vẫn tính; thả chỉ khi lớp vừa NGAY sau khi thả.
    gain = r_scene_gain(p)
    shed = admission(sat_add(held, R_BYTES - gain), 0, T_BYTES) == 'Fits'
    if not shed:
        return 'f', False
    p.shed_scene()
    if admission(r_held_without_scene(p), 0, T_BYTES) == 'Fits':
        p.acquire(T_BYTES)
        return 'F', True
    return 'f', True


def frames_qc(stats):
    """Kịch bản QC dưới luật thả `R` của Q-P15 = (a). Trả (dòng mỗi khung, chất lượng, vào, ra)."""
    global MAX
    saved, MAX = MAX, OUTSIDE + R_BYTES + T_BYTES
    try:
        p = Pool()
        version, prev_q, prev_img, r_img, qs, rows = [0] * CELLS, None, None, None, [], []
        for k in range(len(EVICT)):
            for c in APP_DAMAGE[k]:
                version[c] += 1
            q, shed = admit_layer(p)
            cap_ok(p, k, 'lớp')
            if shed:
                r_img = None  # `R` đã thả: nội dung mất
            qs.append(q)
            img = [(version[c], q if c in ELEM else None) for c in range(CELLS)]
            changed = set(range(CELLS)) if prev_img is None else {c for c in range(CELLS) if img[c] != prev_img[c]}
            if p.scene_id is not None:
                p.ensure_scene()  # pin `R` (khung đọc/ghi `R`)
                damage = set(APP_DAMAGE[k])
                if EXPAND_ON_FALLBACK and q != prev_q:
                    damage |= ELEM
                path = 'P' if damage else 'C'
                assert changed <= damage, ('[QC damage]', k, sorted(changed - damage))
                if WRITE_R_ON_FALLBACK or APP_DAMAGE[k]:
                    for c in damage:
                        r_img[c] = img[c]
            elif r_hard_fits(p, r_rest(p), R_BYTES):
                p.ensure_scene()  # `R` mới: Pending(HeldGrant) tới commit cuối lần thử
                cap_ok(p, k, 'R')
                path, damage, r_img = 'F', set(range(CELLS)), list(img)
            else:
                path, damage = 'D', set(range(CELLS))
            if p.scene_id is not None:
                assert r_img == img, ('[QC retained]', k, r_img, img)
            held = r_gpu_bytes_held(p)
            p.submit()
            p.commit_all()
            p.end_frame()
            if EVICT[k]:
                p.evict_idle()
            if COMPLETE[k]:
                p.complete_up_to(p.submits)
            check_all(p, stats)
            r_state = 'thả' if shed else 'tạo' if path == 'F' else 'có' if p.scene_id is not None else 'không'
            rows.append((k, EVICT[k], COMPLETE[k], cells(APP_DAMAGE[k]), q, r_state, path, cells(damage), held))
            prev_q, prev_img = q, img
        into = sum(1 for a, b in zip(qs, qs[1:]) if a == 'F' and b == 'f')
        out = sum(1 for a, b in zip(qs, qs[1:]) if a == 'f' and b == 'F')
        assert len(qs) >= 6 and into >= 2 and out >= 2, ('[QC kịch bản]', qs)
        return rows, ''.join(qs), into, out
    finally:
        MAX = saved


def abandon_case(st):
    """Codex r5 (2): lần thử bị bỏ khi ô vừa tạo còn pin. Kiểm I-L4 ngay sau `abandon`, trước `end_frame`."""
    p = Pool()
    p.submit()  # submit của khung trước (GPU chưa xong): ô chưa submit lần nào lấy mốc này (bảo thủ, 3.3.3)
    p.acquire(T_BYTES)
    p.ensure_scene()
    check_all(p, st)
    p.abandon()
    check_all(p, st)
    released = sum(1 for s in p.slots.values() if s.state == 'releasing')
    pinned = sum(1 for s in p.slots.values() if s.pinned)
    p.end_frame()
    check_all(p, st)
    assert (released, pinned) == (2, 0), ('[I-L4] lần thử bị bỏ', released, pinned)
    print('lần thử bị bỏ trước kết quả scope: nhả pin trước, thả %d ô Pending; ô bị pin còn lại %d' % (released, pinned))


def headroom(p):
    """Chỗ trống cho lớp khi không có `R`: ngân sách − (phần ngoài pool + byte pool tính, gồm pending_release), bão hoà 0."""
    return max(0, MAX - OUTSIDE - oracle(p)[0])


def layer_retry(hr, upto=rm.N_MAX):
    """Máy retry THẬT (`retry_model.RE`) với phần tử lớp 0 (chi phí `Full` = T_BYTES) thiếu từ 0 và đã tiêu `upto` lượt
    thử theo hạn (mặc định HẾT lượt: chỉ còn (a)): khung ở hạn đánh thức tới khi đủ `upto` lần thử, mỗi khung vẫn thiếu.
    Trả (máy, lần thử cuối, 0 khi chưa thử lần nào)."""
    m = rm.RE()
    m.result(0, set(), set(), {0: (T_BYTES, False)}, 0)
    t = 0
    while m.el[0][0] < upto:
        t = m.wake(0, headroom=hr)
        rm.frame_fixed(m, t, 0, {0: (T_BYTES, False)}, hr)
    assert m.el[0][0] == upto and (m.el[0][1] is None) == (upto == rm.N_MAX) and m.last == (t if upto else None), (
        '[E1 máy retry] chưa hết lượt', m.el, m.last)
    return m, t


def maintenance_e1(p, m, points, st, wake=True):
    """Các mốc bảo trì của chủ sổ (vòng lặp thức vì việc khác, không vẽ). `points` = [(t, submit GPU vừa xong)]: GPU xong
    các submit đó, `poll` (khi có đánh thức), rút ô tiến độ (`drain_checked`, oracle byte trả); byte trả > 0 ⇒ thế hệ
    tăng ⇒ E1 qua máy retry THẬT (`rm.e1_event`, so oracle độc lập) với headroom sau lượt rút. Rồi khung của E1 (nếu có):
    khung xin ('ngay') lập ở mốc cuối, hoặc khung ở hạn đánh thức (`RE.wake`, phải là `last + T_MIN`) khi chỉ có 'hẹn';
    khung đó phải là lần thử (a) gồm phần tử lớp (oracle P1/I-R7), nhận chỗ của lớp, kết quả về máy. Số khung là việc máy
    trả, không do ca kiểm đếm. Trả (byte trả mỗi mốc, việc E1 mỗi mốc có byte, số khung xin, số khung hẹn, lớp hoặc '-')."""
    g, freed_at, acts = 0, [], []
    for t, done in points:
        for k in done:
            p.gpu_finish(k)
        if wake:
            p.poll()
        freed = drain_checked(p)
        check_all(p, st)
        freed_at.append(freed)
        if freed > 0:
            g += 1
            acts.append(rm.e1_event(m, t, g, headroom(p)))
    frames = acts.count('ngay')
    later = 0
    q = '-'
    t = points[-1][0] if frames else None
    if not frames and 'hẹn' in acts:
        t, later = m.wake(g, headroom=headroom(p)), 1
        assert t == m.last + rm.T_MIN, ('[E1 khung xin] hạn của E1 hẹn', t, m.last)
    if t is not None:
        pre = rm.snapshot(m)
        kind, tried, due = m.plan(t, g, headroom=headroom(p))
        rm.check_r7(m, pre, t, g, True, kind, headroom(p))
        assert kind == 'gen' and m.damage == {0}, ('[E1 khung xin] khung E1 xin không thử lớp', kind, m.damage)
        q = admit_layer(p)[0]
        check_all(p, st)
        m.result(t, tried, due, {} if q == 'F' else {0: (T_BYTES, False)}, g)
    return freed_at, acts, frames, later, q


def idle_window_case(st):
    """Codex r5 (4), r6 (3): cửa sổ đứng yên, GPU xong khi không có khung. Ô lớp đã thả chờ GPU; phần tử lớp đã hết lượt
    thử theo hạn trong máy retry thật (chỉ còn E1 "bảo trì trả byte"); ngân sách chỉ đủ khi byte đó về. Mã hôm nay không
    có gì đánh thức vòng lặp cửa sổ hay `poll` device khi GPU xong (3.3.3), nên: (i) không đánh thức ⇒ callback không
    chạy, byte vẫn tính, không E1, không khung; (ii) hẹn bảo trì nội bộ (Q-P16 = (a), chủ dự án 2026-12-21) ⇒ `poll`,
    rút ô tiến độ, bảo trì trả byte (> 0) ⇒ E1 của máy retry xin đúng một khung ⇒ lớp được nhận."""
    global MAX
    saved = MAX
    try:
        res = {}
        for wake in (False, True):
            p = Pool()
            p.acquire(T_BYTES)
            p.submit()
            p.commit_all()
            p.end_frame()
            p.evict_idle()  # ô lớp sang pending_release (GPU chưa xong submit 1)
            MAX = OUTSIDE + T_BYTES
            check_all(p, st)
            m, last = layer_retry(headroom(p))
            # GPU xong submit 1 khi không có khung; ba mốc vòng lặp thức vì việc khác, cách lần thử cuối hơn T_MIN.
            points = [(last + 1000, [p.submits]), (last + 1100, []), (last + 1200, [])]
            freed_at, acts, frames, later, q = maintenance_e1(p, m, points, st, wake)
            assert later == 0, ('[I-L3 cửa sổ đứng yên] hẹn', acts)
            res[wake] = (p.pending, frames, sum(freed_at), q)
        assert res[False][:2] == (T_BYTES, 0) and res[True] == (0, 1, T_BYTES, 'F'), ('[I-L3 cửa sổ đứng yên]', res)
        print('cửa sổ đứng yên, GPU xong khi không có khung: không đánh thức ⇒ pending_release %d, khung xin %d; '
              'hẹn bảo trì nội bộ (Q-P16 (a)) ⇒ bảo trì trả %d, khung xin %d, lớp %s'
              % (res[False][0], res[False][1], res[True][2], res[True][1], res[True][3]))
    finally:
        MAX = saved


# Codex r6 (1), (2): ca viết tay (kỳ vọng không lấy từ mô hình). Ô B thả với submit cuối 2, ô A với submit cuối 4. Lượt
# rút thứ nhất có ba báo (submit 1, 2, 3): B rời sổ ở báo 2 (báo GIỮA), báo 3 không trả gì; lượt rút thứ hai (submit 4)
# trả A. Mỗi lượt trả T_BYTES. Ngân sách ngoài pool + 2 lớp: lượt một đủ chỗ ⇒ 'ngay', lượt hai trước khung xin ⇒
# 'trùng' (hai thông báo bảo trì liên tiếp, một khung). Ngoài pool + 1 lớp: lượt một còn thiếu (A chờ GPU) ⇒ 'không',
# lượt hai ⇒ 'ngay'. Cả hai: đúng một khung xin, lớp được nhận. Ngoài pool, không chỗ cho lớp: hai lượt đều 'không',
# không khung. Ngoài pool + 2 lớp mà hai mốc bảo trì chỉ cách lần thử cuối 100 và 200 ms (< T_MIN): hai lượt 'hẹn', không
# khung xin, một khung ở hạn last + T_MIN thử lớp và nhận. Giữ kết quả `complete_up_to` của báo cuối (đột biến PP-50) ⇒
# lượt một trả 0: đỏ ở `[E1 byte trả]`. Cột: (số lớp ngân sách cho thêm, khoảng từ lần thử cuối tới hai mốc (ms), việc
# E1, số khung xin, số khung hẹn, lớp).
DRAIN_E1_CASES = (
    (2, (1000, 1100), ['ngay', 'trùng'], 1, 0, 'F'),
    (1, (1000, 1100), ['không', 'ngay'], 1, 0, 'F'),
    (0, (1000, 1100), ['không', 'không'], 0, 0, '-'),
    (2, (100, 200), ['hẹn', 'hẹn'], 0, 1, 'F'),
)


def drain_e1_case(st):
    global MAX
    saved = MAX
    try:
        for layers, (d1, d2), want, want_frames, want_later, want_q in DRAIN_E1_CASES:
            p = Pool()
            a = p.acquire(T_BYTES)
            b = p.acquire(T_BYTES)
            for k in range(4):  # submit 1..4: A dùng ở cả bốn, B chỉ ở 1 và 2
                p.slots[a].pinned = True
                p.slots[b].pinned = k < 2
                p.submit()
                p.unpin_all()
            p.commit_all()
            p.end_frame()
            p.evict_idle()  # A (submit cuối 4) và B (submit cuối 2) sang pending_release
            assert (p.slots[a].release_at, p.slots[b].release_at) == (4, 2), ('[E1 byte trả] dựng ca',)
            MAX = OUTSIDE + layers * T_BYTES
            check_all(p, st)
            m, last = layer_retry(headroom(p))
            points = [(last + d1, [1, 2, 3]), (last + d2, [4])]
            freed_at, acts, frames, later, q = maintenance_e1(p, m, points, st)
            got = (freed_at, acts, frames, later, q)
            assert got == ([T_BYTES, T_BYTES], want, want_frames, want_later, want_q), ('[E1 byte trả] ca rút nhiều báo',
                                                                                     layers, got)
            print('rút ô tiến độ (lượt một: báo submit 1, 2, 3, byte về ở báo 2; lượt hai: báo 4), ngân sách ngoài pool + %d '
                  'lớp, mốc bảo trì sau lần thử cuối %d và %d ms: byte trả %s, E1 %s, khung xin %d, khung ở hạn %d, lớp %s'
                  % (layers, d1, d2, freed_at, ', '.join(acts), frames, later, q))
    finally:
        MAX = saved


def epoch_cases(st):
    """Codex r5 (1): thế hệ device của ô, của tiến độ GPU và của callback (`GpuProgress::done`, `resource/ledger.rs:505`)."""
    # (a) Ô SỐNG của device đã mất, thả sau `device_lost`: rời sổ ngay (thế hệ khác), không chờ GPU nào.
    p = Pool()
    p.acquire(T_BYTES)
    p.submit()
    p.commit_all()
    p.end_frame()
    p.device_lost()
    check_all(p, st)
    p.evict_idle()  # thả ô sống của device cũ
    check_all(p, st)
    assert p.pending == 0 and not p.slots, ('[I-L3] thả ô sống sau mất device', p.pending)
    print('thả ô sống của device cũ sau mất device: pending_release %d' % p.pending)
    # (b) Callback muộn của device cũ (submit 5) tới SAU mất device: ô của device mới (submit 1, GPU mới chưa xong) vẫn
    # chờ; chỉ báo của device mới trả byte.
    p = Pool()
    p.acquire(T_BYTES)
    for _ in range(5):
        p.submit()
    p.commit_all()
    p.end_frame()
    old = p.epoch
    p.device_lost()
    p.acquire(T_BYTES)  # device mới: ô mới (texture của device cũ không dùng lại)
    p.submit()
    p.commit_all()
    p.end_frame()
    p.evict_idle()
    check_all(p, st)
    p.note_completed(old, 5)
    p.maintain()
    check_all(p, st)
    late = p.pending
    p.complete_up_to(1)
    check_all(p, st)
    assert (late, p.pending) == (T_BYTES, 0), ('[I-L3] callback muộn của device cũ', late, p.pending)
    print('callback muộn của device cũ (submit 5) sau mất device: ô của device mới vẫn chờ GPU, pending_release %d; '
          'sau báo của device mới: %d' % (late, p.pending))


# ---- Hẹn bảo trì nội bộ của vòng lặp cửa sổ (Q-P16 = (a), chủ dự án 2026-12-21, #195; kế hoạch 3.3.3) ----
# Tác nhân thứ tư của mô hình sự kiện, cạnh sổ, GPU và máy retry. Native: khi sổ pool còn pending_release, `about_to_wait`
# đặt MỘT hẹn (vòng lặp ngủ `WaitUntil` tới đó, không chạy liên tục), tối đa một lần bảo trì mỗi T_MIN; tới hẹn: `poll`
# không chặn, rút ô tiến độ, một `maintain`. Wasm: không hẹn; callback của trình duyệt chạy khi GPU xong (không cần
# `poll`), ghi ô tiến độ và gửi tín hiệu proxy nội bộ, gộp (có tín hiệu chờ thì không gửi thêm). Bảo trì không tự render:
# chỉ byte trả > 0 mới là E1, và chỉ E1 'ngay' của máy retry thật mới xin khung. Huỷ hẹn khi hết byte chờ, mất device,
# đóng cửa sổ.
# Mất device (Codex r7, fix8): callback mất device của wgpu (`attach_health`, `gpu/surface.rs:546-550`) CHỈ gọi
# `GpuHealth::record_lost` (`resource/mod.rs:233`: đặt cờ); nó không chạm sổ và không đánh thức vòng lặp native. Mô hình
# không giả định callback chạy lúc nào: ngay khi mất (luồng khác) hoặc trong `poll` kế tiếp của chủ sổ. Chủ sổ đọc cờ ở
# MỌI mốc của mình (`Maint.note_lost`): đầu lần thử, lần bảo trì (trước và sau `poll`), `about_to_wait`; lần đầu thấy:
# đúng một `device_lost` (chốt như `TextureStore::note_lost`, `gpu/textures.rs:157`), E3, rồi hẹn huỷ, không xin khung.
# Bộ kiểm `check_mt` độc lập với tác nhân: đọc nhật ký, mảng ô, "sự thật GPU" `Pool.truth`, cờ `Health` và nhật ký lần thử
# của vòng lặp, không gọi hàm của `Maint`. Mỗi cờ dưới đây là một điều kiện của quyết định; check_plan.py lật từng cờ
# (hoặc sửa một dòng của `Maint`) và đòi đúng nhãn `[MT …]` đỏ.
MAINT_SPACED = True  # đột biến False: bỏ giới hạn một lần mỗi T_MIN (hẹn ngay lúc `about_to_wait`: vòng lặp không ngủ)
MAINT_CANCEL_CLOSED = True  # đột biến False: đóng cửa sổ (teardown) không huỷ hẹn, không bỏ tín hiệu chờ
MAINT_NEEDS_PENDING = True  # đột biến False: hẹn cả khi sổ không còn pending_release
MAINT_COALESCE = True  # đột biến False (wasm): mỗi callback một tín hiệu proxy, không gộp
MAINT_READS_BEFORE = True  # đột biến False: lần bảo trì không đọc cờ mất device TRƯỚC `poll` (`poll` device đã mất)
MAINT_READS_AFTER = True  # đột biến False: lần bảo trì không đọc cờ SAU `poll` (callback chạy trong `poll` không ai thấy)
MT_CHECK_ORDER = True  # False chỉ trong đột biến: tắt oracle thứ tự để chứng minh phép kiểm hậu quả tự bắt được
MAINT_LOST_LATCH = True  # đột biến False: không chốt: mỗi mốc thấy cờ lại gọi `device_lost` (giải phóng hai lần)
MAINT_LOST_FIRST = True  # đột biến False: about_to_wait quyết hẹn TRƯỚC khi đọc cờ (hẹn cũ sống qua lần ghi nhận)
MAINT_LOST_QUIET = True  # đột biến False: byte do `device_lost` trả đi qua E1 trước E3 (xin khung sau mất device)
MAINT_KEEPS_RETRY = True  # đột biến False: mỗi lần bảo trì tiêu một lượt thử theo hạn của phần tử thiếu
RETRY_SPACED = True  # đột biến False: máy retry bỏ khoảng T_MIN giữa hai lần thử trong vòng lặp (`rm.T_MIN = 0`)
MT_T_MIN = rm.T_MIN  # T_MIN của hẹn bảo trì và của bộ kiểm, chụp lúc nạp: đột biến RETRY_SPACED chỉ đổi máy retry
# Sự kiện đánh thức vòng lặp native: chỉ sự kiện cửa sổ (Codex r8). GPU xong ('gpu'), callback lặp/muộn ('late') và mất
# device ('lost') chỉ đổi trạng thái phía GPU/`Health`; vòng lặp thấy chúng ở lần thức kế tiếp vì việc khác (cửa sổ, hẹn bảo
# trì, khung xin, hạn retry). Wasm: callback của trình duyệt gửi tín hiệu proxy nên mọi sự kiện đánh thức.
NATIVE_WAKES = ('hide', 'show', 'close')
LOOP_STEPS = 2000  # trần số lần thức của một chuỗi: hồi quy busy-loop phải đỏ, không treo
STAMP = [0]  # dấu thứ tự toàn cục (lúc cờ mất device bật, mỗi lần bảo trì xin khung) cho `[MT sau mất]`


def stamp():
    STAMP[0] += 1
    return STAMP[0]


class Health:
    """`GpuHealth` (`resource/mod.rs:225`): callback mất device chỉ gọi `record_lost` (`:233`: lần đầu thắng, cờ bật với
    `Release`); chủ sổ chỉ đọc cờ (`is_lost`, `Acquire`). `seq`: dấu thứ tự lúc cờ bật (sự thật cho bộ kiểm; không mốc nào
    của chủ sổ đọc nó). `calls`: số lần callback chạy (lặp, muộn). `trace`: nhật ký ('đọc' | 'poll', cờ lúc đó) theo thứ tự,
    ghi ở chính lần đọc cờ và chính `Pool.poll`, chỉ cho bộ kiểm (Codex r8)."""

    def __init__(self):
        self.flag, self.seq, self.calls, self.trace = False, None, 0, []

    def is_lost(self):
        """`GpuHealth::is_lost` (`resource/mod.rs:245`): đường đọc cờ duy nhất của chủ sổ."""
        self.trace.append(('đọc', self.flag))
        return self.flag

    def record_lost(self):
        self.calls += 1
        if not self.flag:
            self.flag, self.seq = True, stamp()


class Maint:
    """Tác nhân hẹn bảo trì. `at`: hẹn kế tiếp (native). `signals`: tín hiệu proxy chờ vòng lặp (wasm; thế hệ của
    callback gửi nó, None với callback mất device). `lost`: chốt "đã ghi nhận mất device" của chủ sổ (như
    `TextureStore::lost_noted`). `log`: mỗi lần bảo trì do hẹn hoặc tín hiệu, (t, byte trả, việc E1 hoặc None).
    `lost_log`: mỗi lần ghi nhận mất device, (t, byte `device_lost` trả, mốc ghi nhận). `redraws`, `asks`: số lần và dấu
    thứ tự các lần bảo trì xin khung. `merged`: số callback gộp vào tín hiệu đang chờ (chỉ để báo phủ)."""

    def __init__(self, native, health):
        self.native, self.health = native, health
        self.at = None
        self.signals = []
        self.closed = self.lost = False
        self.log, self.lost_log, self.asks = [], [], []
        self.redraws = self.merged = 0

    def ask(self):
        self.redraws += 1
        self.asks.append(stamp())

    def note_lost(self, p, m, t, g, where):
        """Mốc của chủ sổ đọc cờ mất device (trên luồng giữ sổ). Lần đầu thấy: (1) `ResourceLedger::device_lost()` đúng
        một lần (`resource/ledger.rs:1198`: mọi khoản chờ của device cũ rời sổ, pending_release về 0); (2) E3 của máy
        retry; byte đó KHÔNG là E1 (không xin khung). Hẹn huỷ ở `about_to_wait` (device còn là điều kiện hẹn). Cửa sổ đã
        đóng: sổ bỏ cùng bộ vẽ, không ghi nhận. Trả (device đã mất?, thế hệ ngân sách)."""
        if not self.health.is_lost() or self.closed:
            return self.lost, g
        if self.lost and MAINT_LOST_LATCH:
            return True, g
        self.lost = True
        self.lost_log.append((t, p.device_lost(), where))
        if not MAINT_LOST_QUIET:
            g += 1
            if rm.e1_event(m, t, g, headroom(p)) == 'ngay':
                self.ask()
        m.device_lost()
        return True, g

    def about_to_wait(self, p, m, t, g):
        """Trước khi vòng lặp ngủ: đọc cờ mất device TRƯỚC (thấy ⇒ `device_lost` ⇒ hết byte chờ), rồi native đặt hoặc huỷ
        hẹn: hẹn chỉ khi sổ còn pending_release, cửa sổ mở, device còn; hẹn đã đặt thì giữ (không dời); hẹn mới ở
        t + T_MIN, nên hai lần bảo trì do hẹn cách nhau ≥ T_MIN. Wasm không hẹn. Trả thế hệ ngân sách."""
        if MAINT_LOST_FIRST:
            g = self.note_lost(p, m, t, g, 'chờ')[1]
        if self.native:
            if (self.closed and MAINT_CANCEL_CLOSED) or self.lost or (p.pending == 0 and MAINT_NEEDS_PENDING):
                self.at = None
            elif self.at is None:
                self.at = t + MT_T_MIN if MAINT_SPACED else t
        if not MAINT_LOST_FIRST:
            g = self.note_lost(p, m, t, g, 'chờ')[1]
        return g

    def close(self):
        """Đóng cửa sổ (teardown): huỷ hẹn, bỏ tín hiệu chờ (sổ bị bỏ cùng bộ vẽ, không bảo trì nữa)."""
        self.closed = True
        if MAINT_CANCEL_CLOSED:
            self.at, self.signals = None, []

    def callback(self, p, epoch, k):
        """Wasm: `onSubmittedWorkDone` do trình duyệt chạy khi GPU xong (không cần `poll`): ghi ô tiến độ với thế hệ của
        submit (không đọc thế hệ lúc chạy), gửi tín hiệu proxy nội bộ nếu chưa có tín hiệu chờ (gộp)."""
        p.mailbox.append((epoch, k))
        if self.closed and MAINT_CANCEL_CLOSED:
            return  # proxy nội bộ đã đóng cùng cửa sổ: không tín hiệu
        if not self.signals or not MAINT_COALESCE:
            self.signals.append(epoch)
        else:
            self.merged += 1

    def lost_callback(self):
        """Callback mất device: chỉ `record_lost` (đặt cờ). Native: không đánh thức vòng lặp, không chạm sổ. Wasm (promise
        `GPUDevice.lost` của trình duyệt): thêm tín hiệu proxy nội bộ như callback GPU xong (gộp), để vòng lặp chạy một lần
        bảo trì đọc cờ."""
        self.health.record_lost()
        if self.native or (self.closed and MAINT_CANCEL_CLOSED):
            return
        if not self.signals or not MAINT_COALESCE:
            self.signals.append(None)
        else:
            self.merged += 1

    def fire(self, p, m, t, g, sig=None):
        """Một lần bảo trì do hẹn (native, `sig = None`) hoặc tín hiệu (wasm). Thứ tự: đọc cờ mất device (đã mất thì không
        `poll` device đó); native `poll` không chặn (có thể chạy callback mất device); đọc cờ lần nữa; mất ⇒ dừng sau
        `note_lost` (không rút ô, không E1, không xin khung). Không chặn, không chờ GPU, không tự xin khung. Trả thế hệ
        ngân sách (tăng khi bảo trì trả byte)."""
        self.at = None
        was, lost = self.lost, False
        if MAINT_READS_BEFORE:
            lost, g = self.note_lost(p, m, t, g, 'bảo trì')
        if self.native and not lost:
            p.poll()  # `device.poll(PollType::Poll)`: không chặn, chỉ chạy callback đã tới hạn
            if MAINT_READS_AFTER:
                lost, g = self.note_lost(p, m, t, g, 'bảo trì')
        if lost:
            if not was:
                self.log.append((t, 0, None))  # lần bảo trì ghi nhận mất device: không byte GPU báo, không E1
            return g
        freed = drain_checked(p)  # một `maintain` sau mọi `note_completed`: chỉ byte GPU đã báo xong
        if not MAINT_KEEPS_RETRY:  # đột biến: bảo trì tiêu một lượt thử theo hạn như một lần thử
            for v in m.el.values():
                if v[1] is not None:
                    v[0] += 1
                    v[1] = None if v[0] >= rm.N_MAX else v[1]
        act = None
        if freed > 0:  # tín hiệu lặp hay muộn khác epoch: 0 byte, không E1
            g += 1
            act = rm.e1_event(m, t, g, headroom(p))
            if act == 'ngay':  # chỉ E1 'ngay' của máy retry xin khung; bảo trì không tự render
                self.ask()
        self.log.append((t, freed, act))
        return g


def check_mt(p, m, mt, t, closed_at, phase, ctx):
    """Bộ kiểm độc lập của hẹn bảo trì (nhật ký, mảng ô, sự thật GPU, cờ `Health`, nhật ký lần thử của vòng lặp trong
    `ctx`; không gọi hàm của `Maint`). `phase`: 'sự kiện' (sau sự kiện, trước mốc của chủ sổ), 'bảo trì' (sau một lần
    bảo trì hay một khung), 'chờ' (sau `about_to_wait`)."""
    h = mt.health
    lost_calls = p.lost_calls - ctx['lost0']
    assert lost_calls <= 1, ('[MT mất một lần] device_lost gọi nhiều lần cho một lần mất device', t, lost_calls)
    if phase != 'sự kiện' and h.flag and closed_at is None:
        old = [s.sid for s in p.slots.values() if s.state == 'releasing' and s.epoch < p.epoch]
        assert lost_calls == 1 and not old, ('[MT mất phát hiện] mốc của chủ sổ không ghi nhận mất device', t, phase,
                                             lost_calls, old)
    assert h.seq is None or all(a < h.seq for a in mt.asks), ('[MT sau mất] xin khung sau khi device mất', t, mt.asks,
                                                               h.seq)
    timed = sum(1 for _, k in ctx['tries'] if k == 'timed')
    if ctx['n0'] is not None:
        assert ctx['n0'] + timed <= rm.N_MAX, ('[MT retry lượt] quá N_RETRY_MAX lần thử theo hạn', ctx['n0'], timed)
        assert 0 not in m.el or m.el[0][0] == ctx['n0'] + timed, (
            '[MT retry lượt] lượt đã tiêu khác số lần thử theo hạn của vòng lặp', t, m.el.get(0), ctx['n0'], timed)
    times = [x for x in [ctx['last0']] if x is not None] + [x for x, _ in ctx['tries']]
    assert all(b - a >= MT_T_MIN for a, b in zip(times, times[1:])), ('[MT retry nhịp] hai lần thử cách nhau < T_MIN',
                                                                       times)
    fires = [x[0] for x in mt.log]
    if mt.native:
        gaps = [b - a for a, b in zip(fires, fires[1:])]
        assert all(d >= MT_T_MIN for d in gaps) and len(fires) <= (t - ctx['start']) // MT_T_MIN, (
            '[MT nhịp]', ctx['start'], t, fires)
    else:
        assert mt.at is None, ('[MT wasm] wasm không hẹn poll', mt.at)
        assert len(mt.signals) <= 1, ('[MT gộp] tín hiệu proxy không gộp', mt.signals)
    assert mt.at is None or not (closed_at is not None or (phase == 'chờ' and h.flag)), (
        '[MT huỷ hẹn] còn hẹn sau đóng cửa sổ/mất device', t, mt.at)
    assert closed_at is None or all(f <= closed_at for f in fires), ('[MT huỷ hẹn] bảo trì sau khi đóng', closed_at, fires)
    if phase != 'bảo trì':
        assert mt.at is None or p.pending > 0, ('[MT không pending] hẹn khi không còn pending_release', t, mt.at)
    if phase == 'chờ' and mt.native and closed_at is None and not h.flag and p.pending > 0:
        assert mt.at is not None, ('[MT thiếu hẹn] còn pending_release, cửa sổ mở, device còn mà không hẹn', t, p.pending)
    assert all(a is None for _, f, a in mt.log if f == 0), ('[MT byte một lần] E1 khi bảo trì không trả byte', mt.log)
    assert mt.redraws == sum(1 for _, _, a in mt.log if a == 'ngay'), ('[MT không tự render]', mt.redraws, mt.log)
    for sid, e, at, _ in p.release_log:
        if sid not in p.slots and e == p.epoch:
            assert at <= p.truth.get(e, 0), ('[MT pending sớm] ô rời sổ trước khi GPU xong', sid, at, p.truth)


def check_order(native, h, orders):
    """Oracle độc lập của thứ tự đọc cờ và `poll` (Codex r8), tính từ `Health.trace`, không từ mã của `Maint.fire`. Mỗi lần
    bảo trì native khi cờ chưa bật: đúng 'đọc', 'poll', 'đọc'; cờ đã bật từ trước: đúng một lần 'đọc', không `poll`. Wasm:
    một lần 'đọc', không `poll`. Cả chuỗi: 0 lần `poll` bắt đầu sau khi cờ đã bật (gồm mốc đầu lần thử và `submit`)."""
    if MT_CHECK_ORDER and orders:
        t, was, _, ops = orders[-1]
        want = ['đọc', 'poll', 'đọc'] if native and not was else ['đọc']
        assert ops == want, ('[MT thứ tự] đọc cờ, poll, đọc cờ', t, was, ops, want)
    extra = sum(1 for op, flag in h.trace if op == 'poll' and flag)
    assert extra == 0, ('[MT poll thừa] poll device đã mất: số lần poll sau khi cờ đã bật', extra)


def check_wake(native, t, due, at, w, redraw):
    """Bộ kiểm độc lập của lần thức (Codex r8): vòng lặp native chỉ thức vì sự kiện cửa sổ, hẹn bảo trì, khung đang xin hoặc
    hạn đánh thức của máy retry; GPU xong, callback muộn và mất device không tự đánh thức. `due`: loại các sự kiện tới hạn
    chưa giao; `at`, `w`: hẹn bảo trì và hạn retry lúc vòng lặp ngủ (không đọc `NATIVE_WAKES`)."""
    if native:
        window = [k for k in due if k not in ('gpu', 'late', 'lost')]
        assert window or redraw or any(x is not None and x <= t for x in (at, w)), (
            '[MT đánh thức] việc phía GPU đánh thức vòng lặp native', t, due, at, w)


def loop_frame(p, m, mt, t, g, st):
    """Khung của vòng lặp. `render` đọc cờ mất device TRƯỚC khi chạm pool (`gpu/surface.rs:188`: `lost_message`, lần thử
    `Failed`): mất ⇒ chủ sổ ghi nhận (`note_lost`), không lập khung. Rồi mốc bảo trì đầu lần thử (`poll`, đọc cờ lần nữa,
    rút ô; byte trả > 0 ⇒ thế hệ tăng), pha P của máy retry (oracle P1/I-R7), nhận chỗ của lớp khi có lần thử, kết thúc
    lần thử, kết quả về máy. Trả (thế hệ, lớp hoặc '-', loại lần thử hoặc None, byte rút ở mốc đầu lần thử)."""
    lost, g = mt.note_lost(p, m, t, g, 'lần thử')
    if not lost:
        p.poll()
        lost, g = mt.note_lost(p, m, t, g, 'lần thử')
    if lost:
        check_all(p, st)
        return g, '-', None, 0
    got = drain_checked(p)
    if got > 0:
        g += 1
    hr = headroom(p)
    pre = rm.snapshot(m)
    kind, tried, due = m.plan(t, g, headroom=hr)
    rm.check_r7(m, pre, t, g, True, kind, hr)
    q = '-'
    if kind is not None:
        q = admit_layer(p)[0]
        p.submit()
        p.commit_all()
        p.end_frame()
        m.result(t, tried, due, {} if q == 'F' else {0: (T_BYTES, False)}, g)
    check_all(p, st)
    return g, q, kind, got


def run_loop(p, m, mt, events, t_end, st, ctx):
    """Vòng lặp cửa sổ mô phỏng (đồng hồ ảo ms), ứng dụng không vẽ gì (cửa sổ đứng yên). `events`: [(t, việc, đối số)],
    việc ∈ 'gpu' (GPU xong tới submit k), 'late' (callback lặp/muộn, đối số (thế hệ, submit)), 'hide', 'show', 'close',
    'lost' (callback mất device; native: đối số 'ngay' = chạy ngay ở luồng khác, 'poll' = chạy trong `poll` kế tiếp của
    chủ sổ). Vòng lặp bắt đầu ở `ctx['start']`, thức ở sự kiện cửa sổ kế tiếp (native: `NATIVE_WAKES`; việc phía GPU không
    đánh thức, chỉ được giao ở lần thức kế tiếp, trước `poll` của lần đó; wasm: mọi sự kiện), hẹn bảo trì (native), tín hiệu
    proxy (wasm), khung xin hoặc hạn đánh thức của máy retry (chỉ khi cửa sổ hiện; hạn khi ẩn thuộc pc2). Mỗi lần thức: sự
    kiện tới hạn, tín hiệu, hẹn, khung, rồi `about_to_wait`; `check_wake` khi thức, `check_mt` sau mỗi bước. Lần thử và
    byte rút ở khung ghi vào `ctx`. Trả (số khung, lớp của khung cuối có lần thử, lúc đóng)."""
    def fire(sig=None):
        """Một lần bảo trì, kèm nhật ký (lúc, cờ trước, cờ sau, thứ tự 'đọc'/'poll') cho `check_order`."""
        h = mt.health
        was, k = h.flag, len(h.trace)
        out = mt.fire(p, m, t, g, sig)
        ctx['orders'].append((t, was, h.flag, [op for op, _ in h.trace[k:]]))
        check_all(p, st)
        check_mt(p, m, mt, t, closed_at, 'bảo trì', ctx)
        check_order(mt.native, h, ctx['orders'])
        return out

    ev = sorted(events, key=lambda e: e[0])
    i, t, steps, frames, q, visible, ask, closed_at, g = 0, ctx['start'], 0, 0, '-', True, 0, None, 0
    g = mt.about_to_wait(p, m, t, g)
    check_mt(p, m, mt, t, closed_at, 'chờ', ctx)
    while True:
        steps += 1
        assert steps <= LOOP_STEPS, ('[MT nhịp] vòng lặp không ngủ', t, mt.log[-3:])
        live = visible and not mt.closed
        w = m.wake(g, headroom=headroom(p)) if live else None
        wakes = next((e[0] for e in ev[i:] if not mt.native or e[1] in NATIVE_WAKES), None)
        nxt = [x for x in (wakes, mt.at, w) if x is not None]
        redraw = live and mt.redraws > ask
        if mt.signals or redraw:
            nxt.append(t)
        if not nxt or min(nxt) > t_end:
            return frames, q, closed_at
        t = max(t, min(nxt))
        check_wake(mt.native, t, [e[1] for e in ev[i:] if e[0] <= t], mt.at, w, redraw)
        while i < len(ev) and ev[i][0] <= t:
            _, kind, arg = ev[i]
            i += 1
            if kind == 'gpu':
                p.gpu_finish(arg)
                if not mt.native:  # trình duyệt chạy callback ngay khi GPU xong
                    for e, k in p.fired:
                        mt.callback(p, e, k)
                    p.fired = []
            elif kind == 'late':
                if mt.native:
                    p.fired.append(arg)  # closure chạy ở `poll` kế tiếp, nếu còn ai `poll`
                else:
                    mt.callback(p, *arg)
            elif kind in ('hide', 'show'):
                visible = kind == 'show'
            elif kind == 'close':
                mt.close()
                closed_at = t
            elif kind == 'lost':
                if mt.native and arg == 'poll':
                    p.lost_queued += 1  # callback chạy trong `poll` kế tiếp của chủ sổ, nếu còn ai `poll`
                else:
                    mt.lost_callback()  # chỉ đặt cờ (wasm: thêm tín hiệu proxy)
            check_all(p, st)
        check_mt(p, m, mt, t, closed_at, 'sự kiện', ctx)
        while mt.signals:
            g = fire(mt.signals.pop(0))
        if mt.at is not None and mt.at <= t:
            g = fire()
        w = m.wake(g, headroom=headroom(p))
        if visible and not mt.closed and (mt.redraws > ask or (w is not None and w <= t)):
            ask = mt.redraws
            g, got, kind, freed = loop_frame(p, m, mt, t, g, st)
            frames += 1
            q = got if got != '-' else q
            if kind is not None:
                ctx['tries'].append((t, kind))
            if freed:
                ctx['drained'].append((t, freed))
            check_mt(p, m, mt, t, closed_at, 'bảo trì', ctx)
        g = mt.about_to_wait(p, m, t, g)
        check_mt(p, m, mt, t, closed_at, 'chờ', ctx)
        check_order(mt.native, mt.health, [])  # cả khung: không `poll` nào sau khi cờ đã bật


def mt_setup(room, retry, setup):
    """Trạng thái đầu của một chuỗi hẹn bảo trì. 'một ô': ô lớp đã thả chờ GPU (submit 1). 'đổi device': ô của device cũ
    (submit 5) và ô của device mới (submit 1) cùng thả sau mất device: ô cũ rời sổ ngay, ô mới chờ GPU mới. Ngân sách =
    phần ngoài pool + `room` lớp. Máy retry (`retry`): None = không phần tử nào thiếu; 'hết' = phần tử lớp đã hết lượt thử
    theo hạn (chỉ còn E1); số n = phần tử lớp đã tiêu n lượt, lịch theo hạn còn chạy (Codex r7). Trả (pool, máy, t0 = lần
    thử cuối của máy, 0 nếu máy chưa thử lần nào)."""
    global MAX
    p = Pool()
    p.acquire(T_BYTES)
    for _ in range(5 if setup == 'đổi device' else 1):
        p.submit()
    p.commit_all()
    p.end_frame()
    if setup == 'đổi device':
        p.device_lost()
        p.acquire(T_BYTES)
        p.submit()
        p.commit_all()
        p.end_frame()
    p.evict_idle()
    MAX = OUTSIDE + room * T_BYTES
    if retry is None:
        m = rm.RE()
    else:
        m = layer_retry(headroom(p), rm.N_MAX if retry == 'hết' else retry)[0]
    return p, m, m.last or 0


# Ca viết tay (kỳ vọng không lấy từ mô hình; check_plan.py có bản kỳ vọng riêng). Thời gian tính từ t0 = lần thử cuối
# của máy retry (0 khi máy chưa thử lần nào); vòng lặp bắt đầu ở t0 + trễ, `about_to_wait` đầu tiên đặt hẹn ở đó + T_MIN.
# Cột: (tên, native, chỗ thêm cho lớp, máy retry (None: không phần tử thiếu; 'hết'; số lượt đã tiêu), trạng thái đầu, trễ,
# sự kiện, kỳ vọng (mốc bảo trì, byte trả theo T_BYTES, việc E1, khung xin, khung, lớp, pending_release cuối theo T_BYTES,
# mốc ghi nhận mất device, mốc của chủ sổ đã ghi nhận, byte device_lost trả theo T_BYTES, mốc lần thử, loại lần thử
# ('hạn': theo hạn, 'a': điều kiện (a)), lượt đã tiêu đầu và cuối (None: không có phần tử))).
MT_CASES = (
    ('đứng yên, GPU xong ở +2200 ms', True, 1, 'hết', 'một ô', 0, [(2200, 'gpu', 1)],
     ([500, 1000, 1500, 2000, 2500], [0, 0, 0, 0, 1], [None, None, None, None, 'ngay'], 1, 1, 'F', 0, [], [], [],
      [2500], ['a'], 6, None)),
    ('thu nhỏ ở +100 ms, GPU xong ở +700 ms, hiện lại ở +3000 ms', True, 1, 'hết', 'một ô', 0,
     [(100, 'hide', None), (700, 'gpu', 1), (3000, 'show', None)],
     ([500, 1000], [0, 1], [None, 'ngay'], 1, 1, 'F', 0, [], [], [], [3000], ['a'], 6, None)),
    ('không phần tử thiếu, GPU xong ở +700 ms', True, 1, None, 'một ô', 0, [(700, 'gpu', 1)],
     ([500, 1000], [0, 1], [None, 'không'], 0, 0, '-', 0, [], [], [], [], [], None, None)),
    ('thiếu headroom, GPU xong ở +700 ms', True, 0, 'hết', 'một ô', 0, [(700, 'gpu', 1)],
     ([500, 1000], [0, 1], [None, 'không'], 0, 0, '-', 0, [], [], [], [], [], 6, 6)),
    ('đóng cửa sổ ở +700 ms, GPU xong ở +1200 ms', True, 1, 'hết', 'một ô', 0, [(700, 'close', None), (1200, 'gpu', 1)],
     ([500], [0], [None], 0, 0, '-', 1, [], [], [], [], [], 6, 6)),
    ('mất device ở +700 ms (callback trong poll kế tiếp), callback muộn ở +900 ms', True, 1, 'hết', 'một ô', 0,
     [(700, 'lost', 'poll'), (900, 'late', (0, 1))],
     ([500, 1000], [0, 0], [None, None], 0, 0, '-', 0, [1000], ['bảo trì'], [1], [], [], 6, None)),
    ('wasm, GPU xong ở +1200 ms, callback lặp ở +1200 và +1300 ms', False, 1, 'hết', 'một ô', 0,
     [(1200, 'gpu', 1), (1200, 'late', (0, 1)), (1300, 'late', (0, 1))],
     ([1200, 1300], [1, 0], ['ngay', None], 1, 1, 'F', 0, [], [], [], [1200], ['a'], 6, None)),
    ('wasm, đổi device, callback muộn của device cũ ở +300 ms, GPU mới xong ở +800 ms', False, 1, None, 'đổi device', 0,
     [(300, 'late', (0, 5)), (800, 'gpu', 1)],
     ([300, 800], [0, 1], [None, 'không'], 0, 0, '-', 0, [], [], [], [], [], None, None)),
    # Codex r7 (fix8): mất device khi cửa sổ đứng yên (callback chỉ đặt cờ, không đánh thức; mốc của chủ sổ ghi nhận),
    # và hẹn bảo trì cạnh lịch retry còn lượt (hạn trùng, xen kẽ).
    ('mất device ở +700 ms (callback ngay), callback muộn ở +800 ms', True, 1, 'hết', 'một ô', 0,
     [(700, 'lost', 'ngay'), (800, 'late', (0, 1))],
     ([500, 1000], [0, 0], [None, None], 0, 0, '-', 0, [1000], ['bảo trì'], [1], [], [], 6, None)),
    # Codex r8 (fix9): việc phía GPU không đánh thức vòng lặp native, nên `about_to_wait` chỉ ghi nhận trước hẹn khi một sự
    # kiện cửa sổ đánh thức vòng lặp.
    ('mất device ở +700 ms (callback ngay), thu nhỏ ở +800 ms', True, 1, 'hết', 'một ô', 0,
     [(700, 'lost', 'ngay'), (800, 'hide', None)],
     ([500], [0], [None], 0, 0, '-', 0, [800], ['chờ'], [1], [], [], 6, None)),
    ('thu nhỏ ở +100 ms, mất device ở +700 ms (callback trong poll kế tiếp)', True, 1, 'hết', 'một ô', 0,
     [(100, 'hide', None), (700, 'lost', 'poll')],
     ([500, 1000], [0, 0], [None, None], 0, 0, '-', 0, [1000], ['bảo trì'], [1], [], [], 6, None)),
    ('đã tiêu 2 lượt, hạn retry trùng hẹn ở +2000 ms, GPU xong ở +1700 ms', True, 1, 2, 'một ô', 0, [(1700, 'gpu', 1)],
     ([500, 1000, 1500, 2000], [0, 0, 0, 1], [None, None, None, 'ngay'], 1, 1, 'F', 0, [], [], [], [2000], ['hạn'], 2,
      None)),
    ('đã tiêu 2 lượt, vòng lặp từ +250 ms, hạn retry +2000 ms xen giữa hai hẹn, GPU xong ở +2100 ms', True, 1, 2, 'một ô',
     250, [(2100, 'gpu', 1)],
     ([750, 1250, 1750, 2250], [0, 0, 0, 1], [None, None, None, 'hẹn'], 0, 2, 'F', 0, [], [], [], [2000, 2500],
      ['hạn', 'a'], 2, None)),
    ('đã tiêu 1 lượt, mất device (callback ngay) đúng lúc hẹn và hạn retry ở +1000 ms', True, 1, 1, 'một ô', 0,
     [(1000, 'lost', 'ngay')],
     ([500, 1000], [0, 0], [None, None], 0, 0, '-', 0, [1000], ['bảo trì'], [1], [], [], 1, None)),
    ('wasm, mất device ở +600 ms, callback muộn ở +700 ms, callback mất device lặp ở +800 ms', False, 1, 'hết', 'một ô', 0,
     [(600, 'lost', None), (700, 'late', (0, 1)), (800, 'lost', None)],
     ([600], [0], [None], 0, 0, '-', 0, [600], ['bảo trì'], [1], [], [], 6, None)),
    ('đã tiêu 2 lượt, vòng lặp từ +250 ms, mất device ở +1900 ms (callback ngay), hạn retry ở +2000 ms', True, 1, 2,
     'một ô', 250, [(1900, 'lost', 'ngay')],
     ([750, 1250, 1750], [0, 0, 0], [None, None, None], 0, 1, '-', 0, [2000], ['lần thử'], [1], [], [], 2, None)),
)
MT_SPAN = 6000  # mỗi chuỗi chạy tới t0 + MT_SPAN
MT_KIND = {'timed': 'hạn', 'gen': 'a'}


def mt_run(native, room, retry, setup, lag, events, st):
    """Một chuỗi hẹn bảo trì; sự kiện tính từ t0 (lần thử cuối của máy retry), vòng lặp bắt đầu ở t0 + `lag`. Trả (pool,
    máy, tác nhân, t0, số khung, lớp, lúc đóng, ctx)."""
    global MAX
    saved, saved_t = MAX, rm.T_MIN
    try:
        p, m, t0 = mt_setup(room, retry, setup)
        p.health = Health()
        mt = Maint(native, p.health)
        ctx = {'lost0': p.lost_calls, 'n0': m.el[0][0] if 0 in m.el else None, 'last0': m.last, 'tries': [],
               'drained': [], 'orders': [], 'start': t0 + lag}
        if not RETRY_SPACED:
            rm.T_MIN = 0
        frames, q, closed_at = run_loop(p, m, mt, [(t0 + a, k, x) for a, k, x in events], t0 + MT_SPAN, st, ctx)
        return p, m, mt, t0, frames, q, closed_at, ctx
    finally:
        MAX, rm.T_MIN = saved, saved_t


def mt_cases(st):
    for name, native, room, retry, setup, lag, events, want in MT_CASES:
        p, m, mt, t0, frames, q, _, ctx = mt_run(native, room, retry, setup, lag, events, st)
        got = ([t - t0 for t, _, _ in mt.log], [f // T_BYTES for _, f, _ in mt.log], [a for _, _, a in mt.log],
               mt.redraws, frames, q, p.pending // T_BYTES, [t - t0 for t, _, _ in mt.lost_log],
               [w for _, _, w in mt.lost_log], [f // T_BYTES for _, f, _ in mt.lost_log],
               [t - t0 for t, _ in ctx['tries']], [MT_KIND[k] for _, k in ctx['tries']], ctx['n0'],
               m.el[0][0] if 0 in m.el else None)
        assert got == want and all(f % T_BYTES == 0 for _, f, _ in mt.log + mt.lost_log), ('[MT ca]', name, got, want)
        print('hẹn bảo trì %s: %s: bảo trì ở %s ms, byte trả %s, E1 [%s], khung xin %d, khung %d, lớp %s, pending_release '
              '%d; mất device ở %s ms [%s] trả %s; lần thử ở %s ms [%s], lượt %s→%s'
              % ('native' if native else 'wasm', name, got[0], [f for _, f, _ in mt.log],
                 ', '.join(a or '-' for a in got[2]), got[3], got[4], got[5], p.pending, got[7], ', '.join(got[8]),
                 [f for _, f, _ in mt.lost_log], got[10], ', '.join(got[11]), '-' if got[12] is None else got[12],
                 '-' if got[13] is None else got[13]))


def mt_random(chains=600, seed=20261222):
    """Bộ ngẫu nhiên hẹn bảo trì: native/wasm xen kẽ, chỗ cho lớp 0–2, máy retry không phần tử thiếu, hết lượt hoặc còn
    lượt (đã tiêu 0–3, lịch theo hạn đang chạy; Codex r7), vòng lặp bắt đầu đúng lúc lần thử cuối hoặc trễ dưới T_MIN (hạn
    retry trùng hoặc xen giữa các hẹn), GPU xong ở thời điểm ngẫu nhiên (hoặc không), callback lặp (sau khi GPU xong, có
    khi cùng lúc: gộp), mất device (callback ngay hoặc trong `poll` kế tiếp, có khi lặp) và callback muộn sau đó,
    ẩn/hiện, đóng cửa sổ. Sau mỗi bước: `check_all`, `check_mt`. Cuối chuỗi `[MT sống]`: GPU xong lúc tg (không trước lúc
    vòng lặp bắt đầu), cửa sổ mở và device còn tới tg + T_MIN ⇒ byte về ở một lần bảo trì hay một mốc đầu lần thử trong
    [tg, tg + T_MIN] (wasm: đúng tg)."""
    rng = random.Random(seed)
    st = stats0()
    c = dict.fromkeys(('native', 'wasm', 'fires', 'freed', 'ngay', 'không', 'khác', 'close', 'lost', 'hide', 'merged',
                       'late', 'còn lượt', 'hạn', 'a', 'trùng', 'xen', 'mất bảo trì', 'mất chờ', 'mất lần thử',
                       'mất lặp', 'mất trước poll', 'mất trong poll'), 0)
    for n in range(chains):
        native = n % 2 == 0
        room, retry = rng.choice((0, 1, 2)), rng.choice((None, 'hết', 'hết', 0, 1, 2, 3))
        lag = rng.choice((0, rng.randrange(1, MT_T_MIN)))
        tg = rng.choice((None, rng.randrange(lag, 4000)))
        events = [] if tg is None else [(tg, 'gpu', 1)]
        lost = rng.randrange(0, 5000) if rng.random() < 0.25 else None
        close = rng.randrange(0, 5000) if rng.random() < 0.15 else None
        if lost is not None:
            mode = rng.choice(('ngay', 'poll'))
            events += [(lost, 'lost', mode), (lost + rng.randrange(0, 800), 'late', (0, 1))]
            if rng.random() < 0.5:
                events.append((lost + rng.randrange(0, 1500), 'lost', mode))  # callback mất device lặp/muộn
        if close is not None:
            events.append((close, 'close', None))
        if tg is not None and rng.random() < 0.5:
            events.append((tg + rng.choice((0, 0, rng.randrange(1, 900))), 'late', (0, 1)))  # callback lặp
        if rng.random() < 0.3:
            h = rng.randrange(0, 4000)
            events += [(h, 'hide', None), (h + rng.randrange(1, 2000), 'show', None)]
        p, m, mt, t0, frames, q, closed_at, ctx = mt_run(native, room, retry, 'một ô', lag, events, st)
        if tg is not None:
            end = tg + MT_T_MIN
            blocked = (lost is not None and lost <= end) or (close is not None and close <= end)
            if not blocked:
                at = sorted([t - t0 for t, f, _ in mt.log if f > 0] + [t - t0 for t, _ in ctx['drained']])
                ok = at and tg <= at[0] <= (end if native else tg)
                assert ok and p.pending == 0, ('[MT sống] GPU xong mà byte không về', native, tg, mt.log, ctx['drained'],
                                               p.pending)
        c['native' if native else 'wasm'] += 1
        c['fires'] += len(mt.log)
        c['freed'] += sum(1 for _, f, _ in mt.log if f > 0)
        for _, _, a in mt.log:
            if a is not None:
                c[a if a in ('ngay', 'không') else 'khác'] += 1
        c['close'] += close is not None
        c['lost'] += lost is not None
        c['hide'] += any(k == 'hide' for _, k, _ in events)
        c['merged'] += mt.merged
        c['late'] += sum(1 for _, k, _ in events if k == 'late')
        c['còn lượt'] += isinstance(retry, int)
        c['hạn'] += sum(1 for _, k in ctx['tries'] if k == 'timed')
        c['a'] += sum(1 for _, k in ctx['tries'] if k == 'gen')
        fire_t = {x for x, _, _ in mt.log}
        c['trùng'] += any(x in fire_t for x, _ in ctx['tries'])
        times = [x for x in [ctx['last0']] if x is not None] + [x for x, _ in ctx['tries']]
        c['xen'] += any(a < f < b for a, b in zip(times, times[1:]) for f in fire_t)
        for _, _, w in mt.lost_log:
            c['mất ' + w] += 1
        if native:  # cả hai lần đọc cờ của lần bảo trì đều phải có lúc là lần thấy đầu tiên
            c['mất trước poll'] += any(was for _, was, _, _ in ctx['orders'])
            c['mất trong poll'] += any(now and not was for _, was, now, _ in ctx['orders'])
        c['mất lặp'] += sum(1 for _, k, _ in events if k == 'lost') > 1
    for k in c:  # 'khác' (E1 trùng/hẹn) và 'mất lần thử' (phủ bằng ca viết tay) có thể bằng 0
        assert c[k] > 0 or k in ('khác', 'mất lần thử'), ('[MT phủ]', k, c)
    return chains, c


def main():
    fixed_cases()
    abandon_case(stats0())
    epoch_cases(stats0())
    idle_window_case(stats0())
    drain_e1_case(stats0())
    st = random_suite()
    print('sổ ngẫu nhiên: trạng thái %d, có Pending(HeldGrant) %d, R Pending %d, có pending_release %d, có ô rảnh %d '
          '(GPU chưa xong %d), evict_idle trước commit %d, lần kiểm ở ngân sách không vượt phần cố định + pool %d, '
          'thả ô của device cũ %d, callback muộn %d, lần thử bị bỏ %d, lượt rút nhiều báo có byte %d'
          % (st['states'], st['grant'], st['scene_grant'], st['pending'], st['idle'], st['idle_gpu_busy'],
             st['evict_before_commit'], st['budget_le_held'], st['old_epoch_release'], st['late_callback'],
             st['abandon'], st['drain_multi']))
    rows, qs, into, out = frames_qc(st)
    for row in rows:
        print('QC khung %d: thu hồi %d, GPU xong %d, damage ứng dụng %s; lớp %s, R %s, đường %s, damage %s; byte tính %d'
              % row)
    print('QC nhiều khung sát ngưỡng (Q-P15 = (a)): %d khung, ngân sách %d (ngoài pool + R + lớp), chất lượng %s, '
          'fallback vào %d ra %d; damage, R và trần khớp ở mọi khung'
          % (len(qs), OUTSIDE + R_BYTES + T_BYTES, qs, into, out))
    q_p15_cases(stats0())  # sau QC: đột biến "bỏ vế R" (PP-41) phải đỏ ở QC trước, không ở ca Q-P15
    # Hẹn bảo trì (Q-P16 = (a)) chạy SAU mọi ca cũ: đột biến cũ vẫn đỏ ở đúng nhãn cũ trước khi tới đây.
    mt_cases(stats0())
    chains, c = mt_random()
    print('hẹn bảo trì ngẫu nhiên: chuỗi %d (native %d, wasm %d), lần bảo trì %d (có byte %d), E1 ngay %d, không %d, '
          'khác %d, đóng cửa sổ %d, mất device %d, ẩn %d, callback gộp %d, callback lặp/muộn %d; còn lượt retry %d, lần '
          'thử theo hạn %d, (a) %d, hạn trùng lần bảo trì %d, bảo trì xen giữa hai lần thử %d; mất device ghi nhận ở bảo '
          'trì %d, about_to_wait %d, lần thử %d, callback mất device lặp %d; số lần bảo trì do hẹn ≤ thời gian / T_MIN và '
          'byte về trong T_MIN sau khi GPU xong ở mọi chuỗi'
          % (chains, c['native'], c['wasm'], c['fires'], c['freed'], c['ngay'], c['không'], c['khác'], c['close'],
             c['lost'], c['hide'], c['merged'], c['late'], c['còn lượt'], c['hạn'], c['a'], c['trùng'], c['xen'],
             c['mất bảo trì'], c['mất chờ'], c['mất lần thử'], c['mất lặp']))


if __name__ == '__main__':
    main()
    sys.exit(0)
