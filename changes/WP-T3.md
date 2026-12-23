# WP-T3: Texture API trong `Context` (kế hoạch, BƯỚC 0)

ENGINE-FX-PLAN hàng WP-T3. Nguồn: ADR 0013 (QĐ-5, QĐ-6, QĐ-8..QĐ-10, 4.1, V7–V10, V13, V15, V16), ADR 0014
mục 5.3, ADR 0015 (QĐ-5, QĐ-13), ADR 0018 (QĐ-9, QĐ-13), `changes/WP-T2.md` mục 8. Mã đọc bằng Strix ở
`4214f36`; đường dẫn không ghi gốc nằm trong `crates/macon-engine/src/`. Mục 1 giữ nguyên số dòng và tên hàm ở `4214f36` (mã trước WP này);
từ mục 2 trở đi neo mã theo nhánh t3g. Đã làm: t3a–t3g (mục 15).

KHÔNG làm: `Primitive::Image`, `images_skipped`, `PixelRegion` công khai (WP-IMG); `TargetPool`/RT1; trường
thống kê mới (WP-T4); `create_render_texture`; nâng trần 8192.

Các bảng giữa `<!-- gen:… -->` do `changes/WP-T3-model/check_plan.py --write` sinh; không sửa tay. Hậu điều kiện và vòng đời
texture có **một** nguồn: `changes/WP-T3-model/contract.py`. Phần văn chỉ nêu quy tắc và lý do; khi văn và bảng lệch nhau thì
bảng đúng.

## 1. Hiện trạng và năm lỗ hổng phải đóng

`OffscreenRenderer` đã có tạo, cập nhật, huỷ, `texture_info` và `max_texture_dimension` (WP-T2). Đường cửa sổ có
kho nhưng chưa gọi được. Đọc mã cho thấy nối thẳng API vào `Context` là sai ở năm chỗ:

| # | Lỗ hổng | Bằng chứng | Đóng ở |
|---|---|---|---|
| G-1 | Cửa sổ không bao giờ công bố kết quả: texture ở `Pending` mãi. Offscreen công bố rồi **bỏ** danh sách chuyển trạng thái | `publish_textures` (`gpu/context.rs:817`) chỉ được gọi ở `offscreen.rs:477`, kết quả vào `_published`; `Renderer::render` (`gpu/surface.rs:188`) không gọi | t3b, t3f |
| G-2 | Cửa sổ không bao giờ báo "GPU xong": byte của texture đã huỷ nằm mãi ở `pending_release`, vẫn tính vào trần, tới khi một lần tạo thiếu chỗ phải chờ GPU (tối đa 10 s, trên luồng UI). `upload_pending` cũng không bao giờ giảm: cửa sổ chỉ cập nhật texture, không huỷ gì, vẫn chờ GPU sau mỗi 64 MiB đã ghi, dù GPU đã chép xong từ lâu | `gpu_idle` (`gpu/textures.rs:404`) chỉ được gọi ở `offscreen.rs:556` và trong `reclaim` (`gpu/textures.rs:245`); ngoài `gpu_idle`, chỉ lần chờ ở `make_room_for_upload` (`gpu/textures.rs:593`) đặt lại `upload_pending` | t3c |
| G-3 | Phân giải kết quả mà không vẽ khung làm bản ghi damage lớn không trần. Hôm nay trần đến từ `MAX_OUTSTANDING_OPS`, chỉ đúng vì phân giải và lấy damage luôn đi cùng nhau | `publish` (`gpu/textures.rs:383`) làm cả hai; `record` (`graphics/texture.rs:707`) thêm một mục mỗi lần đổi revision | t3b |
| G-4 | Headless tạo bộ vẽ lười trong lúc `Context` đang mượn `&mut` sổ bộ nhớ, còn `attach_memory` cần chính sổ đó | `Driver::draw_frame` (`headless.rs:1293`) gọi `attach_memory(&self.memory)`; `Context` giữ `memory` (`runtime/context.rs:24`) | t3e |
| G-5 | Phát sự kiện texture qua `dispatch_follow_ups` là đệ quy: ứng dụng cập nhật texture trong mỗi `TextureStatus` làm tràn ngăn xếp | `Runner::dispatch_event` (`platform/mod.rs:272`) tự gọi lại chính nó cho sự kiện theo sau | t3f |

## 2. Mục công khai

Chữ ký chép từ ADR 0013 mục 4.1; `check_plan.py` so từng chữ ký (tên, tham số, kiểu trả về; không so từ khoá `pub`) với văn bản ADR. Không có mục `pub` nào ngoài ADR.
`flush_resources` chỉ có trên `OffscreenRenderer` (ADR không đặt nó trên `Context`). Các kiểu `TextureHandle`,
`TextureStatus`, `TextureFailure`, `TextureInfo` đã công khai từ WP-T1/T2.

<!-- gen:counts -->
Cho Beta, số mục `pub` mới: WP-T3 13, WP-T4 3; test mới: WP-T3 72 (gồm 13 doctest), WP-T4 6. Sau Beta thêm 2 mục, 2 test.
<!-- /gen -->

<!-- gen:items-t3 -->
| Mục `pub` mới | Nguồn | Bước giao | Bước dùng đầu tiên | Trước bước giao, test dùng |
|---|---|---|---|---|
| `OffscreenRenderer::texture_status` | ADR 0013 4.1 | t3d | t3d | `TextureStore::status` |
| `OffscreenRenderer::flush_resources` | ADR 0013 4.1 | t3d | t3d | `Gpu::settle_textures` |
| `OffscreenRenderer::create_texture_blocking` | ADR 0013 4.1 | t3d | t3d | `Gpu::settle_textures` |
| `OffscreenRenderer::update_texture_blocking` | ADR 0013 4.1 | t3d | t3d | `Gpu::settle_textures` |
| `PlatformEvent::TextureStatus` | ADR 0013 4.1 | t3f | t3f | `Gpu::next_texture_report` |
| `Context::create_texture` | ADR 0013 4.1 | t3g | t3g | `Context::service` |
| `Context::update_texture` | ADR 0013 4.1 | t3g | t3g | `Context::service` |
| `Context::destroy_texture` | ADR 0013 4.1 | t3g | t3g | `Context::service` |
| `Context::texture_info` | ADR 0013 4.1 | t3g | t3g | `Context::service` |
| `Context::texture_status` | ADR 0013 4.1 | t3g | t3g | `Context::service` |
| `Context::max_texture_dimension` | ADR 0013 4.1 | t3g | t3g | `Context::service` |
| `Context::create_texture_blocking` | ADR 0013 4.1 | t3g | t3g | `Context::service` |
| `Context::update_texture_blocking` | ADR 0013 4.1 | t3g | t3g | `Context::service` |
<!-- /gen -->

- **Lỗi:** mất device luôn là `Error::DeviceLost`, ở mọi lời gọi, kể cả bản blocking. `Error::Device` chỉ còn cho `Context` không có bộ
  vẽ và lỗi validation. Bản blocking đổi `OutOfMemory` ⇒ `Budget`, `Validation` ⇒ `Device`, `DeviceLost` ⇒ `DeviceLost`. WP này không tự
  thêm biến thể: một PR riêng thêm nó cho cả engine, sau khi ADR được sửa (mục 9 và 12).
- **wasm32:** bốn hàm `*_blocking` có `cfg(not(target_arch = "wasm32"))`, kể cả phương thức trait tương ứng; tài liệu
  mở đầu bằng `Native-only, blocking`.
- **Tài liệu:** mỗi phương thức có `///` tiếng Việt, mục lỗi, và doctest `no_run`.

## 3. Kiểm kê: trạng thái × thao tác × kết quả

### 3.1 Trạng thái

"Lượt phát" là lúc engine phân giải kết quả và phát sự kiện (mục 4.2). Đầu mỗi lần thử vẽ cũng phân giải, nhưng không phát (D3). Hàng "không" ở cột cuối là trạng thái phụ, chỉ dùng cho vài
hàng của 3.3.

<!-- gen:states -->
| Trạng thái | Máy chủ | Nghĩa | Dựng bằng | Đủ mọi thao tác |
|---|---|---|---|---|
| **N** | none | `Context` không có bộ vẽ | không | có |
| **H0** | headless | headless chưa tạo bộ vẽ | không | có |
| **P** | cửa sổ | lần tạo đang chờ, chưa qua khung nào | `create` | có |
| **PU** | cửa sổ | đã `Ready`, đã qua một khung, có cập nhật chờ | `create` → `turn` → `frame` → `update(0)` | có |
| **R** | cửa sổ | `Ready`, đã qua một khung | `create` → `turn` → `frame` | có |
| **F** | cửa sổ | `Failed`, đã qua một khung | `create(Validation)` → `turn` → `frame` | có |
| **D0** | cửa sổ | sinh và huỷ giữa hai khung | `create` → `destroy(0)` | có |
| **D** | cửa sổ | đã huỷ, chưa có submit nào sau lần huỷ | `create` → `turn` → `frame` → `destroy(0)` | có |
| **DG** | cửa sổ | đã huỷ, GPU đã xong và đã báo submit sau lần huỷ, engine chưa rút tiến độ | `create` → `turn` → `frame` → `destroy(0)` → `frame` → `gpu_done` | có |
| **X** | cửa sổ | tay cầm của bộ vẽ khác, trùng số ô với một texture sống ở đây | `create` → `turn` → `frame` | có |
| **L** | cửa sổ | mất device sau khi `Ready`, engine chưa ghi nhận | `create` → `turn` → `frame` → `lose` | có |
| **LP** | cửa sổ | mất device khi lần tạo đang chờ, engine chưa ghi nhận | `create` → `lose` | có |
| **LD** | cửa sổ | đã huỷ rồi mất device, engine chưa ghi nhận | `create` → `turn` → `frame` → `destroy(0)` → `lose` | có |
| **E** | cửa sổ | bộ vẽ chưa có texture nào | không | không |
| **PV** | cửa sổ | cập nhật chờ đã hỏng `Validation` | `create` → `turn` → `frame` → `update(0, Validation)` | không |
| **PE** | cửa sổ | lần tạo chờ đã hỏng `Validation`, engine chưa phân giải | `create(Validation)` | không |
| **PC** | cửa sổ | đủ trần thao tác chờ | `create` → `turn` → `frame` → `update(0)` → `update(0)` → `update(0)` | không |
| **B** | cửa sổ | đầy ngân sách, không có byte chờ | `create` → `create` → `create` → `turn` → `frame` | không |
| **BD** | cửa sổ | đầy ngân sách, byte chờ đủ bù, GPU chưa xong | `create` → `create` → `create` → `turn` → `frame` → `destroy(0)` | không |
| **BG** | cửa sổ | như BD, GPU đã xong | `create` → `create` → `create` → `turn` → `frame` → `destroy(0)` → `frame` → `gpu_done` | không |
| **BS** | cửa sổ | riêng texture sống đã đầy ngân sách, còn byte chờ, GPU chưa xong | `create` → `create` → `create` → `turn` → `frame` → `destroy(0)` → `budget(8)` → `turn` → `frame` | không |
| **BSG** | cửa sổ | như BS, GPU đã xong | `create` → `create` → `create` → `turn` → `frame` → `destroy(0)` → `budget(8)` → `turn` → `frame` → `gpu_done` | không |
| **Po** | offscreen | P trên offscreen | `create` | không |
| **Fo** | offscreen | lần tạo chờ đã hỏng `Validation`, offscreen | `create(Validation)` | không |
| **Do** | offscreen | D trên offscreen | `create` → `turn` → `frame` → `destroy(0)` | không |
| **LPo** | offscreen | LP trên offscreen | `create` → `lose` | không |
<!-- /gen -->

### 3.2 Kết quả lời gọi

Đọc nhanh; là phép chiếu của bảng 3.3, không có thông tin riêng.

