# ADR 0023 — Nhóm tứ giác giữ trên GPU và camera 2D

- **Trạng thái: Chấp nhận, API Experimental — 2026-12-25.** Opus quyết thiết kế và chữ ký theo ủy quyền của chủ dự án (issue #459);
  đây không phải lời của chủ dự án. Chữ ký còn đổi được tới khi bỏ nhãn Experimental.
- **Phạm vi:** issue #459, mục E2 (camera trên một nhóm giữ lại) và E3 (hàng loạt tứ giác xoay, mỗi cái một màu; đổi vài cái không
  dựng lại nhóm). Đích: 100.000 tứ giác, 60 khung/giây.
- **Ngoài phạm vi:** viền (xem mục 7), bo góc, nét đứt, tứ giác không phải hình chữ nhật, chữ theo camera, chọn hình trên GPU, thêm bớt phần tử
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
  nay; ở góc chung của bốn hình tới khoảng 31 %, ở lưới kín các hình 0,3 px tới khoảng 1/e. Ứng dụng cho hai hình chồng nhau khoảng
  1 px nếu cần kín, hoặc bật tuỳ chọn ở mục 6.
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

## 6. Vẽ không khe cho hình đục chung cạnh

- **Trạng thái: Chấp nhận 2026-12-25 sau soát độc lập (Opus, việc kỹ thuật chủ dự án đã giao); API Experimental, mặc định tắt.** Tên,
  công thức và bề rộng phần nới còn đổi được.
- **Vấn đề:** hai hình chung cạnh mỗi hình phủ một phần pixel, trộn "over" nên còn `(1 − a)(1 − b)` nền (QĐ-4). Ứng dụng thấy vạch sáng
  giữa hai lô cùng màu xoay 0,13 rad.

### API cộng thêm

```rust
// graphics::quads::QuadGroupPrimitive (đã #[non_exhaustive])
pub seamless: bool, // mặc định false
pub const fn with_seamless(self, seamless: bool) -> Self;
```

Tuỳ chọn nằm ở lệnh vẽ, không ở nhóm: ứng dụng bật tắt theo mức phóng mà không tải lại gì.

### Cách vẽ

Hình đục phủ **1** ở mọi pixel có tâm nằm trong hình, rồi giảm thẳng về 0 trên một dải hẹp ngoài mỗi cạnh. Trong vùng lát kín, tâm pixel
nào cũng thuộc một hình, nên có ít nhất một hình che hết nền, ở mọi góc xoay, cỡ hình và số mẫu, trong giới hạn chính xác `f32` của nhóm.
Dải rộng 0,5 px cho cạnh từ 2 px và 1 px cho cạnh tới 1 px, đổi liên tục ở giữa; tâm lệch ra ngoài tới 1/16 px vẫn tính là ở trong, để bù
làm tròn. Vậy hai cạnh chung được hở nhau tới 1/8 px; xa gốc nhóm (QĐ-2) và phóng rất lớn thì làm tròn có thể vượt mức đó và lộ khe. Hình
bán trong suốt và hình cỡ 0 giữ cách vẽ của QĐ-4.

### So các cách

Số của mô hình CPU `changes/ENG-MAP-seam/model.py`, màu tuyến tính 0–1; nghĩa từng cột và số đo trên llvmpipe ở `changes/ENG-MAP.md` mục 7.

