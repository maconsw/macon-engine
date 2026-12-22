# Bảng của changes/WP-T3.md và changes/WP-T4.md: sinh từ dữ liệu dưới đây và từ model.py, rồi kiểm thứ tự bước.
# Chạy từ gốc repo: python3 -I -X utf8 changes/WP-T3-model/check_plan.py [--write | --static]
#   không cờ: mọi khối sinh trong hai tài liệu phải trùng từng dòng, mọi luật ở `problems` và `sources` phải đúng;
#   --write: ghi lại các khối sinh; --static: chỉ kiểm luật và nguồn, không chạy mô hình.
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import model  # noqa: E402

ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
SRC = 'crates/macon-engine/src/'
DOCS = ['changes/WP-T3.md', 'changes/WP-T4.md']
STEPS = ['t3a', 't3b', 't3c', 't3d', 't3e', 't3f', 't3g', 't3h', 't4a', 't4b', 't4c']
CTX, OFF = 'Context::', 'OffscreenRenderer::'
CREATE = 'create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error>'
UPDATE_ARGS = '(&mut self, texture: TextureHandle, origin: (u32, u32), image: &DecodedImage) -> Result<(), Error>'
STATUS = 'texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error>'

# Mục pub mới: tên -> (bước giao, chữ ký phải có trong ADR, tệp ADR, đường nội bộ trước bước giao)
A13, A15 = 'docs/adr/0013-texture-api.md', 'docs/adr/0015-gpu-resource-contract.md'
STORE, SERVICE = '`Textures` / `TextureStore`', '`Context::service()`'
ITEMS = {
    OFF + 'texture_status': ('t3d', STATUS, A13, '`TextureStore::status`'),
    OFF + 'flush_resources': ('t3d', 'flush_resources(&mut self) -> Result<Vec<(TextureHandle, TextureStatus)>, Error>',
                              A13, '`Gpu::settle_textures`'),
    OFF + 'create_texture_blocking': ('t3d', CREATE.replace('texture(', 'texture_blocking('), A13, STORE),
    OFF + 'update_texture_blocking': ('t3d', 'update_texture_blocking' + UPDATE_ARGS, A13, STORE),
    'PlatformEvent::TextureStatus': ('t3f', 'PlatformEvent::TextureStatus { texture: TextureHandle, status: '
                                            'TextureStatus }', A13, '`Gpu::next_texture_report`'),
    CTX + 'create_texture': ('t3g', CREATE, A13, SERVICE),
    CTX + 'update_texture': ('t3g', 'update_texture' + UPDATE_ARGS, A13, SERVICE),
    CTX + 'destroy_texture': ('t3g', 'destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error>', A13,
                              SERVICE),
    CTX + 'texture_info': ('t3g', 'texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error>', A13,
                           SERVICE),
    CTX + 'texture_status': ('t3g', STATUS, A13, SERVICE),
    CTX + 'max_texture_dimension': ('t3g', 'max_texture_dimension(&self) -> Option<u32>', A13, SERVICE),
    CTX + 'create_texture_blocking': ('t3g', CREATE.replace('texture(', 'texture_blocking('), A13, SERVICE),
    CTX + 'update_texture_blocking': ('t3g', 'update_texture_blocking' + UPDATE_ARGS, A13, SERVICE),
    'ResourceStats::textures': ('t4a', 'textures: u64', A15, '`TextureStore::len`'),
    'ResourceStats::texture_bytes': ('t4a', 'texture_bytes: u64', A15, '`ResourceLedger::snapshot`'),
    'ResourceStats::pending_release_bytes': ('t4a', 'pending_release_bytes: u64', A15,
                                             '`ResourceLedger::pending_release`'),
    'ResourceStats::gpu_layer_bytes': ('t4b', 'gpu_layer_bytes: u64', A15, '`TargetPool::bytes`'),
    'ResourceStats::transient_peak_bytes': ('t4b', 'transient_peak_bytes: u64', A15,
                                            '`FrameWork::transient_peak_bytes`'),
}
CTX_ITEMS = [k for k in ITEMS if k.startswith(CTX)]
OFF_ITEMS = [k for k in ITEMS if k.startswith(OFF)]
EVENT = 'PlatformEvent::TextureStatus'
STATS_A = ['ResourceStats::textures', 'ResourceStats::texture_bytes', 'ResourceStats::pending_release_bytes']

