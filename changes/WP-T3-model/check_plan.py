# Bảng của changes/WP-T3.md và changes/WP-T4.md: sinh từ contract.py (hậu điều kiện, vòng đời), từ dữ liệu dưới đây (mục pub,
# test, bước, phép đo) và từ model.py (kết quả chạy); rồi kiểm mọi test chỉ cần thứ đã giao ở bước của nó hoặc trước đó.
# Chạy từ gốc repo: python3 -I -X utf8 changes/WP-T3-model/check_plan.py [--write | --static]
#   không cờ: mọi khối sinh trong hai tài liệu phải trùng từng dòng, mọi luật ở `problems` và `sources` phải đúng;
#   --write: ghi lại các khối sinh, chỉ khi mọi phép kiểm trên nội dung mới đều xanh; --static: chỉ kiểm luật và nguồn, không chạy mô hình.
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..', '..'))
sys.path[:0] = [HERE, os.path.join(ROOT, 'tools')]
import contract  # noqa: E402
import model  # noqa: E402
import rust_scan  # noqa: E402

SRC = 'crates/macon-engine/src/'
DOCS = ['changes/WP-T3.md', 'changes/WP-T4.md']
# Việc ngoài hai WP này. `main`: đã có trước chúng.
OUTSIDE = {'main': '`main`', 'adr': 'PR sửa ADR 0013 và 0014 (#225)', 'lost': 'PR thêm `Error::DeviceLost`'}
# Bước -> các bước phải merge trước.
DEPS = {'main': [], 'adr': ['main'], 'lost': ['adr'], 't3a': ['main'], 't3b': ['t3a'], 't3c': ['t3b'],
        't3d': ['t3c', 'adr', 'lost'], 't3e': ['t3d', 'adr', 'lost'], 't3f': ['t3e'],
        't3g': ['t3f'], 't3h': ['t3g'], 't4a': ['t3d'], 't4b': ['main'], 't4c': ['t3g', 't4a']}
LATER = ['t4b']  # hoãn sau Beta: không bước nào khác được chờ, không tiêu chí Beta nào được dựa vào
# Bước viết SDK, ví dụ, ghi chú phát hành cho mục pub của mỗi WP: phải sau mọi bước giao mục đó, trừ bước ở LATER.
DOC_STEPS = {'t3': ['t3g', 't3h'], 't4': ['t4c']}
STEPS = [s for s in DEPS if s not in OUTSIDE]
CTX, OFF = 'Context::', 'OffscreenRenderer::'
CREATE = 'create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error>'
UPDATE_ARGS = '(&mut self, texture: TextureHandle, origin: (u32, u32), image: &DecodedImage) -> Result<(), Error>'
STATUS = 'texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error>'

# Mục pub mới: tên -> (bước giao, chữ ký phải có trong ADR, tệp ADR, đường nội bộ trước bước giao)
A13, A15 = 'docs/adr/0013-texture-api.md', 'docs/adr/0015-gpu-resource-contract.md'
SERVICE, SETTLE = 'Context::service', 'Gpu::settle_textures'
ITEMS = {
    OFF + 'texture_status': ('t3d', STATUS, A13, 'TextureStore::status'),
    OFF + 'flush_resources': ('t3d', 'flush_resources(&mut self) -> Result<Vec<(TextureHandle, TextureStatus)>, Error>',
                              A13, 'Gpu::settle_textures'),
    OFF + 'create_texture_blocking': ('t3d', CREATE.replace('texture(', 'texture_blocking('), A13, SETTLE),
    OFF + 'update_texture_blocking': ('t3d', 'update_texture_blocking' + UPDATE_ARGS, A13, SETTLE),
    'PlatformEvent::TextureStatus': ('t3f', 'PlatformEvent::TextureStatus { texture: TextureHandle, status: '
                                            'TextureStatus }', A13, 'Gpu::next_texture_report'),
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
    'ResourceStats::textures': ('t4a', 'textures: u64', A15, 'TextureStore::len'),
    'ResourceStats::texture_bytes': ('t4a', 'texture_bytes: u64', A15, 'ResourceLedger::snapshot'),
    'ResourceStats::pending_release_bytes': ('t4a', 'pending_release_bytes: u64', A15,
                                             'ResourceLedger::pending_release'),
    'ResourceStats::gpu_layer_bytes': ('t4b', 'gpu_layer_bytes: u64', A15, 'TargetPool::bytes'),
    'ResourceStats::transient_peak_bytes': ('t4b', 'transient_peak_bytes: u64', A15,
                                            'FrameWork::transient_peak_bytes'),
}
CTX_ITEMS = [k for k in ITEMS if k.startswith(CTX)]
OFF_ITEMS = [k for k in ITEMS if k.startswith(OFF)]
EVENT = 'PlatformEvent::TextureStatus'
STATS_A = ['ResourceStats::textures', 'ResourceStats::texture_bytes', 'ResourceStats::pending_release_bytes']

