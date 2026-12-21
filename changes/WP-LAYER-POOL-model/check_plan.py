# Đối chiếu số trong changes/WP-LAYER-POOL.md với đầu ra của hai mô hình và với hằng số trong mã. Cục bộ, không ghi tệp.
# Chạy từ gốc repo: python -I -X utf8 changes/WP-LAYER-POOL-model/check_plan.py
#
# Vì sao có tệp này: các vòng review trước lặp cùng một loại lỗi (số trong kế hoạch lệch với mô hình, bảng R-E lệch với
# mã mô hình). Từ nay mọi số "tính" trong kế hoạch phải nằm trong bảng CHECKS dưới đây hoặc trong khối nguyên văn A.1/A.2;
# tệp này chạy lại hai mô hình, in đầu ra của chúng, rồi kiểm (1) khối A.1/A.2 trùng từng dòng đầu ra; (2) mỗi đoạn kế
# hoạch trong CHECKS chứa đúng số định dạng tiếng Việt sinh từ đầu ra; (3) hằng số kế hoạch dẫn khớp mã. Lệch ⇒ mã thoát 1.
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
PLAN = os.path.join(ROOT, 'changes', 'WP-LAYER-POOL.md')
SRC = os.path.join(ROOT, 'crates', 'macon-engine', 'src')