# Test mới: tên -> (bước, loại, mục pub dùng, đường nội bộ, tiêu chí)
CPU, GPU, BOTH, BENCH, DOC = 'CPU', 'GPU lavapipe', 'CPU + GPU lavapipe', 'đo (`#[ignore]`)', 'doctest `no_run`'
TESTS = {
    'context_event_overhead_timing': ('t3a', BENCH, [], '`ClipboardSim::dispatch`', 'P1'),
    'texture_call_overhead_timing': ('t3a', BENCH, [], '`OffscreenRenderer::create_texture` (đã có)', 'P2'),
    'reports_coalesce_to_one_per_texture': ('t3b', CPU, [], '`Textures::next_report`', 'V15, E1'),
    'reports_skip_destroyed_and_pending_textures': ('t3b', CPU, [], '`Textures::next_report`', 'V15, E2'),
    'settling_without_a_frame_keeps_damage': ('t3b', CPU, [], '`Textures::take_damage`', 'V16, D1'),
    'damage_stays_bounded_without_frames': ('t3b', CPU, [], '`Textures::damage_len`', 'D2'),
    'offscreen_render_queues_reports': ('t3b', GPU, [], '`Gpu::next_texture_report`', 'V15'),
    'damage_compaction_cost_timing': ('t3b', BENCH, [], '`Textures::damage_len`', 'P9'),
    'texture_report_cost_timing': ('t3b', BENCH, [], '`Textures::next_report`', 'P5'),
    'release_needs_a_submit_after_the_destroy': ('t3c', CPU, [], '`TextureStore::note_submit`', 'B1'),
    'completed_bytes_stay_pending_until_drained': ('t3c', CPU, [], '`TextureStore::drain_progress`', 'B1'),
    'late_progress_of_a_lost_device_is_ignored': ('t3c', CPU, [], '`TextureStore::drain_progress`', 'B1'),
    'window_gpu_returns_texture_bytes_without_waiting': ('t3c', GPU, [], '`window_gpu`, `Gpu::submit_frame`', 'B2'),
    'create_polls_before_it_waits': ('t3c', GPU, [], '`TextureStore::idle_count`', 'B2'),
    'texture_progress_poll_timing': ('t3c', BENCH, [], '`TextureStore::drain_progress`', 'P6'),
    'offscreen_texture_status_follows_the_contract': ('t3d', GPU, [OFF + 'texture_status'], '', 'V15'),
    'offscreen_flush_reports_each_transition_once': (
        't3d', GPU, [OFF + 'flush_resources', OFF + 'texture_status'], '', 'V15, E1'),
    'offscreen_blocking_matches_async_plus_flush': (
        't3d', GPU, OFF_ITEMS, '', 'V15'),
    'offscreen_blocking_create_failure_frees_the_slot': ('t3d', GPU, [OFF + 'create_texture_blocking'], '', 'V15'),
    'offscreen_blocking_errors_leave_the_listed_state': (
        't3d', GPU, [OFF + 'create_texture_blocking', OFF + 'update_texture_blocking', OFF + 'texture_status'], '',
        'V15'),
    'offscreen_device_loss_keeps_recorded_failures': ('t3d', GPU, [OFF + 'flush_resources'], '', 'L1'),
    'offscreen_flush_after_device_loss': ('t3d', GPU, [OFF + 'flush_resources'], '', 'V15, L1'),
    'context_without_renderer_refuses_every_texture_call': ('t3e', CPU, [], SERVICE, 'V9'),
    'context_keeps_its_auto_traits': ('t3e', 'biên dịch', [], '`Context`', 'A1'),
    'texture_call_matrix_matches_the_contract': ('t3e', GPU, [], SERVICE, 'V15, V16'),
    'headless_first_resource_call_creates_the_renderer': ('t3e', GPU, [], SERVICE, 'V8, H1'),
    'headless_queries_do_not_create_the_renderer': ('t3e', CPU, [], SERVICE, 'V8, H1'),
    'headless_create_reports_a_missing_adapter': ('t3e', CPU, [], SERVICE + ', hàm dựng tiêm lỗi', 'V8, H1'),
    'headless_lazy_renderer_joins_the_runner_ledger': ('t3e', GPU, [], SERVICE, 'H2'),
    'budget_raise_takes_effect_in_the_next_event': ('t3e', GPU, [], SERVICE, 'V7a'),
    'budget_cut_takes_effect_in_the_next_event': ('t3e', GPU, [], SERVICE, 'V7b'),
    'budget_call_order_inside_an_event_is_irrelevant': ('t3e', GPU, [], SERVICE, 'V7c'),
    'budget_order_holds_before_the_lazy_renderer': ('t3e', GPU, [], SERVICE, 'V7d'),
    'headless_sends_one_event_per_transition': ('t3f', GPU, [EVENT], SERVICE, 'V15, E1'),
    'headless_app_that_never_draws_gets_its_event': ('t3f', GPU, [EVENT], SERVICE, 'V8, E3'),
    'destroy_while_pending_sends_no_event': ('t3f', GPU, [EVENT], SERVICE, 'V15, E2'),
    'handler_that_updates_does_not_starve_the_loop': ('t3f', GPU, [EVENT], SERVICE, 'E4'),
    'texture_event_order_with_timers_and_frames': ('t3f', GPU, [EVENT], SERVICE, 'E3'),
    'ready_event_requests_no_frame': ('t3f', GPU, [EVENT], SERVICE, 'V16, E5'),
    'device_loss_reports_pending_textures_once': ('t3f', GPU, [EVENT], SERVICE, 'V15, L1'),
    'window_simulation_matches_headless_texture_events': ('t3f', CPU, [EVENT], '`Textures::next_report`', 'V15, E3'),
    'script_rejects_texture_status_events': ('t3f', CPU, [EVENT], '', 'E3'),
    'public_texture_round_trip': ('t3g', GPU, [k for k in CTX_ITEMS] + [EVENT], '', 'V15'),
    'public_texture_errors_match_the_contract': ('t3g', GPU, CTX_ITEMS, '', 'V9, V15'),
    'public_budget_order_in_one_event': ('t3g', GPU, [CTX + 'create_texture', CTX + 'destroy_texture'], '',
                                         'V7a, V7b, V7c, V7d'),
    'public_create_in_the_first_event_before_any_frame': ('t3g', GPU, [CTX + 'create_texture'], '', 'V8'),
    'examples/texture_window.rs': ('t3g', 'cửa sổ thật, người xem', CTX_ITEMS + [EVENT], '', 'V10'),
    'texture_fields_follow_the_life_cycle': ('t4a', GPU, STATS_A, '', 'QĐ-11, S3'),
    'texture_fields_never_overlap': ('t4a', GPU, STATS_A, '', 'QĐ-11, S1, S2'),
    'stats_snapshot_is_taken_before_the_event': ('t4a', GPU, STATS_A, '', 'S5'),
    'resource_stats_cost_timing': ('t4a', BENCH, STATS_A, '', 'P8, S5'),
    'gpu_layer_bytes_sums_what_the_pool_keeps': ('t4b', GPU, ['ResourceStats::gpu_layer_bytes'], '', '4.2, S4'),
    'transient_peak_equals_the_last_frame_stats': ('t4b', GPU, ['ResourceStats::transient_peak_bytes'], '', '4.2'),
}
for _k in OFF_ITEMS:
    TESTS['doctest ' + _k] = ('t3d', DOC, [_k], '', 'tài liệu')
