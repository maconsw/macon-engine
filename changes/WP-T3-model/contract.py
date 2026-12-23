# NGUỒN DUY NHẤT của hậu điều kiện và vòng đời texture (WP-T3, WP-T4). Chỉ có dữ liệu VIẾT TAY, không tính từ model.py.
#  - model.py: `Machine` và `Oracle` được so với từng ô ở đây, mỗi bên một lượt riêng;
#  - check_plan.py: mọi bảng trạng thái, hậu điều kiện, vòng đời byte trong hai tài liệu sinh từ đây.
# Sửa hợp đồng = sửa tệp này, rồi chạy `check_plan.py --write`.
from collections import namedtuple

CAP = 3  # MAX_OUTSTANDING_OPS thu nhỏ
SIZE = 4  # byte GPU mỗi texture
SMALL, BIG = 8, 12  # hai mức ngân sách: 2 hay 3 texture

NEW, UP, KILL = ('create', None), ('update', 0, None), ('destroy', 0)
TURN, FRAME, DONE, LOSE = ('turn', None), ('frame',), ('gpu_done',), ('lose',)
READY = [NEW, TURN, FRAME]

# Trạng thái: tên -> (máy chủ, các bước dựng, nghĩa). Texture đang xét là texture 0, trừ X (tay cầm của bộ vẽ khác, trùng số ô).
STATES = {
    'N': ('none', [], '`Context` không có bộ vẽ'),
    'H0': ('headless', [], 'headless chưa tạo bộ vẽ'),
    'P': ('window', [NEW], 'lần tạo đang chờ, chưa qua khung nào'),
    'PU': ('window', READY + [UP], 'đã `Ready`, đã qua một khung, có cập nhật chờ'),
    'R': ('window', READY, '`Ready`, đã qua một khung'),
    'F': ('window', [('create', 'Validation'), TURN, FRAME], '`Failed`, đã qua một khung'),
    'D0': ('window', [NEW, KILL], 'sinh và huỷ giữa hai khung'),
    'D': ('window', READY + [KILL], 'đã huỷ, chưa có submit nào sau lần huỷ'),
    'DG': ('window', READY + [KILL, FRAME, DONE], 'đã huỷ, GPU đã xong và đã báo submit sau lần huỷ, engine chưa rút tiến độ'),
    'X': ('window', READY, 'tay cầm của bộ vẽ khác, trùng số ô với một texture sống ở đây'),
    'L': ('window', READY + [LOSE], 'mất device sau khi `Ready`, engine chưa ghi nhận'),
    'LP': ('window', [NEW, LOSE], 'mất device khi lần tạo đang chờ, engine chưa ghi nhận'),
    'LD': ('window', READY + [KILL, LOSE], 'đã huỷ rồi mất device, engine chưa ghi nhận'),
    # Trạng thái phụ: chỉ có ở vài hàng, không nằm trong bảng trạng thái × thao tác.
    'E': ('window', [], 'bộ vẽ chưa có texture nào'),
    'PV': ('window', READY + [('update', 0, 'Validation')], 'cập nhật chờ đã hỏng `Validation`'),
    'PE': ('window', [('create', 'Validation')], 'lần tạo chờ đã hỏng `Validation`, engine chưa phân giải'),
    'PC': ('window', READY + [UP] * CAP, 'đủ trần thao tác chờ'),
    'B': ('window', [NEW] * 3 + [TURN, FRAME], 'đầy ngân sách, không có byte chờ'),
    'BD': ('window', [NEW] * 3 + [TURN, FRAME, KILL], 'đầy ngân sách, byte chờ đủ bù, GPU chưa xong'),
    'BG': ('window', [NEW] * 3 + [TURN, FRAME, KILL, FRAME, DONE], 'như BD, GPU đã xong'),
    'BS': ('window', [NEW] * 3 + [TURN, FRAME, KILL, ('budget', SMALL), TURN, FRAME],
           'riêng texture sống đã đầy ngân sách, còn byte chờ, GPU chưa xong'),
    'BSG': ('window', [NEW] * 3 + [TURN, FRAME, KILL, ('budget', SMALL), TURN, FRAME, DONE], 'như BS, GPU đã xong'),
    'Po': ('offscreen', [NEW], 'P trên offscreen'),
    'Fo': ('offscreen', [('create', 'Validation')], 'lần tạo chờ đã hỏng `Validation`, offscreen'),
    'Do': ('offscreen', READY + [KILL], 'D trên offscreen'),
    'LPo': ('offscreen', [NEW, LOSE], 'LP trên offscreen'),
}
BASE = ['N', 'H0', 'P', 'PU', 'R', 'F', 'D0', 'D', 'DG', 'X', 'L', 'LP', 'LD']  # mọi thao tác phải có ô ở mọi trạng thái này
OPS = {'create': '`create`', 'create_blocking': '`create_blocking`', 'update': '`update`',
       'update_blocking': '`update_blocking`', 'destroy': '`destroy`', 'read': 'hàm đọc', 'turn': 'lượt phát',
       'frame': 'lần thử vẽ', 'gpu_done': 'GPU xong', 'lose': 'mất device'}