<!-- gen:matrix -->
| Trạng thái | `create` | `create_blocking` | `update` | `update_blocking` | `destroy` | hàm đọc | lượt phát |
|---|---|---|---|---|---|---|---|
| **N** | `Err(Device)` | `Err(Device)` | `Err(Device)` | `Err(Device)` | `Err(Device)` | `Err(Device)` | không sự kiện |
| **H0** | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Err(InvalidHandle)` | không sự kiện |
| **P** | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Ok` | `Pending` | sự kiện `Ready` |
| **PU** | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Ok` | `Pending` | sự kiện `Ready` |
| **R** | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Ok` | `Ready` | không sự kiện |
| **F** | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Ok` | `Failed(Validation)` | không sự kiện |
| **D0** | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Err(InvalidHandle)` | không sự kiện |
| **D** | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Err(InvalidHandle)` | không sự kiện |
| **DG** | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Err(InvalidHandle)` | không sự kiện |
| **X** | `Ok`, `Pending`, revision +1 | `Ok`, `Ready`, revision +1 | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Err(InvalidHandle)` | `Err(InvalidHandle)` | không sự kiện |
| **L** | `Err(DeviceLost)` | `Err(DeviceLost)` | `Err(DeviceLost)` | `Err(DeviceLost)` | `Ok` | `Err(DeviceLost)` | không sự kiện |
| **LP** | `Err(DeviceLost)` | `Err(DeviceLost)` | `Err(DeviceLost)` | `Err(DeviceLost)` | `Ok` | `Err(DeviceLost)` | sự kiện `Failed(DeviceLost)` |
| **LD** | `Err(DeviceLost)` | `Err(DeviceLost)` | `Err(DeviceLost)` | `Err(DeviceLost)` | `Err(InvalidHandle)` | `Err(DeviceLost)` | không sự kiện |
<!-- /gen -->

### 3.3 Hậu điều kiện đầy đủ

Mỗi hàng là kỳ vọng **viết tay**; `Machine` và `Oracle` của mô hình phải khớp từng ô, mỗi bên một lượt (mục 6). Các cột số là
**thay đổi** so với ngay trước thao tác. "Texture" là texture đang xét; với hàm tạo là texture mới. "Sự kiện" là sự kiện của
texture đó ở lượt phát kế tiếp, hoặc ở chính lượt đó. Hàng của test đứng trước t3f đọc cột này qua `Gpu::next_texture_report` hoặc
`flush_resources`. "Kiểm bằng": mã test ở mục 7, bước, và nơi đặt test; `check_plan.py` kiểm rằng bước đó đã có mọi thứ hàng cần.

<!-- gen:rows -->
| Thao tác | Trạng thái | Kết quả | `texture_status` sau đó | Revision | Damage (mục) | Byte sống | Byte chờ | Đã ghi nhận mất device | Lần chờ GPU | Sự kiện | Kiểm bằng |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `create`, `create_blocking` | N | `Err(Device)` | không có tay cầm | — | 0 | 0 | 0 | — | 0 | không | T28, t3e, trong crate |
| `update`, `update_blocking`, `destroy`, hàm đọc | N | `Err(Device)` | `Err(Device)` | — | 0 | 0 | 0 | — | 0 | không | T28, t3e, trong crate |
| lượt phát | N | — | `Err(Device)` | — | 0 | 0 | 0 | — | 0 | không | T45, t3f, trong crate |
| `create` | H0 | `Ok` | `Pending` | +1 | +1 | +cỡ texture | 0 | — | 0 | `Ready` | T31, t3e, trong crate |
| `create_blocking` | H0 | `Ok` | `Ready` | +1 | +1 | +cỡ texture | 0 | — | 0 | `Ready` | T31, t3e, trong crate |
| `update`, `update_blocking`, `destroy`, hàm đọc | H0 | `Err(InvalidHandle)` | `Err(InvalidHandle)` | — | 0 | 0 | 0 | — | 0 | không | T32, t3e, trong crate |
| lượt phát | H0 | — | `Err(InvalidHandle)` | — | 0 | 0 | 0 | — | 0 | không | T45, t3f, trong crate |
| `create` | P PU R F D0 D DG X | `Ok` | `Pending` | +1 | +1 | +cỡ texture | 0 | — | 0 | `Ready` | T30, t3e, trong crate |
| `create_blocking` | P PU R F D0 D DG X | `Ok` | `Ready` | +1 | +1 | +cỡ texture | 0 | — | 0 | `Ready` | T30, t3e, trong crate |
| `create`, `create_blocking` | L LP | `Err(DeviceLost)` | không có tay cầm | — | 0 | 0 | 0 | có | 0 | không | T25, t3d, trong crate |
| `create`, `create_blocking` | LD | `Err(DeviceLost)` | không có tay cầm | — | 0 | 0 | −cỡ texture | có | 0 | không | T25, t3d, trong crate |
| `create` (`OutOfMemory`) | E | `Ok` | `Pending` | +1 | +1 | +cỡ texture | 0 | — | 0 | `Failed(OutOfMemory)` | T20, t3d, trong crate |
| `create` (`Validation`) | E | `Ok` | `Pending` | +1 | +1 | +cỡ texture | 0 | — | 0 | `Failed(Validation)` | T20, t3d, trong crate |
| `create` (`DeviceLost`) | E | `Ok` | `Err(DeviceLost)` | +1 | +1 | +cỡ texture | 0 | **không** | 0 | `Failed(DeviceLost)` | T26, t3d, trong crate |
| `create_blocking` (`OutOfMemory`) | E | `Err(Budget)` | không có tay cầm | — | 0 | 0 | +cỡ texture | — | 0 | không | T24, t3d, trong crate |
| `create_blocking` (`Validation`) | E | `Err(Device)` | không có tay cầm | — | 0 | 0 | +cỡ texture | — | 0 | không | T24, t3d, trong crate |
| `create_blocking` (`DeviceLost`) | E | `Err(DeviceLost)` | không có tay cầm | — | 0 | 0 | 0 | có | 0 | không | T24, t3d, trong crate |
| `create`, `create_blocking` | B | `Err(Budget)` | không có tay cầm | — | 0 | 0 | 0 | — | 0 | không | T24, t3d, trong crate |
| `create` | BD | `Ok` | `Pending` | +1 | +1 | +cỡ texture | −cỡ texture | — | 1 | `Ready` | T15, t3c, trong crate |
| `create` | BG | `Ok` | `Pending` | +1 | +1 | +cỡ texture | −cỡ texture | — | 0 | `Ready` | T15, t3c, trong crate |
| `create` | BS | `Err(Budget)` | không có tay cầm | — | 0 | 0 | 0 | — | 0 | không | T15, t3c, trong crate |
| `create` | BSG | `Err(Budget)` | không có tay cầm | — | 0 | 0 | −cỡ texture | — | 0 | không | T15, t3c, trong crate |
| `update` | P PU R | `Ok` | `Pending` | +1 | +1 | 0 | 0 | — | 0 | `Ready` | T30, t3e, trong crate |
| `update_blocking` | P PU R | `Ok` | `Ready` | +1 | +1 | 0 | 0 | — | 0 | `Ready` | T30, t3e, trong crate |
| `update`, `update_blocking` | F | `Err(InvalidHandle)` | `Failed(Validation)` | 0 | 0 | 0 | 0 | — | 0 | không | T30, t3e, trong crate |
| `update`, `update_blocking` | D0 D DG X | `Err(InvalidHandle)` | `Err(InvalidHandle)` | — | 0 | 0 | 0 | — | 0 | không | T30, t3e, trong crate |
| `update`, `update_blocking` | L | `Err(DeviceLost)` | `Err(DeviceLost)` | 0 | 0 | 0 | 0 | có | 0 | không | T25, t3d, trong crate |
| `update`, `update_blocking` | LP | `Err(DeviceLost)` | `Err(DeviceLost)` | 0 | 0 | 0 | 0 | có | 0 | `Failed(DeviceLost)` | T25, t3d, trong crate |
| `update`, `update_blocking` | LD | `Err(DeviceLost)` | `Err(DeviceLost)` | — | 0 | 0 | −cỡ texture | có | 0 | không | T25, t3d, trong crate |
| `update`, `update_blocking` | PC | `Err(Budget)` | `Pending` | 0 | 0 | 0 | 0 | — | 0 | `Ready` | T24, t3d, trong crate |
| `update` (`OutOfMemory`) | R | `Ok` | `Pending` | +1 | +1 | 0 | 0 | — | 0 | `Failed(OutOfMemory)` | T20, t3d, trong crate |
| `update` (`Validation`) | R | `Ok` | `Pending` | +1 | +1 | 0 | 0 | — | 0 | `Failed(Validation)` | T20, t3d, trong crate |
| `update` (`DeviceLost`) | R | `Ok` | `Err(DeviceLost)` | +1 | +1 | 0 | 0 | **không** | 0 | `Failed(DeviceLost)` | T26, t3d, trong crate |
| `update_blocking` (`OutOfMemory`) | R | `Err(Budget)` | `Failed(OutOfMemory)` | +2 | +2 | 0 | 0 | — | 0 | `Failed(OutOfMemory)` | T24, t3d, trong crate |
| `update_blocking` (`Validation`) | R | `Err(Device)` | `Failed(Validation)` | +2 | +2 | 0 | 0 | — | 0 | `Failed(Validation)` | T24, t3d, trong crate |
| `update_blocking` (`DeviceLost`) | R | `Err(DeviceLost)` | `Err(DeviceLost)` | +2 | +2 | 0 | 0 | có | 0 | `Failed(DeviceLost)` | T24, t3d, trong crate |
| `update_blocking` | PV | `Err(Device)` | `Failed(Validation)` | +2 | +2 | 0 | 0 | — | 0 | `Failed(Validation)` | T24, t3d, trong crate |
| `destroy` | P | `Ok` | `Err(InvalidHandle)` | — | −1 | −cỡ texture | +cỡ texture | — | 0 | không | T30, t3e, trong crate |
| `destroy` | PU R F | `Ok` | `Err(InvalidHandle)` | — | +1 | −cỡ texture | +cỡ texture | — | 0 | không | T30, t3e, trong crate |
| `destroy` | D0 D DG X | `Err(InvalidHandle)` | `Err(InvalidHandle)` | — | 0 | 0 | 0 | — | 0 | không | T30, t3e, trong crate |
| `destroy` | L | `Ok` | `Err(DeviceLost)` | — | +1 | −cỡ texture | 0 | có | 0 | không | T25, t3d, trong crate |
| `destroy` | LP | `Ok` | `Err(DeviceLost)` | — | −1 | −cỡ texture | 0 | có | 0 | không | T25, t3d, trong crate |
| `destroy` | LD | `Err(InvalidHandle)` | `Err(DeviceLost)` | — | 0 | 0 | 0 | **không** | 0 | không | T25, t3d, trong crate |
| hàm đọc | P PU | `Pending` | `Pending` | 0 | 0 | 0 | 0 | — | 0 | `Ready` | T30, t3e, trong crate |
| hàm đọc | R | `Ready` | `Ready` | 0 | 0 | 0 | 0 | — | 0 | không | T30, t3e, trong crate |
| hàm đọc | F | `Failed(Validation)` | `Failed(Validation)` | 0 | 0 | 0 | 0 | — | 0 | không | T30, t3e, trong crate |
| hàm đọc | D0 D DG X | `Err(InvalidHandle)` | `Err(InvalidHandle)` | — | 0 | 0 | 0 | — | 0 | không | T30, t3e, trong crate |
| hàm đọc | L | `Err(DeviceLost)` | `Err(DeviceLost)` | 0 | 0 | 0 | 0 | **không** | 0 | không | T25, t3d, trong crate |
| hàm đọc | LP | `Err(DeviceLost)` | `Err(DeviceLost)` | 0 | 0 | 0 | 0 | **không** | 0 | `Failed(DeviceLost)` | T25, t3d, trong crate |
| hàm đọc | LD | `Err(DeviceLost)` | `Err(DeviceLost)` | — | 0 | 0 | 0 | **không** | 0 | không | T25, t3d, trong crate |
| lượt phát | P PU | — | `Ready` | 0 | 0 | 0 | 0 | — | 0 | `Ready` | T40, t3f, trong crate |
| lượt phát | R | — | `Ready` | 0 | 0 | 0 | 0 | — | 0 | không | T40, t3f, trong crate |
| lượt phát | F | — | `Failed(Validation)` | 0 | 0 | 0 | 0 | — | 0 | không | T40, t3f, trong crate |
| lượt phát | D0 D X | — | `Err(InvalidHandle)` | — | 0 | 0 | 0 | — | 0 | không | T42, t3f, trong crate |
| lượt phát | DG | — | `Err(InvalidHandle)` | — | 0 | 0 | −cỡ texture | — | 0 | không | T46, t3f, trong crate |
| lượt phát | L | — | `Err(DeviceLost)` | 0 | 0 | 0 | 0 | có | 0 | không | T49, t3f, trong crate |
| lượt phát | LP | — | `Err(DeviceLost)` | +1 | +1 | 0 | 0 | có | 0 | `Failed(DeviceLost)` | T49, t3f, trong crate |
| lượt phát | LD | — | `Err(DeviceLost)` | — | 0 | 0 | −cỡ texture | có | 0 | không | T49, t3f, trong crate |
| lần thử vẽ | P PU | — | `Ready` | 0 | −1 | 0 | 0 | — | 0 | `Ready` | T07, t3b, trong crate |
| lần thử vẽ | PE PV | — | `Failed(Validation)` | +1 | −1 | 0 | 0 | — | 0 | `Failed(Validation)` | T07, t3b, trong crate |
| lần thử vẽ | R | — | `Ready` | 0 | 0 | 0 | 0 | — | 0 | không | T07, t3b, trong crate |
| lần thử vẽ | F | — | `Failed(Validation)` | 0 | 0 | 0 | 0 | — | 0 | không | T07, t3b, trong crate |
| lần thử vẽ | D0 X | — | `Err(InvalidHandle)` | — | 0 | 0 | 0 | — | 0 | không | T14, t3c, trong crate |
| lần thử vẽ | D | — | `Err(InvalidHandle)` | — | −1 | 0 | 0 | — | 0 | không | T14, t3c, trong crate |
| lần thử vẽ | DG | — | `Err(InvalidHandle)` | — | 0 | 0 | −cỡ texture | — | 0 | không | T14, t3c, trong crate |
| lần thử vẽ | L | — | `Err(DeviceLost)` | 0 | 0 | 0 | 0 | có | 0 | không | T25, t3d, trong crate |
| lần thử vẽ | LP | — | `Err(DeviceLost)` | +1 | −1 | 0 | 0 | có | 0 | `Failed(DeviceLost)` | T25, t3d, trong crate |
| lần thử vẽ | LD | — | `Err(DeviceLost)` | — | −1 | 0 | −cỡ texture | có | 0 | không | T25, t3d, trong crate |
| lần thử vẽ | Po | — | `Ready` | 0 | −1 | 0 | 0 | — | 0 | `Ready` | T08, t3b, trong crate |
| lần thử vẽ | Fo | — | `Failed(Validation)` | +1 | −1 | 0 | 0 | — | 0 | `Failed(Validation)` | T08, t3b, trong crate |
| lần thử vẽ | Do | — | `Err(InvalidHandle)` | — | −1 | 0 | −cỡ texture | — | 0 | không | cũ `offscreen_texture_create_destroy_cycles_return_every_byte`, t3c, trong crate |
| lần thử vẽ | LPo | — | `Err(DeviceLost)` | +1 | −1 | 0 | 0 | có | 0 | `Failed(DeviceLost)` | T27, t3d, trong crate |
| GPU xong | P PU | — | `Pending` | 0 | 0 | 0 | 0 | — | 0 | `Ready` | T12, t3c, trong crate |
| GPU xong | R | — | `Ready` | 0 | 0 | 0 | 0 | — | 0 | không | T12, t3c, trong crate |
| GPU xong | F | — | `Failed(Validation)` | 0 | 0 | 0 | 0 | — | 0 | không | T12, t3c, trong crate |
| GPU xong | D0 D DG X | — | `Err(InvalidHandle)` | — | 0 | 0 | 0 | — | 0 | không | T12, t3c, trong crate |
| GPU xong | L | — | `Err(DeviceLost)` | 0 | 0 | 0 | 0 | **không** | 0 | không | T25, t3d, trong crate |
| GPU xong | LP | — | `Err(DeviceLost)` | 0 | 0 | 0 | 0 | **không** | 0 | `Failed(DeviceLost)` | T25, t3d, trong crate |
| GPU xong | LD | — | `Err(DeviceLost)` | — | 0 | 0 | 0 | **không** | 0 | không | T25, t3d, trong crate |
| mất device | P PU | — | `Err(DeviceLost)` | 0 | 0 | 0 | 0 | **không** | 0 | `Failed(DeviceLost)` | T25, t3d, trong crate |
| mất device | R F | — | `Err(DeviceLost)` | 0 | 0 | 0 | 0 | **không** | 0 | không | T25, t3d, trong crate |
| mất device | D0 D DG X | — | `Err(DeviceLost)` | — | 0 | 0 | 0 | **không** | 0 | không | T25, t3d, trong crate |
<!-- /gen -->

Các ô ngoài bảng:

- "Hàm đọc" là `texture_status`; `texture_info` trả lỗi như nó ở mọi trạng thái, khi `Ok` có thêm kích thước và byte.
- `max_texture_dimension`: `None` ở N và H0, không tạo bộ vẽ; ngược lại `Some`, kể cả sau mất device.
- Cửa sổ và headless cho cùng kết quả ở mọi ô từ P trở đi, trừ một điểm ở hàng "lần thử vẽ": offscreen chờ GPU trong `render`, nên
  byte của texture đã huỷ về ngay (Do so với D). Test bảng chạy trên cả hai.
- Hàng "lần thử vẽ" là lần thử **có submit**. Lần thử bị bỏ trước submit vẫn rút tiến độ, phân giải và lấy damage, nhưng không
  cấp mốc và không chờ GPU: byte của D và Do ở lại phần chờ, kể cả sau "GPU xong" (B1). Ngoại lệ duy nhất: khung bị từ chối vì đích trung
  gian `PostMultiplied` không vừa ngân sách, xem 4.4.
- **Khung ẩn** của cửa sổ (bề mặt cỡ 0, `SkippedHidden`) **không** phải lần thử vẽ: `Renderer::render` trả về trước khi chạm kho. Nó không
  rút tiến độ, không phân giải, không lấy damage. Kết quả chờ lượt phát, damage chờ lần thử kế tiếp. Offscreen không có ca này:
  cỡ sai trả lỗi **sau** đầu lần thử, tức là một lần thử bị bỏ trước submit.
- Các hàng "lần thử vẽ" là của native, nơi kết quả GPU đã có khi lời gọi trả về. Trên web, kết quả chưa tới thì thao tác vẫn chờ.
- **R1** Lời gọi **bị từ chối** (`Err` trước khi thao tác được nhận) giữ nguyên bảng, trạng thái, revision, damage, hàng
  báo cáo. Chỉ hai thứ có thể đã đổi:
  - byte chờ trả của texture đã huỷ có thể đã **giảm**, không bao giờ tăng: do rút tiến độ, do chờ GPU
    (`changes/WP-T2.md` mục 8, B3), hoặc do chính lời gọi này là nơi đầu tiên ghi nhận mất device (L3);
  - ở H0, lời gọi tạo đã dựng bộ vẽ rồi mới bị từ chối (`Budget`, `InvalidSize`) thì bộ vẽ ở lại: từ đó
    `max_texture_dimension` là `Some`. Dựng thất bại (`NoAdapter`) thì không để lại gì.
- `Err` của bản blocking **sau khi đã nhận** không thuộc R1. Quy tắc ở mục 4.6 (R2), giá trị ở bảng 3.3.
- Kích thước 0, vượt trần cạnh, vùng ngoài texture ⇒ `InvalidSize`; vượt ngân sách ⇒ `Budget`; quá 1.024 thao tác chờ
  trên một texture ⇒ `Budget`: kiểm trong kho, đã có test ở WP-T2; test bảng chạy lại chúng qua `Context`.
- Handle "sinh ra đã chết" (device mất giữa lần kiểm và lần tạo): `create_texture` trả `Ok`, lượt phát kế tiếp báo
  `Failed(DeviceLost)`.

## 4. Thiết kế

### 4.1 `ResourceService`

- `pub(crate) trait ResourceService` ở `runtime/resources.rs` (tệp mới, chỉ dữ liệu thuần, không import `gpu`). Phương
  thức trùng tám phương thức của `Context`.
- `Context` thêm trường `resources: Option<&'a mut (dyn ResourceService + 'static)>`, mặc định `None` trong `Context::new`, gán sau
  như `stats`. Vì vậy 13 chỗ dựng `Context` trong test không phải sửa; chỉ hai chỗ thật gán trường này:
  `platform/mod.rs:449` và `headless.rs:1208`.
- `Context::service()` (`pub(crate)`) trả `Err(Error::Device("no GPU renderer in this context"))` khi trường là `None`.
  Đây là đường test trước bước t3g. Không có bộ vẽ không phải là mất device, nên lỗi này giữ `Error::Device`.
- **Cửa sổ:** `Gpu` cài trait (`gpu/service.rs`); `Renderer::resources` đưa `Gpu` cho `platform`. `state`, `text`, `memory`, `timers` là
  các trường rời nên mượn song song được. Trong test, `window_gpu` (`gpu/surface.rs:608`) dựng `Gpu` đúng đường cửa sổ mà không cần cửa sổ.
- **Headless:** `HeadlessResources` (`headless/resources.rs`) **sở hữu** `Option<OffscreenRenderer>`, cấu hình, mức đo và ngân sách đang hiệu
  lực. Chỉ hai hàm **tạo** dựng bộ vẽ; lỗi `NoAdapter` trả qua chính lời gọi. Các hàm có tay cầm, khi chưa có bộ vẽ, trả `InvalidHandle`: mọi
  tay cầm lúc đó chắc chắn không thuộc bộ vẽ này. `max_texture_dimension` trả `None` (ADR 0013 4.1).
- **G-4:** bộ vẽ tạo trong `event` dùng sổ riêng mà `OffscreenRenderer::new` đã gắn sẵn; ngay sau khi `event` trả về và
  trước mọi việc khác, driver gọi `attach_memory(&self.memory)`. `draw_frame` và service dùng chung một hàm dựng.
  Lỗi gắn sổ làm `run` trả `Err`, như hôm nay.
- Bất biến: **H1** headless chỉ tạo bộ vẽ ở lời gọi tạo hoặc ở khung đầu, lỗi trả qua chính lời gọi, lần sau được thử lại.
  **H2** sau khi `event` trả về, sổ `Context::memory` của runner thấy mọi cache của bộ vẽ lười. **A1** (ngoại lệ chủ dự án chấp nhận 2026-12-23: trên `wasm32`, `Context` không còn `Send` và `Sync`) `Context` giữ nguyên
  các auto trait nó có ở `main`.
- **Khoá GPU:** cửa sổ không lấy `lock_gpu`, như `Renderer::render` hôm nay. Offscreen và headless lấy khoá trong từng
  phương thức, như hiện có. `docs/SDK.md` ghi: chạy `OffscreenRenderer` ở luồng khác cùng lúc với cửa sổ là chưa kiểm (Q1).

### 4.2 Phân giải và phát sự kiện (Q2)

Kết quả error scope của từng thao tác đã có ngay khi lời gọi trả về (`with_frame_scopes` chờ đồng bộ trên native).
Phần cần quyết là **khi nào** nó thành trạng thái công khai.

1. **Lượt phát** xảy ra khi `App::event` đã trả về và mọi lệnh hoãn (gồm `set_budget`) đã áp. Cửa sổ: trong
   `about_to_wait` (`platform/mod.rs:827`), nơi đã có tiền lệ phát `MemoryPressure`. Headless: một nguồn việc mới trong
   `Driver::step` (`headless.rs:1430`), mốc là lúc callback bắt đầu, dấu tạo là lúc callback trả về, như `Woken`.
2. Trong một `event`, texture vừa tạo luôn là `Pending`. Trừ bản blocking, không kết quả GPU nào được công bố giữa chừng một
   `event`: trạng thái chỉ đổi vì chính lời gọi của ứng dụng, hoặc thành `Err(DeviceLost)` khi mất device.
   Khung của `RedrawRequested` vẽ ngay sau khi `App::event` trả về (`Runner::dispatch_event`), **trước** lượt phát, nên nó tự phân giải ở đầu
   lần thử (D3). Nhờ vậy texture tạo hỏng trong chính `event` đó đã là `Failed` khi dựng khung, không làm hỏng cả khung (H-2, S1
   của `changes/WP-IMG.md`). Lần thử vẽ chỉ ghi báo cáo vào hàng; sự kiện vẫn phát ở lượt phát kế tiếp. Vì vậy sự kiện phát giữa hai
   mốc đó (`Frame`, kết quả clipboard) đã thấy trạng thái mới trước khi `TextureStatus` tới.
3. Một lượt làm theo thứ tự: rút tiến độ GPU, phân giải mọi thao tác chờ, rồi phát các báo cáo **có sẵn lúc bắt đầu
   lượt**. Báo cáo sinh trong lúc phát để lượt sau (E4); cửa sổ khi đó đặt `ControlFlow::WaitUntil(bây giờ)`, không đệ
   quy (G-5). Headless phát mỗi báo cáo ở một bước và tính vào `max_events`.
4. Trước khi phát từng báo cáo: tay cầm đã huỷ ⇒ bỏ; texture lại `Pending` ⇒ bỏ, lần phân giải sau báo lại. Sự kiện
   mang trạng thái **lúc phát**. Ví dụ hai texture A, B cùng có báo cáo lúc bắt đầu lượt, callback của A gọi
   `update_texture_blocking` lên B:
   - B chưa phát: báo cáo có sẵn của B phát **ngay trong lượt này**, một sự kiện, mang trạng thái sau lần cập nhật (kể cả
     `Failed`); lần cập nhật không thêm báo cáo thứ hai (E1);
   - B đã phát trong lượt này: lần cập nhật sinh báo cáo mới, để **lượt sau** (E4).

   Thứ tự giữa các texture trong một lượt không phải là hợp đồng.
5. `exit` trong một sự kiện texture dừng phát, như các sự kiện khác. Sau `exit` không phát gì.
6. WP này không xin khung cho `Ready` hay `Failed`. Khi bước i2 của WP-IMG đã merge thì có primitive hiện texture, nhưng "yêu cầu một khung
   khi `Failed`" của V16 (b) cần biết ảnh có đang hiện không: đó là R1 của WP-IMG, bước i5, làm sau t3f. Texture sang `Failed` ở đầu
   một lần thử vẽ thì khung đó đã không vẽ nó, nên không cần xin thêm khung.

Bất biến sự kiện:

- **E1** Mỗi texture có tối đa một báo cáo chờ; mỗi báo cáo thành tối đa một sự kiện.
- **E2** Không sự kiện nào cho tay cầm đã huỷ.
- **E3** Ứng dụng nhận sự kiện mà không cần vẽ khung nào; thứ tự với hẹn giờ, khung, `Woken` theo mốc và dấu tạo.
- **E4** Một lượt phát tối đa số báo cáo có lúc nó bắt đầu.
- **E5** Sự kiện `Ready` không sinh khung và không đổi revision.

### 4.3 Hàng báo cáo và damage

- `Textures` (`graphics/texture.rs`, thuần CPU) giữ hàng báo cáo: `resolve` (`:1216`) ghi texture vào hàng nếu chưa có;
  `next_report` lấy từng báo cáo theo 4.2 mục 4. Huỷ gỡ báo cáo bằng cùng cách bia mộ của `ByTexture`: số báo cáo ≤ số
  texture **còn sống**, số phần tử vật lý ≤ 2 × số báo cáo, dù tạo rồi huỷ bao nhiêu lần mà không có lượt phát nào.
  Nén có thể chạy giữa một lượt phát, nên E4 dừng theo **số thứ tự** của báo cáo cuối lúc bắt đầu lượt, không theo số phần tử.
- `publish` tách hai: phân giải kết quả, và lấy damage.
- **D1** Phân giải không lấy damage. Chỉ đầu một lần thử vẽ mới lấy.
- **D3** Đầu mọi lần thử vẽ, ở **mọi** máy chủ, theo đúng thứ tự: rút tiến độ GPU, phân giải, rồi mới lấy damage. Đảo hai bước sau thì khung
  bỏ ảnh vừa `Failed` lại không có damage cho nó: revision tăng sau khi damage đã lấy.
- **Chỗ đặt D3:** một hàm `Gpu::open_texture_attempt` (t3b; t3c thêm bước rút tiến độ), trả damage đã lấy. Hai nơi gọi:
  - offscreen và headless: đầu `render_attempt` (`offscreen.rs:495`), trước phép kiểm mất device;
  - cửa sổ: trong `Renderer::render`, ngay sau phép kiểm khung ẩn, **trước** phép kiểm mất device và trước khi lấy texture bề mặt. Cả hai đều
    trả về sớm; đặt muộn hơn thì lần thử trên device đã mất không ghi nhận gì, trái L3.

  Lời gọi mà WP-IMG đặt ở đầu `Gpu::draw_frame` (`gpu/draw.rs:581`, S1) giữ nguyên. Từ WP-IMG i3 nó phân giải **và** lấy damage
  (`Gpu::take_texture_damage`, hàm mà `open_texture_attempt` cũng gọi): kết quả hỏng tới giữa hai lời gọi là damage của chính khung bỏ
  ảnh. `Gpu` tự đánh dấu damage đã lấy; giá trị `open_texture_attempt` trả về chỉ để xem.
- **D2** Số mục damage còn giữ của một texture sống ≤ 1 + `MAX_OUTSTANDING_OPS`, dù không khung nào được vẽ. Khi huỷ:
  - texture sinh **sau** lần lấy damage trước: bỏ hết mục của nó, không ghi mục huỷ (chưa khung nào vẽ nó);
  - texture đã qua một lần lấy damage: giữ các mục đang chờ và thêm đúng một mục huỷ.

  Đây là hành vi đã merge (`record_destroy`, `graphics/texture.rs:896`). Bên đọc chỉ cần tập tay cầm có revision đổi (ADR 0015
  QĐ-13), nên texture chạm trần chỉ giữ mục mới nhất của nó. Không dùng lại `ByTexture::remove` cho việc
  chạm trần: nó đánh dấu tay cầm là chết, và `push` (`:236`) có `debug_assert` cấm tay cầm đó quay lại.
- **Thuật toán nén** (Rust làm như lớp `DamageList` của mô hình). Mỗi mục có số thứ tự ghi. Texture chạm trần: ghi số thứ
  tự của mục mới nhất làm **sàn** của nó, cộng số mục cũ vào bộ đếm thừa, đặt `records` về 1, không duyệt danh sách. Chỉ
  duyệt khi mục thừa và mục chết chiếm ít nhất nửa danh sách; lượt duyệt bỏ chúng rồi xoá các sàn. Lấy damage bỏ qua mục
  dưới sàn. Dùng số thứ tự chứ không dùng revision, vì revision bão hoà khi cạn.
- **Chi phí:** một lượt duyệt n mục bỏ ít nhất n/2 mục, mỗi mục chỉ bị bỏ một lần. Tổng số mục duyệt ≤ 2 × số mục đã ghi,
  tức O(1) khấu hao; danh sách vật lý ≤ 2 × phần còn giữ. Nén ngay khi chạm trần **không** đạt: một texture cập nhật liên
  tục cạnh N texture đứng yên phải duyệt cả N mục sau mỗi 1.024 lần ghi. Mô hình đếm số mục duyệt (mục 6); thời gian thật
  là P9.
- `Diagnostics` không đếm lời gọi tạo bị từ chối: lỗi đã trả qua `Err` (ADR 0015 QĐ-6). Bộ đếm chỉ dành cho phần khung bị bỏ.

### 4.4 Trả byte trên đường cửa sổ (G-2)

- Thay "số lần GPU rảnh" (`idles`) bằng **số hiệu mốc**: mỗi submit của khung và mỗi lần chờ GPU cấp một số tăng dần.
  Huỷ ghi mốc `đã cấp + 1`, tức submit **sau** lần huỷ; việc ghi còn treo của texture có thể chỉ được submit lúc đó.
- **Byte chờ của kho có hai loại**, cùng dùng mốc trên:

  | Loại | Sinh ở | Mốc phải xong | Ở đâu |
  |---|---|---|---|
  | Chờ trả | huỷ texture; bản tạo blocking hỏng tự huỷ | submit đầu tiên sau lần huỷ | `pending_release` của sổ; tính vào ngân sách |
  | Upload | mỗi lần tạo hay cập nhật được nhận | submit đầu tiên sau lần ghi | `upload_pending`; ngoài ngân sách, chỉ chịu trần 64 MiB |

  `upload_pending` thành các cặp (mốc, byte), gộp theo mốc: số cặp ≤ số submit chưa rút cộng một. Byte CPU tạm của lần nhân alpha
  trả ngay trong lời gọi, không chờ GPU. "Còn byte chờ" dưới đây là còn **một trong hai** loại.
- Sau submit của khung (`Gpu::submit_frame`, `gpu/context.rs:412`), khi kho còn byte chờ thì đăng ký
  `Queue::on_submitted_work_done`. Callback chỉ ghi mốc vào ô tiến độ nguyên tử, không chạm sổ. Lần thử vẽ bị bỏ trước submit
  (`Gpu::discard_frame`, `render` lỗi sớm) không cấp mốc và không đăng ký gì, trừ một ca (issue #276): đích trung gian của bề mặt
  `PostMultiplied` không vừa ngân sách. Byte chờ nằm trong trần, nên khung bị từ chối vì chính byte đó và không submit nào trả nó. Ở đó
  `TextureStore::submit_release` gửi một submit rỗng khi còn byte chờ trả: cấp mốc, không chờ, không `poll`.
  Lần submit đó có thể chạy callback của lần trước, nên hàm rút ô tiến độ ngay và người gọi kiểm lại ngân sách (issue #281): để
  tới lần thử sau thì vòng `Continuous` đã dừng ở giới hạn lỗi liên tiếp. Byte vẫn chưa về mà trả hết là đủ chỗ thì lần từ chối
  đó chỉ là chờ GPU, không tính là lỗi cứng (`PostMultipliedOutput::refusal`).
  Khung bị từ chối trước khi lấy texture của bề mặt (`acquire_within_budget`), và lần chờ GPU hẹn khung sau ở mọi
  `RedrawMode` (`LoopState::frame_refused`, issue #315). Khoảng nghỉ là 8 ms, gấp đôi sau mỗi lần chờ liên tiếp, trần 128 ms (issue #329;
  chưa đo, chưa thử trên bề mặt Vulkan `PostMultiplied` thật). Trong khoảng đó mọi lời xin khung khác cũng chờ: khung bị từ chối
  không chờ vsync nên không gì khác chặn nhịp. `Frame(ResourceExhausted)` chỉ phát ở lần đầu của chuỗi chờ; lần từ chối hẳn
  (`Refusal::ForGood`) thì luôn phát.
- **Ô tiến độ:** mỗi thế hệ device một `Arc<AtomicU64>`; callback giữ `Arc` của thế hệ đã đăng ký nó và gọi
  `fetch_max(mốc)`. Nhiều callback chạy trước một lần rút, theo thứ tự nào cũng để lại mốc lớn nhất. Thế hệ mới dùng ô mới,
  nên callback muộn ghi vào ô không ai đọc. `note_completed` (`resource/ledger.rs:1146`) kiểm thế hệ lần nữa và lấy max.
- Luồng giữ bộ vẽ rút ô đó ở đầu lần thử vẽ, ở lượt phát, trong `create` khi thiếu ngân sách, và trong `create` hay `update` khi
  lần ghi sẽ đưa `upload_pending` vượt trần. Mỗi lần rút: một `note_completed` với mốc đọc được, một `maintain` (`:1158`), rồi bỏ các
  cặp upload có mốc đã xong.
- **Không `poll` ở đầu khung và ở lượt phát** (W-7, issue #266): `Device::poll` panic khi driver báo mất device. Hai chỗ đó chỉ đọc ô
  (`drain_progress`); callback chạy trong `Queue::submit` của một khung sau, vì wgpu tự bảo trì device ở mỗi submit. Riêng `create` và `update`
  đang thiếu chỗ thì `poll(PollType::Poll)` không chặn trước khi đọc (`poll_progress`), nếu còn byte chờ. Test
  `window_path_sources_never_wait_for_the_gpu` giữ danh sách hàm của `gpu/textures.rs` chạm tới `poll`.
- **Hai mốc khác nhau.** *GPU xong* là khi submit hoàn thành **và** callback của nó đã chạy, ở bên ngoài engine. *Engine đã xử lý* là lần rút tiến độ đầu
  tiên sau đó. Giữa hai mốc byte **vẫn** nằm trong `pending_release`, trong `gpu_bytes_held` và trong trần; đọc thống kê
  không rút tiến độ. Offscreen: `render` thành công tự chờ GPU rồi báo mốc, nên hai mốc trùng nhau ở cuối `render`.
- **L3** Mất device cũng có hai mốc: device mất, và **engine ghi nhận**. Cả hai loại byte chờ về 0 ở mốc thứ hai. Engine ghi nhận ở: lượt
  phát; lần thử vẽ; mọi lời gọi tạo hay cập nhật, kể cả bản blocking và kể cả khi bị từ chối; huỷ **thành công**. Engine không
  ghi nhận ở: hàm đọc (`texture_info`, `texture_status`, `resource_stats` nhận `&self`); huỷ tay cầm không hợp lệ, vì
  `TextureStore::destroy` (`gpu/textures.rs:600`) kiểm tay cầm trước khi đọc sức khoẻ device.
- **B1** Byte chỉ rời sổ ở một lần engine xử lý (rút tiến độ hoặc chờ GPU) mà trước đó đã có một submit sau lần huỷ và GPU
  đã xong submit đó, hoặc device đã mất.
- **B2** Cửa sổ vẽ khung bình thường thì byte chờ về ở lần rút kế tiếp sau khi GPU xong (callback chạy ở submit của một khung sau), không lần nào chờ GPU **vì byte
  chờ** (lần chờ do trần upload 64 MiB là chuyện khác, xem dưới). `create` rút tiến độ trước, chỉ chờ khi vẫn
  thiếu và khoản chờ đủ bù (điều kiện hiện có của `reclaim_would_fit`).
- Cửa sổ đứng yên: không thêm lần đánh thức nào. Callback của một submit được đăng ký **sau** submit đó, nên sớm nhất chạy trong submit của
  khung sau: sau lần huỷ cần **ít nhất hai khung**, và GPU đã xong khung đầu, byte mới về. Cửa sổ đứng yên (kể cả đã vẽ đúng một khung sau lần
  huỷ) giữ byte tới khi có thêm khung hoặc một lần tạo thiếu chỗ, không trả ở sự kiện kế tiếp như Q6 đã viết. `docs/SDK.md` ghi điều này (t3g).
- **U1** Byte của một lần ghi chỉ rời `upload_pending` theo đúng điều kiện của B1, tính từ lần ghi đó. Submit có **trước** lần
  ghi mà xong thì không trả nó.
- **U2** Lần ghi chỉ chờ GPU khi đã rút tiến độ mà tổng vẫn vượt trần. Cửa sổ vẽ khung và GPU theo kịp thì không lần ghi nào chờ, dù
  tổng đã ghi vượt trần nhiều lần và không texture nào bị huỷ.
- Trần 64 MiB giữ nguyên: ghi nhiều hơn trần mà không vẽ khung nào vẫn làm lời gọi chờ GPU. `docs/SDK.md` phải nêu điều đó cho
  đường cửa sổ.

### 4.5 Ngân sách và mất device

- `set_budget` vẫn là lệnh hoãn (ADR 0013 K9). Service headless đọc ngân sách đang hiệu lực lúc `event` bắt đầu, kể cả
  khi chính lời gọi đó tạo bộ vẽ.
- **L1** Sau mất device, khi bộ vẽ đã có: tạo, cập nhật và hai hàm đọc trả `Err(DeviceLost)`, kể cả với tay cầm chết;
  `destroy_texture` trả `Ok` cho tay cầm sống và `InvalidHandle` cho tay cầm chết. Texture còn thao tác chờ được báo `Failed`
  đúng một lần, qua sự kiện hoặc `flush_resources`, trừ khi bị huỷ trước hoặc ứng dụng `exit`. Texture đã `Ready` hay đã
  báo `Failed` không sinh thêm sự kiện (Q3); báo cáo đã vào hàng trước khi mất device vẫn được phát.
- **L2** Lỗi của từng thao tác là nguyên nhân tới **trước**:
  1. mất device đã được ghi nhận lúc error scope của lời gọi đóng ⇒ `DeviceLost`, dù scope có lỗi;
  2. ngược lại scope có lỗi ⇒ giữ `OutOfMemory` hoặc `Validation`, kể cả khi mất device trước lúc phân giải;
  3. scope sạch mà mất device trước lúc phân giải ⇒ `DeviceLost`.

  Lỗi của texture là lỗi của thao tác hỏng đầu tiên theo thứ tự **nhận**. Ví dụ: tạo sạch, cập nhật `Validation`, mất
  device, phân giải ⇒ `DeviceLost`, vì lần tạo được nhận trước. Đây là hành vi đã merge: `classify` (`gpu/textures.rs:291`)
  và `resolve_all` (`gpu/textures.rs:668`, `result.and(Err(DeviceLost))`). ADR hôm nay không nêu thứ tự này; Q8 đã quyết giữ nó.

### 4.6 Bản blocking và `flush_resources`

- `*_blocking` gọi bản thường, phân giải **riêng** texture đó, rồi đổi `Failed` thành `Err`. `create_texture_blocking`
  lỗi thì tự huỷ texture: ứng dụng không có tay cầm để huỷ. `update_texture_blocking` lỗi thì texture ở `Failed`.
- Texture có cập nhật bất đồng bộ đang chờ thì bản blocking phân giải tất cả và trả lỗi **đầu tiên** (L2). Vì vậy
  `update_texture_blocking` có thể trả `Err` dù chính lần ghi của nó thành công.
- **R2** `Err` sau khi đã nhận có hậu điều kiện như bản bất đồng bộ cộng phân giải (V15), không hoàn tác được: GPU có thể
  đã ghi. Giá trị từng cột ở bảng 3.3, các hàng `*_blocking` có lỗi. Hệ quả cho người dùng: sau `create_texture_blocking` hỏng,
  byte của texture còn nằm trong phần chờ trả, nên một lần tạo ngay sau đó có thể phải chờ GPU.
- Loại lỗi không phân biệt R1 với R2: `Budget` có thể là quá trần thao tác chờ (R1) hay hết bộ nhớ (R2). Tài liệu của
  `update_texture_blocking` phải nói cách phân biệt: gọi `texture_status`; `Failed` thì huỷ texture.

- `flush_resources` phân giải mọi thao tác rồi trả mọi chuyển trạng thái **chưa báo**, gồm cả những cái `render` đã
  phân giải trước đó. Nó không submit và không chờ GPU chép xong. Sau mất device: còn chuyển trạng thái chưa báo ⇒ `Ok`
  với danh sách đó (loại lỗi theo L2); không còn ⇒ `Err(DeviceLost)`.

## 5. Diễn giải ADR (không đổi ADR)

I-1..I-7 đã được đồng ý ngày 2026-12-22, quyết theo ủy quyền của chủ dự án (mục 12). I-8 thêm sau review #209 và chưa có quyết định riêng.

| # | Chỗ ADR để ngỏ | Kế hoạch chọn |
|---|---|---|
| I-1 | "Lời gọi tài nguyên đầu tiên" tạo bộ vẽ headless (QĐ-5 mục 1) | Chỉ hàm tạo dựng bộ vẽ; hàm khác trả `InvalidHandle` |
| I-2 | `flush_resources` "trả danh sách chuyển trạng thái" | Mọi chuyển trạng thái chưa báo, mỗi texture một mục |
| I-3 | Tay cầm khi `create_texture_blocking` thất bại | Engine tự huỷ, trả slot và byte |
| I-4 | 5.3 (b) "đếm `Diagnostics`" sau khi hạ trần | Phần khung bị bỏ vì vượt ngân sách vẫn đếm như hôm nay; lời gọi tạo bị từ chối không đếm |
| I-5 | V16 giao cho cả WP-T3 và WP-IMG | WP-T3 kiểm trạng thái, revision, damage; phần pixel, `images_skipped` và xin khung ở WP-IMG. V14 ở WP-IMG |
| I-6 | Câu "`Err` không đổi gì" của `update_texture` (4.1) có áp cho bản blocking không | Chỉ cho lỗi CPU. Lỗi GPU của bản blocking theo V15: bằng bản bất đồng bộ cộng phân giải (R2) |
| I-7 | Callback của một sự kiện gọi bản blocking lên texture khác đang chờ phát | Texture đó phát ngay lượt này, một sự kiện, trạng thái mới; thứ tự giữa các texture không hứa (4.2 mục 4) |
| I-8 | QĐ-5 (bản sửa ở #225, đọc ở `3061f44`) nêu cho cửa sổ và headless chỉ một mốc phân giải là lượt phát | Đầu lần thử vẽ cũng là mốc phân giải, khi nó tới trước lượt phát (D3). Kế hoạch WP-IMG đã merge đòi điều này (S1, I13). Sự kiện vẫn chỉ phát ở lượt phát |

## 6. Mô hình tham chiếu

`changes/WP-T3-model/model.py` có ba bên:

- `contract.py`: hậu điều kiện viết tay, nguồn của mọi bảng ở mục 3 và ở `changes/WP-T4.md`.
- `Machine`: máy trạng thái tăng dần theo mục 4.
- `Oracle`: chỉ giữ nhật ký các lời gọi và sự việc bên ngoài; tự quyết kết quả từng lời gọi và tính mọi đại lượng bằng định nghĩa
  trên nhật ký. Nó không có hàng đợi, danh sách byte chờ, cờ mất device hay cờ có bộ vẽ, và bộ chạy không báo cho nó bước nội bộ nào.

`Machine` và `Oracle` được so với hợp đồng riêng rẽ, rồi so với nhau sau mỗi bước của mọi chuỗi. Ba bên do cùng người viết, nên
một hiểu sai chung về ADR vẫn lọt.

- **Hợp đồng:** mọi thao tác không có lỗi tiêm × mọi trạng thái chính có đúng một ô; thiếu hay trùng là lỗi. Hàng có lỗi tiêm và
  hàng của trạng thái phụ là danh sách chọn tay: bộ kiểm không biết khi thiếu một hàng như vậy.
- **Vét cạn:** mọi chuỗi đúng 4 thao tác, từ máy rỗng, ở cửa sổ, offscreen và headless (bắt đầu từ H0), trên các thao tác của
  hàm `actions`: khung, lần thử vẽ bị bỏ trước submit, GPU xong, mất device (hai việc này chỉ khi đã có bộ vẽ), bốn kiểu lượt phát, ba mức ngân sách, huỷ; tạo với kết quả sạch, `OutOfMemory`, mất device giữa lời gọi; `create_blocking`
  sạch, `Validation`, mất device; cập nhật sạch, `Validation`; `update_blocking` sạch, `OutOfMemory`, mất device. Các tổ hợp
  thao tác và lỗi khác, và chuỗi dài hơn, không nằm trong miền này.
- **Ngẫu nhiên:** cùng tập thao tác, seed cố định.
- **Chuỗi viết tay:** L2, L3, hai mốc của byte, lần thử vẽ bị bỏ trước submit, khung cửa sổ phân giải lần tạo hỏng, upload không kèm lần huỷ nào, E4 với hai texture, số sự kiện của V10, tay cầm chéo giữa hai bộ vẽ, bốn ca ngân
  sách của ADR 0014 5.3, bộ vẽ headless còn lại sau lần tạo bị từ chối, tạo rồi huỷ liên tục không có lượt phát.
- **Đột biến** của `Machine`: chỉ tính là bị bắt khi phép so báo sai lệch; ngoại lệ khác làm cả lượt kiểm hỏng.

<!-- gen:model -->
```text
hợp đồng: 148 ô, Machine và Oracle khớp riêng từng ô
window: 156601 chuỗi độ dài 4 từ máy rỗng, 34744 sự kiện, 0 lệch
window: 500 chuỗi ngẫu nhiên độ dài 40, 1166 sự kiện, 0 lệch
offscreen: 156601 chuỗi độ dài 4 từ máy rỗng, 34744 sự kiện, 0 lệch
offscreen: 500 chuỗi ngẫu nhiên độ dài 40, 1166 sự kiện, 0 lệch
headless: 138181 chuỗi độ dài 4 từ máy rỗng, 33756 sự kiện, 0 lệch
headless: 500 chuỗi ngẫu nhiên độ dài 40, 1102 sự kiện, 0 lệch
ca viết tay: 26 chuỗi, 2 ca tay cầm, 4 ca upload, 40 vòng tạo rồi huỷ, đều đúng
ngân sách, cửa sổ: hai thứ tự gọi cùng cho Budget, Ok, Ok, Budget
ngân sách, headless, chưa có bộ vẽ: hai thứ tự gọi cùng cho Budget, Ok, Ok, Budget
damage, 20000 texture và 80000 cập nhật một texture: duyệt 1.22 mục mỗi mục ghi (nén ngay: 16.40)
đột biến: 41/41 bị bắt
```
<!-- /gen -->

<!-- gen:mutants -->
| Đột biến | Phản ví dụ đã rút gọn | Sai lệch |
|---|---|---|
| `no_coalescing` | `window: create_blocking → create_blocking → update_blocking(1)` | báo cáo trùng hoặc của texture đã huỷ |
| `event_after_destroy` | `window: create_blocking(Validation)` | báo cáo trùng hoặc của texture đã huỷ |
| `drain_until_empty` | `window: create → turn(update_self)` | sự kiện |
| `event_status_is_stale` | `ca viết tay` | trạng thái sự kiện |
| `turn_takes_damage` | `window: create → turn` | damage chờ |
| `damage_uncapped` | `window: create → update_blocking(0) → update(0) → update_blocking(0, DeviceLost)` | damage của texture vượt trần |
| `damage_cap_plus_one` | `window: create → update_blocking(0) → update(0) → update_blocking(0, DeviceLost)` | damage của texture vượt trần |
| `damage_never_compacts` | `window: create_blocking(Validation)` | damage vật lý lớn hơn hai lần phần còn giữ |
| `destroy_always_records` | `window: create_blocking(Validation)` | damage chờ |
| `early_release` | `window: create_blocking(Validation) → turn` | byte |
| `done_is_processed` | `window: create → frame → gpu_done` | byte upload |
| `frame_skips_drain` | `window: create → frame → gpu_done → frame` | byte upload |
| `wait_before_poll` | `window: budget(0) → create_blocking(Validation) → turn(block_other) → create` | byte |
| `read_notes_loss` | `window: create_blocking → lose` | byte upload |
| `dead_destroy_notes_loss` | `window: lose → destroy(0)` | ghi nhận mất device |
| `ready_bumps` | `window: create → turn` | revision |
| `failed_keeps_revision` | `window: create → create → update(1, Validation) → turn(update_self)` | revision |
| `last_failure` | `window: create(OutOfMemory) → create_blocking → create(OutOfMemory) → update(2, Validation) → frame` | trạng thái |
| `lost_is_ready` | `window: create_blocking → turn(update_self) → lose → turn(destroy_other)` | trạng thái sự kiện |
| `lost_overrides` | `window: create(OutOfMemory) → create_blocking(DeviceLost) → turn(update_self)` | trạng thái sự kiện |
| `resolve_at_call` | `window: create` | trạng thái |
| `blocking_leaks` | `window: create_blocking(Validation)` | trạng thái |
| `blocking_err_rolls_back` | `window: create → update_blocking(0, OutOfMemory)` | revision |
| `refused_bumps` | `window: create → create → update(1, Validation) → update(1, Validation) → update_blocking(1)` | bị từ chối mà đổi trạng thái |
| `budget_now` | `window: budget(0) → create` | create |
| `query_creates` | `ca viết tay` | có bộ vẽ |
| `ignores_owner` | `ca viết tay` | ca viết tay "tay cầm của bộ vẽ khác" |
| `destroy_keeps_report` | `window: create_blocking(Validation)` | báo cáo trùng hoặc của texture đã huỷ |
| `reports_never_compact` | `window: create_blocking(Validation)` | hàng báo cáo vật lý lớn hơn hai lần phần còn giữ |
| `refused_drops_renderer` | `headless: budget(0) → turn(destroy_other) → create_blocking` | có bộ vẽ |
| `destroy_drops_waiting` | `window: create → frame → update_blocking(0, OutOfMemory) → destroy(0)` | damage chờ |
| `drop_counts_as_submit` | `window: create_blocking → drop → gpu_done → turn(update_self)` | byte upload |
| `upload_only_with_release` | `window: create → frame → gpu_done → frame` | byte upload |
| `upload_one_bucket` | `window: frame → create_blocking(Validation) → gpu_done → turn(block_other)` | byte upload |
| `upload_waits_before_poll` | `window: create_blocking → update_blocking(0) → frame → gpu_done → create → update(1, Validation) → create → update_blocking(2, OutOfMemory) → update_blocking(1, OutOfMemory)` | byte upload |
| `lost_is_device` | `window: create_blocking(DeviceLost)` | trạng thái |
| `blocking_lost_is_device` | `window: create_blocking(DeviceLost)` | create_blocking |
| `no_renderer_is_lost` | `ô hợp đồng` | ô N × create (None) |
| `window_skips_settle` | `window: create_blocking(Validation) → create_blocking → create_blocking → update(2, Validation) → drop` | trạng thái |
| `damage_before_settle` | `window: create_blocking(Validation) → create_blocking → create_blocking → update(2, Validation) → drop` | damage chờ |
| `frame_drops_reports` | `window: create_blocking → drop → turn(update_self)` | sự kiện sót |
<!-- /gen -->

Mô hình thu nhỏ: trần thao tác chờ là 3, tối đa 4 texture cùng cỡ (trừ chuỗi tạo rồi huỷ), ngân sách 0, 2 hoặc 3 texture, trần upload là 6 lần ghi. Nó không mô tả:
headless thiếu adapter ngoài lời gọi truy vấn, `run` trả lỗi khi khung vượt ngân sách, panic trong
`apply` (mô hình Rust của WP-T2 đã phủ), dùng lại ô với thế hệ mới (test của `resource/table.rs`), `flush_resources`, một
lần ghi lớn hơn trần upload, hết hạn chờ GPU, thứ tự với hẹn giờ, luồng.

## 7. Test

Test "công khai" của WP-T3 nằm ở `crates/macon-engine/tests/texture_context.rs` (thêm một dòng `GPU_TESTS`) và chỉ thấy mục `pub`.
Test "trong crate" được dùng cả đường nội bộ. "Mục `pub` dùng" chỉ liệt kê mục **mới**. `check_plan.py` từ chối test cần mục hay
đường nội bộ của bước chưa merge theo đồ thị bước ở mục 9.

<!-- gen:tests-t3 -->
| Mã | Test | Bước | Loại | Mục `pub` dùng | Đường nội bộ | Nơi | Tiêu chí |
|---|---|---|---|---|---|---|---|
| T01 | `context_event_overhead_timing` | t3a | đo (`#[ignore]`) |  | `ClipboardSim::dispatch` | trong crate | P1 |
| T02 | `texture_call_overhead_timing` | t3a | đo (`#[ignore]`) |  | `OffscreenRenderer::create_texture` | trong crate | P2 |
| T03 | `reports_coalesce_to_one_per_texture` | t3b | CPU |  | `Textures::next_report` | trong crate | V15, E1 |
| T04 | `reports_skip_destroyed_and_pending_textures` | t3b | CPU |  | `Textures::next_report` | trong crate | V15, E2 |
| T05 | `settling_without_a_frame_keeps_damage` | t3b | CPU |  | `Textures::take_damage` | trong crate | V16, D1 |
| T06 | `damage_stays_bounded_without_frames` | t3b | CPU |  | `Textures::damage_len` | trong crate | D2 |
| T07 | `window_attempt_settles_then_takes_damage` | t3b | GPU lavapipe |  | `window_gpu`, `Gpu::open_texture_attempt`, `Gpu::next_texture_report` | trong crate | V16, D1, D3 |
| T08 | `offscreen_render_queues_reports` | t3b | GPU lavapipe |  | `Gpu::next_texture_report` | trong crate | V15, D3 |
| T09 | `damage_compaction_cost_timing` | t3b | đo (`#[ignore]`) |  | `Textures::damage_len` | trong crate | P9 |
| T10 | `texture_report_cost_timing` | t3b | đo (`#[ignore]`) |  | `Textures::next_report` | trong crate | P5 |
| T11 | `release_needs_a_submit_after_the_destroy` | t3c | CPU |  | `TextureStore::note_submit` | trong crate | B1 |
| T12 | `completed_bytes_stay_pending_until_drained` | t3c | CPU |  | `TextureStore::drain_progress` | trong crate | B1 |
| T13 | `late_progress_of_a_lost_device_is_ignored` | t3c | CPU |  | `TextureStore::drain_progress` | trong crate | B1 |
| T14 | `window_gpu_returns_texture_bytes_without_waiting` | t3c | GPU lavapipe |  | `window_gpu`, `Gpu::open_texture_attempt`, `Gpu::submit_frame` | trong crate | B2 |
| T15 | `create_polls_before_it_waits` | t3c | GPU lavapipe |  | `TextureStore::idle_count` | trong crate | B2 |
| T16 | `texture_progress_poll_timing` | t3c | đo (`#[ignore]`) |  | `TextureStore::poll_progress` | trong crate | P6 |
| T17 | `dropped_attempt_keeps_texture_bytes_waiting` | t3c | GPU lavapipe |  | `window_gpu`, `Gpu::open_texture_attempt`, `Gpu::discard_frame`, `TextureStore::drain_progress`, `TextureStore::upload_pending` | trong crate | B1, U1 |
| T18 | `older_submit_does_not_return_newer_uploads` | t3c | GPU lavapipe |  | `window_gpu`, `TextureStore::drain_progress`, `TextureStore::upload_pending` | trong crate | U1 |
| T19 | `window_uploads_without_a_destroy_never_wait` | t3c | GPU lavapipe |  | `window_gpu`, `Gpu::submit_frame`, `TextureStore::idle_count`, `TextureStore::upload_pending` | trong crate | U2 |
| T20 | `offscreen_texture_status_follows_the_contract` | t3d | GPU lavapipe | `OffscreenRenderer::texture_status` | — | trong crate | V15 |
| T21 | `offscreen_flush_reports_each_transition_once` | t3d | GPU lavapipe | `OffscreenRenderer::flush_resources`, `OffscreenRenderer::texture_status` | — | trong crate | V15, E1 |
| T22 | `offscreen_blocking_matches_async_plus_flush` | t3d | GPU lavapipe | 4 mục | — | trong crate | V15 |
| T23 | `offscreen_blocking_create_failure_frees_the_slot` | t3d | GPU lavapipe | `OffscreenRenderer::create_texture_blocking` | — | trong crate | V15 |
| T24 | `offscreen_blocking_errors_leave_the_listed_state` | t3d | GPU lavapipe | `OffscreenRenderer::create_texture_blocking`, `OffscreenRenderer::update_texture_blocking`, `OffscreenRenderer::texture_status` | — | trong crate | V15, R1, R2 |
| T25 | `device_loss_is_noted_only_by_the_listed_calls` | t3d | GPU lavapipe | `OffscreenRenderer::create_texture_blocking`, `OffscreenRenderer::update_texture_blocking`, `OffscreenRenderer::texture_status` | `window_gpu`, `Gpu::open_texture_attempt`, `TextureStore::simulate_device_lost`, `TextureStore::drain_progress` | trong crate | L1, L3, B1 |
| T26 | `offscreen_device_loss_keeps_recorded_failures` | t3d | GPU lavapipe | `OffscreenRenderer::flush_resources` | — | trong crate | L1, L2 |
| T27 | `offscreen_flush_after_device_loss` | t3d | GPU lavapipe | `OffscreenRenderer::flush_resources` | — | trong crate | V15, L1 |
| T28 | `context_without_renderer_refuses_every_texture_call` | t3e | CPU |  | `Context::service` | trong crate | V9 |
| T29 | `context_keeps_its_auto_traits` | t3e | biên dịch |  | `Context` | trong crate | A1 |
| T30 | `texture_call_matrix_matches_the_contract` | t3e | GPU lavapipe |  | `Context::service` | trong crate | V15, V16, R1, D2 |
| T31 | `headless_first_resource_call_creates_the_renderer` | t3e | GPU lavapipe |  | `Context::service` | trong crate | V8, H1 |
| T32 | `headless_queries_do_not_create_the_renderer` | t3e | CPU |  | `Context::service` | trong crate | V8, H1 |
| T33 | `headless_create_reports_a_missing_adapter` | t3e | CPU |  | `Context::service` | trong crate | V8, H1 |
| T34 | `headless_lazy_renderer_joins_the_runner_ledger` | t3e | GPU lavapipe |  | `Context::service` | trong crate | H2 |
| T35 | `budget_raise_takes_effect_in_the_next_event` | t3e | GPU lavapipe |  | `Context::service` | trong crate | V7a |
| T36 | `budget_cut_takes_effect_in_the_next_event` | t3e | GPU lavapipe |  | `Context::service` | trong crate | V7b |
| T37 | `budget_call_order_inside_an_event_is_irrelevant` | t3e | GPU lavapipe |  | `Context::service` | trong crate | V7c |
| T38 | `budget_order_holds_before_the_lazy_renderer` | t3e | GPU lavapipe |  | `Context::service` | trong crate | V7d |
| T39 | `texture_service_overhead_timing` | t3e | đo (`#[ignore]`) |  | `Context::service` | trong crate | P2 |
| T40 | `headless_sends_one_event_per_transition` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service` | trong crate | V15, E1 |
| T41 | `headless_app_that_never_draws_gets_its_event` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service` | trong crate | V8, E3 |
| T42 | `destroy_while_pending_sends_no_event` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service` | trong crate | V15, E2 |
| T43 | `handler_that_updates_does_not_starve_the_loop` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service` | trong crate | E4 |
| T44 | `handler_that_settles_another_texture_sends_its_new_status` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service` | trong crate | E1, E4 |
| T45 | `turn_without_a_renderer_sends_nothing` | t3f | CPU | `PlatformEvent::TextureStatus` | `Context::service` | trong crate | H1, E2 |
| T46 | `turn_returns_finished_texture_bytes` | t3f | GPU lavapipe |  | `window_gpu`, `TextureStore::drain_progress` | trong crate | B1, B2 |
| T47 | `texture_event_order_with_timers_and_frames` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service` | trong crate | E3 |
| T48 | `ready_event_requests_no_frame` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service` | trong crate | V16, E5 |
| T49 | `device_loss_reports_pending_textures_once` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service` | trong crate | V15, L1 |
| T50 | `window_simulation_matches_headless_texture_events` | t3f | CPU | `PlatformEvent::TextureStatus` | `Textures::next_report` | trong crate | V15, E3 |
| T51 | `script_rejects_texture_status_events` | t3f | CPU | `PlatformEvent::TextureStatus` | — | trong crate | E3 |
| T52 | `public_texture_round_trip` | t3g | GPU lavapipe | 9 mục | — | công khai | V15 |
| T53 | `public_texture_errors_match_the_contract` | t3g | GPU lavapipe | 8 mục | — | công khai | V9, V15 |
| T54 | `public_budget_order_in_one_event` | t3g | GPU lavapipe | `Context::create_texture`, `Context::destroy_texture` | — | công khai | V7a, V7b, V7c, V7d |
| T55 | `public_create_in_the_first_event_before_any_frame` | t3g | GPU lavapipe | `Context::create_texture` | — | công khai | V8 |
| T56 | `public_texture_call_overhead_timing` | t3g | đo (`#[ignore]`) | `Context::create_texture`, `Context::destroy_texture` | — | trong crate | P2 |
| T57 | `public_texture_upload_timing` | t3h | đo (`#[ignore]`) | `Context::create_texture`, `Context::destroy_texture` | — | trong crate | P3 |
| T58 | `examples/texture_window.rs` | t3g | cửa sổ thật, người xem | 9 mục | — | — | V10 |
| T67 | `window_render_opens_the_texture_attempt_first` | t3b | CPU |  | `Gpu::open_texture_attempt` | trong crate | D3, L3 |
| T68 | doctest `OffscreenRenderer::texture_status` | t3d | doctest `no_run` | `OffscreenRenderer::texture_status` | — | — | tài liệu |
| T69 | doctest `OffscreenRenderer::flush_resources` | t3d | doctest `no_run` | `OffscreenRenderer::flush_resources` | — | — | tài liệu |
| T70 | doctest `OffscreenRenderer::create_texture_blocking` | t3d | doctest `no_run` | `OffscreenRenderer::create_texture_blocking` | — | — | tài liệu |
| T71 | doctest `OffscreenRenderer::update_texture_blocking` | t3d | doctest `no_run` | `OffscreenRenderer::update_texture_blocking` | — | — | tài liệu |
| T72 | doctest `PlatformEvent::TextureStatus` | t3f | doctest `no_run` | `PlatformEvent::TextureStatus` | — | — | tài liệu |
| T73 | doctest `Context::create_texture` | t3g | doctest `no_run` | `Context::create_texture` | — | — | tài liệu |
| T74 | doctest `Context::update_texture` | t3g | doctest `no_run` | `Context::update_texture` | — | — | tài liệu |
| T75 | doctest `Context::destroy_texture` | t3g | doctest `no_run` | `Context::destroy_texture` | — | — | tài liệu |
| T76 | doctest `Context::texture_info` | t3g | doctest `no_run` | `Context::texture_info` | — | — | tài liệu |
| T77 | doctest `Context::texture_status` | t3g | doctest `no_run` | `Context::texture_status` | — | — | tài liệu |
| T78 | doctest `Context::max_texture_dimension` | t3g | doctest `no_run` | `Context::max_texture_dimension` | — | — | tài liệu |
| T79 | doctest `Context::create_texture_blocking` | t3g | doctest `no_run` | `Context::create_texture_blocking` | — | — | tài liệu |
| T80 | doctest `Context::update_texture_blocking` | t3g | doctest `no_run` | `Context::update_texture_blocking` | — | — | tài liệu |
| cũ | `virtual_ten_seconds_runs_to_the_end` | t3e | đã có, chạy lại | — | — | — | V8 (app không vẽ, không tạo tài nguyên) |
| cũ | `offscreen_texture_create_destroy_without_render_keeps_metadata_bounded` | t3b | đã có, chạy lại | — | — | — | D2 |
| cũ | `offscreen_texture_reclaim_waits_only_when_it_can_help` | t3c | đã có, chạy lại | — | — | — | B2 |
| cũ | `offscreen_texture_create_destroy_cycles_return_every_byte` | t3c | đã có, chạy lại | — | — | — | B1 |
| cũ | `offscreen_texture_update_storm_keeps_pending_uploads_capped` | t3c | đã có, chạy lại | — | — | — | U1 |
| cũ | `offscreen_texture_single_write_over_upload_cap_is_taken_whole` | t3c | đã có, chạy lại | — | — | — | U1 |
| cũ | `queue_submit_lives_only_in_submit_frame_and_wait_idle` | t3c | đã có, chạy lại | — | — | — | S-1 của WP-RT1 |
| cũ | `offscreen_texture_device_loss_contract` | t3d | đã có, chạy lại | — | — | — | V6 |
| cũ | `headless_context_reports_real_resource_stats_after_the_first_frame` | t3e | đã có, chạy lại | — | — | — | ảnh chụp đầu sự kiện |
<!-- /gen -->