def run_model(name):
    t0 = time.time()
    out = subprocess.run([sys.executable, '-I', '-X', 'utf8', os.path.join(HERE, name)], capture_output=True,
                         text=True, encoding='utf-8')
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
    """'0.673' -> '67,3 %'."""
    whole, frac = s.split('.')
    v = int(whole) * 1000 + int(frac.ljust(3, '0')[:3])
    return '%d,%d %%' % (v // 10, v % 10)


def ms_list(xs):
    return '; '.join(vn_int(x) for x in xs)


def const(path, name):
    text = open(os.path.join(SRC, path), encoding='utf-8').read()
    m = re.search(r'const %s: \w+ = (\d+);' % name, text)
    assert m, (path, name)
    return int(m.group(1))


def model_const(name):
    text = open(os.path.join(HERE, 'retry_model.py'), encoding='utf-8').read()
    return int(re.search(r'^%s = (\d+)' % name, text, re.M).group(1))


def parse_pool(lines):
    v = {}
    for ln in lines:
        m = re.match(r'(.+) (single|split): passes (\d+), now (\d+), span (\d+), exact (\d+), larger (\d+), chain (\d+)$',
                     ln)
        if m:
            v[(m.group(1), m.group(2))] = dict(zip(('passes', 'now', 'span', 'exact', 'larger', 'chain'),
                                                   map(int, m.groups()[2:])))
            continue
        m = re.match(r'(.+) (single|split) khung 2, pha 1: một-một đầu (\d+) cuối (\d+); A1 đầu (\d+) cuối (\d+)$', ln)
        if m:
            v[('frame2', m.group(1), m.group(2))] = tuple(map(int, m.groups()[2:]))
            continue
        m = re.match(r'attachment gốc 4 mẫu 1920x1080: (\d+)$', ln)
        if m:
            v['att'] = int(m.group(1))
            continue
        m = re.match(r'ca (\d+)$', ln)
        if m:
            v['cases'] = int(m.group(1))
            continue
        m = re.match(r'(\w+) p50 ([\d.]+) p90 ([\d.]+) max ([\d.]+) min ([\d.]+) mean ([\d.]+)$', ln)
        if m:
            v[m.group(1)] = dict(zip(('p50', 'p90', 'max', 'min', 'mean'), m.groups()[1:]))
            continue
        m = re.match(r'SP: ca (\d+) chọn tách ([\d.]+)$', ln)
        if m:
            v['sp_cases'], v['sp_pick'] = int(m.group(1)), m.group(2)
            continue
        m = re.match(r'SP (byte|pass)/hôm nay p50 ([\d.]+) p90 ([\d.]+) mean ([\d.]+) (?:min|max) ([\d.]+)$', ln)
        if m:
            v['sp_' + m.group(1)] = dict(p50=m.group(2), mean=m.group(4), ext=m.group(5))
    return v


def parse_retry(lines):
    v = {}
    for ln in lines:
        m = re.match(r'chuỗi (\d+), lần thử (\d+)$', ln)
        if m:
            v['chains'] = int(m.group(1))
        m = re.match(r'một phần tử \[(.*)\]$', ln)
        if m:
            v['one'] = [int(x) for x in m.group(1).split(', ')]
        m = re.match(r'(\d+) phần tử: khoá (\d+), lần thử \[(.*)\], mỗi khoá (\d+) lần thử theo hạn$', ln)
        if m:
            v[('overflow', int(m.group(1)))] = (int(m.group(2)), [int(x) for x in m.group(3).split(', ')],
                                                int(m.group(4)))
        m = re.match(r'TooLarge \[(.*)\] theo hạn', ln)
        if m:
            v['too_large'] = [int(x) for x in m.group(1).split(', ')]
        m = re.match(r'hai phần tử (.*)$', ln)
        if m:
            v['two'] = [(int(t), int(e)) for t, e in re.findall(r'\((\d+), \[(\d+)\]\)', m.group(1))]
    return v


def block(plan_lines, prefix):
    """Đoạn kế hoạch bắt đầu bằng dòng có tiền tố `prefix` (sau khi bỏ khoảng trắng đầu): dòng đó và các dòng nối tiếp
    tới dòng trống, dòng bảng, tiêu đề hoặc gạch đầu dòng mới."""
    for i, ln in enumerate(plan_lines):
        if ln.lstrip().startswith(prefix):
            out = [ln]
            for nxt in plan_lines[i + 1:]:
                s = nxt.lstrip()
                if not s or s.startswith(('|', '#', '- ', '```')):
                    break
                out.append(nxt)
            return ' '.join(x.strip() for x in out)
    return None


def code_block(plan_lines, heading):
    i = plan_lines.index(heading)
    j = next(k for k in range(i, len(plan_lines)) if plan_lines[k].startswith('```'))
    k = next(k for k in range(j + 1, len(plan_lines)) if plan_lines[k].startswith('```'))
    return plan_lines[j + 1:k]


def main():
    print('python', sys.version.split()[0])
    pool = run_model('pool_model.py')
    retry = run_model('retry_model.py')
    p, r = parse_pool(pool), parse_retry(retry)
    plan_lines = open(PLAN, encoding='utf-8').read().splitlines()
    timed = const('gpu/frame_timer.rs', 'MAX_TIMED_PASSES')
    retry_frames = const('gpu/retained/policy.rs', 'RETRY_AFTER_FRAMES')

    s20, s20s = p[('S20', 'single')], p[('S20', 'split')]
    m4 = p[('S20 gốc 4 mẫu', 'single')]
    m4s = p[('S20 gốc 4 mẫu', 'split')]
    s10, s10s = p[('S10x2', 'single')], p[('S10x2', 'split')]
    f_s10 = p[('frame2', 'S10x2', 'single')]
    f_s20s = p[('frame2', 'S20', 'split')]
    pr, se, sx, sl, ss = p['pass_ratio'], p['single_exact'], p['split_exact'], p['split_larger'], p['split_span']
    one, two = r['one'], r['two']
    a_times = [t for t, e in two if e == 0]
    b_times = [t for t, e in two if e == 1]
    assert a_times == one, (a_times, one)

    checks = [
        ('- Q-L1 (chủ dự án', ['(%s B so %s B)' % (vn_int(s20['exact']), vn_int(s20s['exact']))]),
        ('Theo lớp mô tả, quét tuyến tính', ['%s cây × 2 thứ tự' % vn_int(p['cases'])]),
        ('| S20 (20 lớp anh em', [vn_int(s20['now']), vn_int(s20['exact']), vn_int(s20s['exact']),
                                  '%d / %d' % (s20['passes'], s20s['passes'])]),
        ('| S20, gốc 4 mẫu', [vn_int(m4['now']), vn_int(m4['exact']), vn_int(m4s['exact']),
                              '%d / %d' % (m4['passes'], m4s['passes'])]),
        ('| S10x2 (10 lớp', [vn_int(s10['now']), vn_int(s10['exact']), vn_int(s10s['exact']),
                             '%d / %d' % (s10['passes'], s10s['passes'])]),
        ('| %s cây ngẫu nhiên' % vn_int(p['cases']), [
            '%s (%s)' % (vn_dec(se['mean']), vn_dec(se['p50'])), '%s (%s)' % (vn_dec(sx['mean']), vn_dec(sx['p50'])),
            '×' + vn_dec(pr['mean']), 'p50 ×' + vn_dec(pr['p50']), '×' + vn_dec(pr['max'])]),
        ('| Như trên, chính sách SP', ['%s (p50 %s)' % (vn_dec(p['sp_byte']['mean']), vn_dec(p['sp_byte']['p50'])),
                                       vn_pct(p['sp_pick']), '×' + vn_dec(p['sp_pass']['mean'])]),
        ('| P-C1 |', [vn_int(s20['exact']), vn_int(s20s['exact']), '%d pass thay %d' % (s20s['passes'], s20['passes']),
                      '%s → %s' % (vn_int(s10['now']), vn_int(s10['exact']))]),
        ('| P-C3 |', [vn_int(m4['exact']), vn_int(s20['now']), vn_int(p['att'])]),
        ('| P-C4 |', ['S20 %d pass' % s20s['passes'], '%d pass không có timestamp' % (s20s['passes'] - timed),
                      'MAX_TIMED_PASSES = %d' % timed]),
        ('| P-C9 |', ['RETRY_AFTER_FRAMES = %d' % retry_frames]),
        ('| P-C12 |', [vn_int(f_s10[0]), vn_int(f_s10[2]), vn_int(f_s10[3]), vn_int(f_s20s[2]), vn_int(f_s20s[3])]),
        ('Mỗi lần thử lập **hai** kế hoạch', [vn_pct(p['sp_pick']), vn_dec(p['sp_byte']['mean']),
                                             '×' + vn_dec(p['sp_pass']['mean']),
                                             'luôn tách (pass ×%s, byte %s)' % (vn_dec(pr['mean']), vn_dec(sx['mean']))]),
        ('| **pa2b**', [vn_int(s10['exact']), vn_int(s20['exact'])]),
        ('| **pa3b**', [vn_int(s20s['exact']), '%d pass' % s20s['passes']]),
        ('| N-P1 |', ['%s / %s / %s' % (vn_int(s20['exact']), vn_int(m4['exact']), vn_int(s10['exact'])),
                      '%s / %s / %s' % (vn_int(s20s['exact']), vn_int(m4s['exact']), vn_int(s10s['exact']))]),
        ('| N-P2 |', ['%d / %d' % (s20s['passes'], s10s['passes'])]),
        ('| Q-P1 |', ['%s→%s' % (vn_int(s20['exact']), vn_int(s20s['exact'])),
                      '%d→%d' % (s20['passes'], s20s['passes'])]),
        ('| Q-P10 |', [vn_dec(sl['mean']), vn_dec(sx['mean'])]),
        ('Đọc: (1)', ['`split_span` %s so `split_exact` %s' % (vn_dec(ss['mean']), vn_dec(sx['mean']))]),
        ('- **I-R5**', [ms_list(one) + ' ms']),
        ('| N-R1 |', ['đúng %d (%s … %s ms)' % (len(one), vn_int(one[0]), vn_int(one[-1])), 'đúng %d' % len(two),
                      'mỗi khoá đúng %d' % r[('overflow', 65)][2]]),
        ('**Giá của lịch theo phần tử', ['%d khung thử trong %d s' % (len(two), (two[-1][0] + 999) // 1000),
                                        'A ở %s … %s' % (vn_int(a_times[0]), vn_int(a_times[-1])),
                                        'B ở %s' % ms_list(b_times)]),
        ('#### 3.4.3', ['%s chuỗi' % vn_int(r['chains'])]),
        ('`T(k) = min(', ['T_MIN = 0,5 s' if model_const('T_MIN') == 500 else 'T_MIN = ?',
                          'N_RETRY_MAX = %d' % model_const('N_MAX')]),
        ('- **Phần tử** =', ['SEEN_MAX = %d' % model_const('SEEN_MAX'),
                             'thứ %d trở đi' % (model_const('SEEN_MAX') + 1)]),
    ]
    bad = 0
    n = 0
    for prefix, wants in checks:
        text = block(plan_lines, prefix)
        n += 1
        if text is None:
            print('LỆCH: không thấy đoạn', repr(prefix))
            bad += 1
            continue
        for w in wants:
            n += 1
            if w not in text:
                print('LỆCH: đoạn %r thiếu %r' % (prefix, w))
                bad += 1
    for heading, out in (('### A.1 `pool_model.py`: đỉnh bộ nhớ theo thuật toán (#174)', pool),
                         ('### A.2 `retry_model.py`: lịch theo phần tử (#178)', retry)):
        n += 1
        got = code_block(plan_lines, heading)
        if got != out:
            bad += 1
            print('LỆCH: khối nguyên văn dưới %r khác đầu ra mô hình' % heading)
            for i, (a, b) in enumerate(zip(got + [''] * len(out), out + [''] * len(got))):
                if a != b:
                    print('  dòng %d: kế hoạch %r / mô hình %r' % (i + 1, a, b))
                    break
    print('check_plan: %d phép kiểm, %d lệch' % (n, bad))
    sys.exit(1 if bad else 0)


main()