TESTS['doctest ' + EVENT] = ('t3f', DOC, [EVENT], '', 'tài liệu')
for _k in CTX_ITEMS:
    TESTS['doctest ' + _k] = ('t3g', DOC, [_k], '', 'tài liệu')

# Test đã có: tên -> (bước, tệp, cách dùng, tiêu chí). `AGAIN`: chạy lại nguyên trạng; ngược lại nêu bước phải mở rộng.
AGAIN, TT = 'đã có, chạy lại', 'src/offscreen/texture_tests.rs'
EXISTING = {
    'virtual_ten_seconds_runs_to_the_end': ('t3e', 'src/headless.rs', AGAIN, 'V8 (app không vẽ, không tạo tài nguyên)'),
    'offscreen_texture_create_destroy_without_render_keeps_metadata_bounded': ('t3b', TT, AGAIN, 'D2'),
    'offscreen_texture_reclaim_waits_only_when_it_can_help': ('t3c', TT, AGAIN, 'B2'),
    'offscreen_texture_create_destroy_cycles_return_every_byte': ('t3c', TT, AGAIN, 'B1'),
    'queue_submit_lives_only_in_submit_frame_and_wait_idle': ('t3c', 'src/gpu/context.rs', AGAIN, 'S-1 của WP-RT1'),
    'offscreen_texture_device_loss_contract': ('t3d', TT, AGAIN, 'V6'),
    'headless_context_reports_real_resource_stats_after_the_first_frame': (
        't3e', 'src/headless.rs', AGAIN, 'ảnh chụp đầu sự kiện'),
    'fixed_scene_stats_are_pinned': ('t4a', 'tests/resource_snapshot.rs', 'đã có, mở rộng ở t4a và t4b',
                                     'trường cũ giữ giá trị'),
}
REQUIRED = ['V7a', 'V7b', 'V7c', 'V7d', 'V8', 'V9', 'V10', 'V15', 'V16', 'QĐ-11', '4.2', 'P1', 'P2', 'P5', 'P6', 'P8', 'P9',
            'A1', 'B1', 'B2', 'D1', 'D2', 'E1', 'E2', 'E3', 'E4', 'E5', 'H1', 'H2', 'L1', 'S1', 'S2', 'S3', 'S4', 'S5']

