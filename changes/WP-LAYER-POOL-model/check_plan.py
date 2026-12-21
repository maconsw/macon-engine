# Đối chiếu số trong changes/WP-LAYER-POOL.md với đầu ra của ba mô hình và với hằng số trong mã. Cục bộ, không ghi tệp.
# Chạy từ gốc repo: python -I -X utf8 changes/WP-LAYER-POOL-model/check_plan.py [--saved DIR]
# (`--saved DIR`: đọc DIR/pool.txt, DIR/retry.txt và DIR/ledger.txt, đầu ra đã lưu của ba mô hình (`pool_model.py`,
# `retry_model.py`, `ledger_model.py`), thay vì chạy lại; chỉ để thử nhanh phần đối chiếu văn bản và đột biến, không phải
# lượt kiểm hợp lệ.)
#
# Vì sao có tệp này: các vòng review lặp cùng một lớp lỗi (số trong kế hoạch lệch mô hình; bộ kiểm có lỗ: r2 `w in
# text`, r3 đột biến tính mọi mã thoát ≠ 0, r4 pin so CHUỖI CON nên `N_RETRY_MAX = 6` đổi thành `60` vẫn qua). Thiết kế
# (lượt r4):
#  (1) khối nguyên văn A.1/A.2/A.4 trùng từng dòng đầu ra; mọi dòng đầu ra khớp đúng một mẫu của bộ phân tích;
#  (2) BẢNG SINH: mọi bảng mà mọi ô số là số tính được do hàm `gen_*` sinh từ đầu ra mô hình, đặt giữa
#      `<!-- model:table TÊN -->` … `<!-- /model:table -->`; so TOÀN BỘ văn bản khối (đầu bảng, mọi hàng, mọi cột);
#  (3) QUÉT BẢNG: mọi bảng markdown khác (ngoài khối mã, ngoài bảng sinh) có chữ số phải nằm trong `TABLE_EXEMPT` kèm
#      lý do (bảng văn xuôi), không thì đỏ; ô thuần số trong bảng miễn là đỏ; miễn không còn khớp bảng nào là đỏ;
#  (4) SỐ GHIM trong văn xuôi (đoạn hoặc ô của bảng miễn): neo bằng tiền tố đoạn hoặc nhãn hàng + tiêu đề cột, mẫu câu
#      xuất hiện ĐÚNG MỘT lần trong ô/đoạn, và mỗi giá trị là TOKEN NGUYÊN VẸN (`token_ok`: không dính chữ số/chữ cái,
#      không dính dấu chấm nghìn/phẩy thập phân nối tiếp chữ số);
#  (5) hằng số kế hoạch dẫn khớp mã; tập dòng bảng R-E = nhãn mô hình đếm, mỗi dòng ≥ 1 lần;
#  (6) ĐỘT BIẾN TỰ ĐỘNG trên bản sao tài liệu trong bộ nhớ: với MỖI số ghim, MỖI ô có chữ số của bảng sinh và số cuối
#      mỗi dòng khối nguyên văn: nối thêm một chữ số, đổi một chữ số, bỏ một chữ số ⇒ phải đỏ (báo theo loại); ca hồi quy
#      Codex r4 (`N_RETRY_MAX = 6` → `60`) phải đỏ; đột biến mô hình chạy trên mã đã sửa trong bộ nhớ, chỉ tính "bị bắt"
#      khi `AssertionError` mang đúng nhãn.
# Lệch hoặc đột biến sống ⇒ mã thoát 1.
import ast
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
PLAN = os.path.join(ROOT, 'changes', 'WP-LAYER-POOL.md')
SRC = os.path.join(ROOT, 'crates', 'macon-engine', 'src')
TIMEOUT = {'pool_model.py': 900, 'retry_model.py': 1800, 'ledger_model.py': 600}
MUTANT_TIMEOUT = 120


def run_model(name, args=()):
    t0 = time.time()
    try:
        out = subprocess.run([sys.executable, '-I', '-X', 'utf8', os.path.join(HERE, name), *args], capture_output=True,
                             text=True, encoding='utf-8', timeout=TIMEOUT[name])
    except subprocess.TimeoutExpired:
        sys.exit('mô hình %s quá %d s (treo?)' % (name, TIMEOUT[name]))
    dt = time.time() - t0
    print('==== %s (mã thoát %d, %.0f s)' % (name, out.returncode, dt))
    print(out.stdout, end='')
    if out.returncode != 0:
        print(out.stderr, end='')
        sys.exit('mô hình %s lỗi' % name)
    return out.stdout.splitlines()


def vn_int(x):
    return '{:,}'.format(int(x)).replace(',', '.')


def vn_dec(s):
    """'0.834' -> '0,834' (giữ đúng chữ số mô hình in)."""
    return s.replace('.', ',')


