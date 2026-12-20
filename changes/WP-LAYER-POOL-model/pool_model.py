# Mô hình đỉnh bộ nhớ target của WP-LAYER-POOL (#174). Cục bộ, không ghi tệp, seed cố định.
# Chạy: python -I -X utf8 changes/WP-LAYER-POOL-model/pool_model.py (khoảng 10 s; kết quả ghi ở WP-LAYER-POOL.md A.1).
# Cây nút có target (lớp/viewport) dưới lớp chính; mỗi pass có thể 4 mẫu (attachment cùng cỡ).
# Thứ tự "single": hậu tố như mã hôm nay (frame_plan/FramePlan::tree): cha vẽ MỘT pass sau mọi con, đọc mọi con.
# Thứ tự "split": cha tách thành k đoạn (k = số con có target), đoạn i chạy ngay sau cây con thứ i và ghép nó
# (Load từ đoạn 2); pass 4 mẫu KHÔNG tách (K13: attachment Discard + resolve, không Load được).
import random
from collections import defaultdict

BPP = 4
SAMPLES = 4


class Node:
    def __init__(self, w, h, msaa=False, children=None):
        self.w, self.h, self.msaa = w, h, msaa
        self.children = children or []


def bytes_of(desc):
    w, h, s = desc
    return w * h * BPP * s


def passes_of(root, split):
    """Danh sách pass: (chủ, đọc [nút], cỡ attachment hoặc None). root.w/h = cỡ đích."""
    out = []

    def emit(n, is_root):
        kids = n.children
        if split and not n.msaa and len(kids) > 1:
            for c in kids:
                emit(c, False)
                out.append((n, [c], None))
        else:
            for c in kids:
                emit(c, False)
            out.append((n, list(kids), (n.w, n.h) if n.msaa else None))

    emit(root, True)
    return out


def logical(root, passes):
    """Target logic: mỗi nút (trừ gốc) một target; mỗi pass 4 mẫu một attachment. Trả [(desc, đầu, cuối)]."""
    first, last, desc = {}, {}, {}
    att = []
    for i, (owner, reads, a) in enumerate(passes):
        if owner is not root:
            first.setdefault(id(owner), i)
            last[id(owner)] = max(last.get(id(owner), i), i)
            desc[id(owner)] = (owner.w, owner.h, 1)
        for c in reads:
            last[id(c)] = i
        if a is not None:
            att.append(((a[0], a[1], SAMPLES), i, i))
    return [(desc[k], first[k], last[k]) for k in desc] + att


def span_peak(targets, npass):
    live = [0] * npass
    for d, a, b in targets:
        for i in range(a, b + 1):
            live[i] += bytes_of(d)
    return max(live) if live else 0


def phys_now(root, passes):
    """Hôm nay: mọi ô cấp trong khung bị pin tới end_frame; attachment một ô mỗi cỡ (msaa_attachments, distinct)."""
    t = logical(root, passes)
    nodes = sum(bytes_of(d) for d, _, _ in t if d[2] == 1)
    atts = sum(bytes_of(d) for d in {d for d, _, _ in t if d[2] > 1})
    return nodes + atts


def linear_scan(targets, fit):
    """Cấp ô theo thứ tự pass. fit = 'exact' (khoá đầy đủ, như PoolBook::acquire) hoặc 'larger' (ô rảnh cùng số
    mẫu, rộng và cao ≥, chọn ít byte nhất). Ô thả SAU pass dùng cuối (không dùng lại trong cùng pass: K3).
    Trả (byte vật lý, gán [chỉ số ô])."""
    order = sorted(range(len(targets)), key=lambda k: (targets[k][1], k))
    slots = []  # desc
    free = []  # chỉ số ô rảnh trong khung
    release_at = defaultdict(list)
    assign = [None] * len(targets)
    cur = -1
    for k in order:
        d, a, b = targets[k]
        while cur < a - 1:
            cur += 1
            free.extend(release_at.pop(cur, []))
        cands = [s for s in free if (slots[s] == d if fit == 'exact' else
                 slots[s][2] == d[2] and slots[s][0] >= d[0] and slots[s][1] >= d[1])]
        if cands:
            s = min(cands, key=lambda s: (bytes_of(slots[s]), s))
            free.remove(s)
        else:
            slots.append(d)
            s = len(slots) - 1
        assign[k] = s
        release_at[b].append(s)
    return sum(bytes_of(d) for d in slots), assign


def check_assignment(targets, assign, fit):
    """Oracle độc lập: hai target cùng ô có khoảng sống rời nhau; mô tả hợp; 'exact' thì số ô mỗi lớp mô tả bằng
    độ chồng lớn nhất của lớp đó (tô màu đồ thị khoảng: tham lam theo điểm đầu là tối ưu)."""
    by = defaultdict(list)
    for k, s in enumerate(assign):
        by[s].append(k)
    for s, ks in by.items():
        ks.sort(key=lambda k: targets[k][1])
        for x, y in zip(ks, ks[1:]):
            assert targets[x][2] < targets[y][1], "chồng khoảng sống trên một ô"
    if fit == 'exact':
        cls = defaultdict(list)
        for k, (d, a, b) in enumerate(targets):
            cls[d].append((a, b))
        for d, iv in cls.items():
            pts = sorted([(a, 1) for a, _ in iv] + [(b + 1, -1) for _, b in iv])
            run = best = 0
            for _, e in pts:
                run += e
                best = max(best, run)
            used = len({assign[k] for k in range(len(targets)) if targets[k][0] == d})
            assert used == best, (d, used, best)


