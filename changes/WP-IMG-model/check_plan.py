# Bảng của changes/WP-IMG.md: sinh từ dữ liệu dưới đây và từ model.py, rồi kiểm nguồn và thứ tự bước.
# Chạy từ gốc repo: python3 -I -X utf8 changes/WP-IMG-model/check_plan.py [--write | --static]
#   không cờ: mọi khối sinh phải trùng, mọi luật phải đúng; --write: ghi lại khối sinh; --static: không chạy mô hình.
# `OK` nghĩa là gì, và không nghĩa là gì: changes/WP-IMG.md mục 6.1.
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import model  # noqa: E402

ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
SRC, DOC = 'crates/macon-engine/src/', 'changes/WP-IMG.md'
STEPS = ['i0', 'i1', 'i2', 'i3', 'i4', 'i5']
DELIVERED = ['i0', 'i1', 'i2', 'i3']                             # bước đã có mã: test của nó phải có, test của bước sau thì chưa
A13, A15 = 'docs/adr/0013-texture-api.md', 'docs/adr/0015-gpu-resource-contract.md'

# Mục pub mới: tên -> (bước giao, khai báo, ADR, ADR ghi tới đâu)
#   FULL: ADR có khai báo trọn vẹn trong khối mã Rust; so cả `pub`, tên, tham số, trường và kiểu, không so attribute.
#   NOTE: ADR chỉ có một dòng chú thích trong khối mã; so được tên và kiểu, không so được `pub`.
#   NAME: ADR chỉ nêu tên, ghi "(đề xuất)"; kiểu và phạm vi công khai là của kế hoạch, chờ chủ dự án.
FULL, NOTE, NAME = 'khai báo đầy đủ', 'dòng chú thích: tên và kiểu', 'chỉ tên, "đề xuất"; kiểu và `pub` chờ Q2'
IP = 'ImagePrimitive::'
ITEMS = {
    'PixelRegion': ('i2', 'pub struct PixelRegion { pub x: u32, pub y: u32, pub width: u32, pub height: u32 }', A13, FULL),
    'ImageSampling': ('i2', 'pub enum ImageSampling { #[default] Linear, Nearest }', A13, FULL),
    'ImagePrimitive': ('i2', 'pub struct ImagePrimitive { pub texture: TextureHandle, pub rect: Rect, pub source: Option<PixelRegion>, '
                       'pub sampling: ImageSampling, pub opacity: f32, }', A13, FULL),
    IP + 'new': ('i2', 'pub const fn new(texture: TextureHandle, rect: Rect) -> Self;', A13, FULL),
    IP + 'with_source': ('i2', 'pub const fn with_source(self, source: PixelRegion) -> Self;', A13, FULL),
    IP + 'with_sampling': ('i2', 'pub const fn with_sampling(self, sampling: ImageSampling) -> Self;', A13, FULL),
    IP + 'with_opacity': ('i2', 'pub fn with_opacity(self, opacity: f32) -> Self;', A13, FULL),
    'Primitive::Image': ('i2', 'enum Primitive { …, Image(ImagePrimitive) }', A13, NOTE),
    'DisplayList::push_image': ('i2', 'impl DisplayList { pub fn push_image(&mut self, image: ImagePrimitive); }', A13, FULL),
    'Diagnostics::images_skipped': ('i2', 'Diagnostics { …, images_skipped: u64 }', A13, NOTE),
    'FrameStats::resource_damage_rects': ('i3', 'resource_damage_rects', A15, NAME),
}
ALL = [k for k in ITEMS if k != 'FrameStats::resource_damage_rects']
DRAW = ['ImagePrimitive', IP + 'new', 'Primitive::Image', 'DisplayList::push_image']
SKIP = 'Diagnostics::images_skipped'
RECTS = 'FrameStats::resource_damage_rects'