`window_gpu` dựng `Gpu`, không có `Renderer`. T07 vì vậy kiểm `Gpu::open_texture_attempt` và thứ tự bên trong nó. Việc `Renderer::render` gọi hàm
đó đúng chỗ (4.3) kiểm bằng quét nguồn, như `render_settles_the_frame_after_its_scopes` của #218: `window_render_opens_the_texture_attempt_first`
đòi đúng một lời gọi, sau phép kiểm khung ẩn và trước `lost_message`. I13 của WP-IMG kiểm phần còn lại: khung không hỏng vì một lần tạo hỏng.

Tiêu chí V của ADR 0013 ở WP này: V7, V8, V9, V10, V15 trọn; V16 phần trạng thái, revision, damage; V13 chạy lại. V1–V6 đã có ở
WP-T1/T2, chỉ chạy lại. V11, V12, V14 và phần pixel của V16 ở WP-IMG.

**V13:** mọi golden hiện có không đổi. Lệnh: các tệp golden trong `GPU_TESTS` với `MACON_REQUIRE_GPU=1`, không đặt
`MACON_UPDATE_GOLDEN`, và `git status` sạch sau khi chạy. Chạy ở t3h, sau commit mã cuối.

**Bốn ca ngân sách** chạy bằng `create_texture` cỡ biết trước, với trần đặt đúng biên và cộng trừ một byte. Ca (b) và (d)
không vẽ khung sau khi hạ trần: headless trả `Error::Budget` từ `run` khi khung vượt trần, là hành vi hiện có.

