# Đối chiếu số trong changes/WP-LAYER-POOL.md với đầu ra của ba mô hình và với hằng số trong mã. Cục bộ, không ghi tệp.
# Chạy từ gốc repo: python -I -B -X utf8 changes/WP-LAYER-POOL-model/check_plan.py [--saved DIR] [--scan-report] [--quick]
#   [--print-table re]
# (`--saved DIR`: đọc DIR/pool.txt, DIR/retry.txt và DIR/ledger.txt, đầu ra đã lưu của ba mô hình (`pool_model.py`,
# `retry_model.py`, `ledger_model.py`), thay vì chạy lại; `--scan-report`: in mọi token số theo nhóm; `--quick`: bỏ đột
# biến và fuzz; `--print-table re`: in khối bảng R-E sinh từ `RE_TABLE`. Các cờ này chỉ để thử nhanh, không phải lượt
# kiểm hợp lệ.)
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
#  (5) hằng số kế hoạch dẫn khớp mã; bảng R-E là bảng sinh, nhãn DUY NHẤT (Codex r6), danh sách nhãn = `ROWS`, mỗi
#      dòng ≥ 1 lần; ca E1 (rút nhiều báo, bốn quyết định) đúng;
#  (6) ĐỘT BIẾN TỰ ĐỘNG trên bản sao tài liệu trong bộ nhớ: ở MỌI vị trí của sáu nhóm (số ghim, số trong mẫu ghim, ô
#      bảng sinh, số cuối dòng khối nguyên văn, token cụm miễn, token ngữ cảnh): nối/đổi/bỏ một chữ số ⇒ phải đỏ; ca hồi
#      quy Codex r2..r6 phải đỏ; đột biến mô hình chạy trên mã đã sửa trong bộ nhớ, chỉ tính "bị bắt" khi
#      `AssertionError` mang đúng nhãn;
#  (8) QUÉT ĐẢO NGƯỢC (Codex r6): mọi token số của toàn văn (trừ bảng sinh, khối nguyên văn) phải ghim, thuộc cụm miễn
#      (đếm chỗ) hoặc thuộc ngữ cảnh khai báo (đếm và băm); FUZZ định dạng ở mọi số ghim và ở câu chèn mới.
# Lệch hoặc đột biến sống ⇒ mã thoát 1.
import ast
import bisect
import hashlib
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
# Mọi tiến trình Python con: cô lập (`-I`), không ghi `__pycache__` (`-B`, Codex r8), UTF-8.
PYTHON = [sys.executable, '-I', '-B', '-X', 'utf8']
NO_B_RE = re.compile(r'python3? -I (?!-B )')  # lệnh Python trong tài liệu/chú thích thiếu `-B`


def bytecode_files():
    """{đường dẫn: (mtime, cỡ)} của mọi tệp trong các `__pycache__` dưới thư mục mô hình."""
    out = {}
    for root, _, files in os.walk(HERE):
        if os.path.basename(root) == '__pycache__':
            for name in files:
                st = os.stat(os.path.join(root, name))
                out[os.path.relpath(os.path.join(root, name), HERE)] = (st.st_mtime_ns, st.st_size)
    return out


def new_bytecode(before, after):
    """Tệp bytecode mới hoặc đã đổi giữa hai lần chụp (tệp có sẵn từ trước, không đổi, thì không tính)."""
    return sorted(k for k, v in after.items() if before.get(k) != v)


def run_model(name, args=()):
    t0 = time.time()
    try:
        out = subprocess.run([*PYTHON, os.path.join(HERE, name), *args], capture_output=True, text=True,
                             encoding='utf-8', timeout=TIMEOUT[name])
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
    # Hẹn bảo trì nội bộ (Q-P16 = (a)): mười sáu ca viết tay (mất device và lịch retry còn lượt từ Codex r7, vòng lặp
    # native chỉ thức vì việc của cửa sổ từ Codex r8) và bộ ngẫu nhiên.
    ('mt_case', r'hẹn bảo trì (native|wasm): ([^:]+): bảo trì ở ' + LIST + r' ms, byte trả ' + LIST + r', E1 \[([^\]]*)\], '
     r'khung xin (\d+), khung (\d+), lớp ([Ff-]), pending_release (\d+); mất device ở ' + LIST + r' ms \[([^\]]*)\] trả '
     + LIST + r'; lần thử ở ' + LIST + r' ms \[([^\]]*)\], lượt (\d+|-)→(\d+|-)'),
    ('mt_random', r'hẹn bảo trì ngẫu nhiên: chuỗi (\d+) \(native (\d+), wasm (\d+)\), lần bảo trì (\d+) \(có byte (\d+)\), '
     r'E1 ngay (\d+), không (\d+), khác (\d+), đóng cửa sổ (\d+), mất device (\d+), ẩn (\d+), callback gộp (\d+), '
     r'callback lặp/muộn (\d+); còn lượt retry (\d+), lần thử theo hạn (\d+), \(a\) (\d+), hạn trùng lần bảo trì (\d+), '
     r'bảo trì xen giữa hai lần thử (\d+); mất device ghi nhận ở bảo trì (\d+), about_to_wait (\d+), lần thử (\d+), '
     r'callback mất device lặp (\d+); số lần bảo trì do hẹn ≤ thời gian / T_MIN và byte về trong T_MIN sau khi GPU xong '
     r'ở mọi chuỗi'),
]
LEDGER_COUNT = {'texture_budget': 6, 'q_p15': 4, 'qc_frame': 8, 'drain_e1': 4, 'mt_case': 16}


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
    # (loại, tên, mốc bảo trì, byte trả, việc E1, khung xin, khung, lớp, pending_release, mốc ghi nhận mất device, mốc của
    # chủ sổ đã ghi nhận, byte device_lost trả, mốc lần thử, loại lần thử, lượt đầu, lượt cuối)
    v['mt'] = [(m.group(1), m.group(2), ints(m.group(3)), ints(m.group(4)), m.group(5), int(m.group(6)), int(m.group(7)),
                m.group(8), int(m.group(9)), ints(m.group(10)), m.group(11), ints(m.group(12)), ints(m.group(13)),
                m.group(14), m.group(15), m.group(16)) for m in got['mt_case']]
    v['mt_random'] = tuple(int(x) for x in got['mt_random'][0].groups())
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
    'Q-P10, Q-P11': 'điểm còn chờ (hoãn), văn xuôi: tên câu hỏi',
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


# ---- (8) quét ĐẢO NGƯỢC mọi token số (Codex r6) ----
# Lớp lỗi lặp năm vòng: bộ quét dựa trên regex "số + đơn vị" luôn có kẽ hở định dạng (r5: `500  ms` hai dấu cách,
# `N_RETRY_MAX = -6` có dấu đều không bị thấy). Thiết kế đảo ngược: token hoá TOÀN văn bản kế hoạch (trừ ba khối nguyên văn
# và các bảng sinh, đã so toàn văn), và MỌI token số là CẦN GIẢI TRÌNH, không dùng danh sách đơn vị. Token số: mọi dãy
# chữ số (kể cả dính chữ bên trái như `S20`, `u64`), với dấu âm/dương đứng trước (`-`, `+`, `−`; dấu không dính chữ/số
# bên trái, nên `k−1` là phép trừ), dấu nghìn/thập phân `.`/`,`/NBSP/khoảng trắng hẹp/`'` giữa hai chữ số, phần mũ khoa
# học (`5e2`, `5E+02`) và luỹ thừa `2^64`; chữ số Unicode (`\d`), chữ số mũ/chỉ số (`²`, `⁶⁴`, `₂`). Số La Mã không tính.
# Mỗi token phải: (i) nằm trong chỗ khớp của một số ghim (mẫu câu đã so đúng nguyên văn, gồm số viết sẵn trong mẫu), (ii)
# nằm trong cụm miễn của `NUM_EXEMPT` (cụm, số chỗ, lý do), hoặc (iii) thuộc một NGỮ CẢNH khai báo ở `CONTEXTS` (bộ nhận
# dạng rõ ràng, lý do), và mỗi ngữ cảnh phải khớp `CONTEXT_COUNT`: số token VÀ dấu băm của dãy token theo thứ tự (thêm
# một số thứ tự, một tệp:dòng hay một định danh có số, hoặc đổi giá trị một token ngữ cảnh, mà không sửa khai báo ⇒ đỏ).
# Token không thuộc nhóm nào ⇒ đỏ. Thứ tự gán: ghim, cụm miễn,
# rồi ngữ cảnh theo thứ tự khai báo; mỗi token được đếm ở đúng một nhóm.
SUPERS = '\u00b2\u00b3\u00b9\u2070\u2074-\u2079\u2080-\u2089'
DIGIT = r'[\d%s]' % SUPERS
SEP = '[.,\u00a0\u202f\u2009\u2007\']'
NUM_TOKEN_RE = re.compile(
    r'(?:(?<![\w%s])[-+\u2212](?=%s))?' % (SUPERS, DIGIT)  # dấu: không dính chữ/số bên trái
    + r'(?<!%s)%s+(?:%s%s+)*' % (DIGIT, DIGIT, SEP, DIGIT)  # bắt đầu ở đầu dãy chữ số, nhóm qua dấu nghìn/thập phân
    + r'(?:[eE][-+]?\d+(?![\w]))?(?:\^%s+)?' % DIGIT)  # mũ khoa học, luỹ thừa
