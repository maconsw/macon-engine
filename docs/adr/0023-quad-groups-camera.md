# ADR 0023 — Nhóm tứ giác giữ trên GPU và camera 2D

- **Trạng thái: Chấp nhận, API Experimental — 2026-12-25.** Opus quyết thiết kế và chữ ký theo ủy quyền của chủ dự án (issue #459);
  đây không phải lời của chủ dự án. Chữ ký còn đổi được tới khi bỏ nhãn Experimental.
- **Phạm vi:** issue #459, mục E2 (camera trên một nhóm giữ lại) và E3 (hàng loạt tứ giác xoay, mỗi cái một màu; đổi vài cái không
  dựng lại nhóm). Đích: 100.000 tứ giác, 60 khung/giây.
- **Ngoài phạm vi:** viền, bo góc, nét đứt, tứ giác không phải hình chữ nhật, chữ theo camera, chọn hình trên GPU, thêm bớt phần tử
  trong nhóm, bỏ phần ngoài khung nhìn trên CPU.
- **Liên quan:** ADR 0013 (tay cầm, lỗi), 0015 (sổ ngân sách, vòng đời), 0017 (damage), 0018 (web), 0020 (kho lưới 3D).

## 1. Bối cảnh

Mọi primitive hiện nay dựng lại instance trên CPU rồi tải lên mỗi khung. 100.000 hình là 6,4 MB mỗi khung (64 byte mỗi hình), kể cả
khi chỉ dịch khung nhìn. `RectPrimitive` cũng không xoay được, và path xoay phải chia lại tam giác khi tỷ lệ đổi.

Kho lưới 3D (`gpu/meshes.rs`) đã có cách giữ buffer qua khung, tính byte vào sổ và xử lý mất device, nhưng chỉ biên dịch trong test.

## 2. Quyết định

### QĐ-1 — Tài nguyên có tay cầm, không phải dữ liệu trong `DisplayList`

| Phương án | Kết luận |
|---|---|
| **(A) Tay cầm như texture: `create_quads`, `update_quads`, `set_quad_colors`, `destroy_quads`** | **Chọn.** Tải đúng phần đổi, vòng đời và ngân sách theo hợp đồng đã có |
| (B) Nhóm bất biến `Arc` trong `DisplayList`, bộ vẽ tự so và tải | Loại: phải giữ bản CPU, phải so nội dung mỗi khung và phải có chính sách đuổi cache |
| (C) `DisplayList` con cộng phép biến hình | Loại: phải đổi mọi pipeline đang có, và vẫn dựng lại instance |

Kho mới ở `gpu/quads.rs`, theo khuôn của `MeshStore`: `ResourceTable`, `ResourceLedger`, `SubmitMarks`. Không dùng chung mã với kho
lưới: lưới chưa công khai và bất biến, nhóm thì sửa được. Loại byte trong sổ dùng lại `ResourceKind::AppMesh` (hình học của ứng dụng,
chỉ chịu trần cứng).

### QĐ-2 — Dữ liệu trên GPU

- Hai buffer mỗi nhóm: hình học 24 byte (tâm, nửa cỡ, cos và sin) và màu 4 byte (RGBA8, sRGB). 100.000 tứ giác tốn 2,8 MB.
- Tách màu ra buffer riêng vì đổi màu là thao tác thường gặp: đổi `n` màu liền nhau tải đúng `4n` byte.
- Màu còn 8 bit mỗi kênh. Đích vẽ cũng 8 bit nên không thấy khác.
- Toạ độ ứng dụng là `f64`. Nhóm lấy gốc là tâm hộp bao lúc tạo và lưu `f32` so với gốc đó, nên toạ độ bản đồ cỡ hàng triệu mét
  không bị rung khi nhóm không trải quá rộng: trong bán kính 8 km sai số dưới 1 mm, ở 100 km khoảng 1 cm. Rộng hơn thì chia nhiều nhóm.
  Gốc không đổi khi cập nhật.

### QĐ-3 — Camera là tham số của lệnh vẽ