ENGINE_OPS = ('frame', 'gpu_done', 'lose')
# Ô không có trong bảng: chưa có bộ vẽ thì không có việc GPU; device chỉ mất một lần. Khung đầu ở H0 dựng bộ vẽ (H1), nên
# không phải một ô của H0: các chuỗi headless của model.py kiểm nó.
ABSENT = {(s, op) for s in ('N', 'H0') for op in ENGINE_OPS} | {(s, 'lose') for s in ('L', 'LP', 'LD')}

# Kết quả một ô. `status`: điều `texture_status` trả sau đó (None: không có tay cầm). `rev`: revision thêm (None: tay cầm chết
# hay không có). `damage`: số mục chờ thêm. `live`, `pending`: byte thêm. `noted`: engine đã ghi nhận mất device chưa (None:
# device còn). `waits`: số lần chờ GPU. `event`: trạng thái báo cho texture này ở lượt phát kế tiếp (hay ở chính lượt đó).
Out = namedtuple('Out', 'result status rev damage live pending noted event waits')
Row = namedtuple('Row', 'ops fault states out test')

# `Err(Device)`: không có bộ vẽ, hay validation. Mất device luôn là `Err(DeviceLost)`, ở mọi lời gọi.
DEV, LOST = 'Err(Device)', 'Err(DeviceLost)'
GONE, BUDGET = 'Err(InvalidHandle)', 'Err(Budget)'
YES, NO = True, False


def out(result, status, rev=None, damage=0, live=0, pending=0, noted=None, event=None, waits=0):
    return Out(result, status, rev, damage, live, pending, noted, event, waits)


# Test kiểm từng hàng
T_NONE = 'context_without_renderer_refuses_every_texture_call'
T_LAZY = 'headless_first_resource_call_creates_the_renderer'
T_QUERY = 'headless_queries_do_not_create_the_renderer'
T_MATRIX = 'texture_call_matrix_matches_the_contract'
T_NOTED = 'device_loss_is_noted_only_by_the_listed_calls'
T_EVENT = 'headless_sends_one_event_per_transition'
T_IDLE_TURN = 'turn_without_a_renderer_sends_nothing'
T_SILENT = 'destroy_while_pending_sends_no_event'
T_LOST_EVENT = 'device_loss_reports_pending_textures_once'
T_TURN_BYTES = 'turn_returns_finished_texture_bytes'
T_TAKE = 'window_attempt_settles_then_takes_damage'
T_WINDOW_BYTES = 'window_gpu_returns_texture_bytes_without_waiting'
T_DONE = 'completed_bytes_stay_pending_until_drained'
T_POLL = 'create_polls_before_it_waits'
T_STATUS = 'offscreen_texture_status_follows_the_contract'
T_ERRORS = 'offscreen_blocking_errors_leave_the_listed_state'
T_FIRST = 'offscreen_device_loss_keeps_recorded_failures'
T_RENDER = 'offscreen_render_queues_reports'
T_RENDER_LOST = 'offscreen_flush_after_device_loss'
T_CYCLES = 'offscreen_texture_create_destroy_cycles_return_every_byte'

FV, FO, FL = 'Failed(Validation)', 'Failed(OutOfMemory)', 'Failed(DeviceLost)'
BOTH_CREATE, BOTH_UPDATE = ('create', 'create_blocking'), ('update', 'update_blocking')


def row(ops, states, result, test, fault=None):
    return Row((ops,) if isinstance(ops, str) else ops, fault, states.split(), result, test)