RETRY_CMD = 'Lệnh: `python3 -I -B -X utf8 changes/WP-LAYER-POOL-model/retry_model.py'
LEDGER_CMD = 'Lệnh: `python3 -I -B -X utf8 changes/WP-LAYER-POOL-model/ledger_model.py'
POOL_CMD = 'Lệnh: `python3 -I -B -X utf8 changes/WP-LAYER-POOL-model/pool_model.py'
# Bộ quét của lượt r5 (regex số + đơn vị), GIỮ chỉ để ca hồi quy r6 chứng minh nó không thấy hai ca của Codex r6.
R5_NUM = r'\d+(?:[.,]\d+)*'
R5_UNIT_RE = re.compile(r'(?<![\w.,])(%s)[ \u00a0]?(?:ms|s|B|KiB|MiB|GiB|lần|lượt|khung|%%|pass|px|chuỗi)(?!\w)' % R5_NUM)
R5_CONST_RE = re.compile(r'\b[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+\b`?\s*(?:=|≤|≥|<|>)\s*`?(?<![\w.,])(%s)(?![\w])' % R5_NUM)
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
    # Quét đảo ngược (Codex r6): số định nghĩa (cảnh, ca kiểm, cỡ đăng ký trước), hiện trạng mã và kết quả đo đã có.
    ('= bước đo ghi ở 7.', 1, 'số mục (mục 7) ở cuối câu'),
    ('20 lớp anh em', 1, 'định nghĩa cảnh S20 (20 lớp anh em, `pool_model.py`); byte của cảnh ở bảng sinh `scenes`'),
    ('thành 20 đoạn', 1, 'hệ quả của định nghĩa S20 (mỗi con một đoạn)'),
    ('(tới 3 bản)', 1, 'hiện trạng: số khung đang bay tối đa của bộ vẽ (mục 2)'),
    ('`ResourceKind` 8 loại', 1, 'hiện trạng mã (`resource/ledger.rs`), mục 2'),
    ('đích 8 bit', 1, 'định dạng đích (8 bit mỗi kênh), không phải số tính'),
    ('82/82', 8, 'kết quả A/B của WP-LAYER (82 ảnh `rt1_ab`), số đo đã có, không phải số tính của kế hoạch'),
    ('82 ca', 3, 'cỡ bộ ảnh `rt1_ab` (82 ca) của WP-LAYER'),
    ('82 sha256', 1, 'cỡ bộ ảnh `rt1_ab` (82 ca) của WP-LAYER'),
    ('hàm gốc 1–3', 1, 'số thứ tự ba hàm gốc của bảng B2'),
    ('× 9 mức', 1, 'chín mức ngân sách của bộ ngẫu nhiên A.4 (tham số `random_suite`)'),
    ('65 và 80 phần tử', 3, 'hai ca tất định của A.2 (`fixed()`); kết quả in ở khối nguyên văn A.2'),
    ('ca 65 phần tử', 1, 'ca tất định của A.2 (`fixed()`)'),
    ('Q-P6-PM: 65 phần tử', 1, 'ca chuyển nhóm của A.2 (`fixed()`); kết quả in ở khối nguyên văn A.2'),
    ('80 phần tử, 0..7', 1, 'ca chuyển nhóm của A.2 (`fixed()`); kết quả in ở khối nguyên văn A.2'),
    ('80 phần tử, 0..15', 1, 'ca chuyển nhóm của A.2 (`fixed()`); kết quả in ở khối nguyên văn A.2'),
    ('≤ 4 tầng', 1, 'cỡ cây của test ngẫu nhiên GPU đăng ký trước (pa4), không phải số tính'),
    ('64 nhận lại đủ', 2, 'mô tả lỗi Codex r2 (phần tử 64 của ca 65 phần tử)'),
    ('phần tử 64', 4, 'phần tử 64 của ca `OVERFLOW` (Q-P8-PM, A.2 `fixed()`): định danh phần tử'),
    ('(chi phí 50)', 1, 'chi phí của phần tử 64 trong ca Q-P8-PM (A.2 `fixed()`)'),
    ('65 (150) không vừa `headroom` 100', 1, 'ca Q-P8-PM của A.2 (`fixed()`: chi phí 150, `headroom` mặc định 100)'),
    ('66 phần tử, 64 chi phí 50', 2, 'ca Q-P8-PM của A.2 (`fixed()`)'),
    ('0..63 và 65 chi phí 150', 1, 'ca Q-P8-PM của A.2 (`fixed()`)'),
    ('còn lại 150', 1, 'ca Q-P8-PM của A.2 (`fixed()`)'),
    ('ca 64/65', 2, 'tên hai ca Q-P8-PM của A.2'),
    ('trực tiếp 12', 3, 'số sự kiện kỳ vọng viết tay của ca hai phần tử (A.2 `assert` từng sự kiện; khối A.2 in số này)'),
    ('tăng 100 → 150', 1, 'ca `headroom` của A.2 (`fixed()`)'),
    ('chi phí 150, đúng biên', 1, 'ca `headroom` của A.2 (`fixed()`)'),
    ('giảm 100 → 49', 1, 'ca `headroom` của A.2 (`fixed()`)'),
    ('chi phí 50 với `headroom` 50', 1, 'ca `headroom` của A.2 (`fixed()`)'),
    ('`cost` 50/150', 1, 'hai mức chi phí của A.2 (`run`)'),
    ('chi phí 50/150', 1, 'hai mức chi phí của A.2 (`run`)'),
    ('thấp hơn 1, bằng và cao hơn 1', 1, 'cách chọn `HEADROOMS` quanh hai mức chi phí (giá trị ghim vào `HEADROOMS`)'),
    ('mặc định 8', 1, 'số tiến trình mặc định của `--jobs` (không đổi kết quả)'),
    ('× 60 sự kiện', 1, 'tham số bộ ngẫu nhiên A.2 (`run`)'),
    ('trên 4, 8 hoặc 80 phần tử với xác suất 0,3, hoặc 80 phần tử với xác suất 0,9', 1,
     'tham số bộ ngẫu nhiên A.2 (`run`)'),
    ('S < 300 dòng, M 300–700', 1, 'quy ước cỡ bước (số dòng), không phải số tính'),
    ('Đăng ký ngân sách 7', 1, 'số mục (mục 7)'),
    ('số đo 7', 2, 'số mục (mục 7)'),
    ('≥ 10.000 kế hoạch', 1, 'cỡ test ngẫu nhiên đăng ký trước (pa2), không phải số tính'),
    ('≥ 10.000 cây', 1, 'cỡ test ngẫu nhiên đăng ký trước (pa3), không phải số tính'),
    ('≥ 2.000 cảnh', 2, 'cỡ test ngẫu nhiên GPU đăng ký trước (pa4), không phải số tính'),
    ('≥ 100.000 thao tác', 3, 'cỡ test ngẫu nhiên đăng ký trước (pb1, N-L1), không phải số tính'),
    ('ca 2 của 3.2.1', 1, 'số ca của bảng 3.2.1'),
    ('**Tổng: 16 bước** (pa0–pa4: 7; pb0, pb1, pb2, pb4: 4; pc0–pc4: 5)', 1, 'đếm hàng của bảng các bước (mục 5)'),
    ('WP-BLUR (5, thứ tự', 1, 'số mục (mục 5)'),
    ('ABBA 24 vòng', 1, 'quy tắc đo của WP-LAYER 7.3 (đăng ký trước)'),
    ('Q-P10/11', 1, 'tên hai câu hỏi Q-P10, Q-P11'),
    (', 5 (', 10, 'số mục 5 (các bước) trong cột "Áp dụng ở" của bảng quyết định'),
    ('| 5 (', 1, 'số mục 5 (các bước) trong cột "Áp dụng ở" của bảng quyết định'),
    ('4 (I-X1)', 1, 'số mục 4 (bất biến) trong cột "Áp dụng ở" của bảng quyết định'),
    ('`1000 / T_MIN`', 1, 'công thức (một giây chia `T_MIN`); giá trị ghim vào `1000 / T_MIN`'),
    ('`6` trong `60`, `16`, `6.5` hay `6,5`', 1, 'ví dụ của phép kiểm token nguyên vẹn (A.3 mục 4)'),
    ('(N ≥ 6, vào ≥ 2, ra ≥ 2)', 1, 'ngưỡng kịch bản QC của chủ dự án; check_plan đòi đúng các ngưỡng này (`qc`)'),
    ('(`6` → `60`)', 1, 'ví dụ đột biến "nối một chữ số" (A.3 mục 6)'),
    ('thành 999', 1, 'giá trị của ca âm tính Codex r2 (ca chạy thật trong check_plan)'),
    ('(submit 5)', 1, 'ca thế hệ device của A.4 (`fixed_cases`): callback muộn của submit 5'),
]


def _prev_is_word_letter(text, lo):
    return lo > 0 and (text[lo - 1].isalpha() or text[lo - 1] == '_')