# Test mới: tên -> (bước, loại, mục pub MỚI dùng, đường nội bộ cách nhau bằng ', ', tiêu chí)
CPU, GPU, BENCH, DOC = 'CPU', 'GPU lavapipe', 'đo (`#[ignore]`)', 'doctest `no_run`'
TESTS = {
    'context_event_overhead_timing': ('t3a', BENCH, [], 'ClipboardSim::dispatch', 'P1'),
    'texture_call_overhead_timing': ('t3a', BENCH, [], OFF + 'create_texture', 'P2'),
    'reports_coalesce_to_one_per_texture': ('t3b', CPU, [], 'Textures::next_report', 'V15, E1'),
    'reports_skip_destroyed_and_pending_textures': ('t3b', CPU, [], 'Textures::next_report', 'V15, E2'),
    'settling_without_a_frame_keeps_damage': ('t3b', CPU, [], 'Textures::take_damage', 'V16, D1'),
    'damage_stays_bounded_without_frames': ('t3b', CPU, [], 'Textures::damage_len', 'D2'),
    'window_attempt_settles_then_takes_damage': (
        't3b', GPU, [], 'window_gpu, Gpu::open_texture_attempt, Gpu::next_texture_report', 'V16, D1, D3'),
    'offscreen_render_queues_reports': ('t3b', GPU, [], 'Gpu::next_texture_report', 'V15, D3'),
    'damage_compaction_cost_timing': ('t3b', BENCH, [], 'Textures::damage_len', 'P9'),
    'texture_report_cost_timing': ('t3b', BENCH, [], 'Textures::next_report', 'P5'),
    'release_needs_a_submit_after_the_destroy': ('t3c', CPU, [], 'TextureStore::note_submit', 'B1'),
    'completed_bytes_stay_pending_until_drained': ('t3c', CPU, [], 'TextureStore::drain_progress', 'B1'),
    'late_progress_of_a_lost_device_is_ignored': ('t3c', CPU, [], 'TextureStore::drain_progress', 'B1'),
    'window_gpu_returns_texture_bytes_without_waiting': (
        't3c', GPU, [], 'window_gpu, Gpu::open_texture_attempt, Gpu::submit_frame', 'B2'),
    'create_polls_before_it_waits': ('t3c', GPU, [], 'TextureStore::idle_count', 'B2'),
    'texture_progress_poll_timing': ('t3c', BENCH, [], 'TextureStore::poll_progress', 'P6'),
    'dropped_attempt_keeps_texture_bytes_waiting': (
        't3c', GPU, [], 'window_gpu, Gpu::open_texture_attempt, Gpu::discard_frame, TextureStore::drain_progress, TextureStore::upload_pending',
        'B1, U1'),
    'older_submit_does_not_return_newer_uploads': (
        't3c', GPU, [], 'window_gpu, TextureStore::drain_progress, TextureStore::upload_pending', 'U1'),
    'window_uploads_without_a_destroy_never_wait': (
        't3c', GPU, [], 'window_gpu, Gpu::submit_frame, TextureStore::idle_count, TextureStore::upload_pending', 'U2'),
    'offscreen_texture_status_follows_the_contract': ('t3d', GPU, [OFF + 'texture_status'], '', 'V15'),
    'offscreen_flush_reports_each_transition_once': (
        't3d', GPU, [OFF + 'flush_resources', OFF + 'texture_status'], '', 'V15, E1'),
    'offscreen_blocking_matches_async_plus_flush': (
        't3d', GPU, OFF_ITEMS, '', 'V15'),
    'offscreen_blocking_create_failure_frees_the_slot': ('t3d', GPU, [OFF + 'create_texture_blocking'], '', 'V15'),
    'offscreen_blocking_errors_leave_the_listed_state': (
        't3d', GPU, [OFF + 'create_texture_blocking', OFF + 'update_texture_blocking', OFF + 'texture_status'], '',
        'V15, R1, R2'),
    'device_loss_is_noted_only_by_the_listed_calls': (
        't3d', GPU, [OFF + 'create_texture_blocking', OFF + 'update_texture_blocking', OFF + 'texture_status'],
        'window_gpu, Gpu::open_texture_attempt, TextureStore::simulate_device_lost, TextureStore::drain_progress', 'L1, L3, B1'),
    'offscreen_device_loss_keeps_recorded_failures': ('t3d', GPU, [OFF + 'flush_resources'], '', 'L1, L2'),
    'offscreen_flush_after_device_loss': ('t3d', GPU, [OFF + 'flush_resources'], '', 'V15, L1'),
    'context_without_renderer_refuses_every_texture_call': ('t3e', CPU, [], SERVICE, 'V9'),
    'context_keeps_its_auto_traits': ('t3e', 'biên dịch', [], 'Context', 'A1'),
    'texture_call_matrix_matches_the_contract': ('t3e', GPU, [], SERVICE, 'V15, V16, R1, D2'),
    'headless_first_resource_call_creates_the_renderer': ('t3e', GPU, [], SERVICE, 'V8, H1'),
    'headless_queries_do_not_create_the_renderer': ('t3e', CPU, [], SERVICE, 'V8, H1'),
    'headless_create_reports_a_missing_adapter': ('t3e', CPU, [], SERVICE, 'V8, H1'),
    'headless_lazy_renderer_joins_the_runner_ledger': ('t3e', GPU, [], SERVICE, 'H2'),
    'budget_raise_takes_effect_in_the_next_event': ('t3e', GPU, [], SERVICE, 'V7a'),
    'budget_cut_takes_effect_in_the_next_event': ('t3e', GPU, [], SERVICE, 'V7b'),
    'budget_call_order_inside_an_event_is_irrelevant': ('t3e', GPU, [], SERVICE, 'V7c'),
    'budget_order_holds_before_the_lazy_renderer': ('t3e', GPU, [], SERVICE, 'V7d'),
    'texture_service_overhead_timing': ('t3e', BENCH, [], SERVICE, 'P2'),
    'headless_sends_one_event_per_transition': ('t3f', GPU, [EVENT], SERVICE, 'V15, E1'),
    'headless_app_that_never_draws_gets_its_event': ('t3f', GPU, [EVENT], SERVICE, 'V8, E3'),
    'destroy_while_pending_sends_no_event': ('t3f', GPU, [EVENT], SERVICE, 'V15, E2'),
    'handler_that_updates_does_not_starve_the_loop': ('t3f', GPU, [EVENT], SERVICE, 'E4'),
    'handler_that_settles_another_texture_sends_its_new_status': ('t3f', GPU, [EVENT], SERVICE, 'E1, E4'),
    'turn_without_a_renderer_sends_nothing': ('t3f', CPU, [EVENT], SERVICE, 'H1, E2'),
    'turn_returns_finished_texture_bytes': ('t3f', GPU, [], 'window_gpu, TextureStore::drain_progress', 'B1, B2'),
    'texture_event_order_with_timers_and_frames': ('t3f', GPU, [EVENT], SERVICE, 'E3'),
    'ready_event_requests_no_frame': ('t3f', GPU, [EVENT], SERVICE, 'V16, E5'),
    'device_loss_reports_pending_textures_once': ('t3f', GPU, [EVENT], SERVICE, 'V15, L1'),
    'window_simulation_matches_headless_texture_events': ('t3f', CPU, [EVENT], 'Textures::next_report', 'V15, E3'),
    'script_rejects_texture_status_events': ('t3f', CPU, [EVENT], '', 'E3'),
    'public_texture_round_trip': ('t3g', GPU, [k for k in CTX_ITEMS] + [EVENT], '', 'V15'),
    'public_texture_errors_match_the_contract': ('t3g', GPU, CTX_ITEMS, '', 'V9, V15'),
    'public_budget_order_in_one_event': ('t3g', GPU, [CTX + 'create_texture', CTX + 'destroy_texture'], '',
                                         'V7a, V7b, V7c, V7d'),
    'public_create_in_the_first_event_before_any_frame': ('t3g', GPU, [CTX + 'create_texture'], '', 'V8'),
    'public_texture_call_overhead_timing': (
        't3g', BENCH, [CTX + 'create_texture', CTX + 'destroy_texture'], '', 'P2'),
    'public_texture_upload_timing': ('t3h', BENCH, [CTX + 'create_texture', CTX + 'destroy_texture'], '', 'P3'),
    'examples/texture_window.rs': ('t3g', 'cửa sổ thật, người xem', CTX_ITEMS + [EVENT], '', 'V10'),
    'texture_fields_follow_the_life_cycle': (
        't4a', GPU, STATS_A + [OFF + 'create_texture_blocking', OFF + 'update_texture_blocking', OFF + 'texture_status'], '',
        'QĐ-11, S3'),
    'texture_fields_match_the_internal_rows': (
        't4a', GPU, STATS_A + [OFF + 'create_texture_blocking', OFF + 'update_texture_blocking', OFF + 'texture_status'],
        'window_gpu, Gpu::open_texture_attempt, TextureStore::simulate_device_lost, TextureStore::drain_progress', 'QĐ-11, S3'),
    'texture_fields_never_overlap': ('t4a', GPU, STATS_A, 'TextureStore::bytes', 'QĐ-11, S1, S2'),
    'resource_stats_cost_timing': ('t4a', BENCH, STATS_A, '', 'P8'),
    'texture_fields_settle_at_the_event_turn': (
        't4c', GPU, STATS_A, 'window_gpu, TextureStore::simulate_device_lost, Gpu::next_texture_report', 'QĐ-11, S3'),
    'stats_snapshot_is_taken_before_the_event': ('t4c', GPU, STATS_A + [CTX + 'create_texture'], '', 'S5'),
    'gpu_layer_bytes_sums_what_the_pool_keeps': ('t4b', GPU, ['ResourceStats::gpu_layer_bytes'], '', '4.2, S4'),
    'transient_peak_equals_the_last_frame_stats': ('t4b', GPU, ['ResourceStats::transient_peak_bytes'], '', '4.2'),
    'window_render_opens_the_texture_attempt_first': ('t3b', CPU, [], 'Gpu::open_texture_attempt', 'D3, L3'),
}
for _k in OFF_ITEMS:
    TESTS['doctest ' + _k] = ('t3d', DOC, [_k], '', 'tài liệu')