def chain_peak(root):
    """Σ byte target trên đường gốc→lá nặng nhất (tiêu chí cũ "Σ biên lớp lồng sâu nhất"), không attachment."""
    def go(n):
        return max([go(c) for c in n.children], default=0) + n.w * n.h * BPP
    return max([go(c) for c in root.children], default=0)


def s20(msaa_root=False):
    return Node(1920, 1080, msaa_root, [Node(600, 450) for _ in range(20)])


def report(name, root):
    row = {}
    for order in ('single', 'split'):
        ps = passes_of(root, order == 'split')
        t = logical(root, ps)
        ex, asg = linear_scan(t, 'exact')
        check_assignment(t, asg, 'exact')
        lg, asg2 = linear_scan(t, 'larger')
        check_assignment(t, asg2, 'larger')
        row[order] = dict(passes=len(ps), now=phys_now(root, ps), span=span_peak(t, len(ps)), exact=ex, larger=lg)
    print(name, row, 'chain', chain_peak(root))


report('S20', s20())
report('S20 gốc 4 mẫu', s20(True))
# Hai lớp lồng: 10 cha 400x300 px, mỗi cha một con 200x150 px (cây cháu dùng lại được giữa anh em).
report('S10x2', Node(1920, 1080, False, [Node(400, 300, False, [Node(200, 150)]) for _ in range(10)]))

SIZES = [(600, 450), (600, 450), (256, 256), (300, 200), (128, 64)]


def rand_tree(rng, depth, budget):
    kids = []
    for _ in range(rng.choice([0, 1, 2, 3, 5, 8]) if depth < 4 else 0):
        if budget[0] <= 0:
            break
        budget[0] -= 1
        w, h = rng.choice(SIZES) if rng.random() < 0.7 else (rng.randint(1, 800), rng.randint(1, 600))
        kids.append(rand_tree_node(rng, w, h, depth + 1, budget))
    return kids


def rand_tree_node(rng, w, h, depth, budget):
    n = Node(w, h, rng.random() < 0.15)
    n.children = rand_tree(rng, depth, budget)
    return n


rng = random.Random(20261220)
stats = defaultdict(list)
cases = 20000
for case in range(cases):
    root = Node(1920, 1080, rng.random() < 0.2)
    root.children = rand_tree(rng, 0, [rng.randint(1, 40)])
    if not root.children:
        continue
    res = {}
    for order in ('single', 'split'):
        ps = passes_of(root, order == 'split')
        t = logical(root, ps)
        ex, asg = linear_scan(t, 'exact')
        check_assignment(t, asg, 'exact')
        lg, asg2 = linear_scan(t, 'larger')
        check_assignment(t, asg2, 'larger')
        sp = span_peak(t, len(ps))
        assert sp <= ex <= phys_now(root, ps), (sp, ex)
        res[order] = (len(ps), phys_now(root, ps), sp, ex, lg)
    now = res['single'][1]
    stats['n'].append(1)
    stats['single_exact'].append(res['single'][3] / now)
    stats['single_larger'].append(res['single'][4] / now)
    stats['split_span'].append(res['split'][2] / now)
    stats['split_exact'].append(res['split'][3] / now)
    stats['split_larger'].append(res['split'][4] / now)
    stats['pass_ratio'].append(res['split'][0] / res['single'][0])
    stats['single_gain'].append(res['single'][3] < now)
    stats['split_gain'].append(res['split'][3] < now)


def q(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(p * len(xs)))]


print('ca', len(stats['n']))
for k in ('single_exact', 'single_larger', 'split_span', 'split_exact', 'split_larger', 'pass_ratio'):
    xs = stats[k]
    print(k, 'p50 %.3f p90 %.3f max %.3f min %.3f mean %.3f' % (q(xs, .5), q(xs, .9), max(xs), min(xs), sum(xs) / len(xs)))
print('tỉ lệ ca giảm byte: single %.3f split %.3f' % (sum(stats['single_gain']) / len(stats['n']),
                                                     sum(stats['split_gain']) / len(stats['n'])))

# Chính sách SP (đề xuất 3.2.4): mỗi khung lập cả hai kế hoạch, chọn kế hoạch tách chỉ khi byte vật lý (khoá
# đầy đủ) nhỏ hơn hẳn; bằng nhau thì giữ một pass mỗi cha (ít pass hơn).
rng = random.Random(20261220)
pick, ratio, pratio, n = 0, [], [], 0
for case in range(cases):
    root = Node(1920, 1080, rng.random() < 0.2)
    root.children = rand_tree(rng, 0, [rng.randint(1, 40)])
    if not root.children:
        continue
    n += 1
    a, b = passes_of(root, False), passes_of(root, True)
    ea = linear_scan(logical(root, a), 'exact')[0]
    eb = linear_scan(logical(root, b), 'exact')[0]
    now = phys_now(root, a)
    if eb < ea:
        pick += 1
        ratio.append(eb / now)
        pratio.append(len(b) / len(a))
    else:
        ratio.append(ea / now)
        pratio.append(1.0)
print('SP: ca', n, 'chọn tách %.3f' % (pick / n))
print('SP byte/hôm nay p50 %.3f p90 %.3f mean %.3f min %.3f' % (q(ratio, .5), q(ratio, .9), sum(ratio) / n, min(ratio)))
print('SP pass/hôm nay p50 %.3f p90 %.3f mean %.3f max %.3f' % (q(pratio, .5), q(pratio, .9), sum(pratio) / n, max(pratio)))