ID_HYPHEN_RE = re.compile(r'(?<![\w])[^\W\d]\w*-$')
# Từ đặt tên theo số (mục 3.4, bước 0, tầng 3 của sổ, đoạn 1 của pass, con thứ 2, pha 1, khung 2): số đứng ngay sau.
SECTION_WORD_RE = re.compile(r'(?:^|[\s(*"])(?:mục|phần|bước|pha|khung|dòng|vòng|cột|hàng|bảng|chương|adr|issue|pr|'
                             r'tầng|đoạn|con|thứ) $', re.I)
DATE_RE = re.compile(r'(?<![\w-])\d{4}-\d{2}-\d{2}(?![\w-])|(?<![\w:])\d{1,2}:\d{2}(?= UTC\b)')
HEX_RE = re.compile(r'(?<![\w])[0-9a-f]{7,40}(?![\w])')
FILELINE_RE = re.compile(r'(?:`|\.(?:rs|md|py|toml|ya?ml|json|wgsl|txt)|(?<![\w])0\d{3}|[( ])(:\d+(?:[-–]\d+)?)')
OP_BEFORE_RE = re.compile(r'(?:[-+−×*/=≠≤≥<>^⇒]|bằng) ?$')
OP_AFTER_RE = re.compile(r' ?(?:[-+−×*/=≠≤≥<>^]|\.\.)')


def _spans_ctx(rx, group=0, keep=lambda s: True):
    def find(text):
        return [m.span(group) for m in rx.finditer(text) if keep(m.group(group))]
    return find


def _hex_spans(text):
    """Mã commit (7–40 chữ số hex, có cả chữ và số) ở bất kỳ đâu; dãy toàn chữ số chỉ khi nằm trọn trong dấu ` (mã commit
    toàn chữ số như `2518887`, seed `20261221`)."""
    out = []
    for m in HEX_RE.finditer(text):
        s, a, b = m.group(0), m.start(), m.end()
        if (re.search('[a-f]', s) and re.search(r'\d', s)) or (text[a - 1:a] == '`' and text[b:b + 1] == '`'):
            out.append((a, b))
    return out


def _history_spans(text):
    """Bản ghi các lượt đã qua: mục 10 (lịch sử) và đoạn "Kết quả trên home1" của A.3 (bản ghi lượt r4)."""
    out = []
    a = text.find('\n## 10. ')
    b = text.find('\n## Phụ lục A', a)
    if a >= 0 and b > a:
        out.append((a, b))
    a = text.find('\nKết quả trên home1 (`remote-check.sh`')
    b = text.find('\n\n', a + 1)
    if a >= 0 and b > a:
        out.append((a, b))
    return out


def _is_section(text, lo, hi):
    tok = text[lo:hi]
    if tok[0] in '+-\u2212':
        return False
    if re.fullmatch(r'\d+(?:\.\d+)+', tok):
        parts = tok.split('.')
        if any(len(x) != 3 for x in parts[1:]) and (parts[0] != '0' or len(parts) >= 3):
            return True  # số mục/phiên bản; `1.200` (mọi phần sau đủ 3 chữ số) là số nghìn, `0.5` là thập phân: không
    if lo >= 2 and re.match(r'[A-Z]\.', text[lo - 2:lo]) and not (lo >= 3 and (text[lo - 3].isalnum() or text[lo - 3] == '_')):
        return True  # phụ lục A.1 … A.4, B.2
    line0 = text.rfind('\n', 0, lo) + 1
    if re.fullmatch(r'#{1,6} ', text[line0:lo]):
        return True  # số đầu tiêu đề
    return bool(SECTION_WORD_RE.search(text[max(0, lo - 12):lo]))


def _is_ordinal(text, lo, hi):
    line0 = text.rfind('\n', 0, lo) + 1
    if not text[line0:lo].strip() and text[hi:hi + 2] == '. ':
        return True  # gạch đầu dòng đánh số `1. `
    return (lo >= 1 and text[lo - 1] == '(' and text[hi:hi + 1] == ')' and hi - lo <= 2
            and not (lo >= 2 and (text[lo - 2].isalnum() or text[lo - 2] == '_')))  # `(1)` liệt kê; `T(1)` không


def _is_ident(text, lo, hi):
    return (_prev_is_word_letter(text, lo) or (lo > 0 and text[lo - 1] == '#')
            or bool(ID_HYPHEN_RE.search(text[max(0, lo - 40):lo])))


def _is_docnum(text, lo, hi):
    return bool(re.fullmatch(r'0\d{3}', text[lo:hi]))


def _is_exit(text, lo, hi):
    return text[lo:hi] in ('0', '1') and text[max(0, lo - 9):lo] == 'mã thoát '


def _is_version(text, lo, hi):
    return bool(re.search(r'(?:wgpu|wgpu-core|Python|naga) $', text[max(0, lo - 10):lo]))


def _is_msaa(text, lo, hi):
    return text[lo:hi] in ('1', '4') and text.startswith(' mẫu', hi)


def _is_zero(text, lo, hi):
    return text[lo:hi] == '0'


def _is_expr(text, lo, hi):
    return text[lo:hi] in ('1', '2') and bool(OP_BEFORE_RE.search(text[max(0, lo - 6):lo])
                                               or OP_AFTER_RE.match(text, hi))


# Ngữ cảnh khai báo (tên, loại nhận dạng, bộ nhận dạng, lý do). Loại 'vùng': hàm trả các khoảng của toàn văn, token nằm
# trọn trong một khoảng thì thuộc ngữ cảnh. Loại 'token': vị từ trên (văn bản, đầu, cuối) của token. Thứ tự là thứ tự gán.
CONTEXTS = [
    ('ngày giờ', 'vùng', _spans_ctx(DATE_RE), 'ngày `YYYY-MM-DD` và giờ `HH:MM UTC` của lịch sử và bản ghi chạy'),
    ('commit, seed', 'vùng', _hex_spans,
     'mã commit (7–40 chữ số hex có cả chữ và số; dãy toàn chữ số chỉ khi nằm trọn trong dấu `), seed của mô hình'),
    ('tệp:dòng', 'vùng', _spans_ctx(FILELINE_RE, 1),
     'số dòng sau `:` ngay sau dấu `, đuôi tệp (`.rs`, `.md`, `.py`…), số tài liệu 4 chữ số (`0015:447`), `(` hoặc dấu '
     'cách (`(:196)`, `K12 :350` trong bảng hiện trạng)'),
    ('số tài liệu', 'token', _is_docnum, 'số ADR/tài liệu 4 chữ số bắt đầu bằng 0 (`0015`, `0019`)'),
    ('định danh', 'token', _is_ident,
     'chữ số dính chữ cái bên trái (`S20`, `u64`, `K2T`, `pb1`, `I-L6`), sau `#` (issue/PR) hoặc sau một từ bắt đầu bằng '
     'chữ cái và dấu `-` (`PP-40`, `B2-9`, `QĐ-15`, `wgpu-core-31.0.1`)'),
    ('mục', 'token', _is_section,
     'số mục/phiên bản có dấu chấm mà một phần sau không đủ 3 chữ số (`3.4.2`, `6.8`, `0.2.12`), `A.1`, số đầu tiêu đề, '
     'số ngay sau từ đặt tên theo số (mục, phần, bước, pha, khung, dòng, vòng, cột, hàng, bảng, chương, ADR, issue, PR, '
     'tầng của sổ, đoạn của pass, con, thứ)'),
    ('thứ tự', 'token', _is_ordinal, 'số thứ tự đầu dòng `1. ` và số liệt kê `(1)` (không dính chữ bên trái)'),
    ('mã thoát', 'token', _is_exit, '`0`/`1` ngay sau "mã thoát"'),
    ('phiên bản', 'token', _is_version, 'số phiên bản ngay sau tên thư viện/công cụ (`wgpu 31`, `Python 3`)'),
    ('số mẫu MSAA', 'token', _is_msaa, '`1`/`4` ngay trước "mẫu": số mẫu MSAA (`Msaa` chỉ có hai mức này)'),
    ('số không', 'token', _is_zero, 'số không (biên rỗng, bão hoà, `n = 0`, `> 0`); không có giá trị nào để tính'),
    ('biểu thức', 'token', _is_expr,
     '`1`/`2` kề toán tử (`k + 1`, `passes += 1`, `k/2`, `k−1`, `≥ 2`, `2..k`, "bằng 1"): hằng của công thức'),
    ('bản ghi lịch sử', 'vùng', _history_spans,
     'mục 10 và đoạn "Kết quả trên home1" của A.3: bản ghi lượt sửa/lượt chạy đã qua (lỗi cũ, số đo đã ghi), không phải '
     'số tính của kế hoạch'),
]
# Mỗi ngữ cảnh: (số token, 12 ký tự đầu SHA-256 của dãy token nối bằng U+001F), đếm trên kế hoạch hiện tại; thêm, bớt hay
# đổi một token ngữ cảnh mà không sửa khai báo ⇒ đỏ. Cập nhật: chạy `--scan-report`, xem từng token, chép số và dấu mới.
CONTEXT_COUNT = {
    'ngày giờ': (119, '17c25bbf017d'),
    'commit, seed': (106, '520aeab06c38'),
    'tệp:dòng': (396, '8fded4efd373'),
    'số tài liệu': (39, '71993ee09197'),
    'định danh': (1952, '1e47bfc8991e'),
    'mục': (502, 'c9aed3ad4b3d'),
    'thứ tự': (91, 'd2a255e995e9'),
    'mã thoát': (6, '10d9f51c572c'),
    'phiên bản': (3, '60a11321b022'),
    'số mẫu MSAA': (24, '8e0969144f81'),
    'số không': (46, '639475bd44c3'),
    'biểu thức': (19, 'a0844baa475d'),
    'bản ghi lịch sử': (27, 'dba68a17c829'),
}


