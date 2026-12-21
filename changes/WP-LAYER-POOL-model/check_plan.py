# Đối chiếu số trong changes/WP-LAYER-POOL.md với đầu ra của hai mô hình và với hằng số trong mã. Cục bộ, không ghi tệp.
# Chạy từ gốc repo: python -I -X utf8 changes/WP-LAYER-POOL-model/check_plan.py [--saved DIR]
# (`--saved DIR`: đọc DIR/pool.txt và DIR/retry.txt, đầu ra đã lưu của hai mô hình, thay vì chạy lại; chỉ để thử nhanh
# phần đối chiếu văn bản, không phải lượt kiểm hợp lệ.)
#
# Vì sao có tệp này: các vòng review trước lặp cùng một loại lỗi (số trong kế hoạch lệch với mô hình, bảng R-E lệch với
# mã mô hình). Mọi số "tính" trong kế hoạch phải nằm trong bảng PINS dưới đây hoặc trong khối nguyên văn A.1/A.2. Tệp này
# chạy lại hai mô hình (có timeout), in đầu ra, rồi kiểm:
#  (1) khối A.1/A.2 trùng từng dòng đầu ra; mọi dòng đầu ra đều được bộ phân tích nhận (không bỏ sót dòng/sự kiện);
#  (2) mỗi số ghim nằm ĐÚNG chỗ: ô bảng (neo bằng nhãn hàng và tiêu đề cột) hoặc đoạn văn (neo bằng tiền tố), trong một
#      mẫu câu chứa số, và mẫu đó xuất hiện ĐÚNG MỘT lần trong ô/đoạn (số trùng ở cột khác không cứu được số sai);
#  (3) hằng số kế hoạch dẫn khớp mã; tập dòng của bảng R-E trùng tập nhãn mô hình đếm, mỗi dòng chạy ≥ 1 lần;
#  (4) đột biến chủ ý: đổi TỪNG số ghim (và một số mỗi dòng của khối nguyên văn) trong bản sao tài liệu trong bộ nhớ
#      ⇒ phép kiểm phải đỏ; đột biến mô hình retry (chạy `--fixed-only` trên mã đã sửa trong bộ nhớ, có timeout) ⇒ phải đỏ.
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


def model_rows():
    return ast.literal_eval(re.search(r'^ROWS = (\(.*\))$', model_source(), re.M).group(1))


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
    ('two', r'hai phần tử: (\d+) sự kiện (\[.*\])'),
]


LEDGER_PATTERNS = [
    ('texture_budget', r'texture_budget: ngân sách (\d+), cố định \+ pool (\d+) \((lớn hơn|bằng|thấp hơn)\) ⇒ (\d+)'),
    ('r_after_evict', r'cấp R sau đuổi ô rảnh, GPU chưa xong: hard_fits (False|True) \(công thức hôm nay (False|True)\); '
     r'sau complete_up_to: (False|True)'),
    ('r_pending', r'R Pending\(HeldGrant\): total (\d+) scene (\d+) trước commit, total (\d+) scene (\d+) sau commit; '
     r'held_without_scene (\d+) cả hai'),
    ('suite', r'sổ ngẫu nhiên: trạng thái (\d+), có Pending\(HeldGrant\) (\d+), R Pending (\d+), có pending_release (\d+), '
     r'có ô rảnh (\d+) \(GPU chưa xong (\d+)\), evict_idle trước commit (\d+), lần kiểm ở ngân sách không vượt '
     r'phần cố định \+ pool (\d+)'),
    ('qc_frame', r'QC \((a|b)\) khung (\d+): thu hồi (\d), GPU xong (\d), damage ứng dụng ([^;]+); lớp ([Ff]), '
     r'R (tạo|có|thả|không), đường ([PCFD]), damage ([^;]+); byte tính (\d+)'),
    ('qc', r'QC nhiều khung sát ngưỡng, Q-P15 \((a|b)\): (\d+) khung, ngân sách (\d+) \(ngoài pool \+ R \+ lớp\), chất '
     r'lượng ([Ff]+), fallback vào (\d+) ra (\d+); damage, R và trần khớp ở mọi khung'),
]
LEDGER_COUNT = {'texture_budget': 6, 'qc_frame': 16, 'qc': 2}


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
    v['qc'] = {m.group(1): (int(m.group(2)), int(m.group(3)), m.group(4), int(m.group(5)), int(m.group(6)))
               for m in got['qc']}
    v['qc_frame'] = {}
    for m in got['qc_frame']:
        v['qc_frame'].setdefault(m.group(1), []).append((int(m.group(2)),) + m.groups()[2:9] + (int(m.group(10)),))
    if sorted(v['qc']) != ['a', 'b'] or any([r[0] for r in v['qc_frame'].get(k, [])] != list(range(8)) for k in 'ab'):
        v['problems'].append('ledger_model: QC phải có hai luật (a), (b), mỗi luật khung 0..7 %r' % sorted(v['qc']))
    return v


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
    m = got['two'][0]
    # Danh sách đầy đủ: mỗi sự kiện (t, [id, ...]) với MỌI id (sự kiện nhiều phần tử không bị bỏ); số sự kiện phân tích
    # phải bằng số mô hình in.
    two = ast.literal_eval(m.group(2))
    assert all(isinstance(t, int) and isinstance(es, list) and all(isinstance(e, int) for e in es) for t, es in two)
    if len(two) != int(m.group(1)):
        v['problems'].append('hai phần tử: mô hình in %s sự kiện, phân tích được %d' % (m.group(1), len(two)))
    v['two'] = two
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