TESTS['doctest ' + EVENT] = ('t3f', DOC, [EVENT], '', 'tài liệu')
for _k in CTX_ITEMS:
    TESTS['doctest ' + _k] = ('t3g', DOC, [_k], '', 'tài liệu')
# Test tích hợp trong `crates/macon-engine/tests/`: chỉ thấy API công khai. Test khác nằm trong crate.
PUBLIC = {k for k in TESTS if k.startswith('public_') and TESTS[k][1] != BENCH} | {
    'texture_fields_follow_the_life_cycle', 'stats_snapshot_is_taken_before_the_event',
    'gpu_layer_bytes_sums_what_the_pool_keeps', 'transient_peak_equals_the_last_frame_stats'}

# Đường nội bộ -> bước giao. `main`: TÊN CUỐI phải có trong mã hôm nay; ngược lại chưa được có. Script không kiểm kiểu mang nó.
# Bước đã làm trên nhánh này: test và đường nội bộ của chúng PHẢI có trong mã.
DONE = ['t3a', 't3b', 't3c', 't3d', 't3e', 't3f', 't3g']
INTERNAL = {
    'ClipboardSim::dispatch': 'main', OFF + 'create_texture': 'main', 'Textures::take_damage': 'main',
    'Textures::damage_len': 'main', 'TextureStore::idle_count': 'main', 'TextureStore::status': 'main',
    'TextureStore::len': 'main', 'TextureStore::bytes': 'main', 'TextureStore::simulate_device_lost': 'main',
    'ResourceLedger::snapshot': 'main', 'ResourceLedger::pending_release': 'main', 'TargetPool::bytes': 'main',
    'FrameWork::transient_peak_bytes': 'main', 'window_gpu': 'main', 'Gpu::submit_frame': 'main', 'Gpu::discard_frame': 'main',
    'TextureStore::upload_pending': 'main', 'Context': 'main',
    'Textures::next_report': 't3b', 'Gpu::next_texture_report': 't3b', SETTLE: 't3b',
    'Gpu::open_texture_attempt': 't3b',
    'TextureStore::note_submit': 't3c', 'TextureStore::drain_progress': 't3c', 'TextureStore::poll_progress': 't3c', SERVICE: 't3e',
}

# Hàng của hợp đồng cần gì: thao tác -> bước giao nó; bản blocking trên bộ vẽ offscreen là mục pub của t3d.
OP_STEP = {'create_blocking': 't3d', 'update_blocking': 't3d', 'turn': 't3f', 'gpu_done': 't3c'}
OP_ITEM = {'create_blocking': OFF + 'create_texture_blocking', 'update_blocking': OFF + 'update_texture_blocking'}

# Phép đo: mã -> (đo gì, ngưỡng, số nền, phép so, máy, WP). Số nền và phép so: danh sách (bước, test hoặc ví dụ).
CPU1, LAVA = 'home1, CPU', 'home1, lavapipe'
UPLOAD, REPORT = 'offscreen_texture_upload_timing', 'examples/frame_report.rs'
PERF = {
    'P1': ('Thời gian thêm của một sự kiện không đụng texture', 'p50 ≤ +100 ns', [('t3a', 'context_event_overhead_timing')],
           [('t3f', 'context_event_overhead_timing')], CPU1, 't3'),
    'P2': ('Thời gian thêm của tạo rồi huỷ ảnh 1×1 qua `Context` so với gọi thẳng `OffscreenRenderer`', 'p50 ≤ +1 µs',
           [('t3a', 'texture_call_overhead_timing')],
           [('t3e', 'texture_service_overhead_timing'), ('t3g', 'public_texture_call_overhead_timing')], LAVA, 't3'),
    'P3': ('Tạo ảnh 1024² qua `Context`, cột "lời gọi"', 'có alpha p95 ≤ 4 ms; đục p95 ≤ 2 ms (ADR 0013 6.2)',
           [('t3a', UPLOAD)], [('t3h', 'public_texture_upload_timing')], LAVA, 't3'),
    'P4': ('Khung không dùng texture', 'p95 ≤ +5%', [('t3a', REPORT)], [('t4a', REPORT), ('t3h', REPORT)], LAVA, 't3'),
    'P5': ('Phân giải và lấy N báo cáo', 'tỉ lệ 100k/10k ≤ 14', [], [('t3b', 'texture_report_cost_timing')], CPU1, 't3'),
    'P9': ('Thời gian mỗi lần đổi revision khi một texture được cập nhật liên tục, không lấy damage, cạnh N texture đứng yên',
           'tỉ lệ N = 100k / N = 1k ≤ 2', [], [('t3b', 'damage_compaction_cost_timing')], CPU1, 't3'),
    'P6': ('Rút tiến độ khi có byte chờ (huỷ hoặc upload)', 'p95 ≤ 50 µs', [], [('t3c', 'texture_progress_poll_timing')], LAVA, 't3'),
    'P7': ('Luồng UI bị chặn trong `create_texture` ở cửa sổ (R-4, X-M)', '1024² như P3; 4096² có alpha p95 ≤ 64 ms', [],
           [('t3h', 'examples/texture_window.rs')], 'RTX 5060, người ngồi máy (#116)', 't3'),
    'P8': ('Thời gian thêm của một lần `resource_stats` với 10.000 texture sống so với 0', 'p50 ≤ +100 ns (đề xuất)', [],
           [('t4a', 'resource_stats_cost_timing')], LAVA, 't4'),
}

# Test đã có: tên -> (bước, tệp, cách dùng, tiêu chí). `AGAIN`: chạy lại nguyên trạng; ngược lại nêu bước phải mở rộng.
AGAIN, TT = 'đã có, chạy lại', 'src/offscreen/texture_tests.rs'
EXISTING = {
    'virtual_ten_seconds_runs_to_the_end': ('t3e', 'src/headless.rs', AGAIN, 'V8 (app không vẽ, không tạo tài nguyên)'),
    'offscreen_texture_create_destroy_without_render_keeps_metadata_bounded': ('t3b', TT, AGAIN, 'D2'),
    'offscreen_texture_reclaim_waits_only_when_it_can_help': ('t3c', TT, AGAIN, 'B2'),
    'offscreen_texture_create_destroy_cycles_return_every_byte': ('t3c', TT, AGAIN, 'B1'),
    'offscreen_texture_update_storm_keeps_pending_uploads_capped': ('t3c', TT, AGAIN, 'U1'),
    'offscreen_texture_single_write_over_upload_cap_is_taken_whole': ('t3c', TT, AGAIN, 'U1'),
    'queue_submit_lives_only_in_submit_frame_and_wait_idle': ('t3c', 'src/gpu/context.rs', AGAIN, 'S-1 của WP-RT1'),
    'offscreen_texture_device_loss_contract': ('t3d', TT, AGAIN, 'V6'),
    'headless_context_reports_real_resource_stats_after_the_first_frame': (
        't3e', 'src/headless.rs', AGAIN, 'ảnh chụp đầu sự kiện'),
    'fixed_scene_stats_are_pinned': ('t4a', 'tests/resource_snapshot.rs', 'đã có, mở rộng ở t4a',
                                     'trường cũ giữ giá trị'),
}
# Tiêu chí Beta: phải có test ở một bước không thuộc LATER. AFTER_BETA: tiêu chí của các bước LATER.
AFTER_BETA = ['4.2', 'S4']
REQUIRED = ['V7a', 'V7b', 'V7c', 'V7d', 'V8', 'V9', 'V10', 'V15', 'V16', 'QĐ-11', 'P1', 'P2', 'P3', 'P5', 'P6', 'P8', 'P9',
            'A1', 'B1', 'B2', 'D1', 'D2', 'D3', 'E1', 'E2', 'E3', 'E4', 'E5', 'H1', 'H2', 'L1', 'L2', 'L3', 'R1', 'R2', 'S1', 'S2', 'S3', 'S5',
            'U1', 'U2']