def plain_regions(doc, blocks):
    """Vùng đã so toàn văn ở chỗ khác (bảng sinh, ba khối nguyên văn), bỏ khỏi quét token."""
    skip = [(m.start(), m.end()) for m in GEN_RE.finditer(doc.text)]
    for heading, _ in blocks:
        if code_block(doc.lines, heading) is None:
            continue
        i = doc.lines.index(heading)
        j = next(k for k in range(i, len(doc.lines)) if doc.lines[k].startswith('```'))
        k = next(k for k in range(j + 1, len(doc.lines)) if doc.lines[k].startswith('```'))
        skip.append((doc.starts[j], doc.starts[k]))
    return sorted(skip)


def prep(spans):
    """Khoảng đã sắp kèm mảng đầu và mảng cuối lớn nhất tích luỹ, cho `_inside`."""
    sp = sorted(spans)
    mx, best = [], -1
    for _, b in sp:
        best = max(best, b)
        mx.append(best)
    return sp, [a for a, _ in sp], mx


def _inside(prepared, lo, hi):
    """`[lo, hi)` nằm trọn trong một khoảng của `prepared` (khoảng có thể lồng nhau)."""
    sp, starts, mx = prepared
    i = bisect.bisect_right(starts, lo) - 1
    while i >= 0 and mx[i] >= hi:
        a, b = sp[i]
        if a <= lo and hi <= b:
            return True
        i -= 1
    return False


def tokens_of(doc, blocks):
    skip = plain_regions(doc, blocks)
    sk = prep(skip)
    return [m.span() for m in NUM_TOKEN_RE.finditer(doc.text) if not _inside(sk, *m.span())]


def classify_tokens(doc, blocks, pin_regions, exempt=None):
    """Gán mỗi token số một nhóm: 'ghim', 'cụm miễn', rồi ngữ cảnh. Trả (vấn đề, {token: nhóm}, {ngữ cảnh: (số token,
    dấu băm)})."""
    exempt = NUM_EXEMPT if exempt is None else exempt
    text = doc.text
    problems, group = [], {}
    toks = tokens_of(doc, blocks)
    pr = prep(pin_regions)
    for lo, hi in toks:
        if _inside(pr, lo, hi):
            group[(lo, hi)] = 'ghim'
    left = [t for t in toks if t not in group]
    for sub, count, why in exempt:
        if not why.strip():
            problems.append('miễn số thiếu lý do: %r' % sub)
        places = []
        for at in [m.start() for m in re.finditer('(?=%s)' % re.escape(sub), text)]:
            got = [(lo, hi) for lo, hi in left if at <= lo and hi <= at + len(sub)]
            if got:
                places.append(got)
        if not places:
            problems.append('miễn số không còn khớp số nào: %r' % sub)
        elif len(places) != count:
            problems.append('miễn số %r che số ở %d chỗ (ghi %d)' % (sub, len(places), count))
        for got in places:
            for t in got:
                group[t] = 'cụm miễn'
    left = [t for t in toks if t not in group]
    counts, seen = {}, {name: [] for name, _, _, _ in CONTEXTS}
    region = {}
    for name, kind, rec, _ in CONTEXTS:
        if kind == 'vùng':
            region[name] = prep(rec(text))
    for lo, hi in left:
        for name, kind, rec, _ in CONTEXTS:
            ok = _inside(region[name], lo, hi) if kind == 'vùng' else rec(text, lo, hi)
            if ok:
                group[(lo, hi)] = name
                seen[name].append(text[lo:hi])
                break
        else:
            i = text.count('\n', 0, lo)
            c = lo - doc.starts[i]
            ln = doc.lines[i]
            problems.append('dòng %d: token số %r không ghim, không sinh, không miễn, không thuộc ngữ cảnh nào (%r)'
                            % (i + 1, text[lo:hi], ln[max(0, c - 30):c + (hi - lo) + 12]))
    for name, _, _, _ in CONTEXTS:
        toks_c = seen[name]
        got = (len(toks_c), hashlib.sha256('\x1f'.join(toks_c).encode('utf-8')).hexdigest()[:12])
        counts[name] = got
        want = CONTEXT_COUNT.get(name)
        if want != got:
            problems.append('ngữ cảnh %r: %d token, dấu %s (khai báo %r)' % (name, got[0], got[1], want))
    return problems, group, counts


PP_ROW_RE = re.compile(r'^\| PP-(\d+) \|', re.M)
PP_TITLE_RE = re.compile(r'^### 6\.5 Kit đột biến \(≥ 15; (\d+) dòng PP\)$', re.M)


def check_pp(text):
    """Kit đột biến 6.5 (Codex r8): số ở tiêu đề = số dòng PP đếm trong bảng; nhãn là đúng 1..N; mọi nhãn PP của đột biến
    mô hình có dòng trong bảng."""
    ids = [int(x) for x in PP_ROW_RE.findall(text)]
    title = [int(x) for x in PP_TITLE_RE.findall(text)]
    problems = []
    if title != [len(ids)]:
        problems.append('kit đột biến 6.5: tiêu đề ghi %r dòng PP, bảng có %d' % (title, len(ids)))
    if sorted(ids) != list(range(1, len(ids) + 1)):
        problems.append('kit đột biến 6.5: nhãn PP trùng hoặc thiếu')
    named = {int(x) for m in RETRY_MUTANTS + LEDGER_MUTANTS for x in re.findall(r'PP-(\d+)', m[0])}
    if not named <= set(ids):
        problems.append('kit đột biến 6.5: đột biến mô hình nêu PP không có dòng %r' % sorted(named - set(ids)))
    return problems


def evaluate(doc, pins, blocks, rows_model, gen, token=True, scan=True):
    """Trả (số phép kiểm, [vấn đề], [vị trí số ghim]); ghi thêm `doc.pin_regions` (chỗ khớp của mẫu ghim) và
    `doc.groups` (nhóm của mỗi token). `token=False` chỉ để chứng minh ca hồi quy r4 (so chuỗi con); `scan=False` chỉ để
    chứng minh ca hồi quy r5 (bộ kiểm không quét số)."""
    problems, spans, regions, n = [], [], [], 0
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
                regions.append((doc.starts[i], doc.starts[i] + len(row_prefix)))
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
        lo_all = where[at[0]]
        hi_all = where[at[0] + len(want) - 1]
        assert lo_all is not None and hi_all is not None, (want,)
        regions.append((lo_all, hi_all + 1))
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
    n += 1
    problems += check_pp(doc.text)
    doc.pin_regions, doc.groups = regions, {}
    if scan:
        n += 1
        scan_problems, doc.groups, doc.counts = classify_tokens(doc, blocks, regions)
        problems += scan_problems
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


def mutation_sites(text, spans, blocks, pins):
    """Sáu nhóm vị trí đột biến: số ghim (vị trí giá trị), số viết sẵn trong mẫu ghim, ô có chữ số của bảng sinh (dãy
    chữ số cuối của ô), số cuối mỗi dòng của khối nguyên văn, mọi token của cụm miễn, mọi token thuộc ngữ cảnh (số mục,
    tệp:dòng, định danh…; bắt nhờ dấu băm của `CONTEXT_COUNT`). Trả {nhóm: [(đầu, cuối, mô tả)]}."""
    doc = Doc(text)
    evaluate(doc, pins, blocks, [], {})
    groups = doc.groups
    val = set(spans)
    sites = {'số ghim': [(lo, hi, 'số ghim %r ở ký tự %d' % (text[lo:hi], lo)) for lo, hi in spans],
             'số trong mẫu ghim': [], 'ô bảng sinh': [], 'khối nguyên văn': [], 'token cụm miễn': [], 'token ngữ cảnh': []}
    for (lo, hi), g in sorted(groups.items()):
        line = text.count('\n', 0, lo) + 1
        if g == 'ghim':
            if not any(a < hi and lo < b for a, b in val):
                sites['số trong mẫu ghim'].append((lo, hi, 'số %r trong mẫu ghim, dòng %d' % (text[lo:hi], line)))
        elif g == 'cụm miễn':
            sites['token cụm miễn'].append((lo, hi, 'số %r trong cụm miễn, dòng %d' % (text[lo:hi], line)))
        else:
            sites['token ngữ cảnh'].append((lo, hi, 'số %r (ngữ cảnh %s), dòng %d' % (text[lo:hi], g, line)))
    for m in GEN_RE.finditer(text):
        pos = m.start(3)
        for line in m.group(3).split('\n'):
            if not re.match(r'^\s*\|[-|]+\|$', line):
                for cell in re.finditer(r'(?<=\|)[^|]+(?=\|)', line):
                    runs = list(re.finditer(r'\d+', cell.group(0)))
                    if runs:
                        lo = pos + cell.start() + runs[-1].start()
                        sites['ô bảng sinh'].append((lo, lo + len(runs[-1].group(0)), 'bảng %s ô %r' % (
                            m.group(2), cell.group(0).strip()[:60])))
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