| Cách | Khe | Mép ngoài to thêm | Nhiều màu, lưới 0,3 px kín: lệch / đổi khi dịch 0,3 px | Thứ tự đè | Pass và bộ nhớ thêm |
|---|---|---|---|---|---|
| Hiện nay | 0,32 | 0 | 0,23 / 0,03 | đúng | không |
| (a) hình học trần, 4 mẫu | 0 | 0 | 0,12 / 0,18 | đúng | không pass; đích 4 mẫu 16 byte/px cho cả pass. Ở 1 mẫu mép răng cưa |
| (b) cộng độ phủ vào đích `float16` | 0 | 0 | 0 / 0,05 | **sai** (hai hình đè nhau thành màu trung bình) | 1 pass, 1 lượt ghép, 8 byte/px |
| (b') bão hoà `SrcAlphaSaturated`, trước ra sau, đích 8 bit | 0,004 | 0 | 0,005 / 0,05 | đúng | 1 pass, 1 lượt ghép, 4 byte/px, thêm một bản nhóm xếp ngược |
| (c) nới 0,5 px | 0,002 | 0,50 px | 0,10 / 0,07 | đúng | không |
| **(c\*) đã chọn** | **0** | **0,31 px** | 0,10 / 0,08 | đúng | **không** |
| (d) lót một bản nới 0,5 px | 0 | 0,52 px | 0,04 / 0,04 | đúng | không pass; gấp đôi số hình |

- **Vì sao không chọn (b'):** ảnh đẹp nhất, là cách duy nhất vừa kín vừa đúng trung bình diện tích ở hình dưới 1 px. Nhưng nó cần một loại
  lớp mới trong kế hoạch khung (ngân sách, kho target, viewport lồng không được vẽ), và một bản dữ liệu thứ hai xếp ngược vì bộ vẽ
  offscreen xin 0 storage buffer nên shader không tự đọc ngược được. Chỉ nên làm khi ứng dụng cần toàn cảnh hình dưới 1 px mà không thay
  bằng khối phố.
- **Vì sao không chọn (a):** 4 mẫu là lựa chọn lúc tạo bộ vẽ, tốn cho mọi thứ trong pass, và hình dưới 1 px nhấp nháy mạnh hơn hẳn.
- **Damage, vẽ một phần, clip, viewport, web:** không đổi gì, vì cùng pass, cùng pipeline, cùng 256 byte bản ghi camera (dùng ô trống có
  sẵn). WGSL chỉ dùng phép tính thường; chưa chạy trên trình duyệt.

### Cái giá

- Mỗi cạnh ngoài to thêm khoảng 0,3 px, và hình vẽ sau lấn hình trước chừng ấy.
- Ở mép ngoài của dãy lô, đầu mỗi cạnh chung có một chấm đậm hơn hình liền tới khoảng 0,25 (màu tuyến tính 0–1, đo bằng `model.py`), vì
  dải mờ của hai hình chồng nhau ở đó. Khi tắt thì chỗ ấy nhạt hơn hình liền, cũng tới 0,25.
- Hình nhỏ đứng rời to lên nhiều: hình 0,3 px sáng gấp khoảng 22 lần diện tích thật, và đường hẹp giữa các lô nhỏ bị lấp.
- **Bật** khi lô đục, thật sự chung cạnh và cạnh ngắn từ khoảng 2 px vật lý. **Tắt** khi lô nhỏ hơn mức đó mà có khe hở. Toàn cảnh có lô
  dưới 1 px thì dùng khối phố.
- Không chữa vân moiré ở toàn cảnh. Lưới 0,3 px nhiều màu đổi khi dịch nhiều hơn hiện nay (0,08 so với 0,03). Khối phố khi thu nhỏ vẫn cần.

## 7. Cỡ nhỏ nhất trên màn và viền

- **Trạng thái: Chấp nhận 2026-12-26 sau soát độc lập (Opus, việc kỹ thuật chủ dự án đã giao); Experimental, mặc định tắt** (issue #481).
  Tên và công thức còn đổi được.
- **Vấn đề:** game phải vẽ thêm đường chính bằng path để đường không biến mất khi thu nhỏ, và phải lót thêm một tứ giác dưới mỗi lô để
  có viền.

### API cộng thêm

```rust
// graphics::quads::QuadGroupPrimitive (đã #[non_exhaustive])
pub min_size: f32,        // dp, mặc định 0: tắt
pub outline_width: f32,   // dp, mặc định 0: tắt
pub outline_color: Color,
pub const fn with_min_size(self, size: f32) -> Self;
pub const fn with_outline(self, width: f32, color: Color) -> Self;
```

Cả hai là tham số của lệnh vẽ, như `seamless`: đổi theo mức phóng mà không tải lại gì, không thêm byte mỗi hình. Số đi trong ô trống của
bản ghi camera 256 byte.

### Cỡ nhỏ nhất

- Mỗi cạnh của hình trên màn là `max(cạnh × zoom, min_size)`, tính riêng từng cạnh, tâm và góc giữ nguyên. Đường dài và mảnh chỉ dày lên.
- Đơn vị là dp như `zoom` và độ dày nét của path, nên trông như nhau ở mọi tỷ lệ màn hình. Chữ "pixels" trong issue #481 được hiểu là dp.
- Hình có một cạnh bằng 0 vẫn ẩn (hợp đồng ở mục 4). Hình alpha 0 cũng vậy.
- **Bấm trúng hình:** engine không dò hình. Ứng dụng dò theo cỡ thấy được thì so với `max(size, min_size / zoom)` theo đơn vị bản đồ.
- **Cái giá:** hình to lên thì đè hàng xóm. Nhóm lô ở toàn cảnh sẽ dính thành mảng, nên tuỳ chọn này dành cho đường và điểm mốc; lô vẫn
  thay bằng khối phố. Khúc cong ghép từ nhiều thanh ngắn phình ra, vì cạnh ngắn của mỗi thanh cũng được nới.

### Viền

- Dải rộng `outline_width` nằm **bên trong** mép, bốn cạnh như nhau. Hình không to ra. Hình hẹp hơn hai lần bề rộng thì toàn màu viền.
- Màu viền phủ **lên** màu của hình, theo alpha của viền; alpha của hình giữ nguyên. Vậy hình ẩn vẫn ẩn, hình mờ có viền mờ.
- `RectPrimitive` thì khác: viền ở đó thay màu nền. Vì vậy không dùng lại kiểu `Border`.
- **Một màu mỗi lệnh vẽ là đủ cho game.** Mã của game lấy màu viền của nhà bằng cách làm sẫm màu nhà 35 %; viền đen mờ cho đúng kiểu đó từ
  một màu chung (alpha khoảng 0,6, vì engine trộn tuyến tính còn game trộn trong sRGB).
- **Game cần ít nhất ba nhóm,** vì kiểu viền khác nhau: nhà; lô trống cùng công trường; cửa hàng trống. Viền của lô trống và công trường lấy
  màu đường, ở nền tối màu đó sáng hơn lô, nên lớp đen mờ không thay được.

| Phương án | Giá | Kết luận |
|---|---|---|
| **Một màu, một bề rộng mỗi lệnh vẽ, phủ lên màu hình** | 0 byte mỗi hình | **Chọn** |
| Màu riêng mỗi hình | 4 byte mỗi hình (0,4 MB cho 100.000), thêm một buffer và một hàm cập nhật màu | Chưa cần |
| Bật tắt từng cạnh | 4 bit mỗi hình, cần thêm một thuộc tính đỉnh | Lúc đó chưa cần; nay là mục 8 |
| Viền nằm ngoài hay giữa mép | 0 byte | Loại: hình sau đè mất viền hình trước khi chung cạnh |

- **Giới hạn:** hai hình chung cạnh có vạch dày gấp đôi ở giữa, và nhà gồm nhiều lô có vạch bên trong. Muốn liền thì gộp thành một hình,
  hoặc giữ cách lót hiện nay cho nhà đó.

### Hoà với phần đã có

- **`seamless`:** cỡ nhỏ nhất áp trước, dải mờ tính theo cỡ mới. Mép ngoài theo công thức không khe, mép trong của viền theo diện tích, nên
  viền không làm lộ nền ở cạnh chung.
- **Độ phủ:** phần viền trong pixel là diện tích hình trừ diện tích phần ruột, nên viền mảnh hơn 1 px nhạt dần, không nhấp nháy khi dịch.
- **1 và 4 mẫu, xoay:** phần nới của hình tính từ cỡ sau khi áp cỡ nhỏ nhất, nên quy tắc `margin_reaches` giữ nguyên.
- **Damage, clip:** lệnh vẽ vẫn bị cắt theo `rect` và làm hỏng cả `rect` khi tham số đổi. Hình to ra không ra khỏi đó.
- **Số âm hay không hữu hạn:** bỏ lệnh vẽ và đếm `quad_groups_skipped`, như camera sai. Kênh màu viền kẹp như màu hình.

### Nét đứt trong nhóm: chỉ phân tích, không đề nghị làm

- **Giá thấp nhất:** hai số (nét, khoảng hở) mỗi lệnh vẽ, 0 byte mỗi hình. Shader tính vị trí dọc chu vi cho mỗi pixel viền.
- **Phần khó:** chia nét cho tròn mỗi cạnh để góc không vỡ, khử răng cưa ở đầu nét, và nét dưới 1 px phải về màu trung bình để không nhấp nháy.
- **Không khớp nhu cầu:** game chỉ vẽ nét đứt ở cạnh ngoài của công trường nhiều lô, nên còn cần chọn cạnh cho từng hình, tức thêm byte. Số
  công trường ít, tứ giác nhỏ cho từng nét hay `StrokeStyle::with_dash` của path là đủ.

## 8. Chọn cạnh có viền

- **Trạng thái: Chấp nhận 2026-12-26 sau soát độc lập (Opus, việc kỹ thuật chủ dự án đã giao); Experimental** (issue #486), phương án (A);
  mặc định như mục 7. Tên và cách vẽ còn đổi được.
- **Vấn đề:** `with_outline` viền cả bốn cạnh của mọi hình, nên nhà ghép từ nhiều lô hiện vạch ở giữa. Game (`outline` và `lot_quad` ở
  `tools/web-view/src/shapes.rs`) đã biết cạnh nào của lô là cạnh ngoài; nó chỉ thiếu chỗ để nói điều đó với engine.

### API cộng thêm

```rust
// graphics::quads
pub struct QuadEdges(/* riêng tư */); // Default: ALL
impl QuadEdges {
    pub const NONE, TOP, RIGHT, BOTTOM, LEFT, ALL: Self;
    pub const fn with(self, other: Self) -> Self;    // cũng có toán tử `|`
    pub const fn without(self, other: Self) -> Self;
    pub const fn contains(self, other: Self) -> bool;
}

// platform::Context và offscreen::OffscreenRenderer
pub fn set_quad_edges(&mut self, group: QuadGroupHandle, first: usize, edges: &[QuadEdges]) -> Result<(), Error>;
```

- Tên cạnh theo hệ trục của chính hình, **trước khi xoay**: `TOP` là phía `-y`, `LEFT` là phía `-x`. Hình xoay thì cạnh xoay theo.
- Cạnh thuộc về nhóm, bề rộng và màu viền vẫn thuộc lệnh vẽ. Không bật `with_outline` thì cạnh không có tác dụng.
- Nhóm mới có đủ bốn cạnh. `update_quads` và `set_quad_colors` không đổi cạnh.
- Lỗi như `set_quad_colors`, thêm `Error::Budget` khi thiếu chỗ cho buffer của lần gọi đầu.

### Để 4 bit ở đâu

| Phương án | Byte GPU mỗi hình | Kết luận |
|---|---|---|
| **(A) Buffer phụ, tạo ở lần `set_quad_edges` đầu tiên** | 0 nếu không dùng; 4 nếu dùng | **Chọn.** Đổi cạnh tải đúng `4n` byte, không cần biết hình |
| (B) Bit thừa của hình học: nhân (cos, sin) với 2^k, k từ 0 tới 15 | 0 | Không mất chính xác, nhưng cạnh phải là trường của `Quad` và đổi bằng `update_quads` (28 byte mỗi hình). `set_quad_edges` không làm được: 4 bit nằm chung từ 32 bit với góc xoay, mà engine không giữ bản CPU (QĐ-5) |
| (C) Bit của màu | 0 | Loại: 32 bit đã dùng hết, lấy bớt là đổi màu; `set_quad_colors` cũng sẽ xoá cạnh |
| (D) 1 byte hay nửa byte mỗi hình | 0,5–1 | Loại: bước của vertex buffer phải chia hết cho 4 trong WebGPU; đọc theo chỉ số thì cần storage buffer (bộ vẽ offscreen xin 0) hoặc texture |

- Buffer phụ lưu cạnh **bị tắt**. WebGPU cho buffer mới toàn số 0, tức đủ bốn cạnh, nên lần đầu cũng chỉ tải đoạn được nêu.
- Nhóm chưa có buffer phụ mà mọi cạnh nêu ra đều là `ALL` thì không tạo gì.
- Buffer phụ là một mục riêng trong sổ của kho: 0,4 MB cho 100.000 hình, về sổ cùng nhóm khi huỷ. Nó sống tới khi huỷ nhóm.
- (B) chỉ đáng chọn hơn nếu 0 byte quan trọng hơn lời gọi riêng: thêm trường `edges` vào `Quad` (đã `#[non_exhaustive]`).

### Cách vẽ

- Nhóm có buffer phụ **và** lệnh vẽ có viền thì dùng pipeline riêng (`quads.wgsl` nối `quads_edges.wgsl`), tạo lười. Mọi trường hợp khác dùng
  pipeline cũ. Số pass, lượt vẽ, buffer mỗi khung và 256 byte camera không đổi.
- Phần ruột là hình chữ nhật lùi vào `outline_width` ở cạnh có viền và **không lùi** ở cạnh không viền. Viền là hình trừ ruột, như mục 7.
- **Góc chỉ có một cạnh viền:** dải viền của cạnh đó chạy thẳng tới hết hình, không vát. Vì vậy dải của hai lô cạnh nhau nối liền.
- **Hình hẹp:** toàn màu viền khi tổng bề rộng viền theo một chiều phủ hết cạnh: hai lần bề rộng nếu cả hai cạnh đối có viền, một lần nếu chỉ
  có một.
- **`seamless`:** ở cạnh không viền, ruột kéo dài qua mép, và dải mờ ngoài cạnh đó nhân vào cả ruột lẫn viền. Nếu giữ công thức của mục 7
  thì phần pixel ngoài mép bị tính là viền và vạch giữa hiện lại.
- **`min_size`:** áp trước, viền tính trên hình đã nới. Hai lô được nới thì đè nhau, nên cạnh chung lệch khỏi chỗ thật như mục 7.
- **Xoay, 1 và 4 mẫu:** cùng phép tính diện tích và cùng phần nới của hình.
- Nhà lát kín nên bật `with_seamless(true)`. Không bật thì cạnh chung còn vạch **nền** mờ của QĐ-4; đó không phải viền.

### Giới hạn: nhà hình L và bậc thang

- **Đoạn chung một phần cạnh.** Bốn bit nói về cả cạnh. Khi cạnh dài của lô này chỉ chung một phần với lô kia, viền cạnh đó thì có vạch trong
  nhà, không viền thì mất viền ở phần ngoài. Cách này không giải được. Ứng dụng phải tách hình tại chỗ hết chung cạnh, để mỗi cạnh hoặc chung
  trọn hoặc ngoài trọn. Game hiện chỉ coi là chung khi hai cạnh trùng cả chiều dài, nên phần chung một phần vẫn có vạch.
- **Góc lõm.** Lô ở góc lõm của chữ L có hai cạnh kề đều chung, nên không vẽ gì ở đó. Hai dải viền của hai lô bên chỉ chạm nhau ở đỉnh, thiếu
  một ô vuông cạnh `outline_width`. Với viền 1 dp gần như không thấy; viền dày thì ứng dụng đặt thêm một hình vuông nhỏ. Mỗi hình còn 28 bit
  trống trong buffer phụ, nên thêm bốn bit góc sau này không tốn byte.

## Lịch sử

- 2026-12-25: Chấp nhận cùng bản cài đặt đầu.
- 2026-12-25: Độ phủ theo hai trục của tứ giác đổi thành diện tích chính xác (review: hình nhỏ xoay nhấp nháy khi dịch, mép sai ở 4 mẫu);
  ghi đúng mức lộ nền ở cạnh chung và giới hạn độ rộng của nhóm. Chữ ký không đổi.
- 2026-12-25: Phần nới hẹp hơn ở 1 mẫu; kho texture và kho nhóm lấy lại byte chờ của nhau. Chữ ký không đổi.
- 2026-12-25: Thêm mục 6 (lúc đó là đề nghị): `QuadGroupPrimitive::seamless`, mặc định tắt; ghi thêm mức lộ nền ở góc chung và hình
  dưới 1 px.
- 2026-12-25: Chấp nhận mục 6 sau soát độc lập; ghi thêm giới hạn `f32`, chấm đậm ở mép ngoài, khi nào bật và tắt. Mã không đổi.
- 2026-12-26: Thêm mục 7 (đề nghị, issue #481): `min_size` và viền trong nhóm, mặc định tắt; phân tích nét đứt.
- 2026-12-26: Chấp nhận mục 7 sau soát độc lập; sửa số nhóm viền mà game cần, ghi rõ đơn vị dp. Mã không đổi.
- 2026-12-26: Thêm mục 8 (đề nghị, issue #486): `set_quad_edges`, chọn cạnh có viền cho từng hình.
- 2026-12-26: Chấp nhận mục 8 sau soát độc lập, phương án (A). Chữ ký và cách vẽ không đổi.