# Neo mã trên cây đã gộp t3g và WP-IMG i2: (tệp, dòng, chuỗi phải có trên dòng đó)
ANCHORS = [
    ('runtime/context.rs', 33, 'pub struct Context<'), ('runtime/context.rs', 52, 'fn new('),
    ('runtime/context.rs', 145, 'fn set_budget('), ('runtime/loop_state.rs', 263, 'struct Commands'),
    ('platform/mod.rs', 70, 'fn deliver_to_app('), ('platform/mod.rs', 428, 'fn dispatch_event('),
    ('platform/mod.rs', 449, 'Context::new('), ('platform/mod.rs', 827, 'fn about_to_wait('),
    ('headless.rs', 395, 'fn engine_owned_name('), ('headless.rs', 1179, 'fn deliver('),
    ('headless.rs', 1208, 'Context::new('), ('headless.rs', 1324, 'fn draw_frame('),
    ('headless.rs', 1430, 'fn step('), ('headless.rs', 957, 'fn run('), ('gpu/draw.rs', 581, 'fn draw_frame('),
    ('gpu/surface.rs', 339, 'fn render('), ('gpu/surface.rs', 608, 'fn window_gpu('),
    ('gpu/context.rs', 412, 'fn submit_frame('), ('gpu/context.rs', 779, 'fn texture_budget('),
    ('gpu/context.rs', 793, 'fn with_texture_budget<'), ('gpu/context.rs', 855, 'fn reclaim_textures('),
    ('gpu/context.rs', 869, 'fn open_texture_attempt('), ('gpu/context.rs', 1168, 'fn stats('),
    ('gpu/textures.rs', 198, 'MAX_PENDING_UPLOAD_BYTES'), ('gpu/textures.rs', 315, 'fn create('),
    ('gpu/textures.rs', 443, 'fn reclaim('), ('gpu/textures.rs', 600, 'fn destroy('),
    ('gpu/textures.rs', 624, 'fn info('), ('gpu/textures.rs', 668, 'fn resolve_all('),
    ('gpu/textures.rs', 746, 'fn gpu_idle('), ('gpu/textures.rs', 998, 'fn make_room_for_upload('),
    ('gpu/textures.rs', 1041, 'fn wait_idle('), ('offscreen.rs', 495, 'open_texture_attempt()'),
    ('offscreen.rs', 574, 'gpu_idle()'), ('offscreen.rs', 957, 'reclaim_textures()'),
    ('graphics/texture.rs', 157, 'pub struct PixelRegion'),
    ('graphics/texture.rs', 172, 'MAX_OUTSTANDING_OPS'), ('graphics/texture.rs', 236, 'fn push('),
    ('graphics/texture.rs', 873, 'fn record('), ('graphics/texture.rs', 896, 'fn record_destroy('),
    ('graphics/texture.rs', 973, 'fn take_damage('), ('graphics/texture.rs', 1216, 'fn resolve('),
    ('gpu/targets.rs', 488, 'fn bytes('), ('gpu/targets/book.rs', 790, 'fn held('),
    ('resource/mod.rs', 143, 'effects_skipped'), ('resource/mod.rs', 149, 'effects_degraded'),
    ('resource/mod.rs', 179, 'pub struct ResourceStats'), ('resource/ledger.rs', 1146, 'fn note_completed('),
    ('resource/ledger.rs', 1158, 'fn maintain('), ('profile.rs', 358, 'transient_peak_bytes'),
    ('gpu/textures.rs', 291, 'fn classify('),
]

# Điều mà kế hoạch này dựa vào ở kế hoạch khác: (tệp, chuỗi phải còn trong tệp). Đổi bên kia thì phải xem lại bên này.
NEIGHBOURS = [
    ('changes/WP-IMG.md', '| **S1** | Mọi kết quả GPU đã biết được phân giải trước khi dựng instance, ở mọi đường vẽ. Đặt ở đầu `draw_frame`'),
    ('changes/WP-IMG.md', '| I13 | `window_gpu_settles_textures_before_it_builds` | i2 |'),
    ('changes/WP-IMG.md', '| **D3** | Lần thử lỗi trước khi vẽ không nuốt thay đổi nào |'),
    ('changes/WP-IMG.md', '**R1:** khi lượt phát của WP-T3 đưa một texture sang `Failed`'),
]


def ready(step, by):
    """`step` đã merge khi làm bước `by`."""
    return step == by or any(ready(step, d) for d in DEPS[by])


def first_use(item, tests):
    return min((STEPS.index(t[0]) for t in tests.values() if item in t[2]), default=None)


def goals(cell):
    return set(cell.split(', '))


def problems(items, tests):
    """Mọi mục pub được dùng và có doctest; không test nào dùng mục pub hay đường nội bộ của bước chưa merge; đủ tiêu chí."""
    out = []
    for name, (step, _sig, _adr, via) in items.items():
        if first_use(name, tests) is None:
            out.append('%s: không test nào dùng' % name)
        if not name.startswith('ResourceStats') and 'doctest ' + name not in tests:
            out.append('%s: thiếu doctest' % name)
        if not ready(INTERNAL[via], step):
            out.append('%s: đường nội bộ %s có sau bước %s' % (name, via, step))
        out += ['bước tài liệu %s không chờ %s, nơi giao %s' % (d, step, name) for d in DOC_STEPS.get(step[:2], ())
                if step not in LATER and not ready(step, d)]
    for name, (step, kind, used, via, _covers) in tests.items():
        if not used and not via:
            out.append('%s: không nêu mục pub hay đường nội bộ' % name)
        if name in PUBLIC and via:
            out.append('%s: test công khai dùng đường nội bộ' % name)
        for item in used:
            if item not in items:
                out.append('%s: mục lạ %s' % (name, item))
            elif not ready(items[item][0], step):
                out.append('%s: dùng %s ở %s, giao ở %s' % (name, item, step, items[item][0]))
        for path in via.split(', ') if via else ():
            if path not in INTERNAL:
                out.append('%s: đường nội bộ lạ %s' % (name, path))
            elif not ready(INTERNAL[path], step):
                out.append('%s: dùng %s ở %s, có ở %s' % (name, path, step, INTERNAL[path]))
    out += ['bước Beta %s chờ %s, bước sau Beta' % (s, d) for s in STEPS for d in LATER if s not in LATER and ready(d, s)]
    covered = set().union(*(goals(t[4]) for t in tests.values()))
    beta = set().union(*(goals(t[4]) for t in tests.values() if t[0] not in LATER))
    out += ['tiêu chí %s chưa có test' % r for r in REQUIRED + AFTER_BETA if r not in (beta if r in REQUIRED else covered)]
    out += ['bước %s không có test' % s for s in STEPS if s not in {t[0] for t in tests.values()} | {'t3h'}]
    return out


def step_of(test, tests):
    return tests[test][0] if test in tests else EXISTING[test][0] if test in EXISTING else None


def internal_only(op, fault, state):
    """Hàng cần tiêm lỗi, mất device, cửa sổ thật hay mốc GPU tách khỏi engine: API công khai không dựng được."""
    host, setup, _why = contract.STATES[state]
    steps = setup + [(op, fault)]
    return state == 'X' or any(a[0] in ('lose', 'gpu_done') or {'OutOfMemory', 'Validation', 'DeviceLost'} & set(a) for a in steps) or (
        host == 'window' and (op == 'frame' or any(a[0] == 'frame' for a in setup[len(contract.READY):])))