ROWS = [
    # Không có bộ vẽ
    row(BOTH_CREATE, 'N', out(DEV, None), T_NONE),
    row(BOTH_UPDATE + ('destroy', 'read'), 'N', out(DEV, DEV), T_NONE),
    row('turn', 'N', out(None, DEV), T_IDLE_TURN),
    row('create', 'H0', out('Ok', 'Pending', 1, 1, SIZE, event='Ready'), T_LAZY),
    row('create_blocking', 'H0', out('Ok', 'Ready', 1, 1, SIZE, event='Ready'), T_LAZY),
    row(BOTH_UPDATE + ('destroy', 'read'), 'H0', out(GONE, GONE), T_QUERY),
    row('turn', 'H0', out(None, GONE), T_IDLE_TURN),
    # Tạo
    row('create', 'P PU R F D0 D DG X', out('Ok', 'Pending', 1, 1, SIZE, event='Ready'), T_MATRIX),
    row('create_blocking', 'P PU R F D0 D DG X', out('Ok', 'Ready', 1, 1, SIZE, event='Ready'), T_MATRIX),
    row(BOTH_CREATE, 'L LP', out(LOST, None, noted=YES), T_NOTED),
    row(BOTH_CREATE, 'LD', out(LOST, None, pending=-SIZE, noted=YES), T_NOTED),
    row('create', 'E', out('Ok', 'Pending', 1, 1, SIZE, event=FO), T_STATUS, 'OutOfMemory'),
    row('create', 'E', out('Ok', 'Pending', 1, 1, SIZE, event=FV), T_STATUS, 'Validation'),
    row('create', 'E', out('Ok', LOST, 1, 1, SIZE, noted=NO, event=FL), T_FIRST, 'DeviceLost'),
    row('create_blocking', 'E', out(BUDGET, None, pending=SIZE), T_ERRORS, 'OutOfMemory'),
    row('create_blocking', 'E', out(DEV, None, pending=SIZE), T_ERRORS, 'Validation'),
    row('create_blocking', 'E', out(LOST, None, noted=YES), T_ERRORS, 'DeviceLost'),
    # Tạo khi thiếu ngân sách
    row(BOTH_CREATE, 'B', out(BUDGET, None), T_ERRORS),
    row('create', 'BD', out('Ok', 'Pending', 1, 1, SIZE, -SIZE, event='Ready', waits=1), T_POLL),
    row('create', 'BG', out('Ok', 'Pending', 1, 1, SIZE, -SIZE, event='Ready'), T_POLL),
    row('create', 'BS', out(BUDGET, None), T_POLL),
    row('create', 'BSG', out(BUDGET, None, pending=-SIZE), T_POLL),
    # Cập nhật
    row('update', 'P PU R', out('Ok', 'Pending', 1, 1, event='Ready'), T_MATRIX),
    row('update_blocking', 'P PU R', out('Ok', 'Ready', 1, 1, event='Ready'), T_MATRIX),
    row(BOTH_UPDATE, 'F', out(GONE, FV, 0), T_MATRIX),
    row(BOTH_UPDATE, 'D0 D DG X', out(GONE, GONE), T_MATRIX),
    row(BOTH_UPDATE, 'L', out(LOST, LOST, 0, noted=YES), T_NOTED),
    row(BOTH_UPDATE, 'LP', out(LOST, LOST, 0, noted=YES, event=FL), T_NOTED),
    row(BOTH_UPDATE, 'LD', out(LOST, LOST, pending=-SIZE, noted=YES), T_NOTED),
    row(BOTH_UPDATE, 'PC', out(BUDGET, 'Pending', 0, event='Ready'), T_ERRORS),
    row('update', 'R', out('Ok', 'Pending', 1, 1, event=FO), T_STATUS, 'OutOfMemory'),
    row('update', 'R', out('Ok', 'Pending', 1, 1, event=FV), T_STATUS, 'Validation'),
    row('update', 'R', out('Ok', LOST, 1, 1, noted=NO, event=FL), T_FIRST, 'DeviceLost'),
    row('update_blocking', 'R', out(BUDGET, FO, 2, 2, event=FO), T_ERRORS, 'OutOfMemory'),
    row('update_blocking', 'R', out(DEV, FV, 2, 2, event=FV), T_ERRORS, 'Validation'),
    row('update_blocking', 'R', out(LOST, LOST, 2, 2, noted=YES, event=FL), T_ERRORS, 'DeviceLost'),
    row('update_blocking', 'PV', out(DEV, FV, 2, 2, event=FV), T_ERRORS),
    # Huỷ
    row('destroy', 'P', out('Ok', GONE, None, -1, -SIZE, SIZE), T_MATRIX),
    row('destroy', 'PU R F', out('Ok', GONE, None, 1, -SIZE, SIZE), T_MATRIX),
    row('destroy', 'D0 D DG X', out(GONE, GONE), T_MATRIX),
    row('destroy', 'L', out('Ok', LOST, None, 1, -SIZE, noted=YES), T_NOTED),
    row('destroy', 'LP', out('Ok', LOST, None, -1, -SIZE, noted=YES), T_NOTED),
    row('destroy', 'LD', out(GONE, LOST, noted=NO), T_NOTED),
    # Hàm đọc: `texture_status`, `texture_info`, thống kê
    row('read', 'P PU', out('Pending', 'Pending', 0, event='Ready'), T_MATRIX),
    row('read', 'R', out('Ready', 'Ready', 0), T_MATRIX),
    row('read', 'F', out(FV, FV, 0), T_MATRIX),
    row('read', 'D0 D DG X', out(GONE, GONE), T_MATRIX),
    row('read', 'L', out(LOST, LOST, 0, noted=NO), T_NOTED),
    row('read', 'LP', out(LOST, LOST, 0, noted=NO, event=FL), T_NOTED),
    row('read', 'LD', out(LOST, LOST, noted=NO), T_NOTED),
    # Lượt phát
    row('turn', 'P PU', out(None, 'Ready', 0, event='Ready'), T_EVENT),
    row('turn', 'R', out(None, 'Ready', 0), T_EVENT),
    row('turn', 'F', out(None, FV, 0), T_EVENT),
    row('turn', 'D0 D X', out(None, GONE), T_SILENT),
    row('turn', 'DG', out(None, GONE, pending=-SIZE), T_TURN_BYTES),
    row('turn', 'L', out(None, LOST, 0, noted=YES), T_LOST_EVENT),
    row('turn', 'LP', out(None, LOST, 1, 1, noted=YES, event=FL), T_LOST_EVENT),
    row('turn', 'LD', out(None, LOST, pending=-SIZE, noted=YES), T_LOST_EVENT),
    # Lần thử vẽ: mọi máy chủ phân giải trước, rồi mới lấy damage (D3)
    row('frame', 'P PU', out(None, 'Ready', 0, -1, event='Ready'), T_TAKE),
    row('frame', 'PE PV', out(None, FV, 1, -1, event=FV), T_TAKE),
    row('frame', 'R', out(None, 'Ready', 0), T_TAKE),
    row('frame', 'F', out(None, FV, 0), T_TAKE),
    row('frame', 'D0 X', out(None, GONE), T_WINDOW_BYTES),
    row('frame', 'D', out(None, GONE, None, -1), T_WINDOW_BYTES),
    row('frame', 'DG', out(None, GONE, pending=-SIZE), T_WINDOW_BYTES),
    row('frame', 'L', out(None, LOST, 0, noted=YES), T_NOTED),
    row('frame', 'LP', out(None, LOST, 1, -1, noted=YES, event=FL), T_NOTED),
    row('frame', 'LD', out(None, LOST, None, -1, pending=-SIZE, noted=YES), T_NOTED),
    row('frame', 'Po', out(None, 'Ready', 0, -1, event='Ready'), T_RENDER),
    row('frame', 'Fo', out(None, FV, 1, -1, event=FV), T_RENDER),
    row('frame', 'Do', out(None, GONE, None, -1, pending=-SIZE), T_CYCLES),
    row('frame', 'LPo', out(None, LOST, 1, -1, noted=YES, event=FL), T_RENDER_LOST),
    # Sự việc bên ngoài, engine chưa biết
    row('gpu_done', 'P PU', out(None, 'Pending', 0, event='Ready'), T_DONE),
    row('gpu_done', 'R', out(None, 'Ready', 0), T_DONE),
    row('gpu_done', 'F', out(None, FV, 0), T_DONE),
    row('gpu_done', 'D0 D DG X', out(None, GONE), T_DONE),
    row('gpu_done', 'L', out(None, LOST, 0, noted=NO), T_NOTED),
    row('gpu_done', 'LP', out(None, LOST, 0, noted=NO, event=FL), T_NOTED),
    row('gpu_done', 'LD', out(None, LOST, noted=NO), T_NOTED),
    row('lose', 'P PU', out(None, LOST, 0, noted=NO, event=FL), T_NOTED),
    row('lose', 'R F', out(None, LOST, 0, noted=NO), T_NOTED),
    row('lose', 'D0 D DG X', out(None, LOST, noted=NO), T_NOTED),
]