# ---- chạy song song các biến thể (đột biến văn bản, fuzz định dạng) ----
# Mỗi biến thể là (đầu, cuối, chuỗi thay); bị bắt = tập vấn đề khác tập của bản gốc. Tiến trình con nhận trạng thái qua
# `fork` (home1, Linux); nơi không có `fork` thì chạy tuần tự.
_W = {}


def _caught(edit):
    lo, hi, new = edit
    text = _W['text']
    doc = Doc(text[:lo] + new + text[hi:])
    got = set(evaluate(doc, _W['pins'], _W['blocks'], _W['rows'], _W['gen'])[1])
    return got != _W['base']


def caught_all(text, pins, blocks, rows_model, gen, base, edits):
    _W.update(text=text, pins=pins, blocks=blocks, rows=rows_model, gen=gen, base=base)
    import multiprocessing
    if 'fork' in multiprocessing.get_all_start_methods() and len(edits) > 50:
        with multiprocessing.get_context('fork').Pool(JOBS) as pool:
            return pool.map(_caught, edits, chunksize=16)
    return [_caught(e) for e in edits]


JOBS = 8


def mutate_text(text, pins, blocks, rows_model, gen, spans):
    """Mọi vị trí × ba loại đột biến. Bị bắt = tập vấn đề khác tập của bản gốc (bản gốc lệch sẵn thì đột biến không được
    tính là bắt chỉ vì lệch có sẵn). Trả ({nhóm: {loại: (bắt, tổng)}}, [sống])."""
    base = set(evaluate(Doc(text), pins, blocks, rows_model, gen)[1])
    sites = mutation_sites(text, spans, blocks, pins)
    jobs = [(group, kind, lo, hi, what) for group, ss in sites.items() for kind in KINDS for lo, hi, what in ss]
    res = caught_all(text, pins, blocks, rows_model, gen, base,
                     [(lo, hi, mutate_value(text[lo:hi], kind)) for _, kind, lo, hi, _ in jobs])
    report, alive = {g: {k: [0, 0] for k in KINDS} for g in sites}, []
    for (group, kind, lo, hi, what), ok in zip(jobs, res):
        report[group][kind][1] += 1
        if ok:
            report[group][kind][0] += 1
        else:
            alive.append('%s (%s): %s' % (group, kind, what))
    return {g: {k: tuple(v) for k, v in ks.items()} for g, ks in report.items()}, alive


# ---- fuzz định dạng (Codex r6) ----
FULLWIDTH = str.maketrans('0123456789', '０１２３４５６７８９')


def vn_number(s):
    """Giá trị của số viết kiểu kế hoạch (`.` nghìn, `,` thập phân); None nếu không đọc được."""
    try:
        return float(s.replace('.', '').replace(',', '.'))
    except ValueError:
        return None


def _group(x, sep):
    s = str(int(x))
    out = []
    while len(s) > 3:
        out.insert(0, s[-3:])
        s = s[:-3]
    return sep.join([s] + out)


def _sci(x, shift=0):
    s = str(int(x)).rstrip('0') or '0'
    exp = len(str(int(x))) - 1 + shift
    return (s[0] + ('.' + s[1:] if len(s) > 1 else '')) + 'e%d' % exp


def fuzz_variants(v, after):
    """Biến thể in ấn hợp lệ của giá trị `v` theo sau là `after`: [(tên, đổi giá trị?, chuỗi thay, số ký tự của `after`
    bị thay)]. Biến thể giữ giá trị cũng phải đỏ ở chỗ ghim (mẫu so nguyên văn); biến thể đổi giá trị phải đỏ ở mọi nơi."""
    x = vn_number(v)
    big = mutate_value(v, 'nối')
    out = [('đổi giá trị (×10)', True, big, 0), ('dấu âm', True, '-' + v, 0), ('dấu trừ Unicode', True, '\u2212' + v, 0),
           ('dấu cộng', False, '+' + v, 0), ('dấu cộng, đổi giá trị', True, '+' + big, 0),
           ('chữ số toàn chiều rộng', False, v.translate(FULLWIDTH), 0)]
    if after.startswith(' '):
        out += [('hai dấu cách, đổi giá trị', True, big + ' ', 0), ('NBSP, đổi giá trị', True, big + '\u00a0', 1)]
        if after[1:2].isalpha():
            # Khoảng trắng GIỮ giá trị chỉ là biến thể khi chữ (đơn vị) theo sau: trước `|` cuối ô, `(`, dấu câu thì
            # Markdown hiện như cũ và không số nào đổi (gate fix6: `thay 21 |`, `đúng 12 (A.2)` từng là "sống").
            out += [('hai dấu cách', False, v + ' ', 0), ('NBSP', False, v + '\u00a0', 1),
                    ('dính đơn vị', False, v, 1), ('dính đơn vị, đổi giá trị', True, big, 1)]
    if x is not None and x == int(x) and x > 0:
        out += [('khoa học', False, _sci(x), 0), ('khoa học, đổi giá trị', True, _sci(x, 1), 0)]
        if x >= 1000:
            out += [('nghìn khoảng trắng hẹp', False, _group(x, '\u202f'), 0),
                    ('nghìn dấu phẩy (kiểu Anh)', True, _group(x, ','), 0),
                    ('nghìn NBSP, đổi giá trị', True, _group(x * 10, '\u00a0'), 0)]
        if after.startswith(' ms'):
            out.append(('ms → s', False, vn_dec('%g' % (x / 1000)) + ' s', 3))
        if re.match(r' s\b', after):
            out.append(('s → ms', False, vn_int(x * 1000) + ' ms', 2))
    if ',' in v:
        out.append(('thập phân dấu chấm (kiểu Anh)', False, v.replace(',', '.'), 0))
    # Biến thể không đổi văn bản (chữ số toàn chiều rộng của giá trị không có chữ số, như dãy chất lượng QC) bị bỏ.
    return [o for o in out if not (o[2] == v and o[3] == 0)]


def fuzz_in_place(text, spans):
    """Mọi biến thể ở MỌI vị trí số ghim: [(vị trí, tên, đổi giá trị?, (đầu, cuối, chuỗi thay))]."""
    out = []
    for lo, hi in spans:
        for name, changes, new, eat in fuzz_variants(text[lo:hi], text[hi:hi + 6]):
            out.append(((lo, hi), name, changes, (lo, hi + eat, new)))
    return out


FUZZ_VALUES = ('500', '6', '1.080.000', '0,5', '23.500')
FUZZ_TEMPLATES = ('Khoảng cách tối thiểu mới {} ms.', 'Hằng `N_RETRY_MAX = {}`.')


def insertion_points(text):
    """Bốn chỗ chèn câu mới: cuối dòng đầu một đoạn văn xuôi, trong ô cuối của một bảng viết tay miễn, cuối một tiêu đề,
    cuối một gạch đầu dòng."""
    pts = []
    for anchor in ('**Hạn đánh thức** báo cho vòng lặp', '| P-C1 |', '#### 3.4.3 ', '- **I-R2** '):
        i = text.index(anchor)
        j = text.index('\n', i)
        pts.append(j - 2 if anchor.startswith('|') else j)
    return pts