def vn_pct(s):
    """'0.673' -> '67,3' (phần trăm, một chữ số thập phân)."""
    whole, frac = s.split('.')
    v = int(whole) * 1000 + int(frac.ljust(3, '0')[:3])
    return '%d,%d' % (v // 10, v % 10)


def ms_list(xs):
    return '; '.join(vn_int(x) for x in xs)


def const(path, name):
    text = open(os.path.join(SRC, path), encoding='utf-8').read()
    m = re.search(r'const %s: \w+ = (\d+);' % name, text)
    assert m, (path, name)
    return int(m.group(1))


def model_source():
    return open(os.path.join(HERE, 'retry_model.py'), encoding='utf-8').read()


def model_const(name):
    return int(re.search(r'^%s = (\d+)' % name, model_source(), re.M).group(1))


def model_re_table(src=None):
    """Hằng `RE_TABLE` của retry_model.py (bảng R-E, nguồn của bảng sinh `re`), đọc bằng `ast`, không chạy mô hình."""
    tree = ast.parse(model_source() if src is None else src)
    node = next(n.value for n in tree.body if isinstance(n, ast.Assign)
                and any(isinstance(t, ast.Name) and t.id == 'RE_TABLE' for t in n.targets))
    return ast.literal_eval(node)


def model_rows():
    """`ROWS` của mô hình = cột nhãn của `RE_TABLE` (danh sách theo thứ tự)."""
    return [row[0] for row in model_re_table()]


def parse(lines, patterns):
    """Mỗi dòng phải khớp đúng một mẫu (re.fullmatch); trả {tên: [match...]} và các dòng không mẫu nào nhận."""
    got, unknown = {}, []
    for ln in lines:
        hits = [(name, m) for name, rx in patterns for m in [re.fullmatch(rx, ln)] if m]
        if len(hits) != 1:
            unknown.append(ln)
            continue
        got.setdefault(hits[0][0], []).append(hits[0][1])
    return got, unknown


POOL_PATTERNS = [
    ('scene', r'(.+) (single|split): passes (\d+), now (\d+), span (\d+), exact (\d+), larger (\d+), chain (\d+)'),
    ('frame2', r'(.+) (single|split) khung 2, pha 1: một-một đầu (\d+) cuối (\d+); A1 đầu (\d+) cuối (\d+)'),
    ('att', r'attachment gốc 4 mẫu 1920x1080: (\d+)'),
    ('oracle', r'oracle bắt (gán sai khoá|gán thiếu|chỉ số ô ngoài phạm vi): ([\w, ]+)'),
    ('cases', r'ca (\d+)'),
    ('dist', r'(\w+) p50 ([\d.]+) p90 ([\d.]+) max ([\d.]+) min ([\d.]+) mean ([\d.]+)'),
    ('gain', r'tỉ lệ ca giảm byte: single ([\d.]+) split ([\d.]+)'),
    ('sp', r'SP: ca (\d+) chọn tách ([\d.]+)'),
    ('spd', r'SP (byte|pass)/hôm nay p50 ([\d.]+) p90 ([\d.]+) mean ([\d.]+) (?:min|max) ([\d.]+)'),
]

LIST = r'\[([\d, ]*)\]'
RETRY_PATTERNS = [
    ('chains', r'chuỗi (\d+), lần thử (\d+)'),
    ('cover', r'phủ dòng R-E((?: \w+ \d+)+)'),
    ('one', r'một phần tử ' + LIST),
    ('overflow', r'(\d+) phần tử: khoá (\d+), lần thử ' + LIST + r', mỗi khoá (\d+) lần thử theo hạn'),
    ('moved', r'(\d+) phần tử, (\d+) hết thiếu ở (\d+) ms: chuyển nhóm (\d+), lần thử ' + LIST
     + r', mỗi phần tử tối đa (\d+) lần thử theo hạn'),
    ('too_large', r'TooLarge ' + LIST + r' theo hạn (\{.*\})'),
    ('clamp', r'kẹp hạn đánh thức ' + LIST),
    ('overflow_fit', r'OVERFLOW theo thành viên: thử \(a\) (\[.*\])'),
    ('headroom', r'headroom: tăng tới đúng biên cost_full ⇒ thử \(a\) (\[.*?\]); giảm dưới cost_full ⇒ lần thử ' + LIST
     + r'; P2 chờ, headroom giảm ⇒ lần thử ' + LIST + r'; P2 chờ, headroom tăng tới biên ⇒ thử \(a\) (\[.*?\]); thành viên '
     r'OVERFLOW đúng biên ⇒ thử \(a\) (\[.*\])'),
    ('two', r'hai phần tử: (\d+) sự kiện (\[.*\])'),
    ('e1_suite', r'E1 \(bộ ngẫu nhiên\): ngay (\d+), trùng (\d+), hẹn (\d+), không (\d+)'),
    ('e1_fixed', r'E1 \(ca tất định\): (\[.*\])'),
]


LEDGER_PATTERNS = [
    ('texture_budget', r'texture_budget: ngân sách (\d+), cố định \+ pool (\d+) \((lớn hơn|bằng|thấp hơn)\) ⇒ (\d+)'),
    ('r_after_evict', r'cấp R sau đuổi ô rảnh, GPU chưa xong: hard_fits (False|True) \(công thức hôm nay (False|True)\); '
     r'sau complete_up_to: (False|True)'),
    ('r_pending', r'R Pending\(HeldGrant\): total (\d+) scene (\d+) trước commit, total (\d+) scene (\d+) sau commit; '
     r'held_without_scene (\d+) cả hai'),
    ('suite', r'sổ ngẫu nhiên: trạng thái (\d+), có Pending\(HeldGrant\) (\d+), R Pending (\d+), có pending_release (\d+), '
     r'có ô rảnh (\d+) \(GPU chưa xong (\d+)\), evict_idle trước commit (\d+), lần kiểm ở ngân sách không vượt '
     r'phần cố định \+ pool (\d+), thả ô của device cũ (\d+), callback muộn (\d+), lần thử bị bỏ (\d+), lượt rút nhiều '
     r'báo có byte (\d+)'),
    ('idle_window', r'cửa sổ đứng yên, GPU xong khi không có khung: không đánh thức ⇒ pending_release (\d+), khung xin '
     r'(\d+); hẹn bảo trì nội bộ \(Q-P16 \(a\)\) ⇒ bảo trì trả (\d+), khung xin (\d+), lớp ([Ff])'),
    ('drain_e1', r'rút ô tiến độ \(lượt một: báo submit 1, 2, 3, byte về ở báo 2; lượt hai: báo 4\), ngân sách ngoài pool '
     r'\+ (\d) lớp, mốc bảo trì sau lần thử cuối (\d+) và (\d+) ms: byte trả \[(\d+), (\d+)\], E1 (\w+), (\w+), khung xin '
     r'(\d+), khung ở hạn (\d+), lớp ([Ff-])'),
    ('abandon', r'lần thử bị bỏ trước kết quả scope: nhả pin trước, thả (\d+) ô Pending; ô bị pin còn lại (\d+)'),
    ('epoch_live', r'thả ô sống của device cũ sau mất device: pending_release (\d+)'),
    ('epoch_late', r'callback muộn của device cũ \(submit (\d+)\) sau mất device: ô của device mới vẫn chờ GPU, '
     r'pending_release (\d+); sau báo của device mới: (\d+)'),
    ('q_p15', r'Q-P15 \(a\) thả R: GPU xong (False|True), ngân sách (\d+) \((đúng bằng|thiếu 1 B)\) ⇒ thả R (False|True), '
     r'lớp ([Ff])'),
    ('q_p15_quota', r'Q-P15 \(a\) R bỏ vì hạn mức \(QuotaBelow\), GPU chưa xong: lớp ([Ff]); bảo trì trả (\d+) ⇒ lớp ([Ff])'),
    ('qc_frame', r'QC khung (\d+): thu hồi (\d), GPU xong (\d), damage ứng dụng ([^;]+); lớp ([Ff]), '
     r'R (tạo|có|thả|không), đường ([PCFD]), damage ([^;]+); byte tính (\d+)'),
    ('qc', r'QC nhiều khung sát ngưỡng \(Q-P15 = \(a\)\): (\d+) khung, ngân sách (\d+) \(ngoài pool \+ R \+ lớp\), chất '
     r'lượng ([Ff]+), fallback vào (\d+) ra (\d+); damage, R và trần khớp ở mọi khung'),
]
LEDGER_COUNT = {'texture_budget': 6, 'q_p15': 4, 'qc_frame': 8, 'drain_e1': 4}


def parse_ledger(lines):
    got, unknown = parse(lines, LEDGER_PATTERNS)
    v = {'unknown': unknown, 'problems': []}
    for name, _ in LEDGER_PATTERNS:
        want = LEDGER_COUNT.get(name, 1)
        if len(got.get(name, [])) != want:
            v['problems'].append('ledger_model: dòng %r xuất hiện %d lần (phải %d)' % (name, len(got.get(name, [])), want))
    if v['problems']:
        return v
    v['texture_budget'] = [(int(m.group(1)), int(m.group(2)), m.group(3), int(m.group(4))) for m in got['texture_budget']]
    v['r_after_evict'] = got['r_after_evict'][0].groups()
    v['r_pending'] = tuple(int(x) for x in got['r_pending'][0].groups())
    v['suite'] = tuple(int(x) for x in got['suite'][0].groups())
    v['abandon'] = tuple(int(x) for x in got['abandon'][0].groups())
    m = got['idle_window'][0]
    v['idle_window'] = tuple(int(x) for x in m.groups()[:4]) + (m.group(5),)
    # (lớp, mốc 1, mốc 2, byte lượt 1, byte lượt 2, (việc E1 lượt 1, lượt 2), khung xin, khung ở hạn, lớp)
    v['drain_e1'] = [tuple(int(x) for x in m.groups()[:5]) + ((m.group(6), m.group(7)), int(m.group(8)), int(m.group(9)),
                                                            m.group(10)) for m in got['drain_e1']]
    v['epoch'] = (int(got['epoch_live'][0].group(1)),) + tuple(int(x) for x in got['epoch_late'][0].groups())
    m = got['qc'][0]
    v['qc'] = (int(m.group(1)), int(m.group(2)), m.group(3), int(m.group(4)), int(m.group(5)))
    v['qc_frame'] = [(int(m.group(1)),) + m.groups()[1:8] + (int(m.group(9)),) for m in got['qc_frame']]
    if [r[0] for r in v['qc_frame']] != list(range(8)):
        v['problems'].append('ledger_model: QC phải có khung 0..7 %r' % [r[0] for r in v['qc_frame']])
    v['q_p15'] = [(m.group(1) == 'True', int(m.group(2)), m.group(3), m.group(4) == 'True', m.group(5))
                  for m in got['q_p15']]
    m = got['q_p15_quota'][0]
    v['q_p15_quota'] = (m.group(1), int(m.group(2)), m.group(3))
    return v


def p_t_bytes():
    """Cỡ một target lớp của mô hình sổ (600 × 450 × 4 B), đọc từ mã mô hình."""
    src = open(os.path.join(HERE, 'ledger_model.py'), encoding='utf-8').read()
    m = re.search(r'^T_BYTES = (\d+) \* (\d+) \* (\d+)', src, re.M)
    return int(m.group(1)) * int(m.group(2)) * int(m.group(3))


def ints(s):
    return [int(x) for x in s.split(', ')] if s else []


def parse_pool(lines):
    got, unknown = parse(lines, POOL_PATTERNS)
    v = {'unknown': unknown}
    for m in got.get('scene', []):
        v[(m.group(1), m.group(2))] = dict(zip(('passes', 'now', 'span', 'exact', 'larger', 'chain'),
                                               map(int, m.groups()[2:])))
    for m in got.get('frame2', []):
        v[('frame2', m.group(1), m.group(2))] = tuple(map(int, m.groups()[2:]))
    v['oracle'] = {m.group(1): m.group(2) for m in got.get('oracle', [])}
    v['att'] = int(got['att'][0].group(1))
    v['cases'] = int(got['cases'][0].group(1))
    for m in got.get('dist', []):
        v[m.group(1)] = dict(zip(('p50', 'p90', 'max', 'min', 'mean'), m.groups()[1:]))
    v['sp_cases'], v['sp_pick'] = int(got['sp'][0].group(1)), got['sp'][0].group(2)
    for m in got.get('spd', []):
        v['sp_' + m.group(1)] = dict(p50=m.group(2), mean=m.group(4), ext=m.group(5))
    return v


def parse_retry(lines):
    got, unknown = parse(lines, RETRY_PATTERNS)
    v = {'unknown': unknown, 'problems': []}
    v['chains'] = int(got['chains'][0].group(1))
    toks = got['cover'][0].group(1).split()
    v['cover'] = {toks[i]: int(toks[i + 1]) for i in range(0, len(toks), 2)}
    v['one'] = ints(got['one'][0].group(1))
    for m in got['overflow']:
        v[('overflow', int(m.group(1)))] = (int(m.group(2)), ints(m.group(3)), int(m.group(4)))
    v['moved'] = [(int(m.group(1)), int(m.group(2)), int(m.group(3)), int(m.group(4)), ints(m.group(5)),
                   int(m.group(6))) for m in got['moved']]
    v['too_large'] = ints(got['too_large'][0].group(1))
    v['clamp'] = ints(got['clamp'][0].group(1))
    v['overflow_fit'] = ast.literal_eval(got['overflow_fit'][0].group(1))
    m = got['headroom'][0]
    v['headroom'] = (ast.literal_eval(m.group(1)), ints(m.group(2)), ints(m.group(3)), ast.literal_eval(m.group(4)),
                     ast.literal_eval(m.group(5)))
    m = got['two'][0]
    # Danh sách đầy đủ: mỗi sự kiện (t, [id, ...]) với MỌI id (sự kiện nhiều phần tử không bị bỏ); số sự kiện phân tích
    # phải bằng số mô hình in.
    two = ast.literal_eval(m.group(2))
    assert all(isinstance(t, int) and isinstance(es, list) and all(isinstance(e, int) for e in es) for t, es in two)
    if len(two) != int(m.group(1)):
        v['problems'].append('hai phần tử: mô hình in %s sự kiện, phân tích được %d' % (m.group(1), len(two)))
    v['two'] = two
    v['e1_suite'] = tuple(int(x) for x in got['e1_suite'][0].groups())
    v['e1_fixed'] = ast.literal_eval(got['e1_fixed'][0].group(1))
    return v


class Doc:
    """Văn bản kế hoạch với vị trí ký tự, để neo ô bảng/đoạn và để đột biến đúng vị trí."""

    def __init__(self, text):
        self.text = text
        self.lines = text.split('\n')
        self.starts = []
        pos = 0
        for ln in self.lines:
            self.starts.append(pos)
            pos += len(ln) + 1

    def para(self, prefix):
        """Đoạn bắt đầu bằng dòng có tiền tố `prefix` (sau khi bỏ khoảng trắng đầu): dòng đó và các dòng nối tiếp tới
        dòng trống, dòng bảng, tiêu đề, gạch đầu dòng mới hoặc rào mã. Trả [(đầu, cuối)] theo dòng, hoặc None."""
        hits = [i for i, ln in enumerate(self.lines) if ln.lstrip().startswith(prefix)]
        if len(hits) != 1:
            return None
        i = hits[0]
        out = [i]
        for j in range(i + 1, len(self.lines)):
            s = self.lines[j].lstrip()
            if not s or s.startswith(('|', '#', '- ', '```')):
                break
            out.append(j)
        return [(self.starts[j], self.starts[j] + len(self.lines[j])) for j in out]

    def cell(self, row_prefix, col):
        """Ô của bảng: hàng duy nhất có dòng bắt đầu bằng `row_prefix`, cột có tiêu đề bắt đầu bằng `col` (tiêu đề =
        dòng đầu của khối bảng). Trả [(đầu, cuối)] của nội dung ô, hoặc None."""
        hits = [i for i, ln in enumerate(self.lines) if ln.startswith('|') and ln.startswith(row_prefix)]
        if len(hits) != 1:
            return None
        i = hits[0]
        h = i
        while h > 0 and self.lines[h - 1].startswith('|'):
            h -= 1
        heads = [c.strip() for c in self.lines[h].split('|')[1:-1]]
        cols = [k for k, c in enumerate(heads) if c.startswith(col)]
        if len(cols) != 1:
            return None
        line = self.lines[i]
        bars = [k for k, ch in enumerate(line) if ch == '|']
        if len(bars) != len(heads) + 1:
            return None
        lo, hi = bars[cols[0]] + 1, bars[cols[0] + 1]
        return [(self.starts[i] + lo, self.starts[i] + hi)]


def norm(doc, spans):
    """Ghép các đoạn (mỗi dòng bỏ khoảng trắng hai đầu, nối bằng một dấu cách); trả chuỗi và vị trí gốc mỗi ký tự."""
    text, where = [], []
    for lo, hi in spans:
        seg = doc.text[lo:hi]
        a = len(seg) - len(seg.lstrip())
        b = len(seg.rstrip())
        if text:
            text.append(' ')
            where.append(None)
        for k in range(a, b):
            text.append(seg[k])
            where.append(lo + k)
    return ''.join(text), where


def place(template, values):
    pieces = template.split('{}')
    assert len(pieces) == len(values) + 1, (template, values)
    out, offs = '', []
    for piece, v in zip(pieces, values):
        out += piece
        offs.append((len(out), len(out) + len(v)))
        out += v
    return out + pieces[-1], offs


def token_ok(s, lo, hi):
    """`s[lo:hi]` là token NGUYÊN VẸN: ký tự kề hai bên không là chữ số/chữ cái/`_`, cũng không là `.`/`,` nối tiếp một
    chữ số (dấu chấm nghìn, dấu phẩy thập phân): `6` trong `60`, `16`, `6.5`, `1.6`, `6,5` hay `x6` đều sai (Codex r4)."""
    def bad(c, nxt):
        return c.isalnum() or c == '_' or (c in '.,' and nxt is not None and nxt.isdigit())
    if lo > 0 and bad(s[lo - 1], s[lo - 2] if lo >= 2 else None):
        return False
    if hi < len(s) and bad(s[hi], s[hi + 1] if hi + 1 < len(s) else None):
        return False
    return True


# ---- (2) bảng sinh ----
GEN_RE = re.compile(r'^( *)<!-- model:table ([\w-]+) -->\n(.*?)\n\1<!-- /model:table -->$', re.S | re.M)


def md_table(head, rows):
    return (['| ' + ' | '.join(head) + ' |', '|' + '---|' * len(head)]
            + ['| ' + ' | '.join(row) + ' |' for row in rows])


def gen_scenes(p, r, lg):
    """Bảng cảnh của mục 2 (A.1): byte Σ ô hôm nay, A1, A1 + A2 và số pass của ba cảnh cố định, rồi cây ngẫu nhiên."""
    rows = []
    for label, key in (('S20 (20 lớp anh em 600 × 450 px, gốc 1 mẫu)', 'S20'),
                       ('S20, gốc 4 mẫu (path ở lớp chính)', 'S20 gốc 4 mẫu'),
                       ('S10x2 (10 lớp 400 × 300 px, mỗi lớp một con 200 × 150 px)', 'S10x2')):
        a, c = p[(key, 'single')], p[(key, 'split')]
        split = vn_int(c['exact']) + (' (không tách, P-C3)' if c['passes'] == a['passes'] else '')
        rows.append([label, vn_int(a['now']), vn_int(a['exact']), split, '%d / %d' % (a['passes'], c['passes'])])
    se, sx, pr = p['single_exact'], p['split_exact'], p['pass_ratio']
    rows.append(['%s cây ngẫu nhiên: byte so hôm nay, trung bình (p50)' % vn_int(p['cases']), '1',
                 '%s (%s)' % (vn_dec(se['mean']), vn_dec(se['p50'])), '%s (%s)' % (vn_dec(sx['mean']), vn_dec(sx['p50'])),
                 'pass ×%s (p50 ×%s, lớn nhất ×%s)' % (vn_dec(pr['mean']), vn_dec(pr['p50']), vn_dec(pr['max']))])
    rows.append(['Như trên, chính sách SP (3.2.4: tách chỉ khi giảm byte)', '1', '—',
                 '%s (p50 %s); chọn tách ở %s %% ca' % (vn_dec(p['sp_byte']['mean']), vn_dec(p['sp_byte']['p50']),
                                                       vn_pct(p['sp_pick'])),
                 'pass ×%s' % vn_dec(p['sp_pass']['mean'])])
    return md_table(['Cảnh (A.1)', 'Hôm nay (Σ ô)', 'A1 (một pass mỗi cha)', 'A1 + A2 (tách)', 'Pass (một / tách)'], rows)


def gen_texture_budget(p, r, lg):
    """Bảng `texture_budget` của 3.3.4 (A.4, Codex r4): ngân sách lớn hơn, bằng, thấp hơn phần cố định + pool."""
    rows = [[vn_int(b), vn_int(h), rel, vn_int(v)] for b, h, rel, v in lg['texture_budget']]
    return md_table(['`max_gpu_bytes` (B)', 'cố định + `total` (B)', 'so với phần giữ', '`texture_budget` (B)'], rows)


def gen_qc(p, r, lg):
    """Bảng QC nhiều khung của 6.8 (A.4): mỗi khung, luật thả `R` của Q-P15 = (a)."""
    rows = []
    for k, ev, done, app, q, rs, path, dmg, held in lg['qc_frame']:
        rows.append([str(k), 'có' if ev == '1' else 'không', 'có' if done == '1' else 'không', app,
                     'Full' if q == 'F' else 'fallback', rs, path, dmg, vn_int(held)])
    return md_table(['Khung', 'Thu hồi ô rảnh cuối khung', 'GPU xong cuối khung', 'Damage ứng dụng', 'Lớp', '`R`', 'Đường',
                     'Damage', 'Byte tính trước submit'], rows)


def gen_q_p15(p, r, lg):
    """Bảng Q-P15 = (a) của 3.3.4 (A.4): thả `R` chỉ khi thả tạo đủ chỗ ngay; kỳ vọng viết tay trong mô hình."""
    rows = [['có' if done else 'chưa', '%s (%s)' % (vn_int(budget), rel), 'có' if shed else 'không',
             'Full' if q == 'F' else 'fallback'] for done, budget, rel, shed, q in lg['q_p15']]
    return md_table(['GPU xong submit cuối của `R`', 'Ngân sách (B)', 'Thả `R`', 'Lớp'], rows)


def gen_re(p, r, lg):
    """Bảng R-E của 3.4.2 (Codex r6): toàn bộ nội dung từ `RE_TABLE` của retry_model.py (nhãn duy nhất, mỗi dòng một
    nhánh có nhãn của máy `RE`)."""
    return md_table(['Dòng', 'Sự kiện', 'Điều kiện', 'Chuyển'], [list(row) for row in model_re_table()])


GENERATED = {'scenes': gen_scenes, 'texture_budget': gen_texture_budget, 'q_p15': gen_q_p15, 'qc': gen_qc, 're': gen_re}


def render(name, lines, indent=''):
    return '\n'.join(indent + x for x in ['<!-- model:table %s -->' % name] + lines + ['<!-- /model:table -->'])


def check_generated(text, gen):
    """Mỗi khối sinh đúng một lần và trùng TOÀN BỘ văn bản sinh; khối lạ, thiếu, trùng, dấu lệch cặp đều là lỗi."""
    problems, found = [], {}
    for m in GEN_RE.finditer(text):
        found.setdefault(m.group(2), []).append(m)
    # Dấu là dòng riêng (thụt lề được); dấu nhắc trong văn xuôi (giữa dấu `) không tính.
    opened = len(re.findall(r'^ *<!-- model:table ', text, re.M))
    closed = len(re.findall(r'^ *<!-- /model:table -->', text, re.M))
    if opened != closed or opened != sum(len(v) for v in found.values()):
        problems.append('bảng sinh: %d dấu mở, %d dấu đóng, %d khối khớp cặp' % (opened, closed,
                                                                             sum(len(v) for v in found.values())))
    for name in sorted(set(found) | set(gen)):
        ms = found.get(name, [])
        if name not in gen:
            problems.append('bảng sinh lạ %r' % name)
            continue
        if len(ms) != 1:
            problems.append('bảng sinh %r xuất hiện %d lần (phải 1)' % (name, len(ms)))
            continue
        want = render(name, gen[name], ms[0].group(1)).split('\n')
        got = ms[0].group(0).split('\n')
        if want != got:
            line0 = text.count('\n', 0, ms[0].start()) + 1
            i = next(i for i in range(max(len(want), len(got)))
                     if (want[i] if i < len(want) else None) != (got[i] if i < len(got) else None))
            problems.append('bảng sinh %r dòng %d: kế hoạch %r / mô hình %r'
                            % (name, line0 + i, got[i] if i < len(got) else None, want[i] if i < len(want) else None))
    return problems


# ---- (3) bảng viết tay ----
# Khoá = ô đầu của hàng thân đầu (cắt 24 ký tự). Mỗi bảng viết tay có chữ số phải ở đây kèm lý do: bảng văn xuôi (số là
# tên mục, tệp:dòng, tên bước/đột biến, câu nguyên văn), số tính trong ô của chúng kiểm bằng số ghim có neo (4). Bảng mới
# có chữ số mà không sinh, không miễn ⇒ đỏ; ô thuần số trong bảng miễn ⇒ đỏ (số tính phải ở bảng sinh), trừ ô khớp mẫu
# được phép của bảng đó (`TABLE_ALLOW`: số mục như `3.1, 3.2.4`).
SEC_REF = r'\d+(\.\d+)+(, \d+(\.\d+)+)*'
TABLE_ALLOW = {'Q-P1': SEC_REF}
TABLE_EXEMPT = {
    'P-C1': 'mâu thuẫn nguồn, văn xuôi; số tính có neo (P-C1, P-C3, P-C4, P-C9, P-C12)',
    'Sổ pool': 'hiện trạng mã, văn xuôi; số là tệp:dòng',
    '`Viewport`': 'ánh xạ loại, văn xuôi; số là tệp:dòng ADR',
    'B2-1': 'nơi đọc, công thức, tệp:dòng đối chiếu Strix, văn xuôi; ca số ở bảng sinh `texture_budget`',
    '`Ok`': 'máy trạng thái, văn xuôi (`n = 0`, tên dòng R-E)',
    '**pa0**': 'bước và test, văn xuôi; số tính có neo (pa2b, pa3b)',
    'pa0': 'điều kiện bắt đầu: tên bước và quyết định',
    'PP-1': 'kit đột biến, văn xuôi (tên đột biến, tên test)',
    '#174': 'điều kiện đóng issue: tên issue, bước, đột biến',
    'N-P1': 'ngân sách, văn xuôi; số tính có neo (N-P1, N-P2, N-P6, N-R1)',
    'RP-1': 'rủi ro, văn xuôi',
    'Q-P1': 'quyết định nguyên văn của chủ dự án, văn xuôi; số tính có neo (Q-P1, Q-P10)',
    'Q-P6-PM': 'quyết định PM, văn xuôi',
    'Q-P16 (mới)': 'điểm còn chờ, văn xuôi',
    'Đổi cỡ, tắt cờ, không cò': 'đường bỏ `R` (Q-P15, 3.3.4): điều kiện, tệp:dòng, văn xuôi',
    'Tách pass cha 4 mẫu (att': 'nợ kỹ thuật, văn xuôi',
}
NUM_CELL_RE = re.compile(r'^[\d\s.,;:()×/+−\-±≈~%]*\d[\d\s.,;:()×/+−\-±≈~%]*$')


def cells_of(line):
    return [c.strip() for c in line.strip().strip('|').split('|')]


def hand_tables(text):
    """Bảng markdown viết tay (ngoài khối mã, ngoài khối sinh): [(dòng đầu, khoá, [hàng thân (ô)])]."""
    spans = [(m.start(), m.end()) for m in GEN_RE.finditer(text)]
    lines, out, fence, off, pos = text.split('\n'), [], False, [], 0
    for ln in lines:
        off.append(pos)
        pos += len(ln) + 1
    i = 0
    while i < len(lines):
        s = lines[i].strip()
        if s.startswith('```'):
            fence = not fence
        inside = any(a <= off[i] < b for a, b in spans)
        if (not fence and not inside and s.startswith('|') and i + 1 < len(lines)
                and re.match(r'^\|[-| :]+\|$', lines[i + 1].strip())):
            j = i + 2
            while j < len(lines) and lines[j].strip().startswith('|'):
                j += 1
            body = [cells_of(x) for x in lines[i + 2:j]]
            out.append((i + 1, body[0][0][:24] if body else '', body))
            i = j
            continue
        i += 1
    return out


def check_hand_tables(text, exempt=None):
    exempt = TABLE_EXEMPT if exempt is None else exempt
    problems, seen = [], set()
    for line0, key, body in hand_tables(text):
        if not any(re.search(r'\d', c) for row in body for c in row):
            continue
        if key not in exempt:
            problems.append('dòng %d: bảng có số viết tay, không sinh từ mô hình, không miễn (ô đầu %r)' % (line0, key))
            continue
        seen.add(key)
        if not exempt[key].strip():
            problems.append('dòng %d: bảng miễn thiếu lý do (ô đầu %r)' % (line0, key))
        for n, row in enumerate(body):
            for c in row:
                v = re.sub(r'[`*]', '', c).strip()
                if NUM_CELL_RE.match(v) and not (key in TABLE_ALLOW and re.fullmatch(TABLE_ALLOW[key], v)):
                    problems.append('dòng %d: ô thuần số %r trong bảng viết tay %r' % (line0 + 2 + n, v, key))
    for key in sorted(set(exempt) - seen):
        problems.append('miễn bảng không còn khớp bảng nào: %r' % key)
    return problems


# ---- (5) quét số có đơn vị (Codex r5) ----
# Mọi số đi với đơn vị (`UNITS`) hoặc sau tên hằng (`N_RETRY_MAX = 6`, `T_MIN` = 500 ms) trong văn xuôi, bảng viết tay
# và khối mã khác A.1/A.2/A.4 phải: (i) là giá trị của một số ghim, (ii) nằm trong bảng sinh hay khối nguyên văn (đã so
# toàn văn), hoặc (iii) nằm trong một chuỗi của `NUM_EXEMPT` kèm lý do. Số không thuộc ba nhóm ⇒ đỏ; chuỗi miễn không
# còn khớp số nào, hoặc số chỗ chuỗi miễn che số khác số ghi kèm ⇒ đỏ (sửa một trong hai chỗ giống nhau không
# lọt qua nhờ chỗ còn lại). Miễn bảng (`TABLE_EXEMPT`) KHÔNG che số có đơn vị (N-R2 từng lọt qua đúng lỗ này, Codex r5).
UNITS = r'(?:ms|s|B|KiB|MiB|GiB|lần|lượt|khung|%|pass|px|chuỗi)'
NUM = r'\d+(?:[.,]\d+)*'
UNIT_RE = re.compile(r'(?<![\w.,])(%s)[ \u00a0]?%s(?!\w)' % (NUM, UNITS))
CONST_RE = re.compile(r'\b[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+\b`?\s*(?:=|≤|≥|<|>)\s*`?(?<![\w.,])(%s)(?![\w])' % NUM)
RETRY_CMD = 'Lệnh: `python3 -I -X utf8 changes/WP-LAYER-POOL-model/retry_model.py'
LEDGER_CMD = 'Lệnh: `python3 -I -X utf8 changes/WP-LAYER-POOL-model/ledger_model.py'
POOL_CMD = 'Lệnh: `python3 -I -X utf8 changes/WP-LAYER-POOL-model/pool_model.py'
NUM_EXEMPT = [
    ('"20,6 MiB → 1,03 MiB"', 1, 'trích nguyên văn issue #174 (số của issue, không phải của kế hoạch)'),
    ('(6.1 B)', 3, 'số mục: mục 6.1, phần B (mô hình sổ), không phải byte'),
    ('**thiếu 1 B**', 1, 'biên của ca Q-P15 (định nghĩa: ngân sách thiếu một byte); số tính ở bảng sinh `q_p15`'),
    ('đúng bằng/thiếu 1 B', 1, 'biên của ca Q-P15 (định nghĩa); số tính ở bảng sinh `q_p15`'),
    ('`MACON_REQUIRE_GPU=1`', 1, 'biến môi trường của CI, không phải số đo'),
    ('pha 1 khung 2', 1, 'tên pha và khung của A.1 (định danh), không phải số đo'),
    ('`TooLarge`: 0 khung theo hạn; cửa sổ ẩn: 0 khung theo hạn', 1, 'định nghĩa I-R8 và E4 (không có khung theo hạn); A.2 '
     '`assert` I-R8 và E4'),
    ('N ≥ 6 khung', 2, 'ngưỡng độ dài QC của chủ dự án; check_plan đòi dãy QC của A.4 ≥ 6 khung (kiểm trước, `qc`)'),
    ('≤ +2 %', 2, 'ngân sách đăng ký trước (WP-LAYER 7.2), không phải số tính'),
    ('≤ +10 %', 1, 'ngân sách đăng ký trước, không phải số tính'),
    ('600 × 450 px', 1, 'cỡ cảnh S8 (định nghĩa cảnh của pool_model), không phải số tính'),
    ('`N_RETRY_MAX = 6` → `60`', 2, 'mô tả ca hồi quy Codex r4 (giá trị trước/sau đột biến); ca chạy thật trong check_plan'),
    ('`N_RETRY_MAX = 6` đổi thành `60`', 1, 'mô tả ca hồi quy Codex r4 (giá trị trước/sau đột biến)'),
    ('`N_RETRY_MAX = 60`', 1, 'mô tả ca hồi quy Codex r4 (giá trị sau đột biến)'),
    ('1/7/16/17/33/30.000 ms', 1, 'tham số bộ ngẫu nhiên A.2 (`run` của retry_model.py), không phải kết quả'),
    ('±7 ms, 8 % thế hệ tăng, 2 % mất device, 5 % khung không kết quả', 1, 'tham số bộ ngẫu nhiên A.2 (`run`)'),
    ('5 % khung ẩn', 1, 'tham số bộ ngẫu nhiên A.2 (`run`)'),
    ('10 % phần tử `TooLarge`', 1, 'tham số bộ ngẫu nhiên A.2 (`run`)'),
    ('5 % bước khung', 1, 'tham số bộ ngẫu nhiên A.2 (`run`: đổi headroom giữa thế hệ)'),
    ('3.000 chuỗi × 60', 1, 'tham số bộ ngẫu nhiên A.4 (`random_suite` của ledger_model.py); số trạng thái phủ được ghim'),
    ('(18 s)', 1, 'thời gian chạy đo trên home1 (bản ghi kết quả A.3)'),
    ('(102 s)', 1, 'thời gian chạy đo trên home1 (bản ghi kết quả A.3)'),
    ('(26 s)', 1, 'thời gian chạy đo trên home1 (bản ghi kết quả A.3)'),
    ('`REMOTE_EXIT=0`', 1, 'mã thoát ghi lại của cổng home1'),
    ('N-R2 `≥ 500 ms` từng lọt', 1, 'mô tả lỗi Codex r5 (giá trị N-R2 lúc đó); số N-R2 thật ghim vào T_MIN'),
    ('N-R2 `≥ 500 ms` →\n   `5000 ms`', 1, 'mô tả ca hồi quy Codex r5 (giá trị trước/sau đột biến); ca chạy thật trong '
     'check_plan'),
]


def unit_hits(doc, blocks):
    """Vị trí (đầu, cuối) của số có đơn vị hoặc sau tên hằng, ngoài bảng sinh và ngoài ba khối nguyên văn."""
    skip = [(m.start(), m.end()) for m in GEN_RE.finditer(doc.text)]
    for heading, _ in blocks:
        if code_block(doc.lines, heading) is None:
            continue
        i = doc.lines.index(heading)
        j = next(k for k in range(i, len(doc.lines)) if doc.lines[k].startswith('```'))
        k = next(k for k in range(j + 1, len(doc.lines)) if doc.lines[k].startswith('```'))
        skip.append((doc.starts[j], doc.starts[k]))
    out = set()
    for rx in (UNIT_RE, CONST_RE):
        for m in rx.finditer(doc.text):
            lo, hi = m.span(1)
            if not any(a <= lo < b for a, b in skip):
                out.add((lo, hi))
    return sorted(out)


def check_units(doc, spans, blocks, exempt=None):
    exempt = NUM_EXEMPT if exempt is None else exempt
    problems = []
    hits = unit_hits(doc, blocks)
    left = [(lo, hi) for lo, hi in hits if not any(a < hi and lo < b for a, b in spans)]
    covered = set()
    for sub, count, why in exempt:
        if not why.strip():
            problems.append('miễn số thiếu lý do: %r' % sub)
        # Chỗ xuất hiện có che số (chỗ trong bảng sinh/khối nguyên văn đã được so toàn văn, không tính).
        places = [got for got in ([(lo, hi) for lo, hi in left if at <= lo and hi <= at + len(sub)]
                                  for at in [m.start() for m in re.finditer('(?=%s)' % re.escape(sub), doc.text)]) if got]
        if not places:
            problems.append('miễn số không còn khớp số nào: %r' % sub)
        elif len(places) != count:
            problems.append('miễn số %r che số ở %d chỗ (ghi %d)' % (sub, len(places), count))
        for got in places:
            covered.update(got)
    for lo, hi in left:
        if (lo, hi) not in covered:
            i = doc.text.count('\n', 0, lo)
            ln = doc.lines[i]
            c = lo - doc.starts[i]
            problems.append('dòng %d: số %r không ghim, không sinh, không miễn (%r)'
                            % (i + 1, doc.text[lo:hi], ln[max(0, c - 30):c + (hi - lo) + 12]))
    return problems


def evaluate(doc, pins, blocks, rows_model, gen, token=True, scan=True):
    """Trả (số phép kiểm, [vấn đề], [vị trí số ghim]). `token=False` chỉ để chứng minh ca hồi quy r4 (so chuỗi con);
    `scan=False` chỉ để chứng minh ca hồi quy r5 (bộ kiểm không quét số có đơn vị)."""
    problems, spans, n = [], [], 0
    for loc, template, values in pins:
        n += 1
        if loc[0] == 'para':
            region = doc.para(loc[1])
            where_txt = 'đoạn %r' % loc[1]
        else:
            _, row_t, row_v, col = loc
            row_prefix, row_offs = place(row_t, row_v)
            region = doc.cell(row_prefix, col)
            where_txt = 'ô (%r, %r)' % (row_prefix, col)
            if region is not None:
                i = next(i for i, ln in enumerate(doc.lines) if ln.startswith('|') and ln.startswith(row_prefix))
                spans += [(doc.starts[i] + a, doc.starts[i] + b) for a, b in row_offs]
                line = doc.lines[i]
                for a, b in row_offs:
                    if token and not token_ok(line, a, b):
                        problems.append('%s: nhãn hàng %r không là token nguyên vẹn' % (where_txt, line[a:b]))
        if region is None:
            problems.append('không thấy (hoặc không duy nhất) %s' % where_txt)
            continue
        text, where = norm(doc, region)
        want, offs = place(template, values)
        at = [m.start() for m in re.finditer('(?=%s)' % re.escape(want), text)]
        if len(at) != 1:
            problems.append('%s: %r xuất hiện %d lần (phải đúng 1)' % (where_txt, want, len(at)))
            continue
        for a, b in offs:
            if token and not token_ok(text, at[0] + a, at[0] + b):
                ctx = text[max(0, at[0] + a - 3):at[0] + b + 3]
                problems.append('%s: %r của %r không là token nguyên vẹn (%r)' % (where_txt, text[at[0] + a:at[0] + b],
                                                                                 want, ctx))
            lo, hi = where[at[0] + a], where[at[0] + b - 1]
            assert lo is not None and hi is not None and hi - lo == b - a - 1, (want, a, b)
            spans.append((lo, hi + 1))
    for heading, out in blocks:
        n += 1
        got = code_block(doc.lines, heading)
        if got is None:
            problems.append('thiếu khối nguyên văn dưới %r (tiêu đề hoặc rào mã không thấy)' % heading)
            continue
        if got != out:
            problems.append('khối nguyên văn dưới %r khác đầu ra mô hình' % heading)
            for i, (a, b) in enumerate(zip(got + [''] * len(out), out + [''] * len(got))):
                if a != b:
                    problems.append('  dòng %d: kế hoạch %r / mô hình %r' % (i + 1, a, b))
                    break
    n += 2
    problems += check_generated(doc.text, gen)
    problems += check_hand_tables(doc.text)
    if scan:
        n += 1
        problems += check_units(doc, spans, blocks)
    # Bảng R-E: nhãn duy nhất (Codex r6: bản r5 đưa nhãn vào tập nên hai dòng P1 vẫn qua), rồi danh sách nhãn = `ROWS`.
    n += 1
    rows_plan = re_rows(doc)
    if rows_plan is None:
        problems.append('thiếu bảng R-E (dòng tiêu đề không thấy)')
    else:
        dup = sorted({x for x in rows_plan if rows_plan.count(x) > 1})
        if dup:
            problems.append('bảng R-E: nhãn trùng %s' % ', '.join('%s ×%d' % (x, rows_plan.count(x)) for x in dup))
        if rows_plan != list(rows_model):
            problems.append('bảng R-E %s khác nhãn mô hình %s' % (rows_plan, list(rows_model)))
    return n, problems, sorted(set(spans))


def re_rows(doc):
    """Nhãn các dòng thân của bảng R-E theo thứ tự (DANH SÁCH, không tập: nhãn trùng phải thấy được)."""
    head = '| Dòng | Sự kiện | Điều kiện | Chuyển |'
    if head not in doc.lines:
        return None
    i = doc.lines.index(head)
    out = []
    for ln in doc.lines[i + 2:]:
        if not ln.startswith('|'):
            break
        out.append(ln.split('|')[1].strip())
    return out


def code_block(plan_lines, heading):
    """Khối rào mã đầu tiên sau dòng tiêu đề `heading`; None khi thiếu tiêu đề hoặc rào mã (người gọi báo lỗi có
    kiểm soát, không ném ngoại lệ)."""
    if heading not in plan_lines:
        return None
    i = plan_lines.index(heading)
    j = next((k for k in range(i, len(plan_lines)) if plan_lines[k].startswith('```')), None)
    if j is None:
        return None
    k = next((k for k in range(j + 1, len(plan_lines)) if plan_lines[k].startswith('```')), None)
    if k is None:
        return None
    return plan_lines[j + 1:k]


KINDS = ('nối', 'đổi', 'bỏ')


def mutate_value(s, kind):
    """Đột biến `s` theo loại: nối thêm một chữ số sau chữ số cuối (`6` → `60`, ca Codex r4), đổi chữ số cuối, bỏ chữ số
    cuối. Giá trị không có chữ số (dãy chất lượng `FfFF…` của QC): nhân đôi, đổi hoa/thường, bỏ chữ cái cuối."""
    digits = [i for i, ch in enumerate(s) if ch.isdigit()]
    if digits:
        k = digits[-1]
        new = {'nối': s[k] + '0', 'đổi': str((int(s[k]) + 1) % 10), 'bỏ': ''}[kind]
    else:
        k = max(i for i, ch in enumerate(s) if ch.isalpha())
        new = {'nối': s[k] * 2, 'đổi': s[k].swapcase(), 'bỏ': ''}[kind]
    return s[:k] + new + s[k + 1:]


def mutation_sites(text, spans, blocks):
    """Bốn nhóm vị trí đột biến: số ghim (vị trí giá trị), ô có chữ số của bảng sinh (dãy chữ số cuối của ô), số cuối
    mỗi dòng của khối nguyên văn, MỌI số có đơn vị hoặc sau tên hằng ngoài hai loại khối trên (ghim hay miễn; Codex r5).
    Trả {nhóm: [(đầu, cuối, mô tả)]}."""
    doc = Doc(text)
    sites = {'số ghim': [(lo, hi, 'số ghim %r ở ký tự %d' % (text[lo:hi], lo)) for lo, hi in spans],
             'ô bảng sinh': [], 'khối nguyên văn': [],
             'số có đơn vị': [(lo, hi, 'số %r dòng %d' % (text[lo:hi], text.count('\n', 0, lo) + 1))
                              for lo, hi in unit_hits(doc, blocks)]}
    for m in GEN_RE.finditer(text):
        pos = m.start(3)
        for line in m.group(3).split('\n'):
            if not re.match(r'^\s*\|[-|]+\|$', line):
                for cell in re.finditer(r'(?<=\|)[^|]+(?=\|)', line):
                    runs = list(re.finditer(r'\d+', cell.group(0)))
                    if runs:
                        lo = pos + cell.start() + runs[-1].start()
                        sites['ô bảng sinh'].append((lo, lo + len(runs[-1].group(0)), 'bảng %s ô %r' % (
                            m.group(2), cell.group(0).strip())))
            pos += len(line) + 1
    for heading, _ in blocks:
        if code_block(doc.lines, heading) is None:
            continue
        i = doc.lines.index(heading)
        j = next(k for k in range(i, len(doc.lines)) if doc.lines[k].startswith('```'))
        k = j + 1
        while not doc.lines[k].startswith('```'):
            runs = list(re.finditer(r'\d+', doc.lines[k]))
            if runs:
                lo = doc.starts[k] + runs[-1].start()
                sites['khối nguyên văn'].append((lo, lo + len(runs[-1].group(0)), 'khối nguyên văn dòng %d' % (k + 1)))
            k += 1
    return sites


def mutate_text(text, pins, blocks, rows_model, gen, spans):
    """Mọi vị trí × ba loại đột biến. Bị bắt = tập vấn đề khác tập của bản gốc (bản gốc lệch sẵn thì đột biến không được
    tính là bắt chỉ vì lệch có sẵn). Trả ({nhóm: {loại: (bắt, tổng)}}, [sống])."""
    base = set(evaluate(Doc(text), pins, blocks, rows_model, gen)[1])
    report, alive = {}, []
    for group, sites in mutation_sites(text, spans, blocks).items():
        report[group] = {}
        for kind in KINDS:
            caught = 0
            for lo, hi, what in sites:
                doc = Doc(text[:lo] + mutate_value(text[lo:hi], kind) + text[hi:])
                if set(evaluate(doc, pins, blocks, rows_model, gen)[1]) != base:
                    caught += 1
                else:
                    alive.append('%s (%s): %s' % (group, kind, what))
            report[group][kind] = (caught, len(sites))
    return report, alive


# Đột biến mô hình: (tên, chuỗi cũ, chuỗi mới, nhãn phép kiểm phải bắt). Mỗi chuỗi cũ phải xuất hiện đúng một lần trong
# tệp mô hình. "Bị bắt" CHỈ khi tiến trình con kết thúc bằng AssertionError mang đúng nhãn (vd. `[I-R3 phần tử]`) của bất
# biến mà đột biến nhắm tới; lỗi khác (SyntaxError, NameError, lỗi khởi động...) là "đột biến không hợp lệ", AssertionError
# mang nhãn khác là "bắt sai phép kiểm": cả hai đều làm check_plan đỏ, không được tính là bắt.
RETRY_MUTANTS = [
    ('K0M tắt: phần tử rời OVERFLOW nhận n = 0 (hành vi bản trước, Codex r2)', 'INHERIT = True', 'INHERIT = False',
     '[I-R3 phần tử]'),
    ('K0M bỏ lần thử của nhóm trong khung chuyển', 'in_due, in_tried = OVERFLOW in due, OVERFLOW in tried',
     'in_due, in_tried = False, False', '[I-R3 phần tử]'),
    ('nhóm OVERFLOW bỏ qua K3 (PP-21)', "            if in_due:\n                self.hit['K3'] += 1",
     "            if in_due and k != OVERFLOW:\n                self.hit['K3'] += 1", '[I-R3 phần tử]'),
    ('hạn đánh thức không kẹp last + T_MIN (PP-13)', 'ds = [d if f is None else max(d, f) for', 'ds = [d for',
     '[I-R4 đánh thức lặp]'),
    ('P1 đòi t > last + T_MIN (oracle P1 độc lập bắt ở khung không thử; trước oracle độc lập: đánh thức lặp I-R4)',
     'spaced = self.last is None or t >= self.last + T_MIN',
     'spaced = self.last is None or t > self.last + T_MIN', '[I-R7 damage]'),
    ('nhóm OVERFLOW xét headroom bằng chi phí lớn nhất của nhóm (Codex r3; oracle P1 độc lập bắt trước ca 64/65)',
     'FIT_PER_MEMBER = True', 'FIT_PER_MEMBER = False', '[I-R7 damage]'),
    ('lịch sai: phần tử mới đặt lại n của phần tử khác (PP-15, Codex r3)', "                    self.hit['K2'] += 1\n",
     "                    self.hit['K2'] += 1\n                    for v in keep.values():\n                        v[0] = 0\n",
     '[I-R6 hai phần tử]'),
    ('thành viên đến hạn sai: khoá OVERFLOW đến hạn không đưa thành viên vào damage (Codex r4, PP-42; trước đây oracle gọi '
     'cùng hàm nên sống)', '            out |= self.members\n', '            out |= set()\n', '[I-R7 damage]'),
    ('đến hạn sai: phần tử đến hạn khi t > d thay d ≤ t (Codex r4, PP-42)', 'and t >= d}', 'and t > d}', '[I-R7 damage]'),
    ('headroom cố định: khung bỏ headroom hiện tại, dùng HEADROOM = 100 (Codex r5, PP-49)',
     '        hr = headroom  # headroom của khung này\n', '        hr = HEADROOM  # headroom của khung này\n', '[I-R7 damage]'),
    ('biên cost_full: khoá riêng vừa headroom khi cost < headroom thay ≤ (Codex r5, PP-48)',
     "return {k} if self.el[k][2] <= headroom else set()", "return {k} if self.el[k][2] < headroom else set()",
     '[I-R7 damage]'),
    ('biên cost_full: thành viên OVERFLOW vừa headroom khi cost < headroom thay ≤ (Codex r5, PP-48)',
     'return {e for e in self.members if self.mcost[e] <= headroom}',
     'return {e for e in self.members if self.mcost[e] < headroom}', '[I-R7 damage]'),
    # E1 (Codex r6): ba trường hợp và chống xin trùng; oracle độc lập `oracle_e1` và ca tất định viết từ bảng R-E.
    ('E1 bỏ khoảng T_MIN: xin khung ngay cả khi t < last + T_MIN (PP-19, PP-51)',
     '        if self.last is None or t >= self.last + T_MIN:\n            if self.requested:',
     '        if True:\n            if self.requested:', '[E1 quyết định]'),
    ('E1 xin khung khi không phần tử nào vừa headroom (ADR 0015 QĐ-15, PP-52)',
     "        if not self.gen_ready(g, headroom):\n            return 'không'",
     "        if not self.el:\n            return 'không'", '[E1 quyết định]'),
    ('E1 xin trùng: nhiều thông báo bảo trì liên tiếp, mỗi thông báo một khung (PP-53)',
     '            if self.requested:\n', '            if False:\n', '[E1 quyết định]'),
]

# Đột biến của mô hình sổ (A.4): mỗi nơi đọc của bảng B2 trở về công thức hôm nay (hoặc bản kế hoạch trước), mỗi đột
# biến phải bị đúng nhãn của nơi đọc đó bắt; hai đột biến QC nhiều khung (yêu cầu chủ dự án, 6.8).
LEDGER_MUTANTS = [
    ('gpu_bytes_held đọc targets.bytes() (bỏ pending_release, PP-35)',
     'return sat_add(sat_add(FIXED, total), OUTSIDE - FIXED)',
     'return sat_add(sat_add(FIXED, p.bytes_live()), OUTSIDE - FIXED)', '[B2 gpu_bytes_held]'),
    ('held_without_scene đọc bytes_transient() (PP-36)', 'return sat_add(OUTSIDE, sat_sub(total, scene))\n',
     'return sat_add(OUTSIDE, p.bytes_transient())\n', '[B2 held_without_scene]'),
    ('texture_budget đọc targets.bytes() (PP-25)', 'return sat_sub(MAX, sat_add(FIXED, total))',
     'return sat_sub(MAX, sat_add(FIXED, p.bytes_live()))', '[B2 texture_budget]'),
    ('texture_budget bỏ bão hoà: trừ thường, ra số âm (Codex r4, PP-40)', 'return sat_sub(MAX, sat_add(FIXED, total))',
     'return MAX - (FIXED + total)', '[B2 texture_budget]'),
    ('SceneRoom::hard_fits đọc rest + bytes_transient() (Codex r3, PP-28)',
     'return admission(sat_add(rest, sat_sub(total, scene)), 0, size)',
     'return admission(sat_add(rest, p.bytes_transient()), 0, size)', '[B2 hard_fits]'),
    ('rest của choose_path = held_without_scene − bytes_transient (tính pending hai lần, PP-29)', '    return OUTSIDE\n',
     '    return sat_sub(r_held_without_scene(p), p.bytes_transient())\n', '[B2 hard_fits]'),
    ('scene = held(SceneTarget), bỏ R Pending(HeldGrant) (Codex r3, PP-30)',
     'return self.held + self.reserved + self.pending, self.scene_held + self.scene_reserved',
     'return self.held + self.reserved + self.pending, self.scene_held', '[B2 đẳng thức]'),
    ('total bỏ pending_release của sổ pool (PP-37)',
     'return self.held + self.reserved + self.pending, self.scene_held + self.scene_reserved',
     'return self.held + self.reserved, self.scene_held + self.scene_reserved', '[B2 đẳng thức]'),
    ('samples::branch trừ mọi byte ô rảnh như đã thả (PP-31)',
     'return chk_sub(r_held_without_scene(p), p.release_gain(p.idle_unpinned()))',
     'return chk_sub(r_held_without_scene(p), sum(p.slots[s].size for s in p.idle_unpinned()))',
     '[B2 samples::branch]'),
    ('instance_room trừ idle_reclaimable (PP-32)',
     'return sat_sub(r_held_without_scene(p), p.release_gain(p.idle_unpinned()))',
     'return sat_sub(r_held_without_scene(p), sum(p.slots[s].size for s in p.idle_unpinned()))',
     '[B2 instance_room]'),
    ('Admit::reclaim trừ cỡ ô đã thả (PP-33)', 'gain = p.release_gain([sid])', 'gain = p.slots[sid].size',
     '[B2 Admit::reclaim]'),
    ('thả R tính là trả ngay toàn bộ byte R (PP-34)', 'return p.release_gain([p.scene_id])',
     'return p.slots[p.scene_id].size', '[B2 shed R]'),
    ('QC: damage không mở rộng khi fallback đổi (PP-38)', 'EXPAND_ON_FALLBACK = True', 'EXPAND_ON_FALLBACK = False',
     '[QC damage]'),
    ('QC: retained target không đổi khi fallback đổi (PP-39)', 'WRITE_R_ON_FALLBACK = True',
     'WRITE_R_ON_FALLBACK = False', '[QC retained]'),
    ('QC: phép nhận chỗ của lớp bỏ vế R (ngưỡng thiếu byte R, Codex r4, PP-41)', 'SCENE_IN_ADMISSION = True',
     'SCENE_IN_ADMISSION = False', '[QC trần cứng]'),
    ('lần thử bị bỏ không nhả pin trước khi thả grant (Codex r5, PP-46): sổ tự kiểm khi thả',
     '        self.unpin_all()  # nhả pin TRƯỚC khi thả grant\n', '', '[I-L4]'),
    ('lần thử bị bỏ không nhả pin, sổ không tự kiểm: oracle sau từng thao tác phải bắt (Codex r5, PP-46)',
     ('        self.unpin_all()  # nhả pin TRƯỚC khi thả grant\n',
      "        assert not s.pinned, ('[I-L4] thả ô bị pin', sid)  # I-L4: không thao tác sổ nào thả ô bị pin\n"),
     ('', ''), '[I-L4]'),
    ('bảo trì không rút ô tiến độ do callback ghi (cửa sổ đứng yên, Codex r5, PP-47)',
     '        for epoch, k in self.mailbox:\n            self.note_completed(epoch, k)\n',
     '        for epoch, k in []:\n            self.note_completed(epoch, k)\n', '[I-L3 cửa sổ đứng yên]'),
    ('lượt rút giữ kết quả complete_up_to của báo cuối (byte về ở báo giữa bị mất, E1 không tới; Codex r6, PP-50)',
     '        for epoch, k in self.mailbox:\n            self.note_completed(epoch, k)\n        self.mailbox = []\n'
     '        return self.maintain()\n',
     '        freed = 0\n        for epoch, k in self.mailbox:\n            freed = self.complete_up_to_at(epoch, k)\n'
     '        self.mailbox = []\n        return freed\n', '[E1 byte trả]'),
    ('E1 do ca kiểm tự đếm: byte trả > 0 luôn tính một khung, bỏ quyết định của máy retry (Codex r6 (3), PP-54)',
     "    frames = acts.count('ngay')\n", '    frames = min(1, len(acts))\n', '[E1 khung xin]'),
    ('thế hệ device: GpuProgress::done bỏ epoch, ô sống thả sau mất device vẫn chờ GPU (Codex r5, PP-44)',
     'return epoch != self.epoch or at <= self.completed', 'return at <= self.completed', '[I-L3]'),
    ('thế hệ device: note_completed bỏ epoch, callback muộn của device cũ trả byte của device mới (Codex r5, PP-45)',
     '        if epoch == self.epoch:\n            self.completed = max(self.completed, k)',
     '        if True:\n            self.completed = max(self.completed, k)', '[I-L3]'),
    ('Q-P15 phương án (b), đã loại theo quyết định: thả R như main dù không tạo chỗ ngay (PP-43)',
     "shed = admission(sat_add(held, R_BYTES - gain), 0, T_BYTES) == 'Fits'",
     "shed = verdict == 'FitsAfterShed' or admission(held, 0, T_BYTES) == 'Fits'", '[Q-P15 (a)]'),
]
LEDGER_INVALID = [
    ('hỏng cú pháp', 'R_BYTES = 1920', 'R_BYTES = = 1920'),
    ('tên không tồn tại', 'T_BYTES = 600', 'T_BYTES = T_BYTES_ + 600'),
]

# Tự kiểm bộ phân loại: đột biến hỏng cú pháp/tên phải được phân loại "không hợp lệ" (không phải "bị bắt").
INVALID_MUTANTS = [
    ('hỏng cú pháp', 'INHERIT = True', 'INHERIT = = True'),
    ('tên không tồn tại', 'INHERIT = True', 'INHERIT = True_'),
]


def classify(returncode, stderr, tag):
    """'bắt' | 'sống' | 'không hợp lệ' | 'sai phép kiểm' (xem chú thích RETRY_MUTANTS)."""
    if returncode == 0:
        return 'sống'
    last = (stderr.strip().splitlines() or [''])[-1]
    if not last.startswith('AssertionError'):
        return 'không hợp lệ'
    return 'bắt' if tag in last else 'sai phép kiểm'


def pairs_of(old, new):
    """Một đột biến là một cặp (cũ, mới), hoặc hai bộ cùng dài khi phải sửa nhiều chỗ cùng lúc."""
    return list(zip(old, new)) if isinstance(old, tuple) else [(old, new)]


def run_mutant(src, old, new, args):
    """Chạy mã mô hình đã sửa qua stdin (thư mục làm việc = thư mục mô hình, để `ledger_model` nhập `retry_model`);
    trả (mã thoát, stderr) hoặc None khi treo."""
    for o, n in pairs_of(old, new):
        src = src.replace(o, n)
    try:
        out = subprocess.run([sys.executable, '-I', '-X', 'utf8', '-', *args], input=src,
                             capture_output=True, text=True, encoding='utf-8', timeout=MUTANT_TIMEOUT,
                             cwd=HERE)
    except subprocess.TimeoutExpired:
        return None
    return out.returncode, out.stderr


def mutate_model(name_file, mutants, invalid, args):
    """Đột biến một tệp mô hình. Trả ((bắt đúng, tổng), (không hợp lệ phân loại đúng, tổng), [sống/sai])."""
    src = open(os.path.join(HERE, name_file), encoding='utf-8').read()
    caught, alive = 0, []
    first = None
    for name, old, new, tag in mutants:
        counts = [src.count(o) for o, _ in pairs_of(old, new)]
        if counts != [1] * len(counts):
            alive.append('%s: %s: chuỗi gốc xuất hiện %r lần' % (name_file, name, counts))
            continue
        res = run_mutant(src, old, new, args)
        if res is None:
            alive.append('%s: %s: treo quá %d s' % (name_file, name, MUTANT_TIMEOUT))
            continue
        kind = classify(res[0], res[1], tag)
        last = (res[1].strip().splitlines() or [''])[-1]
        if first is None:
            first = res
        if kind == 'bắt':
            caught += 1
            print('  đỏ đúng phép kiểm %s: %s: %s' % (tag, name, last[:150]))
        else:
            alive.append('%s: %s: %s (%s)' % (name_file, name, kind, last[:150]))
    inv_ok = 0
    for name, old, new in invalid:
        res = run_mutant(src, old, new, args)
        kind = None if res is None else classify(res[0], res[1], '[')
        if kind == 'không hợp lệ':
            inv_ok += 1
        else:
            alive.append('%s: đột biến không hợp lệ %r bị phân loại %r' % (name_file, name, kind))
    # Tự kiểm: cùng đầu ra của đột biến đầu với nhãn sai phải là "sai phép kiểm", không phải "bắt".
    if first is not None and classify(first[0], first[1], '[nhãn không có]') != 'sai phép kiểm':
        alive.append('%s: bộ phân loại không phát hiện bắt sai phép kiểm' % name_file)
    return (caught, len(mutants)), (inv_ok, len(invalid)), alive


def main(argv):
    print('python', sys.version.split()[0])
    # Cờ phụ (không phải lượt kiểm hợp lệ): `--print-table TÊN` in khối bảng sinh để chép vào kế hoạch; `--scan-report`
    # in mọi token số theo nhóm; `--quick` bỏ đột biến, fuzz và đột biến mô hình.
    opts = {'saved': None, 'print': None, 'report': False, 'quick': False}
    i = 0
    while i < len(argv):
        if argv[i] in ('--saved', '--print-table'):
            opts['saved' if argv[i] == '--saved' else 'print'] = argv[i + 1]
            i += 2
            continue
        if argv[i] not in ('--scan-report', '--quick'):
            sys.exit('đối số lạ: %r' % argv[i])
        opts['report' if argv[i] == '--scan-report' else 'quick'] = True
        i += 1
    if opts['print']:
        gen_print = {name: fn for name, fn in GENERATED.items()}
        if opts['print'] != 're':
            sys.exit('--print-table chỉ in được bảng không cần đầu ra mô hình: re')
        print(render('re', gen_print['re'](None, None, None)))
        return
    if opts['saved']:
        print('(đầu ra đã lưu ở %s; không chạy mô hình, không phải lượt kiểm hợp lệ)' % opts['saved'])
        pool = open(os.path.join(opts['saved'], 'pool.txt'), encoding='utf-8').read().splitlines()
        retry = open(os.path.join(opts['saved'], 'retry.txt'), encoding='utf-8').read().splitlines()
        ledger = open(os.path.join(opts['saved'], 'ledger.txt'), encoding='utf-8').read().splitlines()
    else:
        pool = run_model('pool_model.py')
        retry = run_model('retry_model.py')
        ledger = run_model('ledger_model.py')
    p, r, lg = parse_pool(pool), parse_retry(retry), parse_ledger(ledger)
    pre = ['đầu ra mô hình có dòng không bộ phân tích nào nhận: %r' % ln
           for ln in p['unknown'] + r['unknown'] + lg['unknown']]
    pre += r['problems'] + lg['problems']
    if lg['problems']:
        for msg in pre:
            print('LỆCH:', msg)
        sys.exit('ledger_model: đầu ra thiếu dòng')
    if lg['r_after_evict'] != ('False', 'True', 'True'):
        pre.append('ca Codex r3 (cấp R sau đuổi ô rảnh) %r khác (False, True, True)' % (lg['r_after_evict'],))
    # Codex r5 (1): ô sống của device cũ thả sau mất device rời sổ ngay; callback muộn của device cũ không trả byte của
    # ô device mới.
    if lg['epoch'][0] != 0 or lg['epoch'][2:] != (p_t_bytes(), 0):
        pre.append('thế hệ device: %r khác (0, _, %d, 0)' % (lg['epoch'], p_t_bytes()))
    # Codex r5 (2): lần thử bị bỏ nhả pin trước khi thả grant; không ô nào bị pin ở Releasing.
    if lg['abandon'][0] == 0 or lg['abandon'][1] != 0:
        pre.append('lần thử bị bỏ: %r (phải thả > 0 ô, còn 0 ô bị pin)' % (lg['abandon'],))
    # Codex r5 (4): cửa sổ đứng yên, không đánh thức ⇒ byte kẹt, 0 khung; hẹn bảo trì nội bộ ⇒ trả byte, đúng 1 khung.
    tb = p_t_bytes()
    if lg['idle_window'] != (tb, 0, tb, 1, 'F'):
        pre.append('cửa sổ đứng yên: %r khác (%d, 0, %d, 1, F)' % (lg['idle_window'], tb, tb))
    # Codex r6 (1)–(4): byte trả của lượt rút nhiều báo (byte ở báo giữa) kích hoạt E1 qua máy retry thật; kỳ vọng viết
    # tay từ dòng E1 của bảng R-E (độc lập với kỳ vọng trong ledger_model.py).
    want_drain = [(2, 1000, 1100, tb, tb, ('ngay', 'trùng'), 1, 0, 'F'), (1, 1000, 1100, tb, tb, ('không', 'ngay'), 1, 0, 'F'),
                  (0, 1000, 1100, tb, tb, ('không', 'không'), 0, 0, '-'), (2, 100, 200, tb, tb, ('hẹn', 'hẹn'), 0, 1, 'F')]
    if lg['drain_e1'] != want_drain:
        pre.append('rút ô tiến độ nhiều báo / E1: %r khác %r' % (lg['drain_e1'], want_drain))
    want_e1 = [('ngay', 100), ('trùng', 110), ('khung', 110, [0]), ('hẹn', 300, 610), ('không', 400, 610),
               ('khung', 610, [0]), ('ngay', 1200), ('khung', 1200, [0])]
    if r['e1_fixed'] != want_e1:
        pre.append('E1 ca tất định %r khác %r' % (r['e1_fixed'], want_e1))
    if min(r['e1_suite']) == 0:
        pre.append('E1 bộ ngẫu nhiên: có trường hợp không chạy %r' % (r['e1_suite'],))
    if min(lg['suite']) == 0:
        pre.append('sổ ngẫu nhiên: có trạng thái không được phủ %r' % (lg['suite'],))
    qn, qmax, qs, qin, qout = lg['qc']
    if qn < 6 or qin < 2 or qout < 2:
        pre.append('QC nhiều khung: %r không đủ N ≥ 6, vào ≥ 2, ra ≥ 2' % (lg['qc'],))
    # Q-P15 = (a): bốn ca (GPU chưa xong/đã xong × đúng bằng/thiếu 1 B): chỉ "đã xong, đúng bằng" thả `R`; ca hạn mức.
    want_q = [(False, 'đúng bằng', False, 'f'), (False, 'thiếu 1 B', False, 'f'), (True, 'đúng bằng', True, 'F'),
              (True, 'thiếu 1 B', False, 'f')]
    if [(d, rel, s, q) for d, _, rel, s, q in lg['q_p15']] != want_q or lg['q_p15_quota'][::2] != ('f', 'F'):
        pre.append('Q-P15 (a): ca %r / %r khác kỳ vọng' % (lg['q_p15'], lg['q_p15_quota']))
    rows = model_rows()
    if set(r['cover']) != set(rows) or min(r['cover'].values()) == 0:
        pre.append('phủ dòng R-E %r khác ROWS %r hoặc có dòng 0' % (r['cover'], rows))
    timed = const('gpu/frame_timer.rs', 'MAX_TIMED_PASSES')
    retry_frames = const('gpu/retained/policy.rs', 'RETRY_AFTER_FRAMES')

    s20, s20s = p[('S20', 'single')], p[('S20', 'split')]
    m4, m4s = p[('S20 gốc 4 mẫu', 'single')], p[('S20 gốc 4 mẫu', 'split')]
    s10, s10s = p[('S10x2', 'single')], p[('S10x2', 'split')]
    s8, s8s = p[('S8', 'single')], p[('S8', 'split')]
    want_oracle = {k: 'exact, larger' for k in ('gán sai khoá', 'gán thiếu', 'chỉ số ô ngoài phạm vi')}
    if p['oracle'] != want_oracle:
        pre.append('oracle pool_model: ca âm %r khác %r' % (p['oracle'], want_oracle))
    if s8s['passes'] > timed:
        pre.append('cảnh đo GPU S8 tách có %d pass > MAX_TIMED_PASSES %d' % (s8s['passes'], timed))
    f_s10 = p[('frame2', 'S10x2', 'single')]
    f_s20s = p[('frame2', 'S20', 'split')]
    pr, se, sx, sl, ss = p['pass_ratio'], p['single_exact'], p['split_exact'], p['split_larger'], p['split_span']
    one, two = r['one'], r['two']
    a_times = [t for t, es in two if 0 in es]
    b_times = [t for t, es in two if 1 in es]
    if a_times != one:
        pre.append('hai phần tử: lịch A %r khác lịch một phần tử %r' % (a_times, one))
    ov65 = r[('overflow', 65)]
    if r['overflow_fit'] != [(1200, [64])]:
        pre.append('ca OVERFLOW theo thành viên %r khác [(1200, [64])]' % r['overflow_fit'])
    # Ca headroom đổi (Codex r5), kỳ vọng viết từ bảng R-E: tăng tới đúng biên thử (a) phần tử 1 ở 1.200; giảm dưới biên
    # và P2 chờ rồi headroom giảm giữ đúng lịch một phần tử; P2 chờ rồi headroom tăng thử (a) {0, 1} ở 1.000; thành viên
    # OVERFLOW đúng biên thử (a) phần tử 64 ở 1.200.
    if r['headroom'] != ([(1200, [1])], one, one, [(1000, [0, 1])], [(1200, [64])]):
        pre.append('ca headroom đổi %r khác kỳ vọng' % (r['headroom'],))
    mv = {(c, g, a): (k, ts, mx) for c, g, a, k, ts, mx in r['moved']}
    t_min = model_const('T_MIN')
    seen = model_const('SEEN_MAX')
    ratio = s20['exact'] // s20s['exact']
    s20_gain = str(round(100 * (s20['now'] - s20['exact']) / s20['now']))  # A1 giảm byte S20 bao nhiêu % so hôm nay
    t_cap = int(re.search(r'return min\(\d+ \* 2 \*\* \(k - 1\), (\d+)\)', model_source()).group(1))  # trần T(k)
    window = int(re.search(r'def static\(deficient_at, until=(\d+),', model_source()).group(1))  # cửa sổ N-R1
    late_at = sorted(a for c, g, a in mv if a > one[-1])  # 24.000 ms, hai ca
    early_at = min(a for c, g, a in mv)
    late = [str(c) for c in sorted({c for c, g, a in mv if a > one[-1]})]  # ca chuyển nhóm SAU khi hết lượt

    def cell(row, col, template, *values, row_values=()):
        return (('cell', row, list(row_values), col), template, list(values))

    def para(prefix, template, *values):
        return (('para', prefix), template, list(values))

    pins = [
        para('- Q-L1 (chủ dự án', 'chênh {} lần ở S20 ({} B so {} B)', str(ratio), vn_int(s20['exact']),
             vn_int(s20s['exact'])),
        para('Theo lớp mô tả, quét tuyến tính', '{} cây × 2 thứ tự', vn_int(p['cases'])),
    ]
    pins += [
        cell('| P-C1 |', 'Vấn đề', 'S20 giữ một pass mỗi cha cho {} B cả trước', vn_int(s20['exact'])),
        cell('| P-C1 |', 'Vấn đề', 'Số {} B ({} MiB) chỉ đạt', vn_int(s20s['exact']), vn_dec('%.2f' % (s20s['exact'] / 2 ** 20))),
        cell('| P-C1 |', 'Vấn đề', '(giảm {} %)', s20_gain),
        cell('| P-C1 |', 'Vấn đề', 'khung có {} pass thay {}', str(s20s['passes']), str(s20['passes'])),
        cell('| P-C1 |', 'Cách xử lý', 'S10x2 {} → {} B', vn_int(s10['now']), vn_int(s10['exact'])),
        cell('| P-C3 |', 'Vấn đề', 'giữ {} B ({} B target + attachment 1920 × 1080 × 4 × 4 = {} B', vn_int(m4['exact']),
             vn_int(s20['now']), vn_int(p['att'])),
        cell('| P-C4 |', 'Nguồn', 'MAX_TIMED_PASSES = {}', str(timed)),
        cell('| P-C4 |', 'Vấn đề', 'S20 {} pass', str(s20s['passes'])),
        cell('| P-C4 |', 'Vấn đề', '{} pass không có timestamp', str(s20s['passes'] - timed)),
        cell('| P-C9 |', 'Nguồn', 'RETRY_AFTER_FRAMES = {}', str(retry_frames)),
        cell('| P-C12 |', 'Vấn đề', 'giữ {} B suốt pha 1', vn_int(f_s10[0])),
        cell('| P-C12 |', 'Vấn đề', 'A1 đầu pha 1 {} B, cuối pha 1 {} B', vn_int(f_s10[2]), vn_int(f_s10[3])),
        cell('| P-C12 |', 'Vấn đề', 'S20 tách (SP) đầu {} B, cuối {} B', vn_int(f_s20s[2]), vn_int(f_s20s[3])),
        para('Mỗi lần thử lập **hai** kế hoạch', 'chọn tách ở {} % cây ngẫu nhiên, byte trung bình {}, pass ×{}',
             vn_pct(p['sp_pick']), vn_dec(p['sp_byte']['mean']), vn_dec(p['sp_pass']['mean'])),
        para('Mỗi lần thử lập **hai** kế hoạch', 'luôn tách (pass ×{}, byte {})', vn_dec(pr['mean']), vn_dec(sx['mean'])),
        cell('| **pa2b**', 'Test đỏ trước', '`alias_cousins_share_slot` (S10x2: {} B)', vn_int(s10['exact'])),
        cell('| **pa2b**', 'Test đỏ trước', '`alias_s20_single_pass_no_gain` ({} B)', vn_int(s20['exact'])),
        cell('| **pa3b**', 'Test đỏ trước', '`split_s20_one_target` ({} B, {} pass)', vn_int(s20s['exact']),
             str(s20s['passes'])),
        cell('| N-P1 |', 'Ngân sách', 'Sau pa2b: {} / {} / {} B', vn_int(s20['exact']), vn_int(m4['exact']),
             vn_int(s10['exact'])),
        cell('| N-P1 |', 'Ngân sách', 'sau pa3b (SP): {} / {} / {} B', vn_int(s20s['exact']), vn_int(m4s['exact']),
             vn_int(s10s['exact'])),
        cell('| N-P2 |', 'Ngân sách', '{} / {} (bằng A.1)', str(s20s['passes']), str(s10s['passes'])),
        cell('| N-P6 |', 'Ngân sách', 'S8 (8 lớp anh em 600 × 450 px; không tách {} pass, tách {} pass', str(s8['passes']),
             str(s8s['passes'])),
        cell('| N-P6 |', 'Ngân sách', '{} B so {} B', vn_int(s8['exact']), vn_int(s8s['exact'])),
        cell('| N-P6 |', 'Ngân sách', '≤ `MAX_TIMED_PASSES` = {}', str(timed)),
        cell('| N-P6 |', 'Ngân sách', 'S20 ({} / {} pass)', str(s20['passes']), str(s20s['passes'])),
        cell('| N-P6 |', 'Ngân sách', '{} pass của S20 tách không có timestamp', str(s20s['passes'] - timed)),
        cell('| P-C4 |', 'Cách xử lý', 'S8: {} pass khi tách', str(s8s['passes'])),
        cell('| N-R1 |', 'Ngân sách', '1 phần tử: đúng {} ({} … {} ms)', str(len(one)), vn_int(one[0]),
             vn_int(one[-1])),
        cell('| N-R1 |', 'Ngân sách', '2 phần tử lệch pha: đúng {}', str(len(two))),
        cell('| N-R1 |', 'Ngân sách', '65 hoặc 80 phần tử: mỗi khoá đúng {} lần thử theo hạn', str(ov65[2])),
        cell('| N-R1 |', 'Ngân sách', 'mỗi phần tử tối đa {} lần thử theo hạn', str(max(x[2] for x in mv.values()))),
        cell('| Q-P1 |', 'Quyết định', 'S20 {}→{} B và {}→{} pass', vn_int(s20['exact']), vn_int(s20s['exact']),
             str(s20['passes']), str(s20s['passes'])),
        cell('| Q-P10 |', 'Câu hỏi', '(A.1: byte trung bình {} so {})', vn_dec(sl['mean']), vn_dec(sx['mean'])),
        para('Đọc: (1)', '`split_span` {} so `split_exact` {}', vn_dec(ss['mean']), vn_dec(sx['mean'])),
        para('Đọc: (1)', 'S20 không tách: {} %', s20_gain),
        para('- **I-R5**', '(A.2: {} ms', ms_list(one)),
        para('- **I-R3**', 'mỗi phần tử tối đa {} lần thử theo hạn', str(max(x[2] for x in mv.values()))),
        para('- **I-R3**', 'chuyển nhóm sau khi hết lượt ({} và {} phần tử)', *late),
        para('- **Điều kiện (a) của nhóm `OVERFLOW`', 'A.2: thử (a) ở {} ms, damage chỉ gồm phần tử {}',
             vn_int(r['overflow_fit'][0][0]), str(r['overflow_fit'][0][1][0])),
        para('**Giá của lịch theo phần tử', '{} khung thử trong {} s', str(len(two)), str((two[-1][0] + 999) // 1000)),
        para('**Giá của lịch theo phần tử', 'A ở {} … {}', vn_int(a_times[0]), vn_int(a_times[-1])),
        para('**Giá của lịch theo phần tử', 'B ở {})', ms_list(b_times)),
        para('#### 3.4.3', '(mô hình A.2: {} chuỗi, 0 vi phạm)', vn_int(r['chains'])),
        para('`T(k) = min(', 'T_MIN = {} s', vn_dec('%g' % (t_min / 1000))),
        para('`T(k) = min(', 'N_RETRY_MAX = {}', str(model_const('N_MAX'))),
        para('- **Phần tử** =', 'SEEN_MAX = {}', str(seen)),
        para('- **Phần tử** =', 'phần tử thứ {} trở đi', str(seen + 1)),
        para('**Kiểm của B2.**', '(A.4: {} trạng thái, 0 vi phạm', vn_int(lg['suite'][0])),
        para('**Kịch bản QC (chủ dự án).**', 'ngân sách {} B', vn_int(lg['qc'][1])),
        para('**Kịch bản QC (chủ dự án).**', 'dãy {} khung, chất lượng `{}`, fallback vào {} lần, ra {} lần',
             str(lg['qc'][0]), lg['qc'][2], str(lg['qc'][3]), str(lg['qc'][4])),
    ]
    # Codex r5 (3): mọi số có đơn vị ngoài bảng sinh/khối nguyên văn được ghim, hoặc miễn có lý do (NUM_EXEMPT). N-R2 và
    # các chỗ nêu khoảng cách tối thiểu ghim vào T_MIN; số lượt vào N_MAX; cửa sổ 120 s vào `static(until=…)` của mô hình.
    n_max = model_const('N_MAX')
    per_s = 1000 // t_min
    pins += [
        cell('| N-R2 |', 'Ngân sách', '≥ {} ms ở mọi chuỗi', vn_int(t_min)),
        para('- **I-R2**', '≤ {} khung thử mỗi giây', str(per_s)),
        cell('| RP-5 |', 'Giảm', 'I-R2 chặn ≤ {} khung/giây', str(per_s)),
        para('**Giá của lịch theo phần tử', 'toàn cục tối thiểu {} ms', vn_int(t_min)),
        cell('| Q-P6 |', 'Quyết định', 'toàn cục giữ tối thiểu {} ms', vn_int(t_min)),
        cell('| Q-P6-PM (xác nhận) |', 'Quyết định', 'Giữ tối đa {} lần thử mỗi đợt và khoảng cách tối thiểu {} ms',
             str(n_max), vn_int(t_min)),
        cell('| Q-P6-PM (xác nhận) |', 'Quyết định', 'có ít hơn {} lượt', str(n_max)),
        cell('| Q-P6-PM |', 'Điểm', 'nhận lại đủ {} lượt', str(n_max)),
        para('- **Chuyển nhóm `OVERFLOW`', 'sau {} lần thử phần tử 0', str(n_max)),
        para('- **Chuyển nhóm `OVERFLOW`', 'nhận lại đủ {} lượt', str(n_max)),
        para('- **Chuyển nhóm `OVERFLOW`', 'ít hơn {} lượt', str(n_max)),
        para('- Mô hình A.2 không', 'ít hơn {} lượt', str(n_max)),
        para('`T(k) = min(', 'min({} s × 2^(k−1), {} s)', vn_dec('%g' % (t_min / 1000)), str(t_cap // 1000)),
        para(RETRY_CMD, 'trước ≥ {} ms), I-R3 (mỗi khoá ≤ {} lần thử', vn_int(t_min), str(n_max)),
        para(RETRY_CMD, '{} chuỗi ×', vn_int(r['chains'])),
        para(RETRY_CMD, '`TooLarge` rồi thế hệ tăng ở {} ms', vn_int(r['too_large'][0])),
        para(RETRY_CMD, 'thế hệ tăng ở {} ms), `headroom`', vn_int(r['overflow_fit'][0][0])),
        cell('| N-R1 |', 'Hạng mục', 'trong {} s đồng hồ ảo', str(window // 1000)),
        cell('| N-R1 |', 'Ngân sách', 'cùng {} khung (A.2)', str(len(ov65[1]))),
        cell('| N-R1 |', 'Ngân sách', '(K0M, ba ca A.2): cùng {} khung', str(len(mv[(65, 1, 24000)][1]))),
        para('- **I-R4**', 'trong {} s', str(window // 1000)),
        cell('| **pc2** |', 'Test đỏ trước', 'đếm submit {} s', str(window // 1000)),
        cell('| **pc3** |', 'Test đỏ trước', '"{} khung"', str(retry_frames)),
        cell('| **pc0** |', 'Test đỏ trước', 'thế hệ đổi ở {} ms ⇒ damage', vn_int(r['overflow_fit'][0][0])),
        cell('| **pc0** |', 'Test đỏ trước', 'phần tử 0 hết thiếu ở {} ms', vn_int(late_at[0])),
        cell('| **pc0** |', 'Test đỏ trước', '0..7 hết thiếu ở {} ms', vn_int(late_at[1])),
        cell('| **pc0** |', 'Test đỏ trước', '0..15 hết thiếu ở {} ms', vn_int(early_at)),
        cell('| **pc0** |', 'Test đỏ trước', 'ngẫu nhiên {} chuỗi', vn_int(r['chains'])),
        cell('| #178 |', 'Đóng khi', 'khớp trên {} chuỗi', vn_int(r['chains'])),
        para('pa4 (GPU', '(CPU {} chuỗi)', vn_int(r['chains'])),
        cell('| Q-P1 |', 'Câu hỏi', 'để S20 đạt {} B?', vn_int(s20s['exact'])),
        para('- **Tiến độ GPU theo submit', 'byte kẹt, {} khung', str(lg['idle_window'][1])),
        para(LEDGER_CMD, 'vẫn tính, {} khung', str(lg['idle_window'][1])),
        para('- Hệ quả xuyên khung', 'một dãy {} khung', str(lg['qc'][0])),
        para('- 2026-12-21 (lượt sửa sau review Codex r3', '(≤ {} pass)', str(timed)),
        para(POOL_CMD, '(≤ {} pass khi', str(timed)),
        para('Lệnh (từ gốc repo)', 'timeout tiến trình con: {} s, {} s, {} s', vn_int(TIMEOUT['pool_model.py']),
             vn_int(TIMEOUT['retry_model.py']), vn_int(TIMEOUT['ledger_model.py'])),
        para('1. **Khối nguyên văn.**', 'timeout {} s.', str(MUTANT_TIMEOUT)),
        para('1. **Khối nguyên văn.**', '"≤ {} khung thử mỗi giây"', str(per_s)),
    ]
    # Ca chuyển nhóm in ra phải là đúng ba ca kế hoạch nêu (65/1/24.000, 80/8/24.000, 80/16/3.500).
    if sorted(mv) != [(65, 1, 24000), (80, 8, 24000), (80, 16, 3500)]:
        pre.append('ca chuyển nhóm %r khác ba ca của kế hoạch' % sorted(mv))
    blocks = (('### A.1 `pool_model.py`: đỉnh bộ nhớ theo thuật toán (#174)', pool),
              ('### A.2 `retry_model.py`: lịch theo phần tử (#178)', retry),
              ('### A.4 `ledger_model.py`: sổ của pool, mọi nơi đọc byte, QC nhiều khung (#179, Q-P13)', ledger))
    text = open(PLAN, encoding='utf-8').read()
    gen = {name: fn(p, r, lg) for name, fn in GENERATED.items()}
    n, problems, spans = evaluate(Doc(text), pins, blocks, rows, gen)
    base = set(problems)
    problems = pre + problems
    n += 6  # phân tích đủ dòng, phủ R-E = ROWS, ba ca chuyển nhóm, ca Codex r3 sổ, phủ trạng thái sổ, QC
    for msg in problems:
        print('LỆCH:', msg)
    print('bảng sinh: %d (%s), %d dòng thân; bảng viết tay có chữ số: %d, đều miễn có lý do'
          % (len(gen), ', '.join(sorted(gen)), sum(len(v) - 2 for v in gen.values()),
             sum(1 for _, _, body in hand_tables(text) if any(re.search(r'\d', c) for row in body for c in row))))
    checks = []  # (mô tả, đỏ?) của các ca hồi quy/âm tính; mỗi ca phải đỏ

    def red(mutated, want=None):
        got = set(evaluate(Doc(mutated), pins, blocks, rows, gen)[1])
        return got != base and (want is None or any(want in m for m in got))
    # Ca hồi quy Codex r4: `N_RETRY_MAX = 6` → `60` trong đoạn của bảng R-E. So chuỗi con (bộ kiểm r4) cho qua; token
    # nguyên vẹn phải đỏ.
    r4 = text.replace('`N_RETRY_MAX = 6`.', '`N_RETRY_MAX = 60`.', 1)
    assert r4 != text, 'không thấy `N_RETRY_MAX = 6`. trong kế hoạch'
    sub_base = set(evaluate(Doc(text), pins, blocks, rows, gen, token=False)[1])
    r4_sub_red = set(evaluate(Doc(r4), pins, blocks, rows, gen, token=False)[1]) != sub_base
    checks.append(('ca Codex r4 `N_RETRY_MAX = 6` → `60` (so chuỗi con như bản r4: %s)'
                   % ('đỏ' if r4_sub_red else 'xanh'), red(r4, 'không là token nguyên vẹn')))
    # Ca âm tính của Codex r2: ô "Hôm nay" của S20 (nay trong bảng sinh) thành 999 ⇒ phải đỏ.
    s20row = Doc(text).cell('| S20 (20 lớp anh em', 'Hôm nay (Σ ô)')
    checks.append(('ca âm tính S20 "Hôm nay" = 999',
                   s20row is not None and red(text[:s20row[0][0]] + ' 999 ' + text[s20row[0][1]:], 'bảng sinh')))
    # Ca xoá tiêu đề khối A.1: phải báo "thiếu khối" có kiểm soát, không ném ngoại lệ.
    gone = text.replace(blocks[0][0] + '\n', '### A.1 (tiêu đề đã xoá)\n', 1)
    checks.append(('ca xoá tiêu đề A.1 (báo thiếu khối có kiểm soát)', red(gone, 'thiếu khối nguyên văn')))
    # Bảng số mới viết tay, không sinh, không miễn ⇒ đỏ; dấu đóng của một bảng sinh bị xoá ⇒ đỏ.
    checks.append(('ca bảng số viết tay mới không miễn',
                   red(text + '\n| Ca | Byte |\n|---|---|\n| x | 1.080.000 |\n', 'không miễn')))
    checks.append(('ca xoá dấu đóng bảng sinh', red(text.replace('<!-- /model:table -->', '', 1), 'bảng sinh')))
    # Ca hồi quy Codex r5 (3): N-R2 `≥ 500 ms` → `5000 ms`. Bộ kiểm r4 (không quét số có đơn vị, không ghim N-R2) cho
    # qua; bộ kiểm này phải đỏ (ghim T_MIN và quét).
    nr2 = text.replace('| ≥ 500 ms ở mọi chuỗi', '| ≥ 5000 ms ở mọi chuỗi', 1)
    assert nr2 != text, 'không thấy N-R2 `≥ 500 ms ở mọi chuỗi` trong kế hoạch'
    pins_r4 = [x for x in pins if x[0][:2] != ('cell', '| N-R2 |')]
    r4_base = set(evaluate(Doc(text), pins_r4, blocks, rows, gen, scan=False)[1])
    nr2_old_red = set(evaluate(Doc(nr2), pins_r4, blocks, rows, gen, scan=False)[1]) != r4_base
    checks.append(('ca Codex r5 N-R2 `≥ 500 ms` → `5000 ms` (bộ kiểm r4, không quét, không ghim N-R2: %s)'
                   % ('đỏ' if nr2_old_red else 'xanh'), red(nr2, 'N-R2') and not nr2_old_red))
    # Số có đơn vị mới trong văn xuôi, không ghim, không miễn ⇒ đỏ; miễn không còn khớp ⇒ đỏ.
    checks.append(('ca số có đơn vị mới không ghim, không miễn',
                   red(text + '\nKhoảng cách mới 750 ms.\n', 'không ghim, không sinh, không miễn')))
    checks.append(('ca miễn số không còn khớp', red(text.replace('`REMOTE_EXIT=0`', '`REMOTE_EXIT`', 1),
                                                    'miễn số không còn khớp')))
    for what, ok in checks:
        print('%s: %s' % (what, 'đỏ' if ok else 'XANH (lỗi)'))
    report, alive = mutate_text(text, pins, blocks, rows, gen, spans)
    for group, kinds in report.items():
        print('đột biến %s: %s bị bắt' % (group, ', '.join('%s %d/%d' % (k, c, n_) for k, (c, n_) in kinds.items())))
    (c3, t3), (i3, j3), alive3 = mutate_model('retry_model.py', RETRY_MUTANTS, INVALID_MUTANTS, ['--fixed-only'])
    print('đột biến mô hình retry (--fixed-only): %d/%d bị bắt đúng phép kiểm' % (c3, t3))
    print('đột biến không hợp lệ phân loại đúng: %d/%d' % (i3, j3))
    (c4, t4), (i4, j4), alive4 = mutate_model('ledger_model.py', LEDGER_MUTANTS, LEDGER_INVALID, [])
    print('đột biến mô hình sổ (mỗi nơi đọc B2 + QC): %d/%d bị bắt đúng phép kiểm' % (c4, t4))
    print('đột biến không hợp lệ (mô hình sổ) phân loại đúng: %d/%d' % (i4, j4))
    alive3 = alive3 + alive4
    for a in alive + alive3:
        print('ĐỘT BIẾN SỐNG:', a)
    bad = len(problems) + len(alive) + len(alive3) + sum(1 for _, ok in checks if not ok)
    print('check_plan: %d phép kiểm, %d số ghim, %d lệch' % (n, len(spans), bad))
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main(sys.argv[1:])