MATRIX_TEST = 'texture_call_matrix_matches_the_contract'
CELL_TEST = {('N', None): 'context_without_renderer_refuses_every_texture_call',
             ('H0', None): 'headless_queries_do_not_create_the_renderer',
             ('H0', 'create'): 'headless_first_resource_call_creates_the_renderer',
             ('H0', 'create_blocking'): 'headless_first_resource_call_creates_the_renderer',
             ('LP', 'turn'): 'device_loss_reports_pending_textures_once',
             ('F', 'turn'): 'headless_sends_one_event_per_transition',
             ('P', 'turn'): 'headless_sends_one_event_per_transition',
             ('PU', 'turn'): 'headless_sends_one_event_per_transition',
             ('R', 'turn'): 'headless_sends_one_event_per_transition',
             ('D', 'turn'): 'destroy_while_pending_sends_no_event'}

# Neo mã ở 1cc7927: (tệp, dòng, chuỗi phải có trên dòng đó)
ANCHORS = [
    ('runtime/context.rs', 24, 'pub struct Context<'), ('runtime/context.rs', 40, 'fn new('),
    ('runtime/context.rs', 118, 'fn set_budget('), ('runtime/loop_state.rs', 182, 'struct Commands'),
    ('platform/mod.rs', 50, 'fn deliver_to_app('), ('platform/mod.rs', 272, 'fn dispatch_event('),
    ('platform/mod.rs', 292, 'Context::new('), ('platform/mod.rs', 471, 'fn about_to_wait('),
    ('headless.rs', 390, 'fn engine_owned_name('), ('headless.rs', 1155, 'fn deliver('),
    ('headless.rs', 1184, 'Context::new('), ('headless.rs', 1293, 'fn draw_frame('),
    ('headless.rs', 1408, 'fn step('), ('headless.rs', 1471, 'fn run('),
    ('gpu/surface.rs', 188, 'fn render('), ('gpu/surface.rs', 408, 'fn window_gpu('),
    ('gpu/context.rs', 392, 'fn submit_frame('), ('gpu/context.rs', 734, 'fn texture_budget('),
    ('gpu/context.rs', 748, 'fn with_texture_budget<'), ('gpu/context.rs', 789, 'fn reclaim_textures('),
    ('gpu/context.rs', 799, 'fn publish_textures('), ('gpu/context.rs', 1059, 'fn stats('),
    ('gpu/textures.rs', 103, 'MAX_PENDING_UPLOAD_BYTES'), ('gpu/textures.rs', 192, 'fn create('),
    ('gpu/textures.rs', 239, 'fn reclaim('), ('gpu/textures.rs', 344, 'fn destroy('),
    ('gpu/textures.rs', 368, 'fn info('), ('gpu/textures.rs', 377, 'fn publish('),
    ('gpu/textures.rs', 398, 'fn gpu_idle('), ('gpu/textures.rs', 405, 'fn note_idle('),
    ('gpu/textures.rs', 608, 'fn wait_idle('), ('offscreen.rs', 457, 'publish_textures()'),
    ('offscreen.rs', 524, 'gpu_idle()'), ('offscreen.rs', 761, 'reclaim_textures()'),
    ('graphics/texture.rs', 121, 'pub(crate) struct PixelRegion'), ('graphics/texture.rs', 132, 'MAX_OUTSTANDING_OPS'),
    ('graphics/texture.rs', 183, 'fn push('), ('graphics/texture.rs', 707, 'fn record('),
    ('graphics/texture.rs', 750, 'fn take_damage('), ('graphics/texture.rs', 987, 'fn resolve('),
    ('gpu/targets.rs', 472, 'fn bytes('), ('gpu/targets/book.rs', 763, 'fn held('),
    ('resource/mod.rs', 143, 'effects_skipped'), ('resource/mod.rs', 149, 'effects_degraded'),
    ('resource/mod.rs', 174, 'pub struct ResourceStats'), ('resource/ledger.rs', 1146, 'fn note_completed('),
    ('resource/ledger.rs', 1158, 'fn maintain('), ('profile.rs', 351, 'transient_peak_bytes'),
]