def evaluate(doc, pins, blocks, rows_model):
    """Trả (số phép kiểm, [vấn đề], [vị trí số ghim])."""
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
    # Bảng R-E: tập dòng = tập nhãn mô hình đếm.
    n += 1
    rows_plan = re_rows(doc)
    if rows_plan is None:
        problems.append('thiếu bảng R-E (dòng tiêu đề không thấy)')
    elif rows_plan != set(rows_model):
        problems.append('bảng R-E %s khác nhãn mô hình %s' % (sorted(rows_plan), sorted(rows_model)))
    return n, problems, sorted(set(spans))


def re_rows(doc):
    head = '| Dòng | Sự kiện | Điều kiện | Chuyển |'
    if head not in doc.lines:
        return None
    i = doc.lines.index(head)
    out = set()
    for ln in doc.lines[i + 2:]:
        if not ln.startswith('|'):
            break
        out.add(ln.split('|')[1].strip())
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


def bump(s):
    """Đổi chữ số cuối của `s` (một số định dạng tiếng Việt) thành chữ số khác; giá trị không có chữ số (vd. dãy chất
    lượng `FfFF…` của QC) thì đổi hoa/thường chữ cái cuối."""
    digits = [i for i, ch in enumerate(s) if ch.isdigit()]
    if digits:
        k = digits[-1]
        return s[:k] + str((int(s[k]) + 1) % 10) + s[k + 1:]
    k = max(i for i, ch in enumerate(s) if ch.isalpha())
    return s[:k] + s[k].swapcase() + s[k + 1:]


def mutate_text(text, pins, blocks, rows_model, spans):
    """Đột biến từng số ghim, rồi một số mỗi dòng của khối nguyên văn. Bị bắt = tập vấn đề khác tập vấn đề của bản gốc
    (bản gốc đã lệch thì đột biến không được tính là bắt chỉ vì lệch có sẵn). Trả (bắt/tổng số ghim, bắt/tổng khối,
    sống)."""
    alive = []
    caught = 0
    base_problems = set(evaluate(Doc(text), pins, blocks, rows_model)[1])
    for lo, hi in spans:
        doc = Doc(text[:lo] + bump(text[lo:hi]) + text[hi:])
        if set(evaluate(doc, pins, blocks, rows_model)[1]) != base_problems:
            caught += 1
        else:
            alive.append('số ghim %r ở ký tự %d' % (text[lo:hi], lo))
    base = Doc(text)
    bcaught = btotal = 0
    for heading, _ in blocks:
        if code_block(base.lines, heading) is None:
            alive.append('khối nguyên văn %r không có để đột biến' % heading)
            continue
        i = base.lines.index(heading)
        j = next(k for k in range(i, len(base.lines)) if base.lines[k].startswith('```'))
        k = j + 1
        while not base.lines[k].startswith('```'):
            m = list(re.finditer(r'\d+', base.lines[k]))
            if m:
                btotal += 1
                lo, hi = base.starts[k] + m[-1].start(), base.starts[k] + m[-1].end()
                doc = Doc(text[:lo] + bump(text[lo:hi]) + text[hi:])
                if set(evaluate(doc, pins, blocks, rows_model)[1]) != base_problems:
                    bcaught += 1
                else:
                    alive.append('khối nguyên văn dòng %d' % (k + 1))
            k += 1
    return (caught, len(spans)), (bcaught, btotal), alive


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


def run_mutant(src, old, new, args):
    """Chạy mã mô hình đã sửa qua stdin; trả (mã thoát, stderr) hoặc None khi treo."""
    try:
        out = subprocess.run([sys.executable, '-I', '-X', 'utf8', '-', *args], input=src.replace(old, new),
                             capture_output=True, text=True, encoding='utf-8', timeout=MUTANT_TIMEOUT)
    except subprocess.TimeoutExpired:
        return None
    return out.returncode, out.stderr