- `Camera2d` gồm tâm (`f64`, đơn vị bản đồ), `zoom` (dp mỗi đơn vị bản đồ) và góc xoay. Tâm camera nằm ở giữa ô `rect` của lệnh vẽ.
- Đổi camera chỉ đổi một bản ghi uniform cho mỗi lệnh vẽ (256 byte, do bước dynamic offset), bất kể số tứ giác.
- Tâm camera gửi lên thành hai `f32` (cao, thấp) và shader trừ trước khi nhân zoom, nên dịch chậm ở zoom lớn không giật.
- Có xoay: shader chỉ thêm một phép nhân góc, không tốn thêm dữ liệu.
- Trục y hướng xuống như phần còn lại của engine; góc dương quay theo chiều kim đồng hồ trên màn hình. Bản đồ có y hướng lên thì
  ứng dụng đổi dấu y và góc.
- `to_screen` và `to_map` dùng cùng phép tính để ứng dụng đặt chữ, dò hình được nhấn và phóng quanh con trỏ.

### QĐ-4 — Vẽ

- `Primitive::Quads` nằm trong thứ tự vẽ như mọi primitive: chữ và hình đặt trước ở dưới, đặt sau ở trên. Bị cắt theo `rect` và mọi
  clip cha, kể cả clip bo góc.
- Trong nhóm, tứ giác sau đè tứ giác trước. Màu có alpha được trộn.
- Mép khử răng cưa bằng độ phủ giải tích: đúng diện tích tứ giác trong ô pixel, tính từ `position.xy` (không nội suy varying). Tổng độ
  phủ luôn bằng diện tích hình, nên hình nhỏ hay mảnh hơn 1 px nhạt dần và không nhấp nháy khi dịch, thu nhỏ hay xoay. Hình được nới
  để phủ trọn mọi pixel nó chạm, nên ảnh ở 4 mẫu giống ở 1 mẫu. Ở 1 mẫu chỉ cần phủ tâm các pixel đó, nên phần nới hẹp hơn
  (`margin_reaches`): cùng ảnh từng byte, ít fragment hơn.
- Hai tứ giác chung cạnh lộ nền ở mép khi cạnh không trùng biên pixel, tới 25 % (hai hình cùng phủ nửa pixel), như hình chữ nhật hiện
  nay. Ứng dụng cho hai hình chồng nhau khoảng 1 px nếu cần kín.
- Một lệnh vẽ là một draw instanced, không bỏ phần ngoài khung nhìn trên CPU.
- Pipeline tạo lười ở lệnh vẽ đầu tiên. Khung không có nhóm không tạo pipeline, buffer hay bind group nào thêm, ảnh golden cũ giữ
  nguyên từng byte.

### QĐ-5 — Lỗi, ngân sách, mất device

| Tình huống | Kết quả |
|---|---|
| Nhóm rỗng, số không hữu hạn, cỡ âm, đoạn cập nhật vượt nhóm | `Error::InvalidSize`, không đổi gì |
| Vượt `ResourceBudget` hoặc giới hạn buffer của device; GPU hết bộ nhớ lúc tạo (native) | `Error::Budget` |
| Tay cầm đã huỷ hay của bộ vẽ khác | `Error::InvalidHandle` |
| Device đã mất | `Error::DeviceLost`; huỷ vẫn `Ok` |
| Vẽ nhóm không vẽ được, hay camera sai | Bỏ lệnh đó, đếm `Diagnostics::quad_groups_skipped`; khung vẫn `Ok` |

- Mất device: nhóm chết cùng bộ vẽ. Engine không giữ bản CPU; ứng dụng tạo lại trong `PlatformEvent::GpuRestored`, như texture.
- Trên web lỗi GPU tới sau và được tính vào khung kế tiếp (giới hạn sẵn có của E-W1b). Không có hàm hỏi trạng thái ở bản đầu.
- Mọi lời gọi thuộc nhóm đồng bộ của ADR 0018 QĐ-13 và không chờ GPU. Ngoại lệ trên native: khi thiếu ngân sách mà byte đã huỷ đủ bù,
  hoặc dữ liệu chờ tải vượt 64 MiB, lời gọi chờ GPU có hạn (như texture).
- Texture và nhóm lấy lại được byte chờ GPU của nhau (`gpu/reclaim.rs`): tạo texture ngay sau khi huỷ nhóm, hay ngược lại, không bị từ
  chối khi byte vừa huỷ đủ bù. Khung offscreen thiếu chỗ cho đích cũng lấy lại byte của nhóm.