# Test mới: tên -> (bước, loại, mục pub dùng, cái mà test chặn, tiêu chí)
CPU, GPU, PUB, BENCH = 'CPU', 'GPU, trong crate', 'GPU, `tests/image.rs`', 'đo (`#[ignore]`)'
TESTS = {
    'rect_frame_baseline_timing': ('i0', BENCH, [], 'số nền: 1.000 hình 64², khung không ảnh', 'P2, P3'),
    'image_quad_follows_the_viewport_rounding': ('i1', CPU, [], 'gốc `round`, cỡ `ceil`; cỡ 0, âm, NaN, vô cực', 'G1'),
    'image_texel_coordinates_match_exact_arithmetic': ('i1', CPU, [], '1:1 rơi đúng tâm texel; ca hoà của `Nearest`', 'G2, G3'),
    'cutting_the_image_quad_keeps_its_texels': ('i1', CPU, [], 'quad cắt theo clip, đích rất lớn', 'G4'),
    'image_batches_merge_only_equal_neighbours': ('i1', CPU, [], 'mọi dãy ngắn, so với phép nhóm hiển nhiên', 'B1'),
    'image_builders_follow_the_contract': (
        'i2', CPU, [IP + 'with_source', IP + 'with_sampling', IP + 'with_opacity', 'PixelRegion', 'ImageSampling'],
        'opacity kẹp, NaN thành 0, kể cả gán thẳng vào trường', 'S5'),
    'image_draw_matrix_matches_the_contract': ('i2', GPU, DRAW + [SKIP], 'mọi ô của bảng 2.1, trong gốc, segment, clip, viewport', 'S1, S2, S3, S4'),
    'image_goldens_cover_scales_alpha_source_sampling_opacity': ('i2', PUB, ALL, 'golden mới, dung sai 3/255', 'V11'),
    'atlas_sprites_never_leak_into_each_other': ('i2', PUB, ALL, 'hai sprite sát nhau, `Linear`, 1,5x và 2x, vị trí lẻ', 'V11, G2'),
    'image_pixels_match_the_cpu_reference': ('i2', GPU, ALL, 'công thức `f64`; nền đục và trong suốt; alpha, opacity', 'V11, G2, G3'),
    'destroyed_and_foreign_textures_are_skipped': ('i2', PUB, DRAW + [SKIP], 'khung `Ok`, pixel là nền, số đếm đúng', 'V12, S2'),
    'headless_skips_a_foreign_texture': ('i2', PUB, DRAW + [SKIP], 'tay cầm của bộ vẽ khác, chưa cần WP-T3', 'V12'),
    'window_gpu_settles_textures_before_it_builds': ('i2', GPU, DRAW, 'lần tạo hỏng chưa công bố không làm hỏng cả khung', 'S1'),
    'image_over_budget_is_counted_and_reported': ('i2', GPU, DRAW + [SKIP], 'đúng biên và cộng một; `Error::Budget`', 'S4'),
    'atlas_redraw_counts_skipped_images_once': ('i2', GPU, DRAW + [SKIP], 'lần vẽ lại vì atlas glyph đầy', 'S3'),
    'image_msaa_equals_one_sample': ('i2', GPU, DRAW, '`X4` bằng `Off` từng byte; `Auto` không lên 4 mẫu vì ảnh', 'M1'),
    'lists_without_images_create_no_image_pipeline': ('i2', GPU, [], 'pipeline, sampler tạo lười', 'M2'),
    'image_batch_count_follows_texture_runs': ('i2', GPU, DRAW, '1.000 ảnh, 8 texture: 8 lượt khi xếp nhóm, 1.000 khi xen kẽ', 'B1, P1'),
    'texture_update_redraws_an_unchanged_list': ('i3', PUB, DRAW, 'cùng `Arc<DisplayList>`; `R` tắt và bật; cập nhật, huỷ', 'V14, V16'),
    'texture_damage_matches_the_contract': ('i3', GPU, DRAW + [RECTS], 'mọi ô của bảng 2.2', 'V16, D1, D2'),
    'failed_texture_returns_to_the_background': ('i3', GPU, DRAW + [SKIP], 'tiêm OOM và validation', 'V16, D1'),
    'refused_texture_calls_leave_the_image_alone': ('i3', PUB, DRAW + [RECTS], 'lỗi CPU: ảnh và damage không đổi', 'V16'),
    'texture_change_survives_a_failed_attempt': ('i3', GPU, DRAW + [RECTS], 'lần thử lỗi trước khi vẽ không nuốt thay đổi', 'D3'),
    'texture_change_lookup_visits_only_its_quads': ('i3', CPU, [], 'đếm mục đã đọc: 1 đổi trong 100.000 ảnh', 'D4, P4'),
    'texture_change_never_selects_the_copy_path': ('i3', GPU, DRAW, 'ép cờ đường C và `R` Hợp lệ', 'V14, D1'),
    'random_image_frames_match_a_full_redraw': ('i3', GPU, DRAW, 'chuỗi ngẫu nhiên của mô hình, chạy trên mã thật', 'D1, D2, D3'),
    'random_images_match_the_cpu_reference': ('i4', GPU, ALL, 'cỡ, vùng, tỉ lệ, opacity ngẫu nhiên, seed cố định', 'G1, G2, G3, G4'),
    'image_frame_timing': ('i4', BENCH, DRAW, 'ngân sách mục 7', 'P1, P2, P3'),
    'headless_failed_image_requests_one_frame': ('i5', PUB, DRAW + [SKIP], 'ảnh đang hiện hỏng thì đúng một khung; ở mọi mức đo', 'V16, R1'),
    'headless_ready_image_requests_no_frame': ('i5', PUB, DRAW, '`Ready`, và ảnh hỏng không hiện, không sinh khung', 'V16, R1'),
    'headless_skips_a_destroyed_texture': ('i5', PUB, DRAW + [SKIP], '`destroy_texture` cùng `event` với `draw`', 'V12'),
    'examples/image_window.rs': ('i5', 'cửa sổ thật, người xem', DRAW, 'tạo, cập nhật, huỷ, thu nhỏ, đổi DPI', 'V12, R1'),
}
DOCTESTS = ['ImagePrimitive', 'ImageSampling', 'PixelRegion', 'DisplayList::push_image']
# Tiêu chí nghiệm thu bằng một cổng trên thứ đã có, không bằng test mới: mã -> (các bước phải qua, cổng)
GOLDEN = 'crates/macon-engine/tests/golden'
GATES = {
    'V13': (['i2', 'i3', 'i4'], 'mọi test golden hiện có xanh, không đặt `MACON_UPDATE_GOLDEN`; và `git diff --exit-code '
            '--diff-filter=a origin/main...HEAD -- %s` rỗng (chỉ được thêm tệp)' % GOLDEN),
}
REQUIRED = ['V11', 'V12', 'V13', 'V14', 'V16', 'S1', 'S2', 'S3', 'S4', 'S5', 'G1', 'G2', 'G3', 'G4', 'B1', 'M1', 'M2', 'D1',
            'D2', 'D3', 'D4', 'R1', 'P1', 'P2', 'P3', 'P4']