**Đột biến Rust (t3h):** mỗi đột biến của bảng ở mục 6 một đột biến ứng với nó, cộng: bỏ gắn sổ của bộ vẽ lười, bỏ kiểm thế
hệ ở ô tiến độ, phát sự kiện sau `exit`. Mỗi đột biến phải bị một test nêu tên bắt.

`offscreen_texture_device_loss_contract` hôm nay đòi `Error::Device(_)`. PR thêm `Error::DeviceLost` đổi kỳ vọng đó sang biến thể mới; t3d chạy
lại bản đã đổi.

## 8. Ngân sách hiệu năng (đăng ký trước khi đo; không nới)

P1, P2, P5, P6, P9 và mức 64 ms của P7 là số đề xuất của kế hoạch, không phải của ADR. Trượt thì ghi "KHÔNG ĐẠT" và hỏi chủ dự
án. Đo bản `--release`, xen kẽ ABBA giữa `main` và nhánh, ít nhất 24 vòng.

<!-- gen:perf-t3 -->
| Mã | Đo gì | Ngưỡng | Số nền | Phép so | Máy |
|---|---|---|---|---|---|
| P1 | Thời gian thêm của một sự kiện không đụng texture | p50 ≤ +100 ns | t3a: `context_event_overhead_timing` | t3f: `context_event_overhead_timing` | home1, CPU |
| P2 | Thời gian thêm của tạo rồi huỷ ảnh 1×1 qua `Context` so với gọi thẳng `OffscreenRenderer` | p50 ≤ +1 µs | t3a: `texture_call_overhead_timing` | t3e: `texture_service_overhead_timing`; t3g: `public_texture_call_overhead_timing` | home1, lavapipe |
| P3 | Tạo ảnh 1024² qua `Context`, cột "lời gọi" | có alpha p95 ≤ 4 ms; đục p95 ≤ 2 ms (ADR 0013 6.2) | t3a: `offscreen_texture_upload_timing` | t3h: `public_texture_upload_timing` | home1, lavapipe |
| P4 | Khung không dùng texture | p95 ≤ +5% | t3a: `examples/frame_report.rs` | t4a: `examples/frame_report.rs`; t3h: `examples/frame_report.rs` | home1, lavapipe |
| P5 | Phân giải và lấy N báo cáo | tỉ lệ 100k/10k ≤ 14 | không cần | t3b: `texture_report_cost_timing` | home1, CPU |
| P9 | Thời gian mỗi lần đổi revision khi một texture được cập nhật liên tục, không lấy damage, cạnh N texture đứng yên | tỉ lệ N = 100k / N = 1k ≤ 2 | không cần | t3b: `damage_compaction_cost_timing` | home1, CPU |
| P6 | Rút tiến độ khi có byte chờ (huỷ hoặc upload) | p95 ≤ 50 µs | không cần | t3c: `texture_progress_poll_timing` | home1, lavapipe |
| P7 | Luồng UI bị chặn trong `create_texture` ở cửa sổ (R-4, X-M) | 1024² như P3; 4096² có alpha p95 ≤ 64 ms | không cần | t3h: `examples/texture_window.rs` | RTX 5060, người ngồi máy (#116) |
<!-- /gen -->

Số nền ở t3a đo trên mã chưa đổi, nên chỉ gọi thẳng `OffscreenRenderer`. P2 so hai lần: qua service nội bộ ở t3e, qua `Context` công
khai ở t3g; cả hai phải đạt.

P3: `offscreen_texture_upload_timing` gọi thẳng `OffscreenRenderer::create_texture`, nên chỉ làm số nền. t3h thêm
`public_texture_upload_timing`: cùng ảnh, cùng số mẫu và thứ tự ABBA, nhưng đo quanh `Context::create_texture` trong `App::event` của
headless. Ngưỡng áp cho phép đo này.

P7 không chặn merge nhưng chặn việc tuyên bố đạt trên GPU thật.

### 8.1 Số nền t3a

Đo ở mã của `b01b948` (mã sản phẩm như `867aa8c`), home1, bản `--release`, llvmpipe (LLVM 15.0.7), hai lượt liền nhau, `gate.sh` giữ khoá độc quyền.
Tải máy lúc bắt đầu lượt 1, lượt 2 và lúc xong: 1,98; 5,81; 3,71 (một phần là chính phép đo). Đây là số tham khảo: bước so phải đo lại nền cùng lúc
với nhánh, xen kẽ, không so với số cũ.

| Mã | Đại lượng | Lượt 1 | Lượt 2 |
|---|---|---|---|
| P1 | một sự kiện, p50 / p95 | 124,1 / 124,3 ns | 123,4 / 130,4 ns |
| P2 | tạo rồi huỷ 1×1, p50 / p95 | 9,885 / 11,318 µs | 11,227 / 12,063 µs |
| P3 | `create_texture` 1024² đục, p50 / p95 | 0,767 / 0,936 ms | 0,745 / 0,845 ms |
| P3 | `create_texture` 1024² có alpha, p50 / p95 | 2,046 / 2,799 ms | 2,082 / 2,802 ms |
| P4 | khung (CPU), không đo GPU, p50 / p95 | 23,467 / 25,616 ms | 23,476 / 25,156 ms |
| P4 | khung (CPU), mức `GpuTimings`, p50 / p95 | 25,084 / 27,025 ms | 25,196 / 26,395 ms |

P2 lệch 1,34 µs giữa hai lượt, **lớn hơn** ngưỡng +1 µs của nó: t3e và t3g phải so xen kẽ trong một lần chạy, không trừ hai số đo riêng.

Cách tính P2, đăng ký trước khi đo (review #264): trong **một** tiến trình, mỗi cặp là ABBA (A gọi thẳng `OffscreenRenderer`, B qua `Context`); lấy hiệu
B − A của từng cặp; kết luận bằng trung vị các hiệu kèm khoảng tin cậy 95 %. Đạt khi cận trên ≤ +1 µs, không đạt khi cận dưới > +1 µs, còn lại là "chưa kết
luận được". Cần máy rảnh. Nền đo lại cùng lúc: số của `b01b948` có trước `gpu_shortage` của t3c nên không dùng để so.

### 8.2 Biên dịch thử của t3a

Chèn hàm kiểm vào `runtime/context.rs` của một cây tạm, `cargo check`, không đổi mã trong repo:

| Câu hỏi | Kết quả |
|---|---|
| `Context` hôm nay có `Send`, `Sync`, và hiệp biến theo tham số thời gian sống không | có, cả ba |
| `OffscreenRenderer` có `Send`, `Sync` không | có |
| Cách mượn ở 4.1 với `&mut dyn` trong `Context` có biên dịch không | có |
| Có trường `&mut dyn ResourceService` thì `Context` còn `Send` không | **không** (`E0277`) |
| Với `&mut (dyn ResourceService + Send)` | còn `Send` |
| Trường đó có giữ tính hiệp biến không | **không**: `&'c mut (dyn Trait + 'a)` làm `Context<'a>` bất biến theo `'a` |

Kéo theo cho t3e: trait phải mang `Send` trên native để không bỏ mất `Send` mà `Context` đang có. Tính hiệp biến thì mất với cách mượn này; t3e phải quyết đó có là
đổi hành vi biên dịch của API công khai không.

**Quyết ở t3e:** có, nên không để mất. Kiểu `struct Borrowed<'a>(&'a Context<'a>)` của ứng dụng dựng được từ `&mut Context` chỉ nhờ tính hiệp biến. `&'a mut (dyn
ResourceService + 'static)` vẫn hiệp biến theo `'a`; đổi lại, bên cài phải là `'static`, nên headless sở hữu bộ vẽ thay vì mượn. `Context` cũng đang có
`Sync`, nên trait đòi cả `Send` lẫn `Sync` trên native. Cả hai có test `context_keeps_its_auto_traits`.

### 8.3 Kết quả ở t3b

home1, bản `--release`, hai lượt, máy đang có việc khác (tải khoảng 42–47):

| Mã | Lượt 1 | Lượt 2 | Ngưỡng | Kết luận |
|---|---|---|---|---|
| P9 | 254,6 ns (N = 1k), 198,1 ns (N = 100k): tỉ lệ 0,78 | 176,5 và 183,3 ns: 1,04 | ≤ 2 | đạt |
| P5 | 1,862 ms (10k), 20,886 ms (100k): tỉ lệ 11,22 | 2,579 và 25,787 ms: 10,00 | ≤ 14 | đạt |

Số mục duyệt mỗi lần ghi của P9 (không phụ thuộc máy): 1,97 ở N = 1k và 1,50 ở N = 100k, dưới trần 2 của 4.3.

### 8.4 Kết quả ở t3c

Cùng lần chạy với 8.3; 2.000 mẫu mỗi lượt, mỗi mẫu còn byte chờ cả hai loại:

| Mã | Lượt 1 | Lượt 2 | Ngưỡng | Kết luận |
|---|---|---|---|---|
| P6 | p50 1,08 µs, p95 1,30 µs, lớn nhất 2,55 µs | p50 0,97 µs, p95 1,28 µs, lớn nhất 11,14 µs | p95 ≤ 50 µs | đạt |

## 9. Thang bước

Mỗi bước là một PR. Hoàn thành khi test của bước ở mục 7 xanh, test cũ xanh, cổng đầy đủ trên home1 xanh với
`MACON_REQUIRE_GPU=1`, `cargo check` cho `wasm32-unknown-unknown` (có và không `--tests`) sạch cảnh báo, và codemap khớp.
Thứ tự của cả hai WP, sinh từ `DEPS` trong `check_plan.py`:

<!-- gen:deps -->
| Bước | Chỉ merge sau |
|---|---|
| **t3a** | `main` |
| **t3b** | t3a |
| **t3c** | t3b |
| **t3d** | t3c, PR sửa ADR 0013 và 0014 (#225), PR thêm `Error::DeviceLost` |
| **t3e** | t3d, PR sửa ADR 0013 và 0014 (#225), PR thêm `Error::DeviceLost` |
| **t3f** | t3e |
| **t3g** | t3f |
| **t3h** | t3g |
| **t4a** | t3d |
| **t4b** (sau Beta) | `main` |
| **t4c** | t3g, t4a |
<!-- /gen -->

- **t3d và t3e chỉ merge sau hai PR**, theo đúng thứ tự: PR sửa ADR 0013 và 0014 (chủ dự án merge), rồi PR thêm `Error::DeviceLost` ở mọi chỗ
  engine báo mất device. Lý do: chữ ADR hôm nay cấm biến thể `Error` mới và đòi G2 kết luận trước; và t3d là bước đầu tiên có test đòi
  `Err(DeviceLost)`. `check_plan.py` từ chối ô `Err(DeviceLost)` nào được giao cho test đứng trước PR thứ hai.
- Các bước sau t3d (t3f, t3g, t3h, t4a, t4c) chờ hai PR đó qua t3d. Viết mã trước trên nhánh thì được; merge thì không.
- t3a, t3b, t3c không chờ PR nào ngoài chúng. t4b hoãn sau Beta (`changes/WP-T4.md` mục 5).

| Bước | Nội dung | Điều kiện hoàn thành thêm |
|---|---|---|
| **t3a** | Hai bench số nền của P1 và P2 (gọi thẳng `OffscreenRenderer`) trên mã chưa đổi; ghi số nền của P1–P4. Kiểm bằng biên dịch thử: `Context` hôm nay có `Send` không; `&mut dyn` trong `Context` có biên dịch với cách mượn ở 4.1 không | Số nền hai lượt ghi vào tài liệu này; không đổi mã sản phẩm |
| **t3b** | Hàng báo cáo, tách phân giải khỏi damage, `Gpu::open_texture_attempt` ở cả hai đường vẽ (D3), trần damage (4.3); mô hình `ownership_model` của WP-T1/T2 thêm phân giải không kèm lấy damage | D1–D3; P5, P9 |
| **t3c** | Mốc submit, ô tiến độ, `poll` không chặn, cho cả byte chờ trả và byte upload (4.4) | B1, B2, U1, U2; P6; `reclaim` vẫn trả `Ok(false)` ngay khi không có byte chờ |
| **t3d** | Công khai bốn phương thức của `OffscreenRenderer` | Doctest; R1, R2, L1–L3; sửa `///` nói "`render` là mốc công bố" ở `create_texture`, `update_texture` |
| **t3e** | `ResourceService`, trường `resources`, hai cài đặt, headless lười, bốn ca ngân sách | V7, V8, V9; P2 |
| **t3f** | Biến thể `PlatformEvent::TextureStatus`, lượt phát ở cửa sổ và headless | E1–E5, L1, L2; P1; `engine_owned_name` (`headless.rs:395`) coi sự kiện là của engine; tài liệu "Thứ tự phát" cập nhật |
| **t3g** | Công khai tám phương thức của `Context`; ví dụ `texture_window`; `docs/SDK.md` (mẫu luồng nền giải mã rồi `Proxy::wake`; các câu mà Q1, Q2, Q6 ở mục 12 đòi), tài liệu của `Context` và câu "không vẽ thì không cần adapter" | V7–V10, V15; P2; ví dụ biên dịch trên CI |
| **t3h** | P3, P4 và kết luận hiệu năng, đột biến, V13, người chạy ví dụ cửa sổ, `docs/RELEASE_NOTES.md` cho phần WP-T3 | Mọi ngưỡng có kết luận; biên bản V10 |

Sự kiện (t3f) đứng trước phương thức `Context` (t3g) để API công khai ra đời đã đủ hợp đồng. Ghi chú phát hành có hai đổi
hành vi: thao tác tài nguyên có hiệu lực ngay trong `event`; headless cần adapter khi tạo tài nguyên.

**V10, việc của người xem:** chạy `texture_window`; phím tạo, cập nhật, huỷ texture; cửa sổ in `gpu_bytes_held` và sự kiện.
Đạt khi mọi hàng dưới đây đúng, và thu nhỏ rồi phục hồi không làm mất sự kiện. Số sự kiện là E1, E2 và Q4, không phải "mỗi thao
tác một sự kiện"; mô hình chạy cùng kịch bản, trừ hàng cuối.

| Bước, mỗi bước một phím | Sự kiện sau phím đó | `gpu_bytes_held` |
|---|---|---|
| Tạo một texture | đúng một `Ready` | tăng cỡ texture |
| Cập nhật một lần | đúng một `Ready` | không đổi |
| Cập nhật ba lần trong cùng một phím | đúng một `Ready` | không đổi |
| Huỷ texture đang `Ready` | không | chưa giảm ngay; về giá trị đầu sau vài khung |
| Tạo rồi huỷ trong cùng một phím | không | tăng, rồi về giá trị đầu sau vài khung |
| Tạo ảnh vượt `max_texture_dimension` | không; lời gọi trả `Err(InvalidSize)` | không đổi |

Các trường `textures`, `texture_bytes` chỉ có từ WP-T4, nên ví dụ in chúng ở t4c.

## 10. Tương tác với PR đang mở

Đối chiếu ở `main` `4214f36`. #193, #195, #206, #218 và kế hoạch WP-IMG **đã merge**; #195 là `changes/WP-LAYER-POOL.md`. Ba kế hoạch
#193, #195, WP-IMG chưa có mã trên `main`. Còn mở: #199, #224 (WP-IMG i1), #225.

| Điểm chạm | Phía WP-T3 | Phía kia | Quy tắc |
|---|---|---|---|
| Phân giải và lấy damage: `open_texture_attempt` (`gpu/context.rs:869`) | t3b tách nó từ `publish_textures` (4.3) | WP-IMG i2 phân giải ở đầu `draw_frame` (S1, I13); i3 đánh dấu damage đã lấy trên bản ghi ảnh của khung trước (D3 **của WP-IMG**: lần thử lỗi không nuốt thay đổi) | Theo S1: mọi đường vẽ phân giải trước khi dựng. i2, i3 dự kiến merge trước; t3b rebase, giữ I13 xanh, đổi lời gọi ở `draw_frame` thành chỉ phân giải, và đưa damage mà `open_texture_attempt` trả về vào đúng chỗ đánh dấu của i3. Báo cáo sinh ở mọi lần phân giải phải vào hàng, không bị bỏ như `_published` hôm nay |
| Xin khung khi ảnh đang hiện sang `Failed` | t3f có lượt phát, không xin khung | WP-IMG i5 (R1) | i5 chờ t3b, t3f, t3g; WP-T3 không chờ i5 |
| Ô tiến độ và `Queue::on_submitted_work_done` | t3c, `Gpu::submit_frame` (`gpu/context.rs:412`) | #195 bước pb1, mục 3.3.3: cùng cơ chế cho sổ pool | Một ô duy nhất trong `Gpu`. Bên merge trước giao ô; bên sau thêm sổ của mình vào chỗ rút và vào điều kiện đăng ký callback (còn byte chờ ở bất kỳ sổ nào, hoặc còn byte upload). Quy tắc rút: `note_completed` rồi một `maintain`. Ô giữ mốc lớn nhất (4.4) cho cùng kết quả với ghi từng báo, vì `note_completed` lấy max |
| Hẹn bảo trì khi cửa sổ đứng yên | Không thêm (Q6) | #195 Q-P16 (a): chỉ cho sổ pool | Khi pb1 có, thêm điều kiện "sổ texture còn byte chờ" vào hẹn đó |
| `about_to_wait` (`platform/mod.rs:827`) | Lượt phát, `WaitUntil(bây giờ)` khi còn báo cáo | pb1, pc2 thêm hạn vào `min` | Mỗi bên thêm một vế; bên sau rebase |
| Ngân sách kho: `texture_budget` (`gpu/context.rs:779`) | Không đổi công thức | #195 bước pb2 thay `targets.bytes()` bằng `accounted().total` (B2-3) | Độc lập. Sau pb2, bốn ca ngân sách phải chạy lại: byte chờ của pool làm trần kho nhỏ hơn |
| `reclaim_textures` (`gpu/context.rs:855`) và mốc GPU rảnh | t3c đổi cách đánh số mốc | #193 mục 3.1 dựa vào `Ok(false)` khi không có byte chờ, vào `gpu_idle` ở `offscreen.rs:574` và `idle_count` | Giữ hai hành vi và ba chỗ gọi. Kho của f4 trên cửa sổ hôm nay không có mốc hoàn thành; khi t3c có trước, f4 đọc cùng ô tiến độ. ADR mà f4 chờ (#206) đã merge, nên không giả định t3c tới trước: bên sau rebase |
| Một sổ chung texture và pool | Không làm | #195 để lại cho WP riêng sau pb2 | WP-T3 chỉ dùng sổ hiện có của kho |

- **Giả định:** WP-T3 không cần mã nào của #195 hay #193. Sổ `ResourceLedger` mà kho dùng đã ở `main`.
- **Thứ tự với WP-IMG:** đã quyết (2026-12-22, theo ủy quyền) là i1–i4 merge trước WP-T3. Không bước nào của WP-T3 cần mã của WP-IMG, nên thứ tự
  này không nằm trong `DEPS`; nếu t3b tới trước i2 thì i2 rebase theo cùng quy tắc ở bảng.
- **Thứ tự đề xuất:** t3a, t3b, t3c trước pb1 nếu được. t3e và t3f không chạy song song với WP nào sửa `Context` hoặc
  `Commands`. #199 (WP-LAYER b4) sửa `gpu/context.rs`, `offscreen.rs`, `resource/mod.rs` nhưng **không** chặn t3c: nó merge khi
  đạt, bên sau rebase (quyết 2026-12-22). #207, #208 là PR ADR khác; kế hoạch này không dựa vào chúng. PR ADR mà t3d chờ là #225.

## 11. Rủi ro

- Lời gọi tạo ảnh lớn chặn luồng UI (nhân alpha, chờ error scope). P7 đo; tài liệu khuyên giải mã ở luồng nền.
- Trên Windows, vòng lặp kéo giãn cửa sổ có thể hoãn `about_to_wait`: sự kiện texture tới muộn, không mất.
- Thêm `dyn` vào `Context` có thể làm mất `Send` hoặc tính hiệp biến của kiểu công khai này. t3a kiểm, test
  `context_keeps_its_auto_traits` giữ (A1).

## 12. Quyết định

Ngày 2026-12-22, các câu hỏi dưới đây được **quyết theo ủy quyền của chủ dự án**: chủ dự án giao Opus review và duyệt. Đây không phải lời
của chủ dự án. Ủy quyền này không duyệt trước chữ ADR: PR sửa ADR vẫn do chủ dự án merge.

| # | Câu hỏi | Quyết | Lý do | Kéo theo |
|---|---|---|---|---|
| **Q1** | ADR 0013 mục 9 đòi "G2 kết luận" trước khi merge đường cửa sổ. Bỏ cho WP-T3? | **Bỏ** | G2 chưa bắt đầu, cần người ngồi máy, và không có trong điều kiện Beta. Khung cửa sổ hôm nay cũng không lấy `lock_gpu`, nên khoá riêng lời gọi texture không bảo vệ được gì | SDK ghi: `OffscreenRenderer` ở luồng khác chạy cùng lúc với cửa sổ là chưa kiểm. G2 sau này phải bao cả `ResourceService`. Sửa ADR 0013 mục 9 |
| **Q2** | Phân giải ngay sau `App::event`, không cần khung (4.2)? | **Có** | Kết quả error scope đã có khi lời gọi trả về (native). Giữ chữ cũ thì ứng dụng chờ `Ready` mới vẽ sẽ kẹt | SDK mô tả lượt phát. Sửa ADR 0013 QĐ-5 |
| **Q3** | Hàm đọc sau mất device trả gì? | **`Err`**, loại `DeviceLost` | Khớp `TextureStore::info` đã merge (`gpu/textures.rs:624`), vốn trả `Err` khi mất device; loại lỗi theo quyết định `DeviceLost` bên dưới | `Failed(DeviceLost)` tới qua sự kiện và `flush_resources` (L1). Sửa ADR 0013 QĐ-9, K7 |
| **Q4** | Gộp sự kiện? | **Gộp**: mỗi texture một sự kiện mỗi lượt, mang trạng thái lúc phát | V15 của ADR đã đòi hai `update` liên tiếp gộp một sự kiện | E1, E4. Sửa câu "mỗi lần chuyển" ở ADR 0013 QĐ-5 |
| **Q5** | `Diagnostics::images_skipped` thuộc WP nào? | **WP-IMG**, bước i2 | Ở WP-T4 nó luôn bằng 0 vì chưa có `Primitive::Image` | Không ảnh hưởng WP-T3 |
| **Q6** | Cửa sổ đứng yên tự thức để trả byte? | **Không** ở WP-T3 | Dùng hẹn bảo trì của #195 khi có | SDK ghi: sau lần huỷ cần ít nhất hai khung byte mới về; cửa sổ đứng yên giữ byte tới khi có thêm khung hoặc lần tạo thiếu chỗ (sửa ở t3f, 14.10) |
| **Q7** | `gpu_layer_bytes`, `transient_peak_bytes` | **Hoãn sau Beta**, trái khuyến nghị của kế hoạch | Ở `changes/WP-T4.md` mục 7 | t4c không chờ t4b |
| **Q8** | Lỗi đã ghi rồi mất device: báo lỗi nào? | **Giữ lỗi đã ghi** (L2) | Đúng mã đã merge: `result.and(Err(DeviceLost))` trong `resolve_all` (`gpu/textures.rs:668`) | Sửa ADR 0013 QĐ-9 để nêu thứ tự |
| **DeviceLost** | Loại lỗi khi mất device | **Thêm `Error::DeviceLost(String)`**, dùng ở mọi chỗ báo mất device: khung cửa sổ, offscreen, texture (gồm bản blocking), khởi tạo | Hôm nay nhiều nơi tự ghép thông báo vào `Error::Device`, nên ứng dụng không phân biệt được mất device với lỗi khác; chỉ đổi ở cửa sổ thì vẫn mơ hồ. `Error::Device` giữ cho validation, tạo device thất bại, và `Context` không có bộ vẽ | PR riêng, sau PR ADR. Đổi hành vi ở bản alpha: mã bắt `Error::Device(_)` khi mất device phải sửa, nên phải có trong ghi chú phát hành. Sửa ADR 0013 (QĐ-9, K7) và ADR 0014 4.3 |

Bảy diễn giải I-1..I-7 ở mục 5: đồng ý.

Không còn câu hỏi nào chặn t3a–t3c. Từ t3d trở đi còn chờ hai PR ở mục 9.

## 13. Việc chuyển sang WP triển khai

- `Context` có `Send` hôm nay không, và trait có cần giới hạn `Send` trên native không (t3a). **Đã trả lời:** có, và cần (8.2).
- Hàm dựng bộ vẽ headless nhận lỗi tiêm để test thiếu adapter mà không cần máy không có adapter (t3e).
- `poll(PollType::Poll)` có chạy callback của submit vừa xong trên lavapipe và DX12 đúng như tài liệu wgpu không (t3c). **Trên lavapipe: có**
  (T14, đoạn không ai khác `poll` hay submit). DX12 chưa kiểm: cần CI Windows hoặc máy thật.
- Bao nhiêu khung trễ giữa lần huỷ và lúc byte về, trên cửa sổ thật (t3h, ghi cùng V10).
- OOM thật trên đường cửa sổ: chỉ kiểm bằng tiêm lỗi như WP-T2. Issue #202 (OOM thật với ảnh không đục) đã
  sửa ở #211, đã có trong `main`; t3d viết trên bản đó.

## 14. Rà cùng lớp sau review

### 14.1 Codex r1

Ba lỗi chặn của r1 thuộc ba lớp. Mỗi bất biến (R, H, A, E, D, B, L, S), mỗi hàng bảng ở đây và ở `changes/WP-T4.md` được hỏi
lại ba câu, rồi đối chiếu với mã đọc bằng Strix:

1. **Câu tuyệt đối** ("mọi", "không", "đúng một"): có lời gọi nào phạm không, kể cả bản blocking và headless chưa có bộ vẽ?
2. **Hai nguyên nhân cùng lúc**: khi hai hàng cùng khớp thì hàng nào thắng, và mã đã merge chọn gì?
3. **Mốc thời gian**: sự việc xảy ra, hay engine thấy nó? Ai là người thấy đầu tiên?

| Lớp | Chỗ sai tìm thêm ngoài r1 | Sửa ở |
|---|---|---|
| 1 | Lời gọi tạo ở H0 bị từ chối vẫn để lại bộ vẽ | R1 |
| 1 | "Trạng thái không đổi giữa chừng một `event`": chính `update` đổi nó sang `Pending` | 4.2 mục 2 |
| 1 | "Mọi thao tác trả `Err(Device)`": huỷ tay cầm chết trả `InvalidHandle`; "đúng một lần" không đúng khi huỷ hoặc `exit` | L1 |
| 1 | "Tạo, cập nhật: byte chờ không đổi": có thể giảm khi lời gọi xử lý khoản cũ | WP-T4 mục 2 |
| 2 | Hai thao tác hỏng vì hai lý do trên cùng texture; mất device giữa lời gọi | L2 |
| 2 | Huỷ sau mất device: hàng "Huỷ" nói byte chờ tăng, thật ra 0 | WP-T4 mục 2 |
| 3 | Mất device: byte về khi engine ghi nhận; hàm đọc không ghi nhận | 4.4 (r2: huỷ tay cầm không hợp lệ cũng không, L3) |
| 3 | Mô hình không rút tiến độ ở đầu lần thử vẽ như 4.4 viết | `model.py`, đột biến `frame_skips_drain` |

Các mục còn lại (H1, H2, A1, E1–E5, D1, S1, S2, S4) đứng vững với ba câu trên. Rà bằng đọc nên không loại trừ hết.

Hai điều Codex nêu mà kết quả khác đề xuất: D2 với texture đã huỷ tách thành điều kiện riêng (thêm đúng mục huỷ); và nén
damage không chỉ thiếu chứng minh mà **sai**: cách nén cũ không phải O(1) khấu hao, nên 4.3 đổi thuật toán.

### 14.2 Codex r2: đổi cấu trúc

Ba lỗi chặn của r2 cùng một lớp với r1: văn, mô hình, Oracle và bảng nói khác nhau. Sửa từng chỗ đã không đủ, nên đổi cấu trúc:

| Trước | Sau |
|---|---|
| Bảng ma trận sinh từ `Machine`, bảng `Err` từ kỳ vọng riêng, bảng vòng đời WP-T4 viết tay | Cả ba là phép chiếu của `contract.py` |
| Oracle nhận báo cáo bước nội bộ từ bộ chạy (lần phân giải, rút tiến độ, chờ GPU) theo đúng luồng của `Machine` | Oracle chỉ thấy lời gọi và sự việc bên ngoài, tự suy các mốc đó |
| Thứ tự bước là một đường thẳng `t3a … t4c`: t4a "sau" t3h nên t4a dùng API của t3d không bị báo | Đồ thị phụ thuộc; từng ô × test được kiểm với bước, mục `pub`, và nơi đặt test |
| Tiêu chí bắt buộc là danh sách gõ tay | Bất biến định nghĩa trong văn và điều kiện ở thang bước đều phải có test |

Luật mới tìm thêm các lỗi cùng lớp mà r2 chưa nêu:

- lượt phát khi không có bộ vẽ được giao cho test ở t3e, trước khi có lượt phát (nay là test riêng ở t3f);
- `stats_snapshot_is_taken_before_the_event` ở t4a cần tạo texture **trong** một sự kiện, tức API của t3g (nay ở t4c);
- tiêm lỗi và mất device giả chỉ có trong crate, nên hàng `create_texture_blocking` hỏng không thể nằm ở test công khai (WP-T4 mục 3).

**Phạm vi của bộ kiểm:** nó chứng minh các bảng, hai bên mô hình và kế hoạch test nhất quán với nhau. Nó không chứng minh hợp đồng
đúng với ADR, không đọc được câu văn, và không biết một test có thật sự kiểm ô được giao hay không.

### 14.3 Codex r3

Hai lỗi chặn đều có thật, tái hiện được trên mô hình cũ, và cùng lớp "mô hình lệch hợp đồng":

| Lỗi | Vì sao lọt | Sửa |
|---|---|---|
| Oracle suy "có bộ vẽ" từ số texture, trái R1 và H1 | Chuỗi vét cạn và ngẫu nhiên chỉ chạy cửa sổ và offscreen | Oracle suy từ lời gọi tạo hoặc khung đầu tiên; headless vào cả hai loại chuỗi; đột biến `refused_drops_renderer` |
| Hàng báo cáo của `Machine` lớn theo lịch sử tạo và huỷ, trái 4.3 | Trần đem so là số texture **từng** tạo | Bia mộ và nén như 4.3; trần theo texture còn sống; đột biến `destroy_keeps_report`, `reports_never_compact` |

Giới hạn 50 sự kiện mỗi lượt của `Machine` không có trong hợp đồng, đã bỏ. Hai lỗ hổng ở dữ liệu hay luật được sửa: V7 ở thang bước
cần đủ V7a–V7d, và P4 ở t4a có trong bảng phép đo. Ba điểm còn lại của r3 về bộ kiểm chỉ **thu hẹp tuyên bố**, không thêm luật:

- đường nội bộ chỉ được so tên cuối, không so kiểu mang nó. Các đường `main` được đối chiếu đầy đủ `Kiểu::tên` bằng Strix một
  lần, ở lần sửa này;
- chữ ký không được so từ khoá `pub`;
- hàng có lỗi tiêm bị thiếu không bị phát hiện (mục 6).

### 14.4 Codex r4

Bảy phát hiện đều đúng khi đối chiếu với mã và đã sửa. Hai lỗi chặn được rà theo cả lớp:

| Lỗi | Rà cả lớp | Kết quả |
|---|---|---|
| t4c viết tài liệu cho hai trường của t4b mà không chờ t4b | Mọi bước viết SDK, ví dụ, ghi chú phát hành (t3g, t3h, t4c) so với mọi bước giao mục `pub` | Chỉ t4c thiếu. Luật `DOC_STEPS` giữ điều này (t4b sau đó được hoãn, xem 14.5) |
| Theo dõi tiến độ chỉ gắn với byte chờ trả, nên byte upload không về | Mọi loại byte chờ của kho (chờ trả, upload, CPU tạm) × mọi nơi sinh, đăng ký, rút, chờ, mất device | Upload thiếu ở đăng ký, ở điều kiện `poll` và ở lần rút trước khi chờ. Viết lại 4.4; U1, U2; mô hình có `uploads` |

Năm phát hiện còn lại:

- lần thử vẽ bị bỏ trước submit nay là một thao tác của mô hình (`drop`), với đột biến `drop_counts_as_submit`;
- P3 có phép đo riêng qua `Context`;
- bộ kiểm đọc được mã con như `V7a` và khoảng `V7a–V7d`;
- damage được so theo **số mục** của từng texture, với đột biến `destroy_drops_waiting`;
- `--write` chỉ ghi khi mọi phép kiểm trên nội dung mới đều xanh.

Bảng 3.3 không có cột byte upload: mô hình so nó giữa hai bên sau mỗi bước, và so với bốn ca viết tay.

### 14.5 Ghi quyết định 2026-12-22

- Hợp đồng và mô hình từng dùng chung `Err(Device)` cho "không có bộ vẽ", validation và mất device, nên không phép kiểm nào thấy được nhầm lẫn giữa
  chúng. Nay mất device là `Err(DeviceLost)`; ba đột biến `lost_is_device`, `blocking_lost_is_device`, `no_renderer_is_lost` giữ ranh giới này.
- `check_plan.py`: hai PR ngoài WP nằm trong đồ thị bước; t4b nằm trong danh sách hoãn. Không bước Beta nào được chờ bước hoãn, và test của bước hoãn
  không được tính cho tiêu chí Beta. Mỗi luật có ca self-test làm nó đỏ.

### 14.6 Review Opus ở `56f03e5`

| Phát hiện | Kiểm bằng mã | Sửa |
|---|---|---|
| A1 (chặn): kế hoạch nói khung cửa sổ không phân giải, WP-IMG đã merge nói có | Đúng: `Runner::dispatch_event` gọi `Renderer::render` ngay sau `App::event`, trước `about_to_wait` | D3; hàng P, PU, LP của "lần thử vẽ"; hàng mới PE, PV; ba đột biến `window_skips_settle`, `damage_before_settle`, `frame_drops_reports`; WP-IMG vào mục 10 |
| A2: #199 không chặn t3c | Đúng | Mục 10 |
| A3: "chưa có primitive nào hiện texture" sẽ sai sau i2 | Đúng | 4.2 mục 6 |
| A4: 18 trên 50 neo lệch với `main` | Đúng | Gộp `main` (tới #218), sửa neo trong văn và trong `ANCHORS` |
| Nhỏ: #202, issue của t4b, khung ẩn | Đúng: #211 đã merge, issue #219 đã mở, `is_drawable` trả về trước khi chạm kho | Mục 13; WP-T4 mục 7; 3.3 |

Chỗ đặt lời gọi khác đề xuất ở một điểm: chỉ đặt ở đầu `draw_frame` như S1 thì đủ cho WP-IMG nhưng không đủ cho L3, vì `Renderer::render` trả về
sớm khi mất device (4.3).

A1 lọt vì hợp đồng, `Machine` và `Oracle` cùng chép một câu sai, và không gì so kế hoạch này với kế hoạch khác. `check_plan.py` nay có
`NEIGHBOURS`: các câu của `changes/WP-IMG.md` mà kế hoạch này dựa vào phải còn nguyên chữ. Nó báo khi bên kia **đổi**, không hiểu được nghĩa, và
không biết một điểm chạm chưa được liệt kê.

### 14.7 Review mã t3a–t3c (Opus, bằng đọc mã)

| Phát hiện | Kiểm bằng mã | Sửa |
|---|---|---|
| Quan trọng: `poll` của lần rút tiến độ có thể panic khi driver báo mất device | Đúng: `Device::poll` của wgpu 31 gọi `handle_error_fatal` cho mọi lỗi không phải hết hạn; Vulkan trả được lỗi đó khi đọc fence. Trước t3c đường cửa sổ không gọi `poll` ở đầu khung | `poll_progress`: panic mà device đã được ghi nhận là mất ⇒ mất device; panic khác ném tiếp. Test `device_loss_found_by_the_progress_poll_is_noted` |
| Nhỏ: `create` trả `Budget` khi chính lần rút thấy mất device | Đúng | Kiểm lại sức khoẻ sau lần rút. Test `create_reports_a_device_loss_found_while_draining` |
| Nhỏ: device mất **giữa** một lời gọi thì lời gọi trả lỗi nhưng chưa ghi nhận (L3); byte chờ về 0 ở lời gọi kế tiếp | Đúng, cửa sổ đua rất hẹp | Chưa sửa; việc của t3d, nơi L3 có test |
| Nhỏ: `wait_idle` cũng panic như trên khi mất device lúc đang chờ | Đúng, có sẵn trên `main` | Chưa sửa; nên làm cùng `Error::DeviceLost` |

### 14.8 Quyết định ở t3d

| Điểm | Kiểm bằng mã | Quyết |
|---|---|---|
| `Error::DeviceLost` chưa có trên `main` | PR #249 còn mở ở `c7b6329` lúc làm t3d; nay đã vào `main` (`79de34d`) | Nhánh t3d gộp sẵn #249, rồi gộp lại `main` có nó. Thứ tự merge ở mục 9 giữ đúng |
| Device mất **giữa** lời gọi mà lời gọi không ghi nhận (14.7) | Đúng | `noting_loss`: lời gọi tạo, cập nhật hay chờ GPU trả lỗi trên device đã mất thì ghi nhận ngay. Test `device_loss_inside_a_call_is_noted_by_that_call` |
| Issue #250: chờ GPU mà driver báo mất device thì wgpu panic; `OffscreenRenderer::new` không kiểm mất device | Đúng ở cả ba chỗ (`wait_idle`, `read_back`, `new`) | Sửa: mọi `poll` của kho và của `read_back` đi qua `poll_checked`; `new` kiểm trước khi trả về. Còn lại: `panic = "abort"` vẫn sập, và panic hook vẫn chạy. Test `offscreen_device_loss_while_waiting_or_creating_is_an_error` |
| Issue #266: `poll` ở đầu khung cửa sổ trái W-7 | Đúng: `Queue::submit` của wgpu-core 31.0.1 tự chạy callback của submit đã xong | **Chưa sửa; việc của t3f**, trước t3g. Bỏ `poll` ở đầu khung đổi hợp đồng: hàng DG của "lần thử vẽ" chỉ còn trả byte khi callback đã chạy, B2 trễ thêm một khung, T14 phải viết lại. Lượt phát của t3f cũng rút tiến độ, nên phải quyết chung hai chỗ: cửa sổ đứng yên không submit thì không ai chạy callback. Đề nghị: đầu khung chỉ đọc ô tiến độ, giữ `poll` ở `create`/`update` khi thiếu chỗ; thêm `gpu/textures.rs` vào danh sách quét của `window_path_sources_never_wait_for_the_gpu`. Chưa có đường nào tới được ở cửa sổ khi `Context` chưa có API texture |
| Bản blocking phân giải **riêng** texture đó | — | `ByTexture::take_of`: lấy kết quả của một texture mà không đụng texture khác; so với danh sách ngây thơ trong `by_texture_matches_an_eagerly_compacted_list` |
| `flush_resources` có rút tiến độ GPU không | 4.4 không liệt kê nó | Không: nó chỉ phân giải, byte chờ về như trước |

Test có tên trong bảng mục 7 kiểm đường cửa sổ của L1, L3; phần qua `OffscreenRenderer` nằm ở `offscreen_device_loss_is_noted_by_blocking_calls`.

### 14.9 Quyết định ở t3e

| Điểm | Quyết |
|---|---|
| Hiệp biến, `Send`, `Sync` của `Context` | Giữ cả ba trên native (8.2). Trên `wasm32`, `Context` không còn `Send` và `Sync` vì tài nguyên wgpu ở đó gắn với một luồng; web hiện chỉ biên dịch |
| Mục `pub` mới | Không có. Các lời gọi vẫn là `pub(crate)`; `Context` công khai chúng ở t3g |
| Trait cài cho `Gpu`, không cho `Renderer` | Một bản cài thay vì hai; test không cần cửa sổ |
| Tài liệu người dùng về bộ vẽ lười của headless | Để t3g: trước đó ứng dụng không có cách gọi |
| Chỗ `platform` gán trường `resources` | Chưa có test: cần `ActiveEventLoop` thật. Phần dưới nó (`Gpu` qua `Context::service`) có T30. Ví dụ `texture_window` của t3g và V10 phủ chỗ này |
| Lỗi gắn sổ sau `App::event` | `run` trả `Err`, như ở `draw_frame`; không có test vì không dựng được lỗi đó (cặp tên và bản thể luôn mới) |
| P2 | `texture_service_overhead_timing` đã viết theo 8.1 (401 cặp ABBA, cùng một bộ vẽ) và chạy được. **Chưa đo**: cần máy rảnh |

### 14.10 Quyết định ở t3f

| Điểm | Quyết |
|---|---|
| Issue #266, `poll` ở đầu khung | Đúng, và lượt phát cũng sẽ mắc nếu dùng chung hàm rút. Tách: `drain_progress` chỉ đọc ô, `poll_progress` thêm `poll` và chỉ dùng ở `create`, `update` khi thiếu chỗ. Bảng 3.3 không đổi; định nghĩa "GPU xong" ở 4.4 nay gồm cả việc callback đã chạy |
| `poll` còn lại trong `create`, `update` và các lần chờ | Giữ: không có nó thì ứng dụng không vẽ khung nào không lấy lại được byte. Mất device đúng lúc đó vẫn sập nếu ứng dụng đặt `panic = "abort"`, như #250 |
| Byte khi cửa sổ đứng yên (Q6) | Sau lần huỷ cần ít nhất hai khung (callback của khung đầu chỉ chạy trong submit sau), nên cửa sổ đứng yên giữ byte tới khi có thêm khung hoặc lần tạo thiếu chỗ: hệ quả của việc bỏ `poll`. t3g ghi vào SDK |
| Hàm lượt phát của cửa sổ | `texture_turn` ở `runtime/resources.rs`, không biết winit: test chạy trên kho không GPU. `about_to_wait` gọi nó sau `MemoryPressure` |
| Khi nào cửa sổ thức lại ngay | Còn thao tác chưa phân giải hoặc báo cáo sinh sau mốc của lượt |
| Headless không có việc texture | Không mở lượt, nên không rút tiến độ và không ghi nhận mất device ở đó. Khung và lời gọi tạo, cập nhật vẫn làm; `render` của offscreen tự chờ GPU |
| Lượt phát và khung cùng mốc ở headless | Lượt phát trước khung mà chính callback đó xin. Ở cửa sổ thứ tự này do hệ điều hành quyết định, nên không phải hợp đồng |
| T50 | Vòng lặp cửa sổ mô phỏng chạy trên kho không GPU, so với một chuỗi cố định; `headless_sends_the_conformance_texture_events` (GPU) so headless với cùng chuỗi |
| Chỗ `about_to_wait` gọi lượt phát | Chưa có test: cần `ActiveEventLoop` thật. V10 phủ chỗ này |
| P1 | `context_event_overhead_timing` nay gồm một lượt phát không có việc. **Chưa đo**: cần máy rảnh. P6 cũng cần đo lại vì phép đo nay gọi `poll_progress` |
| Báo cáo đã xếp hàng rồi mới mất device | Vẫn phát (L1, mục 4.5), nên `Ready` có thể tới sau khung báo mất device. Rustdoc nói rõ điều này |
| Vòng lặp modal của Windows (kéo, đổi cỡ, menu) | Lượt phát chờ tới khi thao tác kết thúc: winit không gọi `about_to_wait` ở đó. Rustdoc nói rõ điều này |
| Review Opus bản chưa commit (bằng đọc mã) | 0 Critical, 0 Important, 4 Minor. Đã sửa ba: hai câu rustdoc ở trên, và test canh nay đếm cả chỗ gọi `textures.reclaim(`. Điểm thứ tư là hàng "Chỗ `about_to_wait` gọi lượt phát" |
| Lệnh cửa sổ (thu nhỏ, phóng to) gọi trong `TextureStatus` trên Windows | Review nêu nghi ngờ `Resized` có thể chờ tới thông điệp kế tiếp, như với `MemoryPressure`. Chưa kiểm được: cần cửa sổ thật |

### 14.11 Quyết định ở t3g

| Điểm | Quyết |
|---|---|
| Issue #276, byte chờ không về trên bề mặt `PostMultiplied` | Tái hiện được bằng `refused_post_multiplied_frames_still_return_destroyed_bytes`: bề mặt lớn lên, khung bị từ chối, ứng dụng huỷ texture, mọi khung sau vẫn bị từ chối. Sửa bằng submit rỗng ở 4.4 |
| Vì sao không trừ byte chờ khỏi phép kiểm trần, hay chờ GPU ở đó | Byte chờ vẫn là bộ nhớ GPU đang dùng, nên trừ đi là vượt trần thật. Chờ GPU trên đường cửa sổ bị cấm (W-7) |
| Mục `pub` | Đúng tám phương thức của mục 2, chữ ký theo ADR 0013 mục 4.1. Không thêm mục nào khác |
| `Context` không có bộ vẽ | `max_texture_dimension` trả `None`; bảy hàm kia trả `Error::Device`. T28 nay gọi qua phương thức công khai |
| `GPU_TESTS` trong `ci.yml` | Đã thêm dòng `texture_context` (PM, 2026-12-23: sửa `.github` chỉ để đưa test của chính WP này vào job GPU). P1, P2, P6 chưa đo, dời sang t3h. |
| P2 | `public_texture_call_overhead_timing` dùng chung thân với phép đo của t3e. **Chưa đo**: cần máy rảnh |
| Ví dụ `texture_window` | Chỉ biên dịch. V10 cần người xem ở t3h |

## 15. Đã chạy

### 15.0b t3g

Cổng đầy đủ (có `.rs`) ở commit `79c0a28`, chia phần chạy song song, mỗi phần `REMOTE_EXIT=0`; mỗi máy chỉ một tiến trình test GPU:

| Phần | Kết quả |
|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo doc` với `-D warnings` | đạt |
| doctest | 69 và 19 qua |
| `MACON_REQUIRE_GPU=1 cargo test --workspace --locked --lib --bins --examples` | thư viện 1.472 qua, 0 hỏng, 22 bỏ qua (`#[ignore]`) |
| `MACON_REQUIRE_GPU=1 cargo test --workspace --locked --test "*"` | 36 binary, 321 qua, 0 hỏng |
| `cargo check --target wasm32-unknown-unknown`, có và không `--tests`, `-D warnings` | đạt |
| `check_plan.py` đầy đủ, `check_boundaries.py`, `generate_codemap.py --check`, `check_user_docs.py` | đạt |
| Test của `tools/` (máy dev) | 306 trên 307 qua. Test `--help` của `tools/test_generate_codemap.py` hỏng vì console cp1252; đặt `PYTHONUTF8=1` thì tệp test đó qua cả 102 |

Đỏ trước khi sửa: test của #276 dừng ở `refused forever` với 16.384 byte chờ; T52–T55 không biên dịch được vì thiếu phương thức.

Chưa đo: P2 (cả hai phép so), P1 và P6 từ t3f. Chưa chạy ví dụ trên cửa sổ thật. Chưa chạy trên DX12.

### 15.0 t3f

Cổng đầy đủ (có `.rs`) ở commit mã `bb957e4`, các phần chạy song song, mỗi phần `REMOTE_EXIT=0`:

| Phần | Kết quả |
|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo doc` với `-D warnings` | đạt |
| doctest | 60 và 19 qua |
| `MACON_REQUIRE_GPU=1 cargo test --workspace --locked --lib --bins --examples`, rồi `--test "*"` | 1.470 qua, 0 hỏng, 21 bỏ qua (`#[ignore]`) ở thư viện; 317 qua, 0 hỏng ở phần còn lại |
| `check_boundaries.py`, `generate_codemap.py --check`, `check_user_docs.py`, `check_plan.py` đầy đủ, 307 test của `tools/` (máy dev) | đạt |
| `cargo check --target wasm32-unknown-unknown`, có và không `--tests`, `-D warnings` | đạt, sau khi sửa ba lỗi chỉ có ở `--tests` |

Commit `0398164` (chỉ bỏ `poll`) cũng đạt clippy, doc và 1.454 test `--lib` khi đứng một mình.

Mười đột biến trên mã, tất cả biên dịch được và đều bị bắt (chạy ngay trước hai lần sửa cuối, vốn chỉ đổi `cfg` cho wasm): `poll` trở lại đầu khung, lượt không bao giờ hết,
lượt quên việc mới, phát tiếp sau `exit`, headless phát cả báo cáo mới trong cùng lượt, chỉ coi báo cáo là việc, kịch bản nhận sự kiện của engine, lượt
không phân giải, lượt không rút tiến độ, lượt lấy mất damage.

Chưa đo: P1 và P6 (cần máy rảnh). Chưa chạy trên DX12 và cửa sổ thật.

### 15.0a t3e

Cổng đầy đủ (có `.rs`) ở commit mã `95b96e0`, sáu phần song song trên hai máy, mỗi phần `REMOTE_EXIT=0`: cùng các lệnh như 15.1. Test đơn vị,
binary và ví dụ: 1.388 qua, 0 hỏng, 21 bỏ qua (`#[ignore]`); doctest 57 và 18 qua; test tích hợp 0 hỏng; `check_plan.py` đầy đủ đạt.

Đột biến: bảy trên mã (hỏi cũng tạo bộ vẽ, bản blocking gọi bản thường, ngân sách không áp lúc tạo, không gắn sổ sau `App::event`, lỗi `DeviceLost` khi
không có bộ vẽ, `update` phân giải ngay, ngân sách không áp cho bộ vẽ đang sống) và hai lúc biên dịch (bỏ `'static`, bỏ `Sync`); tất cả đều bị bắt.
`texture_service_overhead_timing` chỉ chạy thử ở bản debug để biết nó chạy được; P2 chưa đo.

### 15.1 t3d

Cổng đầy đủ (có `.rs`) ở commit mã `00feb72`, sáu phần song song, mỗi phần `REMOTE_EXIT=0`. Test tích hợp chạy ở máy thứ hai để không có hai tiến trình test GPU trên một máy.

| Phần | Kết quả |
|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `check_boundaries.py`, `generate_codemap.py --check`, `check_user_docs.py`, test của `tools/` | đạt |
| `cargo doc --workspace --no-deps --locked` với `-D warnings`; doctest | đạt; 57 và 18 qua |
| `cargo check --target wasm32-unknown-unknown`, có và không `--tests`, `-D warnings` | đạt |
| `MACON_REQUIRE_GPU=1 cargo test --workspace --locked --lib --bins --examples` | 1.377 qua, 0 hỏng, 20 bỏ qua (`#[ignore]`) |
| `MACON_REQUIRE_GPU=1 cargo test --workspace --locked --test "*"` | 0 hỏng |
| `check_plan.py` đầy đủ (kèm mô hình) | đạt |

Chín đột biến trên mã t3d đều bị test bắt. Chưa chạy trên DX12 và cửa sổ thật. P2 chưa đo (cần máy rảnh, mục 8.1).

### 15.2 t3a–t3c

Cổng đầy đủ trên home1 ở commit mã cuối `ffd7422`, bốn phần song song, mỗi phần `REMOTE_EXIT=0`:

| Lệnh | Kết quả |
|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `check_boundaries.py`, `generate_codemap.py --check`, `check_user_docs.py`, `unittest discover -s tools` | xanh |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`; `RUSTFLAGS="-D warnings" cargo check -p macon-engine --target wasm32-unknown-unknown --locked`, có và không `--tests` | xanh |
| `MACON_REQUIRE_GPU=1 cargo test --workspace --locked --lib --bins --examples` | 1.347 qua, 0 hỏng, 20 bỏ qua (phép đo chạy tay) |
| `MACON_REQUIRE_GPU=1 cargo test --workspace --locked --test "*"`, rồi `cargo test --workspace --locked --doc` | xanh |

Cây đỏ của từng bước (chép ra ngoài repo rồi bỏ hành vi mới): t3b hỏng 12 test; t3c hỏng 8 test khi cửa sổ không báo tiến độ, 7 test khi mốc lệch một
submit và giữ ô cũ, và riêng T13 khi chỉ giữ ô cũ; bản sửa 14.7 hỏng đúng 2 test của nó. P6 đo lại sau 14.7: p95 1,28 µs.

Neo mã của tài liệu này và `ANCHORS` đã đồng bộ ở t3d (chưa có WP-IMG i1–i4). `DONE` cho `check_plan.py` biết test và đường nội bộ của các bước đã làm phải
có trong mã.

### 15.3 Bản kế hoạch

Bản sửa sau review Opus (14.6), commit `e29aeb2`, chạy trên home1 qua `remote-check.sh`, bốn cổng song song. Sau đó chỉ mục này đổi;
`check_plan.py --static` chạy lại trên máy dev: OK.

| Lệnh | Kết quả |
|---|---|
| `check_plan.py` (gồm toàn bộ `model.py --check`) | 18 mục, 80 test, 51 neo mã, 0 lỗi; mô hình như khối ở mục 6 |
| `python3 -O model.py --check`, `python3 -O check_plan.py --static` | xanh, 41/41 đột biến bị bắt: không phép kiểm nào dựa vào `assert` |
| `cargo fmt --check`, `generate_codemap.py --check`, `check_user_docs.py`, `check_boundaries.py` | xanh |
| `python3 -m unittest discover -s tools -p test_*.py` | 307 test, OK |
| `changes/WP-IMG-model/check_plan.py --static` | **đỏ** (chạy ở `bbceb4e`): neo mã của WP-IMG lệch với `main`. Có sẵn trên `main`, không do nhánh này; không sửa ở đây |

Gate nhẹ, vì diff chỉ có `changes/**`: không chạy clippy, test Rust hay build.