def first_use(item, tests):
    return min((STEPS.index(t[0]) for t in tests.values() if item in t[2]), default=None)


def problems(items, tests):
    """Luật thứ tự: mọi mục pub được dùng, không dùng trước bước giao, đủ doctest, đủ tiêu chí, có đường nội bộ."""
    out = []
    for name, (step, *_rest) in items.items():
        use = first_use(name, tests)
        if use is None:
            out.append('%s: không test nào dùng' % name)
        elif use < STEPS.index(step):
            out.append('%s: dùng ở %s trước khi giao ở %s' % (name, STEPS[use], step))
        if '::' in name and not name.startswith('ResourceStats') and 'doctest ' + name not in tests:
            out.append('%s: thiếu doctest' % name)
    for name, (step, kind, used, via, _covers) in tests.items():
        if not used and not via:
            out.append('%s: không nêu mục pub hay đường nội bộ' % name)
        for item in used:
            if item not in items:
                out.append('%s: mục lạ %s' % (name, item))
    covered = {c for t in tests.values() for c in re.split(r', ', t[4])}
    out += ['tiêu chí %s chưa có test' % r for r in REQUIRED if r not in covered]
    out += ['bước %s không có test' % s for s in STEPS if s not in {t[0] for t in tests.values()} | {'t3h', 't4c'}]
    return out


def read(path):
    with open(os.path.join(ROOT, path), encoding='utf-8') as f:
        return f.read()


def flat(text):
    text = re.sub(r'\s+', ' ', re.sub(r'//[^\n]*', ' ', text) + ' ' + text)
    return text