ANCHORS = [
    ('display_list.rs', 915, 'pub enum Primitive'), ('display_list.rs', 938, 'fn nested('),
    ('display_list.rs', 1001, 'fn limit_content('), ('display_list.rs', 1075, 'Primitive::Path(_)'),
    ('display_list.rs', 1102, 'Primitive::Path(a)'), ('gpu/draw.rs', 147, 'struct LayerBuild'),
    ('gpu/draw.rs', 581, 'fn draw_frame('), ('gpu/draw.rs', 1315, 'fn encode_pass('),
    ('gpu/draw.rs', 1598, 'fn record_leaf('), ('gpu/draw.rs', 1628, 'fn add_list('),
    ('gpu/draw.rs', 1848, 'records_damage = false'), ('gpu/draw.rs', 1973, 'fn instance_fits('),
    ('gpu/batch.rs', 13, 'enum BatchKind'), ('gpu/batch.rs', 68, 'fn push('), ('gpu/pipeline.rs', 23, 'struct PerSamples'),
    ('gpu/pipeline.rs', 385, 'fn texture_sampler_layout('), ('gpu/pipeline.rs', 410, 'fn create_textured_quad_pipeline('),
    ('gpu/textures.rs', 720, 'fn take_damage('), ('gpu/textures.rs', 764, 'fn gpu_texture('), ('gpu/textures.rs', 880, 'mod sealed'),
    ('gpu/textures.rs', 907, 'fn make('), ('gpu/context.rs', 864, 'fn open_texture_attempt('), ('gpu/context.rs', 1021, 'fn drop_mark('),
    ('gpu/surface.rs', 232, 'fn render('), ('gpu/surface.rs', 479, 'fn window_gpu('), ('gpu/target.rs', 48, 'fn viewport_placement('),
    ('gpu/clip.rs', 73, 'fn from_clip('), ('gpu/layer_bounds.rs', 90, 'fn add_list('), ('offscreen.rs', 495, 'open_texture_attempt()'),
    ('graphics/texture.rs', 157, 'struct PixelRegion'), ('graphics/texture.rs', 873, 'fn record('),
    ('damage.rs', 488, 'fn begin('), ('damage.rs', 524, 'fn enter('), ('damage.rs', 785, 'fn forget('), ('damage.rs', 803, 'fn finish('),
    ('resource/mod.rs', 116, 'pub struct Diagnostics'), ('gpu/samples.rs', 14, 'fn requested_samples('),
]