def fuzz_insert(text):
    """Chèn câu mới chứa số (mọi biến thể của mỗi giá trị trong `FUZZ_VALUES`, hai mẫu câu) ở bốn chỗ: [(mô tả, sửa)]."""
    out = []
    for tpl in FUZZ_TEMPLATES:
        for v in FUZZ_VALUES:
            sentence = tpl.format(v)
            k = sentence.index(v)
            forms = [('nguyên dạng', v, 0)] + [(n, new, eat) for n, _, new, eat in fuzz_variants(v, sentence[k + len(v):])]
            for name, new, eat in forms:
                s = ' ' + sentence[:k] + new + sentence[k + len(v) + eat:]
                for at in insertion_points(text):
                    out.append(('%r (%s) chèn ở ký tự %d' % (s.strip(), name, at), (at, at, s)))
    return out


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
    # Hẹn bảo trì nội bộ (Q-P16 = (a), chủ dự án 2026-12-21): mỗi điều kiện của quyết định một đột biến, bộ kiểm độc lập
    # `check_mt` (nhật ký, mảng ô, sự thật GPU) phải đỏ đúng nhãn.
    ('hẹn bảo trì bỏ giới hạn một lần mỗi T_MIN: hẹn ngay lúc about_to_wait, vòng lặp không ngủ (PP-55)',
     'MAINT_SPACED = True', 'MAINT_SPACED = False', '[MT nhịp]'),
    ('tín hiệu lặp hay muộn khác epoch tính là bảo trì trả byte lần hai: E1 thêm (PP-56)',
     '        if freed > 0:  # tín hiệu lặp hay muộn khác epoch: 0 byte, không E1\n',
     '        if freed > 0 or sig is not None:  # tín hiệu lặp hay muộn khác epoch: 0 byte, không E1\n',
     '[MT byte một lần]'),
    ('callback muộn ghi thế hệ hiện tại thay thế hệ của submit: trả byte ô device mới trước khi GPU mới xong (PP-57)',
     'p.mailbox.append((epoch, k))', 'p.mailbox.append((p.epoch, k))', '[MT pending sớm]'),
    ('bảo trì tự render: mỗi lần bảo trì xin một khung, bỏ quyết định E1 của máy retry (PP-58)',
     '        self.log.append((t, freed, act))\n', '        self.redraws += 1\n        self.log.append((t, freed, act))\n',
     '[MT không tự render]'),
    ('đóng cửa sổ (teardown) không huỷ hẹn, không bỏ tín hiệu chờ (PP-59)', 'MAINT_CANCEL_CLOSED = True',
     'MAINT_CANCEL_CLOSED = False', '[MT huỷ hẹn]'),
    ('bảo trì trừ pending sớm: coi mọi submit đã xong, không chờ báo của GPU (PP-60)',
     'freed = drain_checked(p)  # một `maintain`', 'freed = drain_checked(p) + p.complete_up_to(p.submits)  # một `maintain`',
     '[MT pending sớm]'),
    ('hẹn khi sổ không còn pending_release (PP-61)', 'MAINT_NEEDS_PENDING = True', 'MAINT_NEEDS_PENDING = False',
     '[MT không pending]'),
    ('wasm không gộp tín hiệu proxy: mỗi callback một tín hiệu (PP-62)', 'MAINT_COALESCE = True', 'MAINT_COALESCE = False',
     '[MT gộp]'),
    ('wasm hẹn poll như native thay tín hiệu của callback (PP-63)',
     '        if self.native:\n            if (self.closed', '        if True:\n            if (self.closed', '[MT wasm]'),
    # Codex r7 (fix8): mất device trên đường hẹn bảo trì (callback chỉ đặt cờ, mốc của chủ sổ ghi nhận), I-L7 hai chiều,
    # hẹn bảo trì cạnh lịch retry còn lượt.
    # Codex r8 (fix9): hai lần đọc cờ là hai đột biến riêng; mỗi đột biến chạy hai lần: oracle thứ tự bật (đỏ ở thứ tự) và
    # tắt (đỏ ở hậu quả, nên từng lần đọc đều cần thiết, không chỉ vì oracle thứ tự đòi).
    ('lần bảo trì bỏ đọc cờ mất device SAU poll (Codex r7, r8, PP-64)', 'MAINT_READS_AFTER = True',
     'MAINT_READS_AFTER = False', '[MT thứ tự]'),
    ('lần bảo trì bỏ đọc cờ SAU poll, oracle thứ tự tắt: mất device trong poll không ai ghi nhận (Codex r8, PP-64)',
     ('MAINT_READS_AFTER = True', 'MT_CHECK_ORDER = True'), ('MAINT_READS_AFTER = False', 'MT_CHECK_ORDER = False'),
     '[MT mất phát hiện]'),
    ('lần bảo trì bỏ đọc cờ mất device TRƯỚC poll (Codex r8, PP-72)', 'MAINT_READS_BEFORE = True',
     'MAINT_READS_BEFORE = False', '[MT thứ tự]'),
    ('lần bảo trì bỏ đọc cờ TRƯỚC poll, oracle thứ tự tắt: poll device đã mất (Codex r8, PP-72)',
     ('MAINT_READS_BEFORE = True', 'MT_CHECK_ORDER = True'), ('MAINT_READS_BEFORE = False', 'MT_CHECK_ORDER = False'),
     '[MT poll thừa]'),
    ('không chốt ghi nhận mất device: mỗi mốc thấy cờ lại gọi device_lost, giải phóng hai lần (Codex r7, PP-65)',
     'MAINT_LOST_LATCH = True', 'MAINT_LOST_LATCH = False', '[MT mất một lần]'),
    ('about_to_wait quyết hẹn trước khi đọc cờ: hẹn không huỷ sau mất device (Codex r7, PP-66)', 'MAINT_LOST_FIRST = True',
     'MAINT_LOST_FIRST = False', '[MT huỷ hẹn]'),
    ('byte do device_lost trả đi qua E1 trước E3: xin khung sau mất device (Codex r7, PP-67)', 'MAINT_LOST_QUIET = True',
     'MAINT_LOST_QUIET = False', '[MT sau mất]'),
    ('about_to_wait bỏ đặt hẹn khi còn pending_release: chiều thiếu của I-L7 (Codex r7, PP-68)',
     '                self.at = t + MT_T_MIN if MAINT_SPACED else t\n', '                pass\n', '[MT thiếu hẹn]'),
    ('lần bảo trì tiêu một lượt thử theo hạn của phần tử thiếu (Codex r7, PP-69)', 'MAINT_KEEPS_RETRY = True',
     'MAINT_KEEPS_RETRY = False', '[MT retry lượt]'),
    ('máy retry bỏ khoảng T_MIN giữa hai lần thử trong vòng lặp (Codex r7, PP-70)', 'RETRY_SPACED = True',
     'RETRY_SPACED = False', '[MT retry nhịp]'),
    # Codex r8 (fix9): mô hình không được có cơ hội xử lý mà vòng lặp native thật không có.
    ('GPU xong (và callback muộn) đánh thức vòng lặp native: mô hình lợi hơn mã thật (Codex r8, PP-71)',
     "NATIVE_WAKES = ('hide', 'show', 'close')", "NATIVE_WAKES = ('hide', 'show', 'close', 'gpu', 'late')",
     '[MT đánh thức]'),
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
        out = subprocess.run([*PYTHON, '-', *args], input=src,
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
    bytecode0 = bytecode_files()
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
    # Q-P16 = (a) (chủ dự án 2026-12-21): hẹn bảo trì nội bộ. Kỳ vọng viết tay từ quyết định (độc lập với `MT_CASES` của
    # ledger_model.py): native bảo trì mỗi T_MIN từ lúc đặt hẹn, byte về ở lần đầu sau khi GPU xong, chỉ E1 'ngay' xin
    # khung; không phần tử thiếu hay thiếu headroom ⇒ không khung; đóng cửa sổ/mất device ⇒ không bảo trì nữa; wasm bảo
    # trì đúng lúc callback (gộp hai callback cùng lúc), báo lặp hay muộn khác thế hệ trả 0 byte, không E1.
    # Codex r7 (fix8), kỳ vọng viết tay từ 3.3.3: callback mất device chỉ đặt cờ; mốc đầu tiên của chủ sổ sau đó (lần bảo
    # trì trước/sau `poll`, `about_to_wait`, đầu lần thử) gọi `device_lost` đúng một lần, byte chờ về, E3, không E1, không
    # khung, không hẹn nữa; hẹn bảo trì không tiêu lượt retry, lần thử theo hạn ở hạn của máy, khung E1 cách lần thử trước
    # ≥ T_MIN (hạn trùng: một khung; xen kẽ: E1 hẹn tới `last + T_MIN`).
    # Codex r8 (fix9): GPU xong, callback muộn và mất device không đánh thức vòng lặp native: cửa sổ đứng yên thì lần bảo trì
    # do hẹn kế tiếp ghi nhận; `about_to_wait` ghi nhận trước hẹn chỉ khi sự kiện cửa sổ (thu nhỏ) đánh thức vòng lặp.
    want_mt = [
        ('native', 'đứng yên, GPU xong ở +2200 ms', [500, 1000, 1500, 2000, 2500], [0, 0, 0, 0, tb], '-, -, -, -, ngay',
         1, 1, 'F', 0, [], '', [], [2500], 'a', '6', '-'),
        ('native', 'thu nhỏ ở +100 ms, GPU xong ở +700 ms, hiện lại ở +3000 ms', [500, 1000], [0, tb], '-, ngay', 1, 1, 'F',
         0, [], '', [], [3000], 'a', '6', '-'),
        ('native', 'không phần tử thiếu, GPU xong ở +700 ms', [500, 1000], [0, tb], '-, không', 0, 0, '-', 0, [], '', [],
         [], '', '-', '-'),
        ('native', 'thiếu headroom, GPU xong ở +700 ms', [500, 1000], [0, tb], '-, không', 0, 0, '-', 0, [], '', [], [],
         '', '6', '6'),
        ('native', 'đóng cửa sổ ở +700 ms, GPU xong ở +1200 ms', [500], [0], '-', 0, 0, '-', tb, [], '', [], [], '', '6',
         '6'),
        ('native', 'mất device ở +700 ms (callback trong poll kế tiếp), callback muộn ở +900 ms', [500, 1000], [0, 0],
         '-, -', 0, 0, '-', 0, [1000], 'bảo trì', [tb], [], '', '6', '-'),
        ('wasm', 'wasm, GPU xong ở +1200 ms, callback lặp ở +1200 và +1300 ms', [1200, 1300], [tb, 0], 'ngay, -', 1, 1,
         'F', 0, [], '', [], [1200], 'a', '6', '-'),
        ('wasm', 'wasm, đổi device, callback muộn của device cũ ở +300 ms, GPU mới xong ở +800 ms', [300, 800], [0, tb],
         '-, không', 0, 0, '-', 0, [], '', [], [], '', '-', '-'),
        ('native', 'mất device ở +700 ms (callback ngay), callback muộn ở +800 ms', [500, 1000], [0, 0], '-, -', 0, 0, '-',
         0, [1000], 'bảo trì', [tb], [], '', '6', '-'),
        ('native', 'mất device ở +700 ms (callback ngay), thu nhỏ ở +800 ms', [500], [0], '-', 0, 0, '-', 0, [800], 'chờ',
         [tb], [], '', '6', '-'),
        ('native', 'thu nhỏ ở +100 ms, mất device ở +700 ms (callback trong poll kế tiếp)', [500, 1000], [0, 0], '-, -', 0,
         0, '-', 0, [1000], 'bảo trì', [tb], [], '', '6', '-'),
        ('native', 'đã tiêu 2 lượt, hạn retry trùng hẹn ở +2000 ms, GPU xong ở +1700 ms', [500, 1000, 1500, 2000],
         [0, 0, 0, tb], '-, -, -, ngay', 1, 1, 'F', 0, [], '', [], [2000], 'hạn', '2', '-'),
        ('native', 'đã tiêu 2 lượt, vòng lặp từ +250 ms, hạn retry +2000 ms xen giữa hai hẹn, GPU xong ở +2100 ms',
         [750, 1250, 1750, 2250], [0, 0, 0, tb], '-, -, -, hẹn', 0, 2, 'F', 0, [], '', [], [2000, 2500], 'hạn, a', '2',
         '-'),
        ('native', 'đã tiêu 1 lượt, mất device (callback ngay) đúng lúc hẹn và hạn retry ở +1000 ms', [500, 1000], [0, 0],
         '-, -', 0, 0, '-', 0, [1000], 'bảo trì', [tb], [], '', '1', '-'),
        ('wasm', 'wasm, mất device ở +600 ms, callback muộn ở +700 ms, callback mất device lặp ở +800 ms', [600], [0], '-',
         0, 0, '-', 0, [600], 'bảo trì', [tb], [], '', '6', '-'),
        ('native', 'đã tiêu 2 lượt, vòng lặp từ +250 ms, mất device ở +1900 ms (callback ngay), hạn retry ở +2000 ms',
         [750, 1250, 1750], [0, 0, 0], '-, -, -', 0, 1, '-', 0, [2000], 'lần thử', [tb], [], '', '2', '-'),
    ]
    if lg['mt'] != want_mt:
        pre.append('hẹn bảo trì: %r khác %r' % (lg['mt'], want_mt))
    # Không busy-loop (tính lại từ đầu ra, không tin mô hình): mốc native cách nhau ≥ T_MIN, lần thứ i ở ≥ i × T_MIN.
    step = model_const('T_MIN')
    for kind, name, at, *_ in lg['mt']:
        if kind == 'native' and any(x < (i + 1) * step or (i and x - at[i - 1] < step) for i, x in enumerate(at)):
            pre.append('hẹn bảo trì %s: nhịp %r vi phạm T_MIN %d' % (name, at, step))
    mr = lg['mt_random']
    # Mọi bộ đếm > 0, trừ E1 "khác" (trùng/hẹn) ở chỉ số 7 và "mất device ghi nhận ở lần thử" ở chỉ số 20 (phủ bằng ca viết
    # tay của A.4).
    if min(mr[:7] + mr[8:20] + mr[21:]) == 0:
        pre.append('hẹn bảo trì ngẫu nhiên: có trạng thái không được phủ %r' % (mr,))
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
        # Quét đảo ngược (Codex r6) tìm thêm: số lượt ở bảng trạng thái, I-R3 và A.2; tập `HEADROOMS` của A.2.
        para('- **I-R3**', 'ca 65 và 80 phần tử thiếu liên tục, mỗi khoá đúng {}', str(ov65[2])),
        para(RETRY_CMD, 'trong {{}}:', re.search(r'^HEADROOMS = \(([\d, ]+)\)', model_source(), re.M).group(1)),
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
        cell('| Q-P16 |', 'Quyết định', 'mỗi T_MIN ({} ms)', vn_int(t_min)),
        cell('| Q-P6-PM |', 'Điểm', 'nhận lại đủ {} lượt', str(n_max)),
        para('- **Chuyển nhóm `OVERFLOW`', 'sau {} lần thử phần tử 0', str(n_max)),
        para('- **Chuyển nhóm `OVERFLOW`', 'nhận lại đủ {} lượt', str(n_max)),
        para('- **Chuyển nhóm `OVERFLOW`', 'ít hơn {} lượt', str(n_max)),
        cell('| `Hết lượt{n = N_RETRY_MAX}` |', 'Vào khi', 'lần thử theo hạn thứ {} thất bại', str(n_max)),
        para(RETRY_CMD, 'mỗi phần tử ≤ {} trong một đợt', str(n_max)),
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
    pins.append(para('### 6.5 Kit đột biến', '(≥ 15; {} dòng PP)', str(len(PP_ROW_RE.findall(text)))))
    gen = {name: fn(p, r, lg) for name, fn in GENERATED.items()}
    for name in ('WP-LAYER-POOL.md', 'pool_model.py', 'retry_model.py', 'ledger_model.py', 'check_plan.py'):
        src = text if name.endswith('.md') else open(os.path.join(HERE, name), encoding='utf-8').read()
        if NO_B_RE.search(src):
            pre.append('%s: lệnh Python thiếu `-B` (%d chỗ)' % (name, len(NO_B_RE.findall(src))))
    doc0 = Doc(text)
    n, problems, spans = evaluate(doc0, pins, blocks, rows, gen)
    base = set(problems)
    problems = pre + problems
    n += 11  # phân tích đủ dòng, phủ R-E = ROWS, ba ca chuyển nhóm, ca Codex r3 sổ, phủ trạng thái sổ, QC, E1 (sổ, retry),
    #          hẹn bảo trì (Q-P16), `-B` trong mọi lệnh, không bytecode mới (Codex r8)
    for msg in problems:
        print('LỆCH:', msg)
    print('bảng sinh: %d (%s), %d dòng thân; bảng viết tay có chữ số: %d, đều miễn có lý do'
          % (len(gen), ', '.join(sorted(gen)), sum(len(v) - 2 for v in gen.values()),
             sum(1 for _, _, body in hand_tables(text) if any(re.search(r'\d', c) for row in body for c in row))))
    groups = doc0.groups
    cnt = {g: sum(1 for v in groups.values() if v == g) for g in ['ghim', 'cụm miễn'] + [c[0] for c in CONTEXTS]}
    print('quét token số (Codex r6): %d token ngoài bảng sinh và khối nguyên văn; ghim %d, cụm miễn %d (%d cụm); ngữ cảnh: %s'
          % (len(groups), cnt['ghim'], cnt['cụm miễn'], len(NUM_EXEMPT),
             ', '.join('%s %d' % (c[0], cnt[c[0]]) for c in CONTEXTS)))
    if opts['report']:
        for (lo, hi), g in sorted(groups.items()):
            i = text.count('\n', 0, lo)
            c = lo - doc0.starts[i]
            print('TOKEN %s | dòng %d | %r | %r' % (g, i + 1, text[lo:hi], doc0.lines[i][max(0, c - 40):c + (hi - lo) + 20]))
    checks = []  # (mô tả, đỏ?) của các ca hồi quy/âm tính; mỗi ca phải đỏ

    def red(mutated, want=None):
        got = set(evaluate(Doc(mutated), pins, blocks, rows, gen)[1])
        return got != base and (want is None or any(want in m for m in got))

    def r5_sees(sentence):
        """Bộ quét r5 (regex số + đơn vị, hằng = số) có thấy số nào trong câu chèn không."""
        return any(rx.search(sentence) for rx in (R5_UNIT_RE, R5_CONST_RE))
    # Ca hồi quy Codex r4: `N_RETRY_MAX = 6` → `60` trong đoạn của bảng R-E. So chuỗi con (bộ kiểm r4) cho qua; token
    # nguyên vẹn phải đỏ.
    r4 = text.replace('`N_RETRY_MAX = 6`.', '`N_RETRY_MAX = 60`.', 1)
    assert r4 != text, 'không thấy `N_RETRY_MAX = 6`. trong kế hoạch'
    sub_base = set(evaluate(Doc(text), pins, blocks, rows, gen, token=False, scan=False)[1])
    r4_sub_red = set(evaluate(Doc(r4), pins, blocks, rows, gen, token=False, scan=False)[1]) != sub_base
    checks.append(('ca Codex r4 `N_RETRY_MAX = 6` → `60` (so chuỗi con như bản r4: %s)'
                   % ('đỏ' if r4_sub_red else 'xanh'), red(r4, 'không là token nguyên vẹn') and not r4_sub_red))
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
    # Ca hồi quy Codex r5 (3): N-R2 `≥ 500 ms` → `5000 ms`. Bộ kiểm r4 (không quét số, không ghim N-R2) cho qua; bộ kiểm
    # này phải đỏ (ghim T_MIN và quét).
    nr2 = text.replace('| ≥ 500 ms ở mọi chuỗi', '| ≥ 5000 ms ở mọi chuỗi', 1)
    assert nr2 != text, 'không thấy N-R2 `≥ 500 ms ở mọi chuỗi` trong kế hoạch'
    pins_r4 = [x for x in pins if x[0][:2] != ('cell', '| N-R2 |')]
    r4_base = set(evaluate(Doc(text), pins_r4, blocks, rows, gen, scan=False)[1])
    nr2_old_red = set(evaluate(Doc(nr2), pins_r4, blocks, rows, gen, scan=False)[1]) != r4_base
    checks.append(('ca Codex r5 N-R2 `≥ 500 ms` → `5000 ms` (bộ kiểm r4, không quét, không ghim N-R2: %s)'
                   % ('đỏ' if nr2_old_red else 'xanh'), red(nr2, 'N-R2') and not nr2_old_red))
    # Ca hồi quy Codex r6 (5): hai biến thể định dạng mà bộ quét r5 (regex số + đơn vị) không thấy, chèn thành câu mới vào
    # văn xuôi, và `N_RETRY_MAX = -6` thay đúng chỗ ghim. In kèm "bộ quét r5 thấy/không thấy" (phải "không thấy", chứng
    # tỏ ca tái hiện đúng lỗ); bộ quét đảo ngược phải đỏ đúng loại lỗi.
    at = insertion_points(text)[0]
    unexplained = 'không thuộc ngữ cảnh nào'
    for sentence in (' Khoảng cách tối thiểu mới 5000  ms.', ' Khoảng cách tối thiểu mới 500  ms.',
                     ' Hằng `N_RETRY_MAX = -6`.'):
        checks.append(('ca Codex r6 chèn %r (bộ quét r5: %s)' % (sentence.strip(), 'thấy' if r5_sees(sentence) else
                                                                'không thấy'),
                       red(text[:at] + sentence + text[at:], unexplained) and not r5_sees(sentence)))
    neg = text.replace('`N_RETRY_MAX = 6`.', '`N_RETRY_MAX = -6`.', 1)
    checks.append(('ca Codex r6 `N_RETRY_MAX = 6` → `-6` tại chỗ ghim (bộ quét r5: %s)'
                   % ('thấy' if r5_sees('`N_RETRY_MAX = -6`') else 'không thấy'), red(neg, 'N_RETRY_MAX')))
    # Ca hồi quy Codex r6 (6): hai dòng P1 khác nội dung trong bảng R-E. Bộ kiểm r5 (tập nhãn) cho qua; phải đỏ ở "nhãn
    # trùng".
    p1 = next(ln for ln in text.split('\n') if ln.startswith('| P1 |'))
    dup = text.replace(p1 + '\n', p1 + '\n| P1 | Lập khung khác | — | khung thường |\n', 1)
    dup_rows = re_rows(Doc(dup))
    checks.append(('ca Codex r6 hai dòng P1 trong bảng R-E (bộ kiểm r5, tập nhãn: %s)'
                   % ('đỏ' if set(dup_rows) != set(rows) else 'xanh'), red(dup, 'nhãn trùng') and set(dup_rows) == set(rows)))
    # Token mới thuộc một ngữ cảnh (số mục) mà không sửa số khai báo ⇒ đỏ; số mới không ngữ cảnh ⇒ đỏ; miễn không còn khớp.
    checks.append(('ca số mục mới không khai báo (đếm ngữ cảnh)', red(text[:at] + ' (xem 9.9)' + text[at:], 'ngữ cảnh')))
    checks.append(('ca số mới không giải trình', red(text + '\nKhoảng cách mới 750 ms.\n', unexplained)))
    checks.append(('ca miễn số không còn khớp', red(text.replace('`REMOTE_EXIT=0`', '`REMOTE_EXIT`', 1),
                                                    'miễn số không còn khớp')))
    # Kit đột biến (Codex r8): thêm một dòng PP, hoặc trùng nhãn, mà không cập nhật số ở tiêu đề 6.5 ⇒ đỏ.
    last = [ln for ln in text.split('\n') if PP_ROW_RE.match(ln)][-1]
    more = '| PP-%d | dòng thử | test thử |' % (len(PP_ROW_RE.findall(text)) + 1)
    checks.append(('ca thêm một dòng PP không cập nhật tiêu đề 6.5', red(text.replace(last, last + '\n' + more, 1),
                                                                        'tiêu đề ghi')))
    checks.append(('ca dòng PP trùng nhãn', red(text.replace(last, last + '\n' + last, 1), 'nhãn PP trùng')))
    # Không ghi tệp (Codex r8): phép so hai lần chụp phải thấy tệp mới và tệp đổi, không báo tệp cũ nguyên vẹn.
    checks.append(('ca `__pycache__` mới hoặc đổi', new_bytecode({'a': (1, 1), 'b': (1, 1)}, {'a': (1, 1), 'b': (2, 1),
                                                                                     'c': (1, 1)}) == ['b', 'c']))
    checks.append(('ca lệnh Python thiếu `-B`', bool(NO_B_RE.search('python3' + ' -I -X utf8 x.py'))
                   and not NO_B_RE.search('python3 -I -B -X utf8 x.py')))
    for what, ok in checks:
        print('%s: %s' % (what, 'đỏ' if ok else 'XANH (lỗi)'))
    bad_checks = sum(1 for _, ok in checks if not ok)
    if opts['quick'] or opts['report']:
        print('(--quick/--scan-report: bỏ đột biến, fuzz và đột biến mô hình; không phải lượt kiểm hợp lệ)')
        print('check_plan (rút gọn): %d phép kiểm, %d số ghim, %d lệch' % (n, len(spans), len(problems) + bad_checks))
        sys.exit(1)
    report, alive = mutate_text(text, pins, blocks, rows, gen, spans)
    for group, kinds in report.items():
        print('đột biến %s: %s bị bắt' % (group, ', '.join('%s %d/%d' % (k, c, n_) for k, (c, n_) in kinds.items())))
    # Fuzz định dạng (Codex r6): mọi biến thể in ấn ở MỌI chỗ ghim, và chèn câu mới chứa số ở bốn loại chỗ.
    fz = fuzz_in_place(text, spans)
    res = caught_all(text, pins, blocks, rows, gen, base, [e for *_, e in fz])
    names = sorted({name for _, name, _, _ in fz})
    for (pos, name, changes, edit), ok in zip(fz, res):
        if not ok:
            alive.append('fuzz tại chỗ %s ở ký tự %d: %r' % (name, pos[0], edit[2]))
    print('fuzz định dạng tại chỗ: %d dạng, %d số ghim, %d sửa (đổi giá trị %d, giữ giá trị %d), bị bắt %d'
          % (len(names), len(spans), len(fz), sum(1 for f in fz if f[2]), sum(1 for f in fz if not f[2]), sum(res)))
    ins = fuzz_insert(text)
    res2 = caught_all(text, pins, blocks, rows, gen, base, [e for _, e in ins])
    for (what, _), ok in zip(ins, res2):
        if not ok:
            alive.append('fuzz chèn %s' % what)
    print('fuzz định dạng chèn câu mới: %d sửa (%d giá trị, %d mẫu câu, %d chỗ chèn, mỗi giá trị mọi dạng), bị bắt %d'
          % (len(ins), len(FUZZ_VALUES), len(FUZZ_TEMPLATES), len(insertion_points(text)), sum(res2)))
    (c3, t3), (i3, j3), alive3 = mutate_model('retry_model.py', RETRY_MUTANTS, INVALID_MUTANTS, ['--fixed-only'])
    print('đột biến mô hình retry (--fixed-only): %d/%d bị bắt đúng phép kiểm' % (c3, t3))
    print('đột biến không hợp lệ phân loại đúng: %d/%d' % (i3, j3))
    (c4, t4), (i4, j4), alive4 = mutate_model('ledger_model.py', LEDGER_MUTANTS, LEDGER_INVALID, [])
    print('đột biến mô hình sổ (mỗi nơi đọc B2 + QC + E1): %d/%d bị bắt đúng phép kiểm' % (c4, t4))
    print('đột biến không hợp lệ (mô hình sổ) phân loại đúng: %d/%d' % (i4, j4))
    alive3 = alive3 + alive4
    fresh = new_bytecode(bytecode0, bytecode_files())
    print('bytecode mới trong thư mục mô hình sau lượt chạy đủ: %d (có sẵn từ trước: %d)' % (len(fresh), len(bytecode0)))
    alive3 += ['sinh tệp %s (phải không ghi tệp)' % f for f in fresh]
    for a in alive + alive3:
        print('ĐỘT BIẾN SỐNG:', a)
    bad = len(problems) + len(alive) + len(alive3) + bad_checks
    print('check_plan: %d phép kiểm, %d số ghim, %d lệch' % (n, len(spans), bad))
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main(sys.argv[1:])