LIFE, LIFE_IN, LIFE_TURN = ('texture_fields_follow_the_life_cycle', 'texture_fields_match_the_internal_rows',
                            'texture_fields_settle_at_the_event_turn')


def life_test(op, fault, state):
    """Test của WP-T4 kiểm ba trường thống kê ở ô này."""
    return LIFE_TURN if op == 'turn' else LIFE_IN if internal_only(op, fault, state) else LIFE


def cell_tests():
    """(ô, test) cho cả hai WP. N và H0 chưa có bộ vẽ nên không có thống kê texture."""
    for op, fault, state, row in contract.cells():
        yield op, fault, state, row.test
        if state not in ('N', 'H0'):
            yield op, fault, state, life_test(op, fault, state)


def row_problems(tests, pairs=None):
    """Mỗi ô của hợp đồng có test đã tới được nó: đủ bước, đủ mục pub khai báo, đúng loại đường (công khai hay trong crate).
    Ô trả `Err(DeviceLost)` cần PR thêm biến thể đó."""
    out, lost = [], {(op, f, s) for op, f, s, r in contract.cells() if contract.LOST in (r.out.result, r.out.status)}
    for op, fault, state, test in pairs or cell_tests():
        where, step = 'ô %s × %s' % (state, op), step_of(test, tests)
        if step is None:
            out.append('%s: không có test %s' % (where, test))
            continue
        needs = {OP_STEP.get(op, 'main')} | {OP_STEP[a[0]] for a in contract.STATES[state][1] if a[0] == 'gpu_done'}
        needs |= {'lost'} if (op, fault, state) in lost else set()
        out += ['%s: %s ở %s cần bước %s' % (where, test, step, n) for n in sorted(needs) if not ready(n, step)]
        used = tests[test][2] if test in tests else []
        if op in OP_ITEM and any(u.startswith(OFF) for u in used) and OP_ITEM[op] not in used:
            out.append('%s: %s không khai báo %s' % (where, test, OP_ITEM[op]))
        if op in OP_ITEM and test in PUBLIC and OP_ITEM[op] not in used:
            out.append('%s: test công khai %s không khai báo %s' % (where, test, OP_ITEM[op]))
        if test in PUBLIC and internal_only(op, fault, state):
            out.append('%s: test công khai %s không dựng được ô này' % (where, test))
    return sorted(set(out))


def perf_problems(tests, perf):
    """Số nền chỉ dùng thứ có sẵn ở bước của nó; phép so đứng sau số nền."""
    out = []
    for code, (_what, _limit, base, compare, _where, _wp) in perf.items():
        for step, bench in base + compare:
            have = step_of(bench, tests) or 'main'  # `sources` kiểm bench của `main` có thật
            if not ready(have, step):
                out.append('%s: %s ở %s, có ở %s' % (code, bench, step, have))
        out += ['%s: phép so ở %s trước số nền ở %s' % (code, c[0], b[0]) for b in base for c in compare if not ready(b[0], c[0])]
    return out


CODE = r'(?!Q)[A-Z]\d+[a-z]?'


def spans(text):
    """Mã tiêu chí trong câu, kể cả mã con `V7a` và các khoảng `E1–E5`, `V7a–V7d`."""
    out = set(re.findall(r'\b%s\b' % CODE, text))
    for letter, a, b in re.findall(r'\b([A-Z])(\d+)–(?:[A-Z])?(\d+)\b', text):
        out |= {'%s%d' % (letter, n) for n in range(int(a), int(b) + 1)}
    for code, a, b in re.findall(r'\b([A-Z]\d+)([a-z])–(?:\1)?([a-z])\b', text):
        out |= {code + chr(n) for n in range(ord(a), ord(b) + 1)}
    return out


def doc_problems(text, tests):
    """Mọi bất biến định nghĩa bằng chữ đậm có test; mọi điều kiện ở thang bước có test hay phép đo ở bước đó hoặc trước nó."""
    prose, out = MARK.sub('', text), []
    for code in sorted(set(re.findall(r'\*\*(%s)\*\*' % CODE, prose)) - set(contract.STATES)):
        if code not in REQUIRED + AFTER_BETA:
            out.append('%s được định nghĩa nhưng không nằm trong REQUIRED' % code)
    for step, cond in re.findall(r'^\| \*\*(t\d\w)\*\* \|.*\| ([^|]*) \|$', prose, re.M):
        if step not in STEPS:
            out.append('thang bước: bước lạ %s' % step)
            continue
        have = set().union(*(goals(t[4]) for t in tests.values() if ready(t[0], step)))
        have |= {'V7'} if {'V7a', 'V7b', 'V7c', 'V7d'} <= have else set()
        have |= {c for c, p in PERF.items() if any(ready(s, step) for s, _b in p[3])}
        out += ['thang bước %s: %s chưa có test tới bước này' % (step, c) for c in sorted(spans(cond) - have)]
    return out


def read(path):
    with open(os.path.join(ROOT, path), encoding='utf-8') as f:
        return f.read()


def flat(text):
    return re.sub(r'\s+', ' ', text)


def unmark(text):
    """Mục ADR viết mã trong chú thích: bỏ `//` đầu dòng, rồi bỏ chú thích còn lại ở cuối dòng."""
    return '\n'.join(re.sub(r'^\s*//', '', line).split('//')[0] for line in text.split('\n'))


# Phần của ADR được phép chứa chữ ký của mỗi kiểu: (tệp, dòng mở đầu, dòng kết thúc, ADR viết khai báo trong chú thích).
SECTIONS = {
    'Context': (A13, "// runtime/context.rs — impl Context<'_>", '// offscreen.rs — impl OffscreenRenderer', False),
    'OffscreenRenderer': (A13, '// offscreen.rs — impl OffscreenRenderer', '// platform: sự kiện', False),
    'PlatformEvent': (A13, '// platform: sự kiện', '// display_list.rs', True),
    'ResourceStats': (A15, '// ResourceStats {', '// Diagnostics {', True),
}


def signature_problem(name, sig, adr, text):
    """Chữ ký (tên, tham số, kiểu trả về) phải nằm trong đúng mục của kiểu mang nó. Không kiểm từ khoá `pub`."""
    path, start, end, commented = SECTIONS[name.split('::')[0]]
    if adr != path or text.count(start) != 1 or end not in text.split(start)[1]:
        return ['%s: không thấy đúng một mục %r trong %s' % (name, start, adr)]
    section = text.split(start)[1].split(end)[0]
    section = flat(unmark(section) if commented else rust_scan.mask(section[section.index('\n'):]))
    return [] if re.search(r'(?<!\w)' + re.escape(sig), section) else ['%s: chữ ký không có trong mục của nó ở %s' % (name, adr)]


def anchor_problem(path, line, needle, text):
    lines = text.split('\n')
    if not 0 < line <= len(lines):
        return ['neo %s:%d ngoài tệp (%d dòng)' % (path, line, len(lines))]
    got = lines[line - 1]
    return [] if needle in got else ['neo %s:%d không chứa %r: %r' % (path, line, needle, got.strip())]


def neighbour_problem(path, needle, text):
    return [] if needle in text else ['%s không còn chứa %r' % (path, needle)]


def existing_problem(name, path, text):
    """Hàm phải mang `#[test]` (giữa hai dòng chỉ có thuộc tính khác), tính trên mã đã bỏ chú thích và chuỗi."""
    found = re.search(r'#\[test\](?:\s*#\[[^\]]*\])*\s*fn %s\(' % name, rust_scan.mask(text))
    return [] if found else ['test cũ %s không phải `#[test]` trong %s' % (name, path)]