# Phần của ADR được phép chứa chữ ký của mỗi kiểu: (tệp, dòng mở đầu, dòng kết thúc).
SECTIONS = {
    'Context': (A13, "// runtime/context.rs — impl Context<'_>", '// offscreen.rs — impl OffscreenRenderer'),
    'OffscreenRenderer': (A13, '// offscreen.rs — impl OffscreenRenderer', '// platform: sự kiện'),
    'PlatformEvent': (A13, '// platform: sự kiện', '// display_list.rs'),
    'ResourceStats': (A15, '// ResourceStats {', '// Diagnostics {'),
}


def signature_problem(name, sig, adr, text):
    """Chữ ký phải nằm trong đúng mục của kiểu mang nó."""
    path, start, end = SECTIONS[name.split('::')[0]]
    if adr != path or text.count(start) != 1 or end not in text.split(start)[1]:
        return ['%s: không thấy đúng một mục %r trong %s' % (name, start, adr)]
    section = flat(text.split(start)[1].split(end)[0])
    return [] if re.search(r'(?<!\w)' + re.escape(sig), section) else ['%s: chữ ký không có trong mục của nó ở %s' % (name, adr)]


def anchor_problem(path, line, needle, text):
    lines = text.split('\n')
    if not 0 < line <= len(lines):
        return ['neo %s:%d ngoài tệp (%d dòng)' % (path, line, len(lines))]
    got = lines[line - 1]
    return [] if needle in got else ['neo %s:%d không chứa %r: %r' % (path, line, needle, got.strip())]


def existing_problem(name, path, text):
    """Hàm phải mang `#[test]` (giữa hai dòng chỉ có thuộc tính khác hoặc chú thích)."""
    found = re.search(r'#\[test\](?:\s*(?:#\[[^\]]*\]|//[^\n]*))*\s*fn %s\(' % name, text)
    return [] if found else ['test cũ %s không phải `#[test]` trong %s' % (name, path)]


def sources():
    """Chữ ký ở đúng mục ADR, neo mã đúng dòng, test cũ là `#[test]` ở đúng tệp, tên test mới chưa bị dùng.
    Không kiểm được: test có thật sự phủ tiêu chí của nó hay không, và nội dung mã quanh neo."""
    out = []
    for name, (_s, sig, adr, _via) in ITEMS.items():
        out += signature_problem(name, sig, adr, read(adr))
    for path, line, needle in ANCHORS:
        out += anchor_problem(path, line, needle, read(SRC + path))
    for name, (_s, path, _how, _c) in EXISTING.items():
        out += existing_problem(name, path, read('crates/macon-engine/' + path))
    code = ''
    for top in ('src', 'tests', 'examples'):
        for base, _d, files in os.walk(os.path.join(ROOT, 'crates/macon-engine', top)):
            for f in files:
                if f.endswith('.rs'):
                    code += read(os.path.relpath(os.path.join(base, f), ROOT))
    fns = set(re.findall(r'\bfn (\w+)', code))
    out += ['tên test mới %s đã có trong mã' % n for n in TESTS if n in fns]
    known = set(TESTS) | fns | set(model.MUTANTS)
    for doc in DOCS:
        for word in set(re.findall(r'`([a-z0-9]+(?:_[a-z0-9]+){3,})`', read(doc))):
            if word not in known and word not in code:
                out.append('%s nhắc `%s`: không có trong bảng test hay mã' % (doc, word))
    return out


def code_of(name):
    return 'T%02d' % (list(TESTS).index(name) + 1)


def table(head, rows):
    return ['| ' + ' | '.join(head) + ' |', '|' + '---|' * len(head)] + ['| ' + ' | '.join(r) + ' |' for r in rows]


def items_table(wp):
    return table(['Mục `pub` mới', 'Nguồn', 'Bước giao', 'Bước dùng đầu tiên', 'Trước bước giao, test dùng'],
                 [['`%s`' % n, 'ADR 0013 4.1' if adr == A13 else 'ADR 0015 4.2', s, STEPS[first_use(n, TESTS)], via]
                  for n, (s, _sig, adr, via) in ITEMS.items() if s.startswith(wp)])