def read(path):
    with open(os.path.join(ROOT, path), encoding='utf-8') as f:
        return f.read()


def problems(items, tests, gates, required, adr):
    out = []
    for name, (step, *_rest) in items.items():
        used = [STEPS.index(t[0]) for t in tests.values() if name in t[2]]
        if not used:
            out.append('%s: không test nào dùng' % name)
        elif min(used) < STEPS.index(step):
            out.append('%s: dùng trước bước giao %s' % (name, step))
    out += ['%s: mục lạ %s' % (n, u) for n, t in tests.items() for u in t[2] if u not in items]
    covered = {c for t in tests.values() for c in t[4].split(', ')} | set(gates)
    out += ['tiêu chí %s chưa có test hay cổng' % r for r in required if r not in covered]
    out += ['tiêu chí lạ %s' % c for c in covered if c not in required]
    out += ['bước %s không có test' % s for s in STEPS if s not in {t[0] for t in tests.values()}]
    # ADR 0013 mục 7: cột cuối ghi WP chịu trách nhiệm.
    ours = [m.group(1) for m in re.finditer(r'^\| (V\d+) \|.*\|([^|]*)\|$', adr, re.M) if 'WP-IMG' in m.group(2)]
    out += ['ADR 0013 giao %s cho WP-IMG nhưng kế hoạch không kiểm' % v for v in ours if v not in required]
    return out + ([] if ours else ['không đọc được tiêu chí nào của WP-IMG trong ADR 0013'])


def flat(text):
    return re.sub(r'\s+', ' ', text)


def signatures(items, texts):
    """So khai báo với đúng phần của ADR mà mức ghi (FULL, NOTE, NAME) cho phép."""
    out = []
    for name, (_step, sig, adr, level) in items.items():
        rust = '\n'.join(re.findall(r'^```rust\n(.*?)^```', texts[adr], re.S | re.M)).split('\n')
        if level == FULL:
            where = flat('\n'.join(re.sub(r'//.*', '', s) for s in rust))
            ok = sig[-1] in ';}' and re.search(r'(?<![\w(])' + re.escape(sig), where)
        elif level == NOTE:
            ok = any(sig in flat(s) for s in rust if s.startswith('//'))
        else:
            ok = re.search(r'\(đề xuất\):[^.]*`%s`' % sig, texts[adr])
        if not ok:
            out.append('%s: %r không có trong %s ở mức "%s"' % (name, sig, adr, level))
    return out


def document(text):
    """Luật trên chính tài liệu."""
    out = [] if text.startswith('# WP-IMG: ') else ['dòng đầu tài liệu không phải tiêu đề']
    for crit, (steps, _gate) in GATES.items():
        for s in steps:
            row = re.search(r'^\| \*\*%s\*\* \|.*$' % s, text, re.M)
            if not row or not re.search(r'\b%s\b' % crit, row.group(0).split('|')[-2]):
                out.append('mục 8, bước %s: cột "Xong khi" thiếu %s' % (s, crit))
    return out