def doctest_problem(name, step, code):
    """Doctest của bước đã làm: ngay trên `pub fn` (hoặc biến thể có trường của enum) có tài liệu chứa khối `no_run`. So tên cuối, không so kiểu mang nó."""
    found = re.search(r'/// ```no_run\n(?:[ \t]*(?:///|#\[)[^\n]*\n)*[ \t]*(?:pub fn %s\(|%s \{)' % ((name.split('::')[-1],) * 2), code)
    return [] if found else ['thiếu %s của bước đã làm %s' % (name, step)]


def docs(texts):
    return [p for doc in DOCS for p in doc_problems(texts[doc], TESTS)]


def sources(texts):
    """Chữ ký ở đúng mục ADR, neo mã đúng dòng, test cũ là `#[test]` ở đúng tệp, tên test mới chưa bị dùng.
    Đường nội bộ chỉ được so TÊN CUỐI với mọi hàm, trường, struct: `Kiểu::tên` của kiểu khác cũng làm nó xanh.
    Không kiểm được: test có thật sự phủ tiêu chí của nó hay không, và nội dung mã quanh neo."""
    out = []
    for name, (_s, sig, adr, _via) in ITEMS.items():
        out += signature_problem(name, sig, adr, read(adr))
    for path, line, needle in ANCHORS:
        out += anchor_problem(path, line, needle, read(SRC + path))
    for path, needle in NEIGHBOURS:
        out += neighbour_problem(path, needle, read(path))
    for name, (_s, path, _how, _c) in EXISTING.items():
        out += existing_problem(name, path, read('crates/macon-engine/' + path))
    code = ''
    for top in ('src', 'tests', 'examples'):
        for base, _d, files in os.walk(os.path.join(ROOT, 'crates/macon-engine', top)):
            for f in files:
                if f.endswith('.rs'):
                    code += read(os.path.relpath(os.path.join(base, f), ROOT))
    masked = rust_scan.mask(code)
    fns = set(re.findall(r'\bfn (\w+)', masked))
    names = fns | set(re.findall(r'\b(\w+)\s*:', masked)) | set(re.findall(r'\bstruct (\w+)', masked))
    for path, step in INTERNAL.items():
        if (path.split('::')[-1] in names) != (step == 'main' or step in DONE):
            out.append('đường nội bộ %s: khai có ở %s, trái với mã' % (path, step))
    for code_name, p in PERF.items():
        for _step, bench in p[2] + p[3]:
            known = bench in TESTS or bench in fns or os.path.exists(os.path.join(ROOT, 'crates/macon-engine', bench))
            out += [] if known else ['%s: không có phép đo %s' % (code_name, bench)]
    out += ['tên test mới %s đã có trong mã' % n for n in TESTS if n in fns and TESTS[n][0] not in DONE]
    out += ['thiếu test %s của bước đã làm %s' % (n, TESTS[n][0]) for n in TESTS
            if TESTS[n][0] in DONE and n not in fns and not n.startswith('doctest ')
            and not os.path.isfile(os.path.join(ROOT, 'crates/macon-engine', n))]
    for n in TESTS:
        if TESTS[n][0] in DONE and n.startswith('doctest '):
            out += doctest_problem(n, TESTS[n][0], code)
    known = set(TESTS) | fns | set(model.MUTANTS)
    for doc in DOCS:
        for word in set(re.findall(r'`([a-z0-9]+(?:_[a-z0-9]+){3,})`', texts[doc])):
            if word not in known and word not in code:
                out.append('%s nhắc `%s`: không có trong bảng test hay mã' % (doc, word))
    return out


def code_of(name):
    return 'T%02d' % (list(TESTS).index(name) + 1)


def table(head, rows):
    return ['| ' + ' | '.join(head) + ' |', '|' + '---|' * len(head)] + ['| ' + ' | '.join(r) + ' |' for r in rows]


def step_name(step):
    return step + (' (sau Beta)' if step in LATER else '')


def deps_table():
    return table(['Bước', 'Chỉ merge sau'], [['**%s**%s' % (s, step_name(s)[len(s):]), ', '.join(OUTSIDE.get(d, d) for d in DEPS[s])] for s in STEPS])


def items_table(wp):
    return table(['Mục `pub` mới', 'Nguồn', 'Bước giao', 'Bước dùng đầu tiên', 'Trước bước giao, test dùng'],
                 [['`%s`' % n, 'ADR 0013 4.1' if adr == A13 else 'ADR 0015 4.2', step_name(s), STEPS[first_use(n, TESTS)], '`%s`' % via]
                  for n, (s, _sig, adr, via) in ITEMS.items() if s.startswith(wp)])


def tests_table(wp):
    rows = [[code_of(n), '`%s`' % n if not n.startswith('doctest') else 'doctest `%s`' % n[8:], step_name(s), kind,
             ', '.join('`%s`' % u for u in used) if len(used) < 4 else '%d mục' % len(used), ', '.join('`%s`' % v for v in via.split(', ')) if via else '—', 'công khai' if n in PUBLIC else 'trong crate'
             if kind in (CPU, GPU, BENCH, 'biên dịch') else '—', covers]
            for n, (s, kind, used, via, covers) in TESTS.items() if s.startswith(wp)]
    rows += [['cũ', '`%s`' % n, s, how, '—', '—', '—', covers] for n, (s, _path, how, covers) in EXISTING.items()
             if s.startswith(wp)]
    return table(['Mã', 'Test', 'Bước', 'Loại', 'Mục `pub` dùng', 'Đường nội bộ', 'Nơi', 'Tiêu chí'], rows)


def tick(x):
    return '`%s`' % x


def delta(n, unit=None):
    """Byte in theo cỡ texture; số đếm in nguyên."""
    sign = '+' if n > 0 else '−'
    return '0' if n == 0 else '%s%d' % (sign, abs(n)) if unit is None else sign + 'cỡ texture'


def state_table():
    rows = [['**%s**' % s, host if host == 'none' else {'window': 'cửa sổ'}.get(host, host), why,
             ' → '.join(tick(model.show(a)) for a in setup) or 'không', 'có' if s in contract.BASE else 'không']
            for s, (host, setup, why) in contract.STATES.items()]
    return table(['Trạng thái', 'Máy chủ', 'Nghĩa', 'Dựng bằng', 'Đủ mọi thao tác'], rows)


def matrix_table():
    ops = [o for o in contract.OPS if o not in contract.ENGINE_OPS]
    at = {(s, op): r.out for op, fault, s, r in contract.cells() if fault is None}

    def text(op, o):
        if op == 'turn':
            return 'sự kiện `%s`' % o.event if o.event else 'không sự kiện'
        return tick(o.result) if op in ('read', 'destroy') or o.result != 'Ok' else '`Ok`, `%s`, revision +%d' % (o.status, o.rev)
    return table(['Trạng thái'] + [contract.OPS[o] for o in ops],
                 [['**%s**' % s] + [text(op, at[s, op]) for op in ops] for s in contract.BASE])


def where(test):
    code = code_of(test) if test in TESTS else 'cũ `%s`' % test
    return '%s, %s, %s' % (code, step_of(test, TESTS), 'công khai' if test in PUBLIC else 'trong crate')


def op_text(op, fault):
    return contract.OPS[op] + (' (`%s`)' % fault if fault else '')


NOTED = {None: '—', True: 'có', False: '**không**'}