### QĐ-6 — Damage

Cập nhật hay huỷ nhóm làm hỏng các ô đã vẽ nó, qua cùng bản ghi mà ảnh dùng cho texture (khoá là tay cầm thô, không trùng nhau giữa các
kho). Đổi camera là đổi primitive nên cả ô `rect` hỏng.

## 3. API (Experimental)

```rust
// graphics::quads
#[non_exhaustive] pub struct Quad { pub center: [f64; 2], pub size: [f32; 2], pub rotation: f32, pub color: Color }
impl Quad {
    pub const fn new(center: [f64; 2], size: [f32; 2], color: Color) -> Self;
    pub const fn with_rotation(self, radians: f32) -> Self;
}

pub struct QuadGroupHandle { /* riêng tư, như TextureHandle */ }

#[non_exhaustive] pub struct Camera2d { pub center: [f64; 2], pub zoom: f64, pub rotation: f32 }
impl Camera2d {
    pub const fn new(center: [f64; 2], zoom: f64) -> Self;
    pub const fn with_rotation(self, radians: f32) -> Self;
    pub fn to_screen(&self, rect: Rect, point: [f64; 2]) -> Point;
    pub fn to_map(&self, rect: Rect, point: Point) -> [f64; 2];
}

#[non_exhaustive] pub struct QuadGroupPrimitive { pub group: QuadGroupHandle, pub rect: Rect, pub camera: Camera2d }
impl QuadGroupPrimitive {
    pub const fn new(group: QuadGroupHandle, rect: Rect, camera: Camera2d) -> Self;
}

// display_list: Primitive::Quads(QuadGroupPrimitive)
pub fn push_quads(&mut self, quads: QuadGroupPrimitive);

// platform::Context và offscreen::OffscreenRenderer
pub fn create_quads(&mut self, quads: &[Quad]) -> Result<QuadGroupHandle, Error>;
pub fn update_quads(&mut self, group: QuadGroupHandle, first: usize, quads: &[Quad]) -> Result<(), Error>;
pub fn set_quad_colors(&mut self, group: QuadGroupHandle, first: usize, colors: &[Color]) -> Result<(), Error>;
pub fn destroy_quads(&mut self, group: QuadGroupHandle) -> Result<(), Error>;

// Diagnostics
pub quad_groups_skipped: u64
```

Ứng dụng tự xin khung (`request_redraw`) sau khi cập nhật, như với texture.

## 4. Hệ quả

- Chỉ cộng thêm: một biến thể `Primitive`, một trường `Diagnostics` (cả hai kiểu đã `#[non_exhaustive]`), một module, bốn hàm.
- Muốn thêm hay bớt tứ giác thì tạo nhóm mới. Ẩn một cái thì đặt alpha 0 hoặc cỡ 0.
- Đổi rải rác nhiều chỗ là nhiều lần ghi nhỏ. Khi cần đổi hàng nghìn cái không liền nhau, ghi cả đoạn màu (400 KB cho 100.000) rẻ hơn.

## 5. Kiểm chứng

- Ảnh offscreen so với tham chiếu CPU viết riêng trong test; thứ tự với chữ và hình; clip; MSAA; đường vẽ lại một phần khớp vẽ cả khung.
- Đếm byte: đổi camera tải cùng số byte ở 10 và 100.000 tứ giác; đổi `n` màu tải `4n` byte.
- **Chưa kiểm:** tốc độ trên card thật và trong trình duyệt. Số đo trên home1 (card phần mềm) chỉ để so trước và sau; xem
  `changes/ENG-MAP.md`.

## Lịch sử

- 2026-12-25: Chấp nhận cùng bản cài đặt đầu.
- 2026-12-25: Độ phủ theo hai trục của tứ giác đổi thành diện tích chính xác (review: hình nhỏ xoay nhấp nháy khi dịch, mép sai ở 4 mẫu);
  ghi đúng mức lộ nền ở cạnh chung và giới hạn độ rộng của nhóm. Chữ ký không đổi.
- 2026-12-25: Phần nới hẹp hơn ở 1 mẫu; kho texture và kho nhóm lấy lại byte chờ của nhau. Chữ ký không đổi.
