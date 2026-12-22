# Bảng của changes/WP-IMG.md: sinh từ dữ liệu dưới đây và từ model.py, rồi kiểm nguồn và thứ tự bước.
# Chạy từ gốc repo: python3 -I -X utf8 changes/WP-IMG-model/check_plan.py [--write | --static]
#   không cờ: mọi khối sinh phải trùng, mọi luật phải đúng; --write: ghi lại khối sinh; --static: không chạy mô hình.
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import model  # noqa: E402

ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
SRC, DOC = 'crates/macon-engine/src/', 'changes/WP-IMG.md'
STEPS = ['i0', 'i1', 'i2', 'i3', 'i4', 'i5']
A13, A15 = 'docs/adr/0013-texture-api.md', 'docs/adr/0015-gpu-resource-contract.md'

# Mục pub mới: tên -> (bước giao, chuỗi phải có trong ADR, ADR)
IP = 'ImagePrimitive::'
ITEMS = {
    'PixelRegion': ('i2', 'pub struct PixelRegion { pub x: u32, pub y: u32, pub width: u32, pub height: u32 }', A13),
    'ImageSampling': ('i2', 'pub enum ImageSampling { #[default] Linear, Nearest }', A13),
    'ImagePrimitive': ('i2', 'pub struct ImagePrimitive {', A13),
    IP + 'new': ('i2', 'pub const fn new(texture: TextureHandle, rect: Rect) -> Self', A13),
    IP + 'with_source': ('i2', 'pub const fn with_source(self, source: PixelRegion) -> Self', A13),
    IP + 'with_sampling': ('i2', 'pub const fn with_sampling(self, sampling: ImageSampling) -> Self', A13),
    IP + 'with_opacity': ('i2', 'pub fn with_opacity(self, opacity: f32) -> Self', A13),
    'Primitive::Image': ('i2', 'enum Primitive { …, Image(ImagePrimitive) }', A13),
    'DisplayList::push_image': ('i2', 'pub fn push_image(&mut self, image: ImagePrimitive)', A13),
    'Diagnostics::images_skipped': ('i2', 'images_skipped: u64', A13),
    'FrameStats::resource_damage_rects': ('i3', '`resource_damage_rects`', A15),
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
REQUIRED = ['V11', 'V12', 'V14', 'V16', 'S1', 'S2', 'S3', 'S4', 'S5', 'G1', 'G2', 'G3', 'G4', 'B1', 'M1', 'M2', 'D1',
            'D2', 'D3', 'D4', 'R1', 'P1', 'P2', 'P3', 'P4']

ANCHORS = [
    ('display_list.rs', 695, 'pub enum Primitive'), ('display_list.rs', 716, 'fn nested('),
    ('display_list.rs', 777, 'fn limit_content('), ('display_list.rs', 849, 'Primitive::Path(_)'),
    ('display_list.rs', 875, 'Primitive::Path(a)'), ('gpu/draw.rs', 127, 'struct LayerBuild'),
    ('gpu/draw.rs', 540, 'fn draw_frame('), ('gpu/draw.rs', 1262, 'fn encode_pass('),
    ('gpu/draw.rs', 1482, 'fn record_leaf('), ('gpu/draw.rs', 1492, 'fn add_list('),
    ('gpu/draw.rs', 1704, 'records_damage = false'), ('gpu/draw.rs', 1730, 'fn instance_fits('),
    ('gpu/batch.rs', 12, 'enum BatchKind'), ('gpu/batch.rs', 58, 'fn push('), ('gpu/pipeline.rs', 20, 'struct PerSamples'),
    ('gpu/pipeline.rs', 349, 'fn texture_sampler_layout('), ('gpu/pipeline.rs', 374, 'fn create_textured_quad_pipeline('),
    ('gpu/textures.rs', 377, 'fn publish('), ('gpu/textures.rs', 425, 'fn gpu_texture('), ('gpu/textures.rs', 492, 'mod sealed'),
    ('gpu/textures.rs', 515, 'fn make('), ('gpu/context.rs', 799, 'fn publish_textures('), ('gpu/context.rs', 931, 'fn drop_mark('),
    ('gpu/surface.rs', 188, 'fn render('), ('gpu/surface.rs', 408, 'fn window_gpu('), ('gpu/target.rs', 39, 'fn viewport_placement('),
    ('gpu/clip.rs', 34, 'fn from_clip('), ('gpu/layer_bounds.rs', 86, 'fn add_list('), ('offscreen.rs', 457, '_published'),
    ('graphics/texture.rs', 121, 'struct PixelRegion'), ('graphics/texture.rs', 707, 'fn record('),
    ('damage.rs', 457, 'fn begin('), ('damage.rs', 484, 'fn enter('), ('damage.rs', 723, 'fn forget('), ('damage.rs', 738, 'fn finish('),
    ('resource/mod.rs', 116, 'pub struct Diagnostics'), ('gpu/samples.rs', 14, 'fn requested_samples('),
]


def read(path):
    with open(os.path.join(ROOT, path), encoding='utf-8') as f:
        return f.read()


def problems(items, tests):
    out = []
    for name, (step, _sig, _adr) in items.items():
        used = [STEPS.index(t[0]) for t in tests.values() if name in t[2]]
        if not used:
            out.append('%s: không test nào dùng' % name)
        elif min(used) < STEPS.index(step):
            out.append('%s: dùng trước bước giao %s' % (name, step))
    out += ['%s: mục lạ %s' % (n, u) for n, t in tests.items() for u in t[2] if u not in items]
    covered = {c for t in tests.values() for c in t[4].split(', ')}
    out += ['tiêu chí %s chưa có test' % r for r in REQUIRED if r not in covered]
    out += ['tiêu chí lạ %s' % c for c in covered if c not in REQUIRED]
    out += ['bước %s không có test' % s for s in STEPS if s not in {t[0] for t in tests.values()}]
    return out


def sources():
    out, code = [], ''
    for name, (_s, sig, adr) in ITEMS.items():
        text = re.sub(r'\s+', ' ', read(adr))
        if sig not in text:
            out.append('%s: %r không có trong %s' % (name, sig, adr))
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
    out += ['tên test mới %s đã có trong mã' % n for n in TESTS if n in fns]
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
    'items': lambda: table(['Mục `pub` mới', 'Nguồn', 'Bước'], [
        ['`%s`' % n, 'ADR 0013 4.1' if a == A13 else 'ADR 0015 QĐ-12', s] for n, (s, _g, a) in ITEMS.items()]),
    'tests': lambda: table(['Mã', 'Test', 'Bước', 'Loại', 'Nội dung', 'Tiêu chí'], test_rows()),
    'model': lambda: ['```text'] + model.check() + ['```'],
}
MARK = re.compile(r'(<!-- gen:([\w-]+) -->\n)(.*?)(<!-- /gen -->)', re.S)


def self_test():
    """Bộ luật phải đỏ khi một mục giao muộn hơn lần dùng đầu tiên, và khi bỏ mọi test của một tiêu chí."""
    for name, (step, sig, adr) in ITEMS.items():
        assert problems({**ITEMS, name: ('i5', sig, adr)}, TESTS), 'đột biến sống: %s giao ở i5' % name
    for c in REQUIRED:
        assert problems(ITEMS, {k: v for k, v in TESTS.items() if c not in v[4].split(', ')}), 'đột biến sống: bỏ %s' % c


def main():
    self_test()
    bad = problems(ITEMS, TESTS) + sources()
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
    print('\n'.join(bad) or 'check_plan: OK (%d mục, %d test, %d neo mã)' % (len(ITEMS), len(TESTS), len(ANCHORS)))
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