def sources():
    out, code = signatures(ITEMS, {a: read(a) for a in (A13, A15)}) + document(read(DOC)), ''
    if not any(f.endswith('.png') for _b, _d, files in os.walk(os.path.join(ROOT, GOLDEN)) for f in files):
        out.append('V13: %s không có ảnh golden nào' % GOLDEN)
    for path, line, needle in ANCHORS:
        lines = read(SRC + path).split('\n')
        # Strix trỏ dòng đầu của khai báo, có thể là dòng tài liệu: chuỗi phải nằm trong khai báo bắt đầu ở đó.
        at = next((i for i, s in enumerate(lines[line - 1:line + 40]) if needle in s), None)
        if at is None or any(s.strip() and not s.strip().startswith(('///', '#[', '//')) for s in lines[line - 1:line - 1 + at]):
            out.append('neo %s:%d không trỏ vào %r' % (path, line, needle))
    for top in ('src', 'tests', 'examples'):
        for base, _d, files in os.walk(os.path.join(ROOT, 'crates/macon-engine', top)):
            code += ''.join(read(os.path.relpath(os.path.join(base, f), ROOT)) for f in files if f.endswith('.rs'))
    fns = set(re.findall(r'\bfn (\w+)', code))
    for name, (step, *_rest) in TESTS.items():
        if name.endswith('.rs'):                        # ví dụ của i5, không phải hàm test
            continue
        if (name in fns) != (step in DELIVERED):
            out.append('test %s của %s: %s trong mã' % (name, step, 'đã có' if name in fns else 'chưa có'))
    known = {(p, n) for p, n, _x in ANCHORS}
    for path, line in set(re.findall(r'`([\w/]+\.rs):(\d+)`', read(DOC))):
        if (path, int(line)) not in known:
            out.append('tài liệu trỏ %s:%s không có trong ANCHORS' % (path, line))
    return out


def table(head, rows):
    return ['| ' + ' | '.join(head) + ' |', '|' + '---|' * len(head)] + ['| ' + ' | '.join(r) + ' |' for r in rows]


STATES = {'P': 'vừa tạo, chưa phân giải', 'PU': 'đã `Ready`, có cập nhật chờ', 'R': '`Ready`',
          'PE': 'kết quả GPU đã hỏng, chưa công bố', 'F': '`Failed`', 'D': 'đã huỷ', 'X': 'của bộ vẽ khác'}
HOWS = {'fits': 'thường', 'source': 'vùng nguồn rỗng sau kẹp', 'tight': 'hết chỗ cho instance', 'hidden': 'không nhìn thấy'}
EVENTS = {'none': 'không gì', 'ready': '`Pending` sang `Ready`', 'update': 'cập nhật được nhận', 'failed': 'sang `Failed`',
          'destroy': 'huỷ', 'early': 'cập nhật, rồi một lần thử lỗi trước khi vẽ'}
PLACES = {'root': 'ở gốc', 'seg': 'trong segment dùng lại', 'vp': 'trong viewport'}


def test_rows():
    rows = [['I%02d' % (i + 1), '`%s`' % n, s, kind, what, cov] for i, (n, (s, kind, _u, what, cov)) in enumerate(TESTS.items())]
    return rows + [['—', 'doctest của `%s`' % '`, `'.join(DOCTESTS), 'i2', 'doctest `no_run`', 'ví dụ biên dịch', 'tài liệu']]


BLOCKS = {
    'draws': lambda: table(['Texture'] + list(HOWS.values()), [
        ['**%s** %s' % (s, t)] + [model.cell(s, h) for h in HOWS] for s, t in STATES.items()]),
    'changes': lambda: table(['Giữa hai khung'] + list(PLACES.values()), [
        [t] + [model.change(e, p) for p in PLACES] for e, t in EVENTS.items()]),
    'items': lambda: table(['Mục `pub` mới', 'Nguồn', 'ADR ghi tới đâu', 'Bước'], [
        ['`%s`' % n, 'ADR 0013 4.1' if a == A13 else 'ADR 0015 QĐ-12', lv, s] for n, (s, _g, a, lv) in ITEMS.items()]),
    'gates': lambda: table(['Tiêu chí', 'Sau commit mã cuối của', 'Cổng'], [
        ['**%s**' % c, ', '.join(steps), gate] for c, (steps, gate) in GATES.items()]),
    'tests': lambda: table(['Mã', 'Test', 'Bước', 'Loại', 'Nội dung', 'Tiêu chí'], test_rows()),
    'model': lambda: ['```text'] + model.check() + ['```'],
}
MARK = re.compile(r'(<!-- gen:([\w-]+) -->\n)(.*?)(<!-- /gen -->)', re.S)