def cells(rows=ROWS):
    """Mọi ô: (thao tác, lỗi, trạng thái, hàng)."""
    return [(op, r.fault, s, r) for r in rows for op in r.ops for s in r.states]


def coverage_problems(rows=ROWS):
    """Không ô nào trùng; mọi thao tác KHÔNG lỗi tiêm × trạng thái chính đều có ô; mọi trạng thái có ít nhất một hàng.
    Không biết khi thiếu một hàng có lỗi tiêm, hay một thao tác ở trạng thái phụ."""
    seen, bad = set(), []
    for op, fault, s, _r in cells(rows):
        if (op, fault, s) in seen:
            bad.append('hợp đồng: trùng ô %s × %s (%s)' % (s, op, fault))
        if (s, op) in ABSENT:
            bad.append('hợp đồng: ô %s × %s không tồn tại' % (s, op))
        seen.add((op, fault, s))
    bad += ['hợp đồng: thiếu ô %s × %s' % (s, op) for s in BASE for op in OPS
            if (op, None, s) not in seen and (s, op) not in ABSENT]
    return bad + ['hợp đồng: trạng thái %s không có hàng nào' % s for s in STATES if s not in {c[2] for c in seen_cells(rows)}]


def seen_cells(rows):
    return [(op, fault, s) for op, fault, s, _r in cells(rows)]