def tests_table(wp):
    rows = [[code_of(n), '`%s`' % n if not n.startswith('doctest') else 'doctest `%s`' % n[8:], s, kind,
             ', '.join('`%s`' % u for u in used) if len(used) < 4 else '%d mục' % len(used), via or '—', covers]
            for n, (s, kind, used, via, covers) in TESTS.items() if s.startswith(wp)]
    rows += [['cũ', '`%s`' % n, s, how, '—', '—', covers] for n, (s, _path, how, covers) in EXISTING.items()
             if s.startswith(wp)]
    return table(['Mã', 'Test', 'Bước', 'Loại', 'Mục `pub` dùng', 'Đường nội bộ', 'Tiêu chí'], rows)


def matrix_table():
    cells = model.matrix()
    rows = []
    for s in model.STATES:
        row = ['**%s**' % s]
        for op in model.OPS:
            test = CELL_TEST.get((s, op)) or CELL_TEST.get((s, None)) or MATRIX_TEST
            if op == 'turn' and test == MATRIX_TEST:
                test = 'headless_sends_one_event_per_transition'
            row.append('%s (%s)' % (cells[op, s], code_of(test)))
        rows.append(row)
    return table(['Trạng thái'] + ['`%s`' % o if o != 'turn' else 'lượt phát' for o in model.OPS], rows)


def post_table():
    head = ['Lời gọi trả `Err`', 'Lỗi', 'Texture sau đó', 'Revision', 'Damage', 'Byte sống', 'Byte chờ', 'Sự kiện ở lượt phát']
    rows = []
    for label, (err, status, rev, dmg, live, waiting, events) in model.post_cases():
        rows.append([label, '`%s`' % err, status if ' ' in status else '`%s`' % status,
                     '—' if rev is None else '+%d' % rev if rev else 'không đổi', 'thêm mục' if dmg else 'không đổi',
                     '+%d' % live if live else 'không đổi', '+cỡ texture' if waiting else 'không đổi',
                     ', '.join('`%s`' % e for e in events) or 'không'])
    return table(head, rows)


def mutants_table():
    lines()
    return table(['Đột biến', 'Phản ví dụ đã rút gọn', 'Sai lệch'],
                 [['`%s`' % n, '`%s`' % seq, why] for n, (seq, why) in model.KILLS.items()])


LINES = []


def lines():
    """`model.check()` chạy một lần cho cả hai khối dùng nó."""
    if not LINES:
        LINES.extend(model.check())
    return LINES


BLOCKS = {
    'post': post_table, 'mutants': mutants_table,
    'items-t3': lambda: items_table('t3'), 'items-t4': lambda: items_table('t4'), 'tests-t3': lambda: tests_table('t3'),
    'tests-t4': lambda: tests_table('t4'), 'matrix': matrix_table,
    'model': lambda: ['```text'] + lines() + ['```'],
    'counts': lambda: ['Số mục `pub` mới: WP-T3 %d, WP-T4 %d. Test mới: WP-T3 %d (gồm %d doctest), WP-T4 %d.' % (
        sum(v[0] < 't4' for v in ITEMS.values()), sum(v[0] > 't4' for v in ITEMS.values()),
        sum(v[0] < 't4' for v in TESTS.values()), sum(n.startswith('doctest') for n in TESTS),
        sum(v[0] > 't4' for v in TESTS.values()))],
}
MARK = re.compile(r'(<!-- gen:([\w-]+) -->\n)(.*?)(<!-- /gen -->)', re.S)