def rows_table():
    """Hậu điều kiện đầy đủ: mỗi hàng của contract.ROWS một dòng, không gộp thêm."""
    head = ['Thao tác', 'Trạng thái', 'Kết quả', '`texture_status` sau đó', 'Revision', 'Damage (mục)', 'Byte sống', 'Byte chờ',
            'Đã ghi nhận mất device', 'Lần chờ GPU', 'Sự kiện', 'Kiểm bằng']
    rows = []
    for r in contract.ROWS:
        o = r.out
        rows.append([', '.join(op_text(op, r.fault) for op in r.ops), ' '.join(r.states), tick(o.result) if o.result else '—',
                     tick(o.status) if o.status else 'không có tay cầm', '—' if o.rev is None else delta(o.rev), delta(o.damage),
                     delta(o.live, 'byte'), delta(o.pending, 'byte'), NOTED[o.noted], str(o.waits),
                     tick(o.event) if o.event else 'không', where(r.test)])
    return table(head, rows)


def life_table():
    """Ba trường thống kê của WP-T4: chiếu của contract.ROWS, gộp các ô cùng thao tác có cùng thay đổi và cùng test."""
    groups = {}
    for op, fault, state, r in contract.cells():
        if state in ('N', 'H0'):
            continue
        o = r.out
        key = (op, fault, 'nhận' if o.result == 'Ok' else 'từ chối hoặc hỏng' if o.result and op != 'read' else '—',
               o.live, o.pending, o.noted, life_test(op, fault, state))
        groups.setdefault(key, []).append(state)
    return table(['Thao tác hoặc thời điểm', 'Trạng thái', 'Lời gọi', '`textures`', '`texture_bytes`', 'Phần chờ của kho',
                  'Đã ghi nhận mất device', 'Kiểm bằng'],
                 [[op_text(op, fault), ' '.join(states), res, delta(live // contract.SIZE), delta(live, 'byte'), delta(pend, 'byte'),
                   NOTED[noted], where(test)] for (op, fault, res, live, pend, noted, test), states in groups.items()])


def perf_table(wp):
    def show(runs):
        return '; '.join('%s: `%s`' % r for r in runs) or 'không cần'
    return table(['Mã', 'Đo gì', 'Ngưỡng', 'Số nền', 'Phép so', 'Máy'],
                 [[code, what, limit, show(base), show(compare), machine]
                  for code, (what, limit, base, compare, machine, w) in PERF.items() if w == wp])


def mutants_table():
    lines()
    return table(['Đột biến', 'Phản ví dụ đã rút gọn', 'Sai lệch'],
                 [['`%s`' % n, '`%s`' % seq, why] for n, (seq, why) in model.KILLS.items()])


LINES = []


def count(what, wp):
    return sum(v[0].startswith(wp) and v[0] not in LATER for v in what.values())


def lines():
    """`model.check()` chạy một lần cho cả hai khối dùng nó."""
    if not LINES:
        LINES.extend(model.check())
    return LINES


BLOCKS = {
    'deps': deps_table,
    'states': state_table, 'rows': rows_table, 'life': life_table, 'mutants': mutants_table,
    'perf-t3': lambda: perf_table('t3'), 'perf-t4': lambda: perf_table('t4'),
    'items-t3': lambda: items_table('t3'), 'items-t4': lambda: items_table('t4'), 'tests-t3': lambda: tests_table('t3'),
    'tests-t4': lambda: tests_table('t4'), 'matrix': matrix_table,
    'model': lambda: ['```text'] + lines() + ['```'],
    'counts': lambda: ['Cho Beta, số mục `pub` mới: WP-T3 %d, WP-T4 %d; test mới: WP-T3 %d (gồm %d doctest), WP-T4 %d. Sau Beta thêm %d mục, %d test.' % (
        count(ITEMS, 't3'), count(ITEMS, 't4'), count(TESTS, 't3'), sum(n.startswith('doctest') for n in TESTS), count(TESTS, 't4'),
        sum(v[0] in LATER for v in ITEMS.values()), sum(v[0] in LATER for v in TESTS.values()))],
}
MARK = re.compile(r'(<!-- gen:([\w-]+) -->\n)(.*?)(<!-- /gen -->)', re.S)


def self_test():
    """Mỗi luật phải đỏ với đúng lỗi của nó khi chỉ luật đó bị phạm."""
    def expect(got, want, what):
        if got != want:
            raise SystemExit('self-test %s: có %r, cần %r' % (what, got, want))

    def with_test(name, **change):
        fields = dict(zip(('step', 'kind', 'used', 'via', 'covers'), TESTS[name]), **change)
        return {**TESTS, name: tuple(fields.values())}
    for name, v in ITEMS.items():
        users = [(k, t[0]) for k, t in TESTS.items() if name in t[2]]
        late = {**DEPS, 'cuối': ['t3h', 't4b', 't4c']}
        DEPS.update(late)
        expect(problems({**ITEMS, name: ('cuối',) + v[1:]}, TESTS),
               ['%s: dùng %s ở %s, giao ở cuối' % (k, name, s) for k, s in users], 'giao muộn ' + name)
        del DEPS['cuối']
        unused = {k: t[:2] + ([u for u in t[2] if u != name], t[3] or ('' if k in PUBLIC else 'Context')) + t[4:]
                  for k, t in TESTS.items()}
        bare = ['%s: không nêu mục pub hay đường nội bộ' % k for k, t in unused.items() if not t[2] and not t[3]]
        expect(problems(ITEMS, unused), ['%s: không test nào dùng' % name] + bare, 'không dùng ' + name)
        if 'doctest ' + name in TESTS:
            expect(problems(ITEMS, {k: t for k, t in TESTS.items() if k != 'doctest ' + name}),
                   ['%s: thiếu doctest' % name], 'bỏ doctest ' + name)
    for goal in REQUIRED + AFTER_BETA:
        rest = {k: t[:4] + (', '.join(c for c in t[4].split(', ') if c != goal),) for k, t in TESTS.items()}
        expect(problems(ITEMS, rest), ['tiêu chí %s chưa có test' % goal], 'bỏ tiêu chí ' + goal)
    window = 'examples/texture_window.rs'
    expect(problems(ITEMS, {k: t for k, t in TESTS.items() if k != window}), ['tiêu chí V10 chưa có test'], 'bỏ ' + window)
    bare = 'context_without_renderer_refuses_every_texture_call'
    expect(problems(ITEMS, with_test(bare, via='')), ['%s: không nêu mục pub hay đường nội bộ' % bare], 'bỏ đường nội bộ')
    expect(problems(ITEMS, with_test(bare, used=['X::y'])), ['%s: mục lạ X::y' % bare], 'mục lạ')
    moved = {k: (('t3c',) + t[1:] if t[0] == 't3b' else t) for k, t in TESTS.items()}
    expect(problems(ITEMS, moved), ['bước t3b không có test'], 'bước trống')
    expect(problems(ITEMS, with_test('reports_coalesce_to_one_per_texture', via='TextureStore::drain_progress')),
           ['reports_coalesce_to_one_per_texture: dùng TextureStore::drain_progress ở t3b, có ở t3c'], 'đường nội bộ tới sau')
    expect(problems(ITEMS, with_test(LIFE, via='window_gpu')), ['%s: test công khai dùng đường nội bộ' % LIFE], 'công khai')
    # Hàng của hợp đồng: ba lỗi mà Codex r2 thấy ở T48, mỗi lỗi một ca.
    keep, DEPS['t4a'] = DEPS['t4a'], ['t3c']
    early = row_problems(TESTS, [('create_blocking', None, 'R', LIFE)])
    DEPS['t4a'] = keep
    expect(early, ['ô R × create_blocking: %s ở t4a cần bước t3d' % LIFE], 'test trước bước giao API')
    expect(row_problems(with_test(LIFE, used=STATS_A), [('create_blocking', None, 'R', LIFE)]),
           ['ô R × create_blocking: test công khai %s không khai báo %screate_texture_blocking' % (LIFE, OFF)], 'thiếu khai báo')
    expect(row_problems(TESTS, [('create_blocking', 'OutOfMemory', 'E', LIFE)]),
           ['ô E × create_blocking: test công khai %s không dựng được ô này' % LIFE], 'tiêm lỗi từ test công khai')
    expect(row_problems(TESTS, [('read', None, 'R', 'x')]), ['ô R × read: không có test x'], 'test lạ')
    first = contract.ROWS[0]
    expect(contract.coverage_problems(contract.ROWS + [first._replace(ops=('create',))]), ['hợp đồng: trùng ô N × create (None)'], 'trùng ô')
    expect(contract.coverage_problems(contract.ROWS[1:]),
           ['hợp đồng: thiếu ô N × create', 'hợp đồng: thiếu ô N × create_blocking'], 'thiếu ô')
    expect(perf_problems(TESTS, {'P0': ('', '', [('t3a', 'public_texture_call_overhead_timing')], [('t3g', 'texture_call_overhead_timing')],
                                       '', 't3')}), ['P0: public_texture_call_overhead_timing ở t3a, có ở t3g'], 'số nền dùng API chưa có')
    expect(doc_problems('**Z9** x\n| **t3b** | y | D1, E1–E3 |', TESTS),
           ['Z9 được định nghĩa nhưng không nằm trong REQUIRED', 'thang bước t3b: E3 chưa có test tới bước này'], 'tiêu chí trong tài liệu')
    part = {k: t[:4] + (t[4].replace('V7b', 'x'),) for k, t in TESTS.items()}
    expect(doc_problems('| **t3e** | y | V7 |', part), ['thang bước t3e: V7 chưa có test tới bước này'], 'V7 thiếu một ca')
    # Codex r4: mã con đứng riêng trong thang bước, và khoảng của chúng.
    expect(doc_problems('| **t3d** | y | V7a |', TESTS), ['thang bước t3d: V7a chưa có test tới bước này'], 'mã con')
    expect(doc_problems('| **t3e** | y | V7a–V7d |', part), ['thang bước t3e: V7b chưa có test tới bước này'], 'khoảng mã con')
    keep, DOC_STEPS['t3'] = DOC_STEPS['t3'], ['t3f']
    early = problems(ITEMS, TESTS)
    DOC_STEPS['t3'] = keep
    expect(early, ['bước tài liệu t3f không chờ t3g, nơi giao ' + k for k in CTX_ITEMS], 'tài liệu trước mục pub')
    # Hoãn t4b sau Beta: không bước Beta nào chờ nó, và test của nó không thay được test của tiêu chí Beta.
    DEPS['t4c'].append('t4b')
    early = problems(ITEMS, TESTS)
    DEPS['t4c'].remove('t4b')
    expect(early, ['bước Beta t4c chờ t4b, bước sau Beta'], 'Beta chờ bước hoãn')
    late = with_test('gpu_layer_bytes_sums_what_the_pool_keeps', covers='4.2, S4, P8')
    late['resource_stats_cost_timing'] = TESTS['resource_stats_cost_timing'][:4] + ('x',)
    expect(problems(ITEMS, late), ['tiêu chí P8 chưa có test'], 'tiêu chí Beta dựa vào bước hoãn')
    DEPS['t3d'].remove('lost')
    early = row_problems(TESTS, [('read', None, 'L', contract.T_NOTED)])
    DEPS['t3d'].append('lost')
    expect(early, ['ô L × read: %s ở t3d cần bước lost' % contract.T_NOTED], 'mất device trước PR DeviceLost')
    # Chữ ký chỉ còn ở mục của kiểu kia thì mục này phải đỏ, mục kia vẫn xanh.
    adr = read(A13)
    cut = adr.replace('pub fn ' + STATUS, 'pub fn gone()', 1)
    expect(signature_problem(CTX + 'texture_status', STATUS, A13, cut),
           ['%stexture_status: chữ ký không có trong mục của nó ở %s' % (CTX, A13)], 'chữ ký sai mục')
    expect(signature_problem(OFF + 'texture_status', STATUS, A13, cut), [], 'chữ ký mục kia')
    dead = adr.replace('pub fn ' + STATUS, '// pub fn ' + STATUS)
    expect(signature_problem(CTX + 'texture_status', STATUS, A13, dead),
           ['%stexture_status: chữ ký không có trong mục của nó ở %s' % (CTX, A13)], 'chữ ký trong chú thích')
    expect(anchor_problem('a.rs', 9, 'x', 'x\n'), ['neo a.rs:9 ngoài tệp (2 dòng)'], 'neo ngoài tệp')
    expect(anchor_problem('a.rs', 1, 'y', 'x\n'), ["neo a.rs:1 không chứa 'y': 'x'"], 'neo lệch')
    expect(neighbour_problem('b.md', 'S1', 'x'), ["b.md không còn chứa 'S1'"], 'kế hoạch bên cạnh đổi')
    fence = '/// ```no_run\n/// x\n/// ```\n'
    expect(doctest_problem('doctest A::f', 't3d', fence + '#[cfg(x)]\npub fn f('), [], 'doctest thật')
    expect(doctest_problem('doctest A::f', 't3d', fence + 'pub fn g() {}\npub fn f('), ['thiếu doctest A::f của bước đã làm t3d'],
           'doctest của hàm khác')
    expect(doctest_problem('doctest E::V', 't3f', fence + '    V {'), [], 'doctest của biến thể')
    expect(existing_problem('t', 'a.rs', '#[test]\n// c\n#[ignore]\nfn t() {}'), [], 'test thật')
    expect(existing_problem('t', 'a.rs', '// #[test]\nfn t() {}'), ['test cũ t không phải `#[test]` trong a.rs'], '#[test] trong chú thích')
    expect(existing_problem('t', 'a.rs', '#[test]\nfn u() {}\nfn t() {}'),
           ['test cũ t không phải `#[test]` trong a.rs'], 'hàm không phải test')


def main():
    write, built = '--write' in sys.argv, {}
    bad = contract.coverage_problems() + problems(ITEMS, TESTS)
    if not bad:
        bad += row_problems(TESTS) + perf_problems(TESTS, PERF)
    if bad:  # dữ liệu sai: báo trước, self-test và bảng sinh dựa trên dữ liệu đúng
        print('\n'.join(bad))
        sys.exit(1)
    self_test()
    old = {doc: read(doc) for doc in DOCS}
    if '--static' in sys.argv:
        bad += docs(old) + sources(old)
        print('\n'.join(bad) or 'check_plan --static: OK')
        sys.exit(1 if bad else 0)

    def fill(m):
        if m.group(2) not in built:
            built[m.group(2)] = '\n'.join(BLOCKS[m.group(2)]()) + '\n'
        return m.group(1) + built[m.group(2)] + m.group(4)
    new = {doc: MARK.sub(fill, old[doc]) for doc in DOCS}
    bad += docs(new) + sources(new) + ['khối %s không nằm trong tài liệu nào' % b for b in BLOCKS if b not in built]
    if not write:
        bad += ['%s: khối sinh lệch dữ liệu (chạy --write)' % doc for doc in DOCS if new[doc] != old[doc]]
    elif not bad:  # chỉ ghi khi nội dung mới đã qua mọi phép kiểm
        for doc in DOCS:
            with open(os.path.join(ROOT, doc), 'w', encoding='utf-8', newline='\n') as f:
                f.write(new[doc])
    print('\n'.join(bad) or 'check_plan: OK (%d mục, %d test, %d neo mã)' % (len(ITEMS), len(TESTS), len(ANCHORS)))
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