def mutate_model(name_file, mutants, invalid, args):
    """Đột biến một tệp mô hình. Trả ((bắt đúng, tổng), (không hợp lệ phân loại đúng, tổng), [sống/sai])."""
    src = open(os.path.join(HERE, name_file), encoding='utf-8').read()
    caught, alive = 0, []
    first = None
    for name, old, new, tag in mutants:
        if src.count(old) != 1:
            alive.append('%s: %s: chuỗi gốc xuất hiện %d lần' % (name_file, name, src.count(old)))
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
    if argv[:1] == ['--saved']:
        print('(đầu ra đã lưu ở %s; không chạy mô hình, không phải lượt kiểm hợp lệ)' % argv[1])
        pool = open(os.path.join(argv[1], 'pool.txt'), encoding='utf-8').read().splitlines()
        retry = open(os.path.join(argv[1], 'retry.txt'), encoding='utf-8').read().splitlines()
        ledger = open(os.path.join(argv[1], 'ledger.txt'), encoding='utf-8').read().splitlines()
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
    if min(lg['suite']) == 0:
        pre.append('sổ ngẫu nhiên: có trạng thái không được phủ %r' % (lg['suite'],))
    for rule, (qn, qmax, qs, qin, qout) in sorted(lg['qc'].items()):
        if qn < 6 or qin < 2 or qout < 2:
            pre.append('QC nhiều khung (%s): %r không đủ N ≥ 6, vào ≥ 2, ra ≥ 2' % (rule, lg['qc'][rule]))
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
    mv = {(c, g, a): (k, ts, mx) for c, g, a, k, ts, mx in r['moved']}
    t_min = model_const('T_MIN')
    seen = model_const('SEEN_MAX')
    ratio = s20['exact'] // s20s['exact']
    late = [str(c) for c in sorted({c for c, g, a in mv if a > one[-1]})]  # ca chuyển nhóm SAU khi hết lượt

    def cell(row, col, template, *values, row_values=()):
        return (('cell', row, list(row_values), col), template, list(values))

    def para(prefix, template, *values):
        return (('para', prefix), template, list(values))

    T2 = 'Hôm nay (Σ ô)', 'A1 (một pass', 'A1 + A2 (tách)', 'Pass (một / tách)'
    pins = [
        para('- Q-L1 (chủ dự án', 'chênh {} lần ở S20 ({} B so {} B)', str(ratio), vn_int(s20['exact']),
             vn_int(s20s['exact'])),
        para('Theo lớp mô tả, quét tuyến tính', '{} cây × 2 thứ tự', vn_int(p['cases'])),
    ]
    for row, a, c in (('| S20 (20 lớp anh em', s20, s20s), ('| S20, gốc 4 mẫu', m4, m4s), ('| S10x2 (10 lớp', s10, s10s)):
        pins += [cell(row, T2[0], '{}', vn_int(a['now'])), cell(row, T2[1], '{}', vn_int(a['exact'])),
                 cell(row, T2[2], '{}', vn_int(c['exact'])),
                 cell(row, T2[3], '{} / {}', str(a['passes']), str(c['passes']))]
    pins += [
        cell('| {} cây ngẫu nhiên', T2[1], '{} ({})', vn_dec(se['mean']), vn_dec(se['p50']), row_values=[vn_int(p['cases'])]),
        cell('| {} cây ngẫu nhiên', T2[2], '{} ({})', vn_dec(sx['mean']), vn_dec(sx['p50']), row_values=[vn_int(p['cases'])]),
        cell('| {} cây ngẫu nhiên', T2[3], 'pass ×{} (p50 ×{}, lớn nhất ×{})', vn_dec(pr['mean']), vn_dec(pr['p50']),
             vn_dec(pr['max']), row_values=[vn_int(p['cases'])]),
        cell('| Như trên, chính sách SP', T2[2], '{} (p50 {}); chọn tách ở {} % ca', vn_dec(p['sp_byte']['mean']),
             vn_dec(p['sp_byte']['p50']), vn_pct(p['sp_pick'])),
        cell('| Như trên, chính sách SP', T2[3], 'pass ×{}', vn_dec(p['sp_pass']['mean'])),
        cell('| P-C1 |', 'Vấn đề', 'S20 giữ một pass mỗi cha cho {} B cả trước', vn_int(s20['exact'])),
        cell('| P-C1 |', 'Vấn đề', 'Số {} B (1,03 MiB) chỉ đạt', vn_int(s20s['exact'])),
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
        para('**Kịch bản QC (chủ dự án).**', 'ngân sách {} B', vn_int(lg['qc']['a'][1])),
        para('**Kịch bản QC (chủ dự án).**', '(a): dãy {} khung, chất lượng `{}`, fallback vào {} lần, ra {} lần',
             str(lg['qc']['a'][0]), lg['qc']['a'][2], str(lg['qc']['a'][3]), str(lg['qc']['a'][4])),
        para('**Kịch bản QC (chủ dự án).**', '(b): dãy {} khung, chất lượng `{}`, fallback vào {} lần, ra {} lần',
             str(lg['qc']['b'][0]), lg['qc']['b'][2], str(lg['qc']['b'][3]), str(lg['qc']['b'][4])),
    ]
    # Ca chuyển nhóm in ra phải là đúng ba ca kế hoạch nêu (65/1/24.000, 80/8/24.000, 80/16/3.500).
    if sorted(mv) != [(65, 1, 24000), (80, 8, 24000), (80, 16, 3500)]:
        pre.append('ca chuyển nhóm %r khác ba ca của kế hoạch' % sorted(mv))
    blocks = (('### A.1 `pool_model.py`: đỉnh bộ nhớ theo thuật toán (#174)', pool),
              ('### A.2 `retry_model.py`: lịch theo phần tử (#178)', retry),
              ('### A.4 `ledger_model.py`: sổ của pool, mọi nơi đọc byte, QC nhiều khung (#179, Q-P13)', ledger))
    text = open(PLAN, encoding='utf-8').read()
    n, problems, spans = evaluate(Doc(text), pins, blocks, rows)
    problems = pre + problems
    n += 6  # phân tích đủ dòng, phủ R-E = ROWS, ba ca chuyển nhóm, ca Codex r3 sổ, phủ trạng thái sổ, QC
    for msg in problems:
        print('LỆCH:', msg)
    # Ca âm tính của Codex r2: cột "Hôm nay" của S20 thành 999 (số đúng vẫn còn ở cột A1) ⇒ phải đỏ.
    d0 = Doc(text)
    s20row = d0.cell('| S20 (20 lớp anh em', T2[0])
    neg = text[:s20row[0][0]] + ' 999 ' + text[s20row[0][1]:]
    neg_red = set(evaluate(Doc(neg), pins, blocks, rows)[1]) != set(problems) - set(pre)
    print('ca âm tính S20 "Hôm nay" = 999: %s' % ('đỏ' if neg_red else 'XANH (lỗi)'))
    # Ca xoá tiêu đề khối A.1: phải báo "thiếu khối" có kiểm soát, không ném ngoại lệ.
    gone = text.replace(blocks[0][0] + '\n', '### A.1 (tiêu đề đã xoá)\n', 1)
    gone_probs = evaluate(Doc(gone), pins, blocks, rows)[1]
    gone_red = any(m.startswith('thiếu khối nguyên văn') for m in gone_probs)
    print('ca xoá tiêu đề A.1: %s' % ('đỏ có kiểm soát' if gone_red else 'XANH (lỗi)'))
    (c1, t1), (c2, t2), alive = mutate_text(text, pins, blocks, rows, spans)
    print('đột biến số ghim: %d/%d bị bắt' % (c1, t1))
    print('đột biến khối nguyên văn: %d/%d bị bắt' % (c2, t2))
    (c3, t3), (i3, j3), alive3 = mutate_model('retry_model.py', RETRY_MUTANTS, INVALID_MUTANTS, ['--fixed-only'])
    print('đột biến mô hình retry (--fixed-only): %d/%d bị bắt đúng phép kiểm' % (c3, t3))
    print('đột biến không hợp lệ phân loại đúng: %d/%d' % (i3, j3))
    (c4, t4), (i4, j4), alive4 = mutate_model('ledger_model.py', LEDGER_MUTANTS, LEDGER_INVALID, [])
    print('đột biến mô hình sổ (mỗi nơi đọc B2 + QC): %d/%d bị bắt đúng phép kiểm' % (c4, t4))
    print('đột biến không hợp lệ (mô hình sổ) phân loại đúng: %d/%d' % (i4, j4))
    alive3 = alive3 + alive4
    for a in alive + alive3:
        print('ĐỘT BIẾN SỐNG:', a)
    bad = len(problems) + len(alive) + len(alive3) + (0 if neg_red else 1) + (0 if gone_red else 1)
    print('check_plan: %d phép kiểm, %d số ghim, %d lệch' % (n, len(spans), bad))
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main(sys.argv[1:])