# Sửa ADR hay tài liệu theo từng cặp dưới đây thì phép kiểm tương ứng phải đỏ.
ADR_EDITS = [
    (A13, 'pub opacity: f32,', 'pub opacity: f64,'), (A13, 'pub source: Option<PixelRegion>,', 'source: Option<PixelRegion>,'),
    (A13, 'pub rect: Rect,  ', 'pub rect: Rect, pub extra: u32,  '), (A13, 'pub height: u32 }', 'pub height: u64 }'),
    (A13, 'Linear, Nearest }', 'Linear, Nearest, Cubic }'), (A13, 'pub struct ImagePrimitive', 'struct ImagePrimitive'),
    (A13, 'opacity: f32) -> Self;', 'opacity: f32) -> Option<Self>;'), (A13, 'images_skipped: u64 }', 'images_skipped: u32 }'),
    (A13, 'pub fn push_image(&mut self', 'fn push_image(&mut self'), (A13, 'Image(ImagePrimitive) }', 'Image(Arc<ImagePrimitive>) }'),
    (A15, '`resource_damage_rects` (', '`texture_damage_rects` ('), (A15, 'thêm (đề xuất): `passes`', 'thêm: `passes`'),
]


def self_test():
    """Mỗi luật phải đỏ trên dữ liệu đã làm hỏng."""
    adr, doc = {a: read(a) for a in (A13, A15)}, read(DOC)

    def red(found, what):
        if not found:
            raise SystemExit('đột biến sống: %s' % what)
    for name, (_step, *rest) in ITEMS.items():
        red(problems({**ITEMS, name: ('i5', *rest)}, TESTS, GATES, REQUIRED, adr[A13]), '%s giao ở i5' % name)
    for c in REQUIRED:
        tests = {k: v for k, v in TESTS.items() if c not in v[4].split(', ')}
        gates = {k: v for k, v in GATES.items() if k != c}
        lost = 'tiêu chí %s chưa có test hay cổng' % c
        red(lost in problems(ITEMS, tests, gates, REQUIRED, adr[A13]), 'bỏ mọi test và cổng của %s' % c)
        if c.startswith('V'):                           # bỏ khỏi cả REQUIRED: chỉ còn bảng của ADR nhắc
            found = problems(ITEMS, tests, gates, [r for r in REQUIRED if r != c], adr[A13])
            red(any(c in p and 'ADR 0013' in p for p in found), 'bỏ %s khỏi REQUIRED' % c)
    for path, old, new in ADR_EDITS:
        if old not in adr[path]:
            raise SystemExit('đột biến không áp được: %r' % old)
        red(signatures(ITEMS, {**adr, path: adr[path].replace(old, new)}), '%s thành %s' % (old, new))
    red(document('\nreal\t0m1s\n' + doc), 'đầu ra lệnh trước tiêu đề')
    for s in GATES['V13'][0]:
        row = re.search(r'^\| \*\*%s\*\* \|.*$' % s, doc, re.M).group(0)
        red(document(doc.replace(row, row.replace('V13', 'V99'))), 'bước %s không nhắc V13' % s)


def main():
    self_test()
    bad = problems(ITEMS, TESTS, GATES, REQUIRED, read(A13)) + sources()
    if (list(STATES), list(HOWS), list(EVENTS), list(PLACES)) != (
            list(model.WAYS), list(model.HOWS), list(model.CHANGES), list(model.PLACES)):
        bad.append('hàng hay cột của hai bảng không trùng mô hình')
    if '--static' not in sys.argv:
        text, used = read(DOC), set()

        def fill(m):
            used.add(m.group(2))
            return m.group(1) + '\n'.join(BLOCKS[m.group(2)]()) + '\n' + m.group(4)
        new = MARK.sub(fill, text)
        if '--write' in sys.argv:
            with open(os.path.join(ROOT, DOC), 'w', encoding='utf-8', newline='\n') as f:
                f.write(new)
        elif new != text:
            bad.append('khối sinh lệch dữ liệu (chạy --write)')
        bad += ['khối %s không nằm trong tài liệu' % b for b in BLOCKS if b not in used]
    print('\n'.join(bad) or 'check_plan: OK (%d mục, %d test, %d cổng, %d neo mã)' % (
        len(ITEMS), len(TESTS), len(GATES), len(ANCHORS)))
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