def self_test():
    """Mỗi luật phải đỏ với đúng lỗi của nó khi chỉ luật đó bị phạm."""
    def expect(got, want, what):
        assert got == want, 'đột biến %s: có %r, cần %r' % (what, got, want)

    def with_test(name, **change):
        fields = dict(zip(('step', 'kind', 'used', 'via', 'covers'), TESTS[name]), **change)
        return {**TESTS, name: tuple(fields.values())}
    for name, v in ITEMS.items():
        use = first_use(name, TESTS)
        expect(problems({**ITEMS, name: (STEPS[use + 1],) + v[1:]}, TESTS),
               ['%s: dùng ở %s trước khi giao ở %s' % (name, STEPS[use], STEPS[use + 1])], 'giao muộn ' + name)
        unused = {k: t[:2] + ([u for u in t[2] if u != name], t[3] or 'x') + t[4:] for k, t in TESTS.items()}
        expect(problems(ITEMS, unused), ['%s: không test nào dùng' % name], 'không dùng ' + name)
        if 'doctest ' + name in TESTS:
            expect(problems(ITEMS, {k: t for k, t in TESTS.items() if k != 'doctest ' + name}),
                   ['%s: thiếu doctest' % name], 'bỏ doctest ' + name)
    for goal in REQUIRED:
        rest = {k: t[:4] + (', '.join(c for c in t[4].split(', ') if c != goal),) for k, t in TESTS.items()}
        expect(problems(ITEMS, rest), ['tiêu chí %s chưa có test' % goal], 'bỏ tiêu chí ' + goal)
    window = 'examples/texture_window.rs'
    expect(problems(ITEMS, {k: t for k, t in TESTS.items() if k != window}), ['tiêu chí V10 chưa có test'], 'bỏ ' + window)
    bare = 'context_without_renderer_refuses_every_texture_call'
    expect(problems(ITEMS, with_test(bare, via='')), ['%s: không nêu mục pub hay đường nội bộ' % bare], 'bỏ đường nội bộ')
    expect(problems(ITEMS, with_test(bare, used=['X::y'])), ['%s: mục lạ X::y' % bare], 'mục lạ')
    moved = {k: (('t3c',) + t[1:] if t[0] == 't3b' else t) for k, t in TESTS.items()}
    expect(problems(ITEMS, moved), ['bước t3b không có test'], 'bước trống')
    # Chữ ký chỉ còn ở mục của kiểu kia thì mục này phải đỏ, mục kia vẫn xanh.
    adr = read(A13)
    cut = adr.replace('pub fn ' + STATUS, 'pub fn gone()', 1)
    expect(signature_problem(CTX + 'texture_status', STATUS, A13, cut),
           ['%stexture_status: chữ ký không có trong mục của nó ở %s' % (CTX, A13)], 'chữ ký sai mục')
    expect(signature_problem(OFF + 'texture_status', STATUS, A13, cut), [], 'chữ ký mục kia')
    expect(anchor_problem('a.rs', 9, 'x', 'x\n'), ['neo a.rs:9 ngoài tệp (2 dòng)'], 'neo ngoài tệp')
    expect(anchor_problem('a.rs', 1, 'y', 'x\n'), ["neo a.rs:1 không chứa 'y': 'x'"], 'neo lệch')
    expect(existing_problem('t', 'a.rs', '#[test]\n// c\n#[ignore]\nfn t() {}'), [], 'test thật')
    expect(existing_problem('t', 'a.rs', '#[test]\nfn u() {}\nfn t() {}'),
           ['test cũ t không phải `#[test]` trong a.rs'], 'hàm không phải test')


def main():
    write, bad, built = '--write' in sys.argv, problems(ITEMS, TESTS), {}
    self_test()
    if '--static' in sys.argv:
        bad += sources()
        print('\n'.join(bad) or 'check_plan --static: OK')
        sys.exit(1 if bad else 0)
    for doc in DOCS:
        text = read(doc)

        def fill(m):
            body = built.setdefault(m.group(2), None) or '\n'.join(BLOCKS[m.group(2)]()) + '\n'
            built[m.group(2)] = body
            return m.group(1) + body + m.group(4)
        new = MARK.sub(fill, text)
        if write:
            with open(os.path.join(ROOT, doc), 'w', encoding='utf-8', newline='\n') as f:
                f.write(new)
        elif new != text:
            bad.append('%s: khối sinh lệch dữ liệu (chạy --write)' % doc)
    bad += sources() + ['khối %s không nằm trong tài liệu nào' % b for b in BLOCKS if b not in built]
    print('\n'.join(bad) or 'check_plan: OK (%d mục, %d test, %d neo mã)' % (len(ITEMS), len(TESTS), len(ANCHORS)))
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
