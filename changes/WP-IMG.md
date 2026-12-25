# WP-IMG: `Primitive::Image` (kế hoạch, BƯỚC 0)

**Mục tiêu:** ứng dụng vẽ được texture của mình trong `DisplayList`, và ảnh đổi nội dung thì khung sau hiện đúng dù danh
sách không đổi.

Nguồn: ENGINE-FX-PLAN hàng WP-IMG; ADR 0013 (QĐ-4, QĐ-6, QĐ-7, QĐ-11, 4.1, 6.2, V11–V14, V16); ADR 0015 (QĐ-8, QĐ-12,
QĐ-13, T-revision); ADR 0017 QĐ-8; `changes/WP-T2.md`; kế hoạch WP-T3 (PR #209, chưa merge, đọc ở `9483122`). Mã đọc bằng
Strix ở `23aa323`; đường dẫn không ghi gốc nằm trong `crates/macon-engine/src/`. Chưa viết mã, chưa biên dịch thử.

KHÔNG làm: bo góc ảnh, lặp (repeat), mipmap, định dạng thứ hai, `create_render_texture`, API texture trong `Context`
(WP-T3), đường vẽ một phần (E-D3b), cache lớp (WP-FXCACHE).

Các khối giữa `<!-- gen:… -->` do `changes/WP-IMG-model/check_plan.py --write` sinh; không sửa tay.

## 1. Hiện trạng: sáu chỗ phải xử lý

| # | Hiện trạng | Bằng chứng | Bước |
|---|---|---|---|
| H-1 | Kho texture cố ý không cho phần còn lại của crate cầm `wgpu::Texture`; chỉ test đọc được | `mod sealed` (`gpu/textures.rs`), `gpu_texture` (`gpu/textures.rs`) | i2 |
| H-2 | `Renderer::render` không phân giải kết quả texture. Một texture tạo hỏng mà chưa công bố vẫn là `Pending`; vẽ nó gây lỗi validation cho **cả khung** | `gpu/surface.rs`; chỗ gọi duy nhất ngoài test: `offscreen.rs` | i2 |
| H-3 | Offscreen lấy danh sách texture đổi nội dung rồi **bỏ** | `open_texture_attempt` (`offscreen.rs`) | i3 |
| H-4 | Damage chỉ nhìn danh sách. Segment cùng `Arc` được dùng lại nguyên, nên ảnh trong đó đổi mà damage rỗng | `enter` (`damage.rs`), `finish` (`damage.rs`) | i3 |
| H-5 | Đầu lần thử lấy damage của kho, nhưng lần thử có thể lỗi trước khi vẽ (thiếu font, cỡ sai, vượt ngân sách). Thay đổi khi đó mất | `take_damage` (`gpu/textures.rs`) chạy trước `draw_frame` (`gpu/draw.rs`) | i3 |
| H-6 | Shader ghép viewport nội suy UV từ đỉnh. Rasterizer D3D dời đỉnh về lưới 1/256 px nên UV lệch; hình, bóng và gradient đã bỏ cách này (`changes/RECT-LOCAL-131.md`) | `gpu/blit.wgsl`, `create_textured_quad_pipeline` (`gpu/pipeline.rs`) | i1, i2 |

Hôm nay đường D và F đều vẽ lại toàn khung, nên H-4 chưa làm sai pixel. Nó làm sai `FrameStats`, sai đầu vào của bộ
chọn đường, và sẽ thành pixel cũ khi E-D3b vẽ một phần. ADR 0015 QĐ-13 đòi đóng nó cùng `Primitive::Image`.

## 2. Kiểm kê: trạng thái texture × cách vẽ

Mỗi ô là một lần vẽ của mô hình (mục 6), đã được Oracle đối chiếu số ảnh vẽ, số ảnh bỏ, `over_budget` và toàn bộ tập
damage. Ô của 2.1 thử mọi cách tới trạng thái (vd. hỏng khi tạo và khi cập nhật) ở cả ba chỗ đặt.

### 2.1 Một khung

<!-- gen:draws -->
| Texture | thường | vùng nguồn rỗng sau kẹp | hết chỗ cho instance | không nhìn thấy |
|---|---|---|---|---|
| **P** vừa tạo, chưa phân giải | vẽ | bỏ, đếm | bỏ, đếm, `over_budget` | không vẽ, không đếm |
| **PU** đã `Ready`, có cập nhật chờ | vẽ | bỏ, đếm | bỏ, đếm, `over_budget` | không vẽ, không đếm |
| **R** `Ready` | vẽ | bỏ, đếm | bỏ, đếm, `over_budget` | không vẽ, không đếm |
| **PE** kết quả GPU đã hỏng, chưa công bố | bỏ, đếm | bỏ, đếm | bỏ, đếm | không vẽ, không đếm |
| **F** `Failed` | bỏ, đếm | bỏ, đếm | bỏ, đếm | không vẽ, không đếm |
| **D** đã huỷ | bỏ, đếm | bỏ, đếm | bỏ, đếm | không vẽ, không đếm |
| **X** của bộ vẽ khác | bỏ, đếm | bỏ, đếm | bỏ, đếm | không vẽ, không đếm |
<!-- /gen -->

Mọi ô "bỏ" cộng một vào `images_skipped`, khung vẫn `Ok`, pixel là nền; riêng ô có `over_budget` làm offscreen trả
`Error::Budget`, như hình và chữ. Test: I07 cho mọi ô, I11 và I12 qua API công khai, I14 cho cột hết chỗ.

- "Không nhìn thấy" gồm: đích rỗng, toạ độ không hữu hạn, opacity 0, nằm ngoài clip hay ngoài đích.
- Vẽ hay bỏ không phụ thuộc chỗ đặt ảnh (gốc, segment, clip, viewport), đường D hay F, offscreen, headless hay cửa sổ.
- Mất device: offscreen trả `Error::Device`, cửa sổ báo lỗi khung, trước khi xét ảnh nào. Không đếm.
- Hàng P: nếu GPU đã trả kết quả khi khung bắt đầu (native) thì S1 đưa nó sang R hoặc F trước khi vẽ. Ô ghi "vẽ" là khi kết
  quả chưa tới, kể cả khi sau đó nó hỏng (web, mục 10).
- Nội dung vẽ là mọi cập nhật đã nhận, kể cả khi còn `Pending` (ADR 0013 4.1).

### 2.2 Hai khung liên tiếp, cùng một danh sách

Damage của khung sau khi chỉ có một việc xảy ra giữa hai khung (test I20):

<!-- gen:changes -->
| Giữa hai khung | ở gốc | trong segment dùng lại | trong viewport |
|---|---|---|---|
| không gì | rỗng | rỗng | rỗng |
| `Pending` sang `Ready` | rỗng | rỗng | rỗng |
| cập nhật được nhận | hộp ảnh | hộp ảnh | hộp của khối |
| sang `Failed` | hộp ảnh | hộp ảnh | hộp của khối |
| huỷ | hộp ảnh | hộp ảnh | hộp của khối |
| cập nhật, rồi một lần thử lỗi trước khi vẽ | hộp ảnh | hộp ảnh | hộp của khối |
<!-- /gen -->

Toàn khung vẫn hỏng khi khung trước hoặc khung này bỏ thứ gì vì ngân sách, và ở khung đầu, như hôm nay.

## 3. Mục công khai

Không mục nào ngoài ADR. `check_plan.py` chỉ so được tới mức ADR ghi, theo cột thứ ba. Hai mục có dòng chú thích là trường của
struct đã công khai và biến thể của enum đã công khai; `pub` của trường `images_skipped` là theo các trường bên cạnh.

<!-- gen:items -->
| Mục `pub` mới | Nguồn | ADR ghi tới đâu | Bước |
|---|---|---|---|
| `PixelRegion` | ADR 0013 4.1 | khai báo đầy đủ | i2 |
| `ImageSampling` | ADR 0013 4.1 | khai báo đầy đủ | i2 |
| `ImagePrimitive` | ADR 0013 4.1 | khai báo đầy đủ | i2 |
| `ImagePrimitive::new` | ADR 0013 4.1 | khai báo đầy đủ | i2 |
| `ImagePrimitive::with_source` | ADR 0013 4.1 | khai báo đầy đủ | i2 |
| `ImagePrimitive::with_sampling` | ADR 0013 4.1 | khai báo đầy đủ | i2 |
| `ImagePrimitive::with_opacity` | ADR 0013 4.1 | khai báo đầy đủ | i2 |
| `Primitive::Image` | ADR 0013 4.1 | dòng chú thích: tên và kiểu | i2 |
| `DisplayList::push_image` | ADR 0013 4.1 | khai báo đầy đủ | i2 |
| `Diagnostics::images_skipped` | ADR 0013 4.1 | dòng chú thích: tên và kiểu | i2 |
| `FrameStats::resource_damage_rects` | ADR 0015 QĐ-12 | chỉ tên, "đề xuất"; kiểu và `pub` chờ Q2 | i3 |
<!-- /gen -->

- `PixelRegion` đã có trong crate (`graphics/texture.rs`), chỉ đổi thành công khai.
- `FrameStats::resource_damage_rects: u32`, cùng kiểu `damage_rects`: số hộp cộng vào damage vì texture đổi, trước khi gộp.
  ADR 0015 chỉ nêu tên và ghi "đề xuất": kiểu `u32` và việc công khai là đề nghị của kế hoạch này, chưa được duyệt (Q2).
- Trường của `ImagePrimitive` gán thẳng được, nên bộ vẽ kẹp opacity lần nữa: ngoài `[0, 1]` thì kẹp, NaN thành 0.

## 4. Thiết kế

### 4.1 Hình học và lấy mẫu

- Đích: `PixelRect::from_clip` (`gpu/clip.rs`), cùng quy tắc với `viewport_placement` (`gpu/target.rs`): gốc làm tròn,
  cỡ `ceil`. Không áp trần cạnh texture cho đích.
- CPU cắt quad theo clip và đích, nên quad nằm trọn trên lưới pixel và ảnh phóng rất lớn không mất độ chính xác. Không có
  cạnh khử răng cưa.
- Instance 64 byte, bốn `vec4`: đích đã cắt; toạ độ texel ở góc đích và bước mỗi pixel; khoảng kẹp; opacity, cỡ đích, cờ
  `Nearest`. Tính bằng `f64`, ghi `f32`.
- Fragment tính `t = t0 + (position.xy − đích.xy) × bước`, không có varying nội suy (H-6). Không `set_viewport`, như các
  pipeline khác.
- `Linear`: kẹp `t` vào `[x + 0,5; x + rộng − 0,5]` rồi lấy mẫu mức 0.
- `Nearest`: lấy `floor(t + 1/256)`, kẹp vào vùng, lấy mẫu ở tâm texel đó. Khi tỉ lệ là 1,5x, tâm pixel rơi đúng biên hai
  texel; không có độ dời thì sai số `f32` chọn texel nào tuỳ tỉ lệ và driver. Độ dời làm ca hoà luôn chọn texel bên phải.
- `source` kẹp vào texture bằng phép cộng bão hoà. Ra khỏi shader: màu mẫu (premultiplied tuyến tính) nhân opacity.

| Bất biến | |
|---|---|
| **G1** | Đích của ảnh trùng đích của viewport cùng `rect`, cùng scale |
| **G2** | Không đọc texel ngoài vùng nguồn; ảnh 1:1 đọc đúng tâm texel |
| **G3** | `Nearest` tất định ở mọi ca hoà |
| **G4** | Cắt quad theo clip không đổi pixel nào khi ảnh 1:1 hoặc khi `Nearest` gặp ca hoà. Ngoài ra toạ độ dời dưới 1/512 texel; `Nearest` chỉ đổi sang texel kề, và chỉ khi tâm pixel cách ngưỡng của `floor` không quá 1/1024 texel |

G4 không thể là "không đổi pixel nào": `t0` và bước làm tròn về `f32` sau khi cắt, nên hai cách cắt cho hai sai số khác nhau. Ví
dụ: vùng 1.752 texel từ texel 4.551 vẽ ra 10.709 pixel ở x = 150; pixel 1.537 đổi texel khi mép cắt dời từ 150 sang 746.
Damage không cắt quad, nên D1 không bị ảnh hưởng. Cách giữ tuyệt đối: câu hỏi Q5.

### 4.2 Bỏ hay vẽ

Kiểm theo đúng thứ tự: nhìn thấy, tay cầm, vùng nguồn, ngân sách.

| Bất biến | |
|---|---|
| **S1** | Mọi kết quả GPU đã biết được phân giải trước khi dựng instance, ở mọi đường vẽ. Đặt ở đầu `draw_frame` (`gpu/draw.rs`), điểm chung của offscreen và cửa sổ; lần gọi ở `offscreen.rs` giữ lại |
| **S2** | Tay cầm chết, giả, của bộ vẽ khác hoặc `Failed` không bao giờ tới lệnh vẽ GPU |
| **S3** | `images_skipped` tăng đúng số ảnh nhìn thấy mà bị bỏ, mỗi lần thử một lần, kể cả khi vẽ lại vì atlas đầy |
| **S4** | Chỉ ảnh bị bỏ vì ngân sách cộng `over_budget`. Ảnh chết **không** vào `drop_mark` (`gpu/context.rs`): nó tất định theo danh sách và revision, nếu tính thì mọi khung có tay cầm chết đều hỏng toàn khung |
| **S5** | Opacity luôn hữu hạn trong `[0, 1]` khi tới GPU |

Phép nhận chỗ dùng `instance_fits` (`gpu/draw.rs`) với 64 byte, như hình.

### 4.3 Texture, pipeline, gộp lượt

- `GpuTexture::make` (`gpu/textures.rs`) tạo luôn **một** bind group cho texture, trong error scope của lần tạo: lỗi thuộc
  đúng texture đó. Module kín có thêm một phương thức gắn bind group vào render pass; không trả tay cầm `wgpu` nào, nên
  sổ byte vẫn đúng (H-1).
- Sampler ở nhóm 1: hai sampler dùng chung của bộ vẽ (ADR 0013 QĐ-4). Cần layout riêng, không dùng `texture_sampler_layout`
  (`gpu/pipeline.rs`).
- Pipeline theo số mẫu qua `PerSamples` (`gpu/pipeline.rs`), tạo lười ở pass đầu tiên có ảnh, như bóng.
- Lượt mới `BatchKind::Image` (`gpu/batch.rs`) mang vị trí của tay cầm và chế độ lấy mẫu trong bảng phụ của `BatchPlan`
  (issue #318). **B1:** ảnh chỉ gộp với lượt ngay trước khi
  cùng texture, cùng lấy mẫu, cùng scissor; thứ tự vẽ giữ nguyên. Engine không sắp lại ảnh theo texture.
- **M1:** `Msaa::X4` cho ảnh bằng `Off` từng byte; `Msaa::Auto` không lên 4 mẫu vì ảnh (`gpu/samples.rs`).
- **M2:** danh sách không ảnh không tạo pipeline, sampler hay buffer nào thêm. Layout của texture tạo cùng kho.

### 4.4 Damage theo texture

- `DamageTracker` giữ thêm bản ghi ảnh của khung trước: các mục `(tay cầm, hộp)`, nối thành chuỗi theo tay cầm. Dựng lại
  mỗi khung khi duyệt danh sách, **kể cả** trong nhánh dùng lại (`records_damage = false`, `gpu/draw.rs`).
- Ảnh trong viewport ghi hộp của viewport (ADR 0015 QĐ-13). Ảnh trong lớp cũng vậy: hộp của lớp.
- Khi lấy damage của kho, đánh dấu ngay trên bản ghi những tay cầm có trong đó. Dấu chỉ mất khi `finish` dùng nó hoặc khi
  `forget` (`damage.rs`) bỏ cả bản ghi. Bộ nhớ vì vậy bị chặn bởi số ảnh của khung trước (H-5).
- Không cần so revision: mỗi lần revision tăng, kho đã ghi một mục (`record`, `graphics/texture.rs`), kể cả khi bộ đếm
  bão hoà. Hộp của khung trước là đủ, vì tay cầm chết hoặc `Failed` không sống lại và texture không đổi cỡ.

| Bất biến | |
|---|---|
| **D1** | Pixel khác khung trước đều nằm trong damage, kể cả khi danh sách không đổi |
| **D2** | `Ready`, và lời gọi bị từ chối, không sinh damage |
| **D3** | Lần thử lỗi trước khi vẽ không nuốt thay đổi nào |
| **D4** | Tìm hộp của texture đổi: O(số tay cầm đổi + số ảnh của chúng) |

### 4.5 Xin khung khi ảnh hỏng (cần WP-T3)

**R1:** khi lượt phát của WP-T3 đưa một texture sang `Failed` mà ảnh của nó **đã được vẽ** ở khung gần nhất thì engine xin
đúng một khung. `Ready` không xin. Tập "đã được vẽ" lấy từ các lượt ảnh của khung vừa dựng, nên có cả ở
`ProfileLevel::Off`, khi không có bản ghi damage. Cập nhật và huỷ: câu hỏi Q1.

## 5. Phần nào cần WP-T3

| Phần | Cần WP-T3? | Dùng gì |
|---|---|---|
| i0–i4: vẽ, đếm, damage, API công khai, V11, V13, V14, V16 phần pixel | **Không** | `create_texture`, `update_texture`, `destroy_texture` của `OffscreenRenderer` đã ở `main` |
| V12 trên headless | Một nửa | Tay cầm của bộ vẽ khác: thử được ngay (i2). Tay cầm đã huỷ: cần `Context::destroy_texture` (t3g) |
| Ảnh trong cửa sổ | Có | Mã vẽ có từ i2, nhưng ứng dụng chỉ tạo được texture từ t3g |
| R1, V16 (b) phần "một khung được yêu cầu" | Có | Lượt phát (t3f) |
| `examples/image_window.rs` | Có | t3g |

Giao diện hai bên phải khớp:

| Điểm chạm | WP-T3 | WP-IMG | Quy tắc |
|---|---|---|---|
| Tách `publish_textures` (nay là `open_texture_attempt`, `gpu/context.rs`) thành phân giải và lấy damage | t3b | i2 gọi phân giải ở `draw_frame`; i3 dùng damage | Bên sau rebase. i3 giữ "lấy damage" ở đầu lần thử, đúng D1 của WP-T3 |
| Nén damage, giữ mục mới nhất mỗi texture | t3b | Chỉ cần tập tay cầm | Tương thích |
| Trạng thái phân giải ngay sau `App::event` | t3f, chờ Q2 của WP-T3 | S1 không phụ thuộc: đầu khung vẫn phân giải | Kết quả Q2 nào cũng đúng |
| `images_skipped` | Q5 của WP-T3 đề nghị giao WP-IMG | i2 giao | Kế hoạch này giả định đề nghị đó được duyệt |
| Byte của texture huỷ khi khung còn dùng | t3c: mốc submit sau lần huỷ | Khung giữ bind group tới khi submit | Không cần pin thêm |

**#199 (WP-LAYER b4)** đổi `add_list`, `LayerBuild` và `layer_bounds`. WP-IMG không chờ nó (Q4). Bên merge sau rebase và nhận phần
ảnh trong lớp: trừ gốc của target, nhân hệ số alpha của lớp lùi vào opacity, và báo mực qua `record_leaf`.

## 6. Mô hình tham chiếu

`changes/WP-IMG-model/model.py` có `Machine` theo mục 4 và `Oracle` chỉ giữ nhật ký rồi tính lại từ đầu: tay cầm nào vẽ được,
pixel nào đổi, texture nào hỏng khi đang hiện. Gộp lượt so với phép nhóm hiển nhiên. Toạ độ texel `f32` so với phân số đúng, và so cùng một pixel trước và sau khi cắt quad.

<!-- gen:model -->
```text
khung và damage: 22684 chuỗi (4 cách tạo texture x mọi chuỗi 3 việc, 300 chuỗi ngẫu nhiên 40 việc, 6000 chuỗi 8 việc), 0 lệch
đột biến khung và damage: 20/20 bị bắt
gộp lượt: 11111 dãy tới 4 lệnh, 0 lệch
đột biến gộp lượt: 6/6 bị bắt
bảng 2.1: 28 ô, bảng 2.2: 18 ô, mỗi ô đối chiếu với Oracle, 0 lệch
đột biến khung và damage mà riêng hai bảng bắt: 16/16
toạ độ texel: sai số f32 lớn nhất 0.000658 texel, dưới nửa độ dời 0.001953
Nearest: 1301 ca hoà đều chọn texel bên phải; bỏ độ dời thì 42 ca chọn sai
cắt quad: 336888 cặp trước và sau khi cắt; 1016 cặp đổi sang texel kề, đều cách ngưỡng không quá 1/1024 texel
cắt quad: toạ độ dời tối đa 0.000977 texel
Linear: rò tối đa 0.000235 trọng số ở texture tới 8192, tức 0.78/255 trên nền đen
đột biến lấy mẫu: 4/4 bị bắt
```
<!-- /gen -->

- Kết quả GPU có thể tới ngay (native) hoặc tới sau khi khung đã vẽ lúc `Pending` (web). Thiếu ca thứ hai thì ba đột biến
  sống: damage khi `Ready`, thiếu damage khi `Failed`, và bỏ ảnh `Pending`.
- Texture được vẽ có đủ bốn cách tạo: thành công, hỏng ngay, hỏng tới muộn, thành công tới muộn.
- Mô hình thu nhỏ: ba danh sách cố định (hai bảng dùng danh sách một ảnh), damage là tập hộp chưa gộp, "hết ngân sách" bỏ mọi ảnh cùng lúc. Nó không mô tả
  chữ, atlas thật, lớp hay thứ tự luồng.
- Ngoài ca hoà, độ dời của `Nearest` có thể chọn texel kế khi tâm pixel cách biên dưới 1/128 texel. Tham chiếu CPU của test
  dùng cùng quy tắc và bỏ qua dải đó.
- Rò của `Linear` là sai số làm tròn khi chuẩn hoá toạ độ, tính cho phép lọc lý tưởng. Phần cứng thật chưa đo.

### 6.1 `check_plan: OK` nghĩa là gì

Có: khai báo khớp ADR tới mức ghi ở mục 3; mỗi mục `pub` có test không sớm hơn bước giao; mỗi tiêu chí, kể cả mọi V mà ADR 0013
giao cho WP-IMG, có test hoặc cổng nêu tên; neo mã còn đúng; khối sinh khớp mô hình; mỗi luật đỏ khi dữ liệu bị làm hỏng.

Không: checker không biên dịch Rust, không so attribute (`derive`, `#[non_exhaustive]`), không xét test có thật sự kiểm tiêu chí
của nó, và không chạy cổng V13. Neo mã là chuỗi phải còn trong mã của tệp, không ghim số dòng và không cho biết nó nằm ở đâu.

## 7. Test và ngân sách

<!-- gen:tests -->
| Mã | Test | Bước | Loại | Nội dung | Tiêu chí |
|---|---|---|---|---|---|
| I01 | `rect_frame_baseline_timing` | i0 | đo (`#[ignore]`) | số nền: 1.000 hình 64², khung không ảnh | P2, P3 |
| I02 | `image_quad_follows_the_viewport_rounding` | i1 | CPU | gốc `round`, cỡ `ceil`; cỡ 0, âm, NaN, vô cực | G1 |
| I03 | `image_texel_coordinates_match_exact_arithmetic` | i1 | CPU | 1:1 rơi đúng tâm texel; ca hoà của `Nearest` | G2, G3 |
| I04 | `cutting_the_image_quad_keeps_its_texels` | i1 | CPU | quad cắt theo clip, đích rất lớn | G4 |
| I05 | `image_batches_merge_only_equal_neighbours` | i1 | CPU | mọi dãy ngắn, so với phép nhóm hiển nhiên | B1 |
| I06 | `image_builders_follow_the_contract` | i2 | CPU | opacity kẹp, NaN thành 0, kể cả gán thẳng vào trường | S5 |
| I07 | `image_draw_matrix_matches_the_contract` | i2 | GPU, trong crate | mọi ô của bảng 2.1, trong gốc, segment, clip, viewport | S1, S2, S3, S4 |
| I08 | `image_goldens_cover_scales_alpha_source_sampling_opacity` | i2 | GPU, `tests/image.rs` | golden mới, dung sai 3/255 | V11 |
| I09 | `atlas_sprites_never_leak_into_each_other` | i2 | GPU, `tests/image.rs` | hai sprite sát nhau, `Linear`, 1,5x và 2x, vị trí lẻ | V11, G2 |
| I10 | `image_pixels_match_the_cpu_reference` | i2 | GPU, trong crate | công thức `f64`; nền đục và trong suốt; alpha, opacity | V11, G2, G3 |
| I11 | `destroyed_and_foreign_textures_are_skipped` | i2 | GPU, `tests/image.rs` | khung `Ok`, pixel là nền, số đếm đúng | V12, S2 |
| I12 | `headless_skips_a_foreign_texture` | i2 | GPU, `tests/image.rs` | tay cầm của bộ vẽ khác, chưa cần WP-T3 | V12 |
| I13 | `window_gpu_settles_textures_before_it_builds` | i2 | GPU, trong crate | lần tạo hỏng chưa công bố không làm hỏng cả khung | S1 |
| I14 | `image_over_budget_is_counted_and_reported` | i2 | GPU, trong crate | đúng biên và cộng một; `Error::Budget` | S4 |
| I15 | `atlas_redraw_counts_skipped_images_once` | i2 | GPU, trong crate | lần vẽ lại vì atlas glyph đầy | S3 |
| I16 | `image_msaa_equals_one_sample` | i2 | GPU, trong crate | `X4` bằng `Off` từng byte; `Auto` không lên 4 mẫu vì ảnh | M1 |
| I17 | `lists_without_images_create_no_image_pipeline` | i2 | GPU, trong crate | pipeline, sampler tạo lười | M2 |
| I18 | `image_batch_count_follows_texture_runs` | i2 | GPU, trong crate | 1.000 ảnh, 8 texture: 8 lượt khi xếp nhóm, 1.000 khi xen kẽ | B1, P1 |
| I19 | `texture_update_redraws_an_unchanged_list` | i3 | GPU, `tests/image.rs` | cùng `Arc<DisplayList>`; `R` tắt và bật; cập nhật, huỷ | V14, V16 |
| I20 | `texture_damage_matches_the_contract` | i3 | GPU, trong crate | mọi ô của bảng 2.2 | V16, D1, D2 |
| I21 | `failed_texture_returns_to_the_background` | i3 | GPU, trong crate | tiêm OOM và validation | V16, D1 |
| I22 | `refused_texture_calls_leave_the_image_alone` | i3 | GPU, `tests/image.rs` | lỗi CPU: ảnh và damage không đổi | V16 |
| I23 | `texture_change_survives_a_failed_attempt` | i3 | GPU, trong crate | lần thử lỗi trước khi vẽ không nuốt thay đổi | D3 |
| I24 | `texture_change_lookup_visits_only_its_quads` | i3 | CPU | đếm mục đã đọc: 1 đổi trong 100.000 ảnh | D4, P4 |
| I25 | `texture_change_never_selects_the_copy_path` | i3 | GPU, trong crate | ép cờ đường C và `R` Hợp lệ | V14, D1 |
| I26 | `random_image_frames_match_a_full_redraw` | i3 | GPU, trong crate | chuỗi ngẫu nhiên của mô hình, chạy trên mã thật | D1, D2, D3 |
| I27 | `random_images_match_the_cpu_reference` | i4 | GPU, trong crate | cỡ, vùng, tỉ lệ, opacity ngẫu nhiên, seed cố định | G1, G2, G3, G4 |
| I28 | `image_frame_timing` | i4 | đo (`#[ignore]`) | ngân sách mục 7 | P1, P2, P3 |
| I29 | `headless_failed_image_requests_one_frame` | i5 | GPU, `tests/image.rs` | ảnh đang hiện hỏng thì đúng một khung; ở mọi mức đo | V16, R1 |
| I30 | `headless_ready_image_requests_no_frame` | i5 | GPU, `tests/image.rs` | `Ready`, và ảnh hỏng không hiện, không sinh khung | V16, R1 |
| I31 | `headless_skips_a_destroyed_texture` | i5 | GPU, `tests/image.rs` | `destroy_texture` cùng `event` với `draw` | V12 |
| I32 | `examples/image_window.rs` | i5 | cửa sổ thật, người xem | tạo, cập nhật, huỷ, thu nhỏ, đổi DPI | V12, R1 |
| — | doctest của `ImagePrimitive`, `ImageSampling`, `PixelRegion`, `DisplayList::push_image` | i2 | doctest `no_run` | ví dụ biên dịch | tài liệu |
<!-- /gen -->

`tests/image.rs` thêm một dòng `GPU_TESTS`. Golden mới của I08 phải được người xem duyệt trước khi commit. Tiêu chí không có test
mới, nghiệm thu bằng cổng:

<!-- gen:gates -->
| Tiêu chí | Sau commit mã cuối của | Cổng |
|---|---|---|
| **V13** | i2, i3, i4 | mọi test golden hiện có xanh, không đặt `MACON_UPDATE_GOLDEN`; và `git diff --exit-code --diff-filter=a origin/main...HEAD -- crates/macon-engine/tests/golden` rỗng (chỉ được thêm tệp) |
<!-- /gen -->

**Đột biến Rust (i4):** đủ 20 đột biến khung, 6 đột biến gộp lượt và 4 đột biến lấy mẫu của mô hình, cộng: bỏ kẹp nửa
texel, nội suy UV từ đỉnh, nhân alpha hai lần, đảo hai sampler. Mỗi đột biến phải bị một test nêu tên bắt. Đột biến nội
suy UV có thể chỉ lộ trên WARP.

Ngân sách đăng ký trước khi đo, không nới. P1 là số của ADR; P2–P4 là đề xuất của kế hoạch. Trượt thì ghi "KHÔNG ĐẠT" và hỏi.
P2, P3 đo bản `--release`, xen kẽ ABBA, ít nhất 24 vòng.

| Mã | Đo gì | Ngưỡng | Máy |
|---|---|---|---|
| P1 | 1.000 ảnh 64², 8 texture, 1080p, xếp nhóm theo texture | GPU ≤ 0,3 ms; đúng 8 lượt | GPU: RTX 5060, người ngồi máy. Số lượt: lavapipe |
| P2 | CPU dựng và encode khung P1, so với 1.000 hình 64² | p50 ≤ 1,5 lần | home1 |
| P3 | Khung không có ảnh, so với `main` | p95 ≤ +5% | home1 |
| P4 | Mục phải đọc khi 1 texture đổi trong 100.000 ảnh | đúng số ảnh của texture đó | home1, bộ đếm |

Ghi thêm, không có ngưỡng: 1.000 ảnh xen kẽ 8 texture (1.000 lượt), vì ADR 0013 cho phép số lượt bằng số lần đổi texture.
P1 phần GPU không chặn merge, nhưng chặn việc tuyên bố đạt.

## 8. Các bước

Mỗi bước là một PR trên làn L-DRAW, tuần tự. Mỗi bước: viết test của bước, chạy thấy đỏ đúng lý do, viết mã, chạy xanh. Hoàn
thành khi cổng đầy đủ trên home1 xanh với `MACON_REQUIRE_GPU=1`, `cargo check` cho wasm32 sạch, codemap khớp.

| Bước | Mục giao | Đỏ trước vì | Xong khi |
|---|---|---|---|
| **i0** | Bench nền cho P2, P3; không đổi mã sản phẩm | (đo) | Số nền hai lượt ghi vào tài liệu này |
| **i1** | `gpu/image.rs` (mới): đặt quad, toạ độ texel, instance, thuần CPU; `BatchKind::Image` | Hàm chưa có | G1–G4, B1; `expect(dead_code)` có ghi chú, i2 gỡ |
| **i2** | `gpu/image.wgsl`, bind group, sampler, pipeline; mọi mục công khai trừ `resource_damage_rects`; S1 ở `draw_frame`; nhánh ảnh ở mọi `match`; bước CI | `Primitive::Image` chưa có; I13 đỏ khi bỏ lời gọi phân giải | V11, V12 (offscreen và nửa headless), S1–S5, M1, M2; V13; doctest |
| **i3** | Bản ghi ảnh trong `damage.rs`; nối damage của kho; `resource_damage_rects`; ảnh trong mô hình `damage_tests` | I20: damage rỗng ở nhánh dùng lại; I23: thay đổi mất | V14, V16 (a), (c), pixel của (b); D1–D4; V13 |
| **i4** | Test ngẫu nhiên với tham chiếu CPU, đột biến, đo; `docs/SDK.md`, `docs/RELEASE_NOTES.md`, câu "ảnh chưa có" ở `lib.rs` và `display_list.rs` | (nghiệm thu) | Mọi ngưỡng có kết luận; V13 |
| **i5** | R1; test headless; `examples/image_window.rs`. **Cần t3b, t3f, t3g** | Không khung nào được xin | V12, V16 trọn; hai đột biến `shown_needs_profiler`, `shown_accumulates` bị bắt (i4 chưa chạy được vì R1 chưa có mã); biên bản của người xem |

Nhánh phải thêm ở i2: `nested` (`display_list.rs`), `limit_content` (`display_list.rs`), huỷ (`display_list.rs`), so sánh
(`display_list.rs`), `add_list` (`gpu/draw.rs`), biên lớp (`gpu/layer_bounds.rs`), và các `match` trong test. Byte
instance ảnh phải vào cả hai hàm `used`, `instance_bytes` và `encode_pass` (`gpu/draw.rs`).

i2 không tách nhỏ hơn: ADR 0013 QĐ-7 đòi biến thể công khai ra đời cùng pipeline vẽ nó.

## 9. Diễn giải ADR (chủ dự án có thể bác khi review)

| # | Chỗ ADR để ngỏ | Kế hoạch chọn |
|---|---|---|
| J-1 | Ảnh chết nhưng không nhìn thấy có đếm không | Không, như path nằm ngoài clip |
| J-2 | Đích rỗng hoặc toạ độ không hữu hạn | Không vẽ, không đếm, không lỗi |
| J-3 | `Nearest` ở ca hoà | Texel bên phải, bên dưới |
| J-4 | Bản ghi damage của ADR 0017 có `content_revision` | Chỉ giữ tay cầm: kho đã báo mọi lần đổi (4.4) |
| J-5 | "Ảnh đang hiển thị" | Đã được vẽ ở khung gần nhất, không xét bị hình khác che |
| J-6 | "Kết quả không phụ thuộc clip" ở mức bit | Trừ dải sai số `f32` của G4 (Q5) |

## 10. Rủi ro

- Độ chính xác lọc của WARP và RTX 5060 chưa kiểm; ca atlas không rò của V11 là phép thử thật.
- lavapipe ở 4 mẫu từng rò scissor một pixel. Quad ảnh đã cắt trên CPU nên không dựa vào scissor, nhưng M1 phải xác nhận.
- Thêm bind group vào `make` làm lần tạo texture chậm hơn: chạy lại `offscreen_texture_upload_timing` ở i4, ngưỡng của ADR 0013 6.2.
- Web: kết quả GPU tới muộn, nên texture tạo hỏng có thể được vẽ khi còn `Pending` và làm hỏng khung đó. Native không có ca
  này nhờ S1. Đường web hiện chưa chạy; ADR 0018 phải xử khi mở nó.
- Ảnh thu nhỏ quá hai lần bị răng cưa (ADR 0013 QĐ-4): ghi trong `docs/SDK.md`.

## 11. Câu hỏi cho chủ dự án

| # | Câu hỏi | Khuyến nghị | Hệ quả |
|---|---|---|---|
| **Q1** | Cửa sổ đứng yên, ứng dụng gọi `update_texture` hoặc `destroy_texture` cho ảnh đang hiện. Engine có tự xin khung không? ADR chỉ nói rõ cho `Failed` | **Không.** Ứng dụng gọi `request_redraw`, như khi đổi danh sách; ghi rõ trong SDK | Tự xin thì video gọn hơn, nhưng ứng dụng nạp 100 ảnh rồi mới vẽ sẽ sinh khung thừa. Chặn i5 |
| **Q2** | `FrameStats::resource_damage_rects` chỉ là "đề xuất" trong ADR 0015 QĐ-12, nhưng T-revision đòi nó. Có công khai không? | **Có**, ở i3 | Không: giữ nội bộ, test đọc qua đường trong crate. Chặn i3 |
| **Q3** | Có merge i1–i4 trước WP-T3 không? Khi đó `Primitive::Image` công khai nhưng cửa sổ chưa tạo được texture | **Có.** Hai làn độc lập tới i5 | Không: Desktop Beta chờ hai WP nối tiếp |
| **Q4** (đã chốt: không chờ) | i1 có chờ #199 merge không? | **Có** nếu #199 merge sớm; cả hai sửa `gpu/draw.rs` và `add_list` | Không chờ: bên merge sau rebase phần ảnh trong lớp (mục 5). Chặn i1 |
| **Q5** (đã chốt: chấp nhận) | Chấp nhận dải sai số của G4 không? Nó chỉ chạm ảnh `Nearest` khác tỉ lệ 1:1, ở pixel có tâm gần như trúng ngưỡng | **Có.** Giữ quad cắt trên CPU, 64 byte | Không: chỉ cắt theo đích, để scissor lo clip. Khi đó kết quả không phụ thuộc clip, nhưng M1 dựa vào scissor, nơi lavapipe ở 4 mẫu từng rò một pixel. Chặn i1 |

## 12. Đã chạy khi soạn kế hoạch

Mọi lệnh chạy trên home1 qua `remote-check.sh`. Máy dev không chạy cargo.

| Lệnh | Kết quả |
|---|---|
| `check_plan.py` (không cờ, chạy cả mô hình) | 11 mục, 32 test, 1 cổng, 37 neo mã, 0 lỗi; chạy với `python3 -O` cho cùng kết quả |
| Vét cạn ca hoà của `Nearest` khi **không** có độ dời (script dùng một lần, không commit) | 4.686 trên 255.759 ca chọn sai texel, vd. vùng 2 texel vẽ ra 41 pixel. Vì vậy 4.1 có độ dời |
| `cargo fmt --check`, `generate_codemap.py --check`, `check_user_docs.py`, `check_boundaries.py`, `unittest discover -s tools` | xanh; 307 test, OK |

Gate nhẹ, vì diff chỉ có `changes/**`: không chạy clippy, test Rust hay build. Khi soạn, bốn đột biến sống đã lộ ba chỗ yếu của
chính mô hình: thiếu kết quả GPU tới muộn, thiếu chuỗi dài vừa phải, và mọi danh sách mẫu đều hiện cùng một tập texture. Cả ba đã
sửa; không lỗi nào thuộc thiết kế.

Sửa sau review r1: hàng P trước đây dựng như PU; texture tạo hỏng không bao giờ được vẽ trong mô hình; ô của hai bảng không qua
Oracle. Sửa cả ba không đổi ô nào. Phép so trước và sau khi cắt quad thì bác G4 bản đầu ("không đổi texel của pixel nào"), nên G4
đã được viết lại.

## 13. Đã giao

Q4 và Q5 chốt ngày 2026-12-22: i1 không chờ #199, và dải sai số của G4 được chấp nhận.

**i0.** `rect_frame_baseline_timing` (`tests/lifecycle.rs`, test tích hợp nên thư viện được dựng không `cfg(test)`) đo
`encode_ns + upload_ns` của 1.000 hình 64² trên 1920 × 1080, 200 mẫu mỗi cảnh, xen kẽ ABBA: `rects` (một lượt vẽ, mẫu so của
P2) và `clipped` (1.000 lượt vẽ, cho P3 thấy chi phí mỗi lượt).

```sh
cargo test --release --locked -p macon-engine --test lifecycle rect_frame_baseline_timing -- --ignored --nocapture
```

Số nền của P3, đo ngày 2026-12-22 ở `596ff9e` (có bench, chưa có mã i1, vì `BatchKind::Image` làm mọi `Batch` to lên). home1, 28
luồng, llvmpipe (LLVM 15.0.7), cổng đo độc quyền, hai lượt liền nhau trên cùng binary:

| Cảnh | Lượt vẽ | Lượt 1: p50 / p95 (µs) | Lượt 2: p50 / p95 (µs) |
|---|---|---|---|
| `rects` | 1 | 886,7 / 923,9 | 884,0 / 918,4 |
| `clipped` | 1.000 | 1.276,6 / 1.366,4 | 1.244,1 / 1.324,5 |

Hai lượt lệch p95 0,6% (`rects`) và 3,2% (`clipped`), tức cùng cỡ với ngưỡng +5% của P3. Vì vậy i4 không được so với bảng này mà
phải đo lại `596ff9e` xen kẽ ABBA với head trong cùng một cổng; bảng chỉ cho biết cỡ số và độ nhiễu.

**i1.** `gpu/image.rs` có `ImageQuad::place`, `ImageQuad::instance` và `clamp_source`; `BatchKind::Image` mang tay cầm và cách
lấy mẫu. Bộ vẽ chưa dùng chúng, nên `gpu/image.rs` và biến thể mang `expect(dead_code)`: i2 dùng tới thì trình biên dịch đòi
gỡ. `ImageSampling` nằm ở `graphics/texture.rs`, chưa công khai. Kẹp opacity (S5) thuộc i2.

**i2.** Mọi mục công khai của mục 3 trừ `resource_damage_rects`. `ImageSampling` chuyển sang `display_list.rs`, nơi ADR 0013 4.1 đặt
nó. Khác hay rõ hơn bản kế hoạch:

- **S1:** `Gpu::settle_textures` (tách sẵn ở WP-T3 t3b) được gọi ở đầu `draw_frame`, sau lần gọi trong `open_texture_attempt`. Nó
  chỉ phân giải: báo cáo trạng thái ở lại trong hàng của WP-T3, damage ở lại trong kho cho i3.
- **I13** chạy trên bộ vẽ cửa sổ không bề mặt của `gpu/window_fault_tests.rs`. Lỗi tiêm mới `Fault::BrokenTexture` tạo texture
  không hợp lệ thật, nên thiếu S1 thì chính khung đó báo lỗi validation.
- **`encode_pass`** có nhánh `BatchKind::Image` và không còn `_`: loại lượt mới mà quên nối thì không biên dịch.
- **Độ dời 1/256:** `the_shader_uses_the_same_nearest_bias` so hằng trong `image.wgsl` với hằng của test;
  `nearest_bias_is_one_part_in_256` kiểm trên GPU rằng độ dời nằm giữa 1/258 và 1/254.
- **Gộp lượt:** `image_batches_split_on_a_reused_slot` kiểm hai tay cầm cùng ô, khác thế hệ.
- **Hàng P** của bảng 2.1 được thử cả khi kết quả GPU chưa tới (`TextureStore::withhold_results`, chỉ test).

`image` đã có trong `GPU_TESTS` của `ci.yml`.

**Golden I08.** Chủ dự án duyệt bốn ảnh golden của I08 (`image_1x.png`, `image_1_25x.png`, `image_1_5x.png`, `image_2x.png`)
ngày 2026-12-23. Ảnh commit trùng byte với bản đã duyệt, không sinh lại. Câu "ảnh chưa có" ở `lib.rs`, `docs/SDK.md`,
`docs/RELEASE_NOTES.md` và `docs/ARCHITECTURE.md` được sửa cùng lúc (N-2 của review PR #251), sớm hơn i4.

**i3.** Bản ghi ảnh (`damage/images.rs`), damage của kho nối vào damage của khung, và `FrameStats::resource_damage_rects: u32`
công khai: Q2 đã quyết theo ủy quyền của chủ dự án (2026-12-22). Khác hay rõ hơn bản kế hoạch:

- **Một chỗ lấy damage của kho:** `Gpu::take_texture_damage` (`gpu/context.rs`) phân giải, lấy và đánh dấu vào bộ theo dõi.
  `open_texture_attempt` (đầu lần thử, offscreen và cửa sổ) và đầu `draw_frame` đều gọi nó, nên lỗi lộ ra giữa hai lần gọi vào đúng
  khung đó. `window_attempt_keeps_the_texture_damage_it_takes` kiểm cả hai chỗ.
- **D3:** dấu nằm trong bản ghi của khung trước và chỉ mất khi một khung khép xong, nên lần thử lỗi trước khi vẽ không nuốt nó.
  Lần thử lỗi **sau** khi tính damage đã dùng hết dấu; khung kế tiếp vẫn vẽ toàn khung vì `R` Cũ
  (`a_failure_after_the_damage_is_followed_by_a_full_redraw`).
- **Hộp của ảnh:** ảnh ở màn hình ghi hộp của chính nó; ảnh trong viewport ghi hộp của quad viewport, vì đó là vùng màn hình đổi.
  Ảnh bị bỏ không ghi gì: texture chết không sống lại, còn bỏ vì ngân sách đã là toàn khung. Mức `Off` không tính hình học.
- **`resource_damage_rects`** đếm hộp khác nhau, và bằng 0 khi damage là toàn khung.
- **I25 và I26** ép đường P và C bằng `PathCaps`; sản phẩm vẫn tắt cả hai. I26 chỉ ép C ở danh sách không có viewport: kế hoạch
  khung của E-D3a từ chối C khi có viewport (`UnusedTransient`). Damage của ảnh trong viewport do I20 và mô hình kiểm.
- **Test chặn:** `partial_and_copy_paths_stay_off_until_they_are_proven` đỏ khi mặc định của `PathCaps` bật P hay C, và chú thích
  của nó liệt kê những gì E-D3b phải có trước. (2026-12-25: E-D3b bật P và C, test này được bỏ; xem `changes/E-D3.md` mục 10.4.)

**P3 sau khi sửa (issue #318): ĐẠT**, đo ngày 2026-12-24, một lượt, cùng kit và cùng ngưỡng với lần trượt ghi ngay dưới.
a = `596ff9e`, b = `0fc980f5`; 24 vòng ABBA, cổng độc quyền trên home1; kit không thấy cargo/rustc ở đầu hoặc cuối vòng.

| Cảnh | a: p50 / p95 (µs) | b: p50 / p95 (µs) | b/a p50 | b/a p95 |
|---|---|---|---|---|
| `rects` | 892,8 / 930,1 | 901,8 / 942,1 | 1,010 | **1,013** |
| `clipped` | 1.277,4 / 1.364,0 | 1.345,5 / 1.423,6 | 1,053 | **1,044** |

Hai thay đổi: nguồn ảnh của lượt vẽ nằm ở bảng phụ của `BatchPlan` (`734918c1`); `axis_px` và `PixelRect::from_clip` có đường
nhanh cho toạ độ thường, test so nó với phần chậm (`0fc980f5`). Lần đo gộp cả hai, không tách phần của từng cái. `clipped` chỉ
còn cách ngưỡng 0,6 điểm phần trăm, và p50 của nó (không phải số quyết định) vẫn tăng 5,3%. Số thô:
`changes/WP-IMG-perf/318-fix-raw.txt`.

**P3 (phần đo của i4): KHÔNG ĐẠT**, đo ngày 2026-12-23. Khung không có ảnh, a = `596ff9e` (chưa có ảnh), b = `1badfca7`
(`main`), `rect_frame_baseline_timing` bản release, A B B A × 24 vòng (mỗi bên 48 lượt, mỗi lượt 200 mẫu một cảnh), home1,
llvmpipe (LLVM 15.0.7), cổng đo độc quyền; không vòng nào thấy cargo, rustc hay binary test khác ở đầu hoặc cuối vòng. Số
quyết định, chốt trong kit trước khi đo: trung vị p95 của b chia của a, mỗi cảnh ≤ 1,05.

| Cảnh | a: p50 / p95 (µs, trung vị 48 lượt) | b: p50 / p95 (µs) | b/a p50 | b/a p95 | p95 từng lượt: a; b (µs) |
|---|---|---|---|---|---|
| `rects` (1 lượt vẽ) | 888,5 / 930,4 | 943,7 / 985,9 | 1,062 | **1,060** | 915,5–946,9; 973,6–1.000,5 |
| `clipped` (1.000 lượt vẽ) | 1.275,9 / 1.360,6 | 1.398,0 / 1.492,7 | 1,096 | **1,097** | 1.344,0–1.382,4; 1.473,7–1.519,7 |

Số thô và kit: `changes/WP-IMG-perf/` (`p3-raw.txt`, `run.py`; kit chạy trên thư mục có `a/` và `b/` là `git archive` của hai
commit). Ngưỡng giữ nguyên, chờ chủ dự án quyết. **Chưa quy được cho phần ảnh:** từ `596ff9e` tới `1badfca7` còn nhiều thay
đổi khác của `main` (cửa sổ và texture của WP-T3, khôi phục thiết bị, path, 3D), và lần đo này không tách chúng. P1, P2,
I27 (`random_images_match_the_cpu_reference`), I28 (`image_frame_timing`) và đột biến của i4 chưa làm; `image_window` có từ
nay nhưng chưa ai xem trên cửa sổ thật (I32).

**Phần còn nợ của i4 (issue #355)**, ngày 2026-12-24.

| Mục | Kết luận |
|---|---|
| P1, số lượt vẽ | **ĐẠT**: `image_batch_count_follows_texture_runs` (I18), 1.000 ảnh, 8 texture, đúng 8 lượt |
| P1, thời gian GPU ≤ 0,3 ms | **Chưa đo.** Cần RTX 5060 và người ngồi máy: `MACON_IMAGE_TIMING_HARDWARE=1` với lệnh của I28 |
| P2 | **Chưa đăng ký**, chưa có kết luận đạt hay trượt. `image_frame_timing` đã viết; chưa chạy theo quy trình đo (cổng độc quyền) |
| I27 | **ĐẠT**: `random_images_match_the_cpu_reference`, 600 ca. Đột biến bỏ kẹp nửa texel làm nó đỏ; đột biến bỏ độ dời `Nearest` thì không, `nearest_bias_is_one_part_in_256` bắt |
| Cảnh atlas 1.000 và 10.000 chỗ | Có trong `image_frame_timing`; **không có ngưỡng đăng ký** (câu hỏi dưới) |

Một lượt chạy thử `image_frame_timing` (release, home1, llvmpipe, cổng không độc quyền), **số chưa đăng ký**, chỉ cho biết cỡ
số (p50 / p95, µs, `encode_ns + upload_ns`):

| Cảnh | p50 / p95 |
|---|---|
| 1.000 hình 64² | 590,3 / 634,3 |
| 1.000 ảnh 64², 8 lượt | 475,2 / 511,2 |
| 1.000 ảnh 64², 1.000 lượt | 915,7 / 995,9 |
| atlas 1.000 chỗ 16², cập nhật mỗi khung | 975,4 / 1.161,6 |
| atlas 10.000 chỗ 16², cập nhật mỗi khung | 12.761,1 / 13.354,8 |

Đột biến Rust của i4 (mục 7) chạy ở #377, kết quả ở [`WP-IMG-mutations.md`](WP-IMG-mutations.md): mọi đột biến áp được đều
bị bắt; hai đột biến của R1 chờ i5. Tham chiếu CPU của I27 vẫn vay `upload_pixels` và hàm sRGB của
sản phẩm; chấp nhận vì phép nhân alpha có test `f64` riêng.

**Cảnh atlas, quyết định** (Opus quyết theo ủy quyền của chủ dự án, 2026-12-24): KHÔNG đặt ngưỡng, giữ làm số theo dõi trong
`image_frame_timing`. Lý do: cảnh (nêu ở #286) không có trong bảng ngân sách; P3 đã là cổng cho khung không ảnh. Số tham khảo:
10.000 chỗ, p50 khoảng 12,8 ms trên llvmpipe.

**P3, quy nguyên nhân (issue #318)**, đo ngày 2026-12-23 và 2026-12-24. Cùng kit, cùng cách đo, ngưỡng giữ nguyên; bốn cặp
commit liền kề, mỗi cặp một cổng độc quyền, 24 vòng ABBA, không vòng nào bị tiến trình ngoài làm nhiễu. p95 là trung vị 48 lượt
(µs).

| Cặp | a → b | `rects`: a → b | b/a | `clipped`: a → b | b/a |
|---|---|---|---|---|---|
| 1 | `596ff9e` → `e159101d` | 931,1 → 940,1 | 1,010 | 1.364,1 → 1.406,8 | 1,031 |
| 2 | `e159101d` → `817a7a03` (#272) | 939,2 → 959,8 | 1,022 | 1.404,8 → 1.436,5 | 1,023 |
| 3 | `817a7a03` → `4ffd5f13` | 960,5 → 980,1 | 1,021 | 1.435,2 → 1.486,3 | 1,036 |
| 4 | `4ffd5f13` → `1badfca7` | 981,5 → 986,9 | 1,006 | 1.488,7 → 1.493,7 | 1,003 |

**Kết luận:** không cặp nào vượt +5%. P3 trượt do cộng dồn: tích bốn tỉ số là 1,059 (`rects`) và 1,096 (`clipped`), khớp số đo
trực tiếp 1,060 và 1,097. Ba commit ở giữa được đo hai lần ở hai cổng khác nhau, p95 lệch nhau không quá 0,2%. Cặp 4 (có i2, i3
và khôi phục thiết bị) gần như không góp.

Nguyên nhân dưới đây **suy từ diff, chưa đo tách**:

- **Cặp 1** (`clipped` +42,7 µs, `rects` +9,0 µs): i1 (PR #224) thêm `BatchKind::Image { texture, sampling }`. Theo cách xếp
  trường thì `Batch` to thêm khoảng 16 byte (48 → 64, ước tính), và cảnh 1.000 lượt chịu nhiều nhất. Cặp này còn nhiều merge khác.
- **Cặp 2** (+20,6 và +31,7 µs): việc thêm cho mỗi hình ở `rect_instance` (`axis_px` hai lần, `margin`), phép kiểm hình rỗng ở
  `add_rect_shape`, và cho mỗi clip ở `PixelRect::from_clip` (tính qua closure, mép xa bằng `f64`).
- **Cặp 3** (+19,6 và +51,1 µs): **chưa quy được.** Diff không đổi mã nào trong đường được đo (`draw_frame`: `draw.rs`,
  `batch.rs`, `instance.rs`, `clip.rs`, damage, chữ, paint, path). Giả thuyết: crate lớn thêm làm trình biên dịch chia đơn vị
  sinh mã hay nội tuyến khác đi (bản release dùng mặc định: nhiều đơn vị sinh mã, không LTO). Chưa kiểm.

**Đề xuất sửa** (chưa làm; mỗi mục phải đo lại cùng cách): (1) đưa `texture` và `sampling` của lượt ảnh sang bảng phụ của lớp,
`BatchKind::Image` chỉ mang chỉ số `u32`; (2) `rect_instance` có đường nhanh nội tuyến cho hình nằm gần đích, `from_clip` chỉ
lấy `f64` khi tích `f32` không hữu hạn hay mép quá lớn, giữ hành vi của #238; (3) để tách giả thuyết của cặp 3, đo lại cặp đó với
`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1` (chỉ để chẩn đoán, không thay số của P3). Số thô: `changes/WP-IMG-perf/318-p1-raw.txt`
tới `318-p4-raw.txt`.
