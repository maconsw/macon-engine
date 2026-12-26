# WP-CLIP: clip bo góc cho `ClipGroup` (E5.2; kế hoạch, BƯỚC 0)

**Mục tiêu:** ứng dụng cắt được nội dung bất kỳ (hình, chữ, path, bóng, viewport, sau này là ảnh) theo hình chữ nhật bo góc,
mép mượt, không tốn target.

Trạng thái: kế hoạch; câu hỏi ở mục 9 đã quyết theo ủy quyền của chủ dự án (2026-12-22).
Đã làm c0, c1 (còn nợ P2) và c2; c3, c4 chưa. Mã đọc bằng Strix ở `2505922`; neo dòng theo nhánh c2 (gộp `main` ở `e62036d4`);
đường dẫn không ghi gốc nằm trong `crates/macon-engine/src/`. Khối `gen:model` do `changes/WP-CLIP-model/model.py --write`
sinh; không sửa tay. `mut_model.py` cùng thư mục kiểm rằng mô hình biết báo lỗi.

Nguồn: `docs/RELEASE_ALPHA_BETA.md` mục 0; ADR 0013 QĐ-7; ADR 0015; ADR 0017 QĐ-8; ADR 0019 QĐ-3, QĐ-8, mục 9;
`changes/WP-LAYER.md`; `changes/WP-IMG.md`; spike E5.2 (`docs/research/e5-2-clip-spike.md`, chỉ có trên nhánh
`e5-2-spike`, commit `ff9ebb3`); SCOPE v2 của PM và hai phán quyết Opus ngày 2026-12-22 (đều ngoài repo).

## 1. Trả lời trước

### 1.1 Clip bo góc có phải điều kiện Beta không?

**Có, theo SCOPE v2. Chữ trong repo thì chưa nói rõ.**

| Nguồn | Nguyên văn | Đọc ra |
|---|---|---|
| `docs/RELEASE_ALPHA_BETA.md:14` | "**E5 Graphics 2D**: clip, ảnh, path, gradient, MSAA hoàn tất" | Chỉ ghi "clip", không nói loại nào |
| SCOPE v2, mục 1 (chủ dự án duyệt có điều kiện 2026-12-12) | "E5 Graphics 2D (ảnh, path, gradient trên GPU, MSAA, clip bo góc)" | Nêu đích danh |
| SCOPE v2, mục 3, hàng 12 | "E5-CLIP-R … P1 … quyết định API (Q2)" | Trong phạm vi, ưu tiên sau ảnh; API chưa duyệt |
| `docs/RELEASE_NOTES.md:158`, dưới "Vẽ 2D (E5) chưa hoàn tất" | "Clip mới có hình chữ nhật; clip bo góc/path chưa có" | Coi là phần còn thiếu của E5 |
| `docs/RELEASE_NOTES.md:176` | "E5 hoàn tất (ảnh, path, gradient lên màn hình, MSAA)" | Lúc lập kế hoạch danh sách còn thiếu cho Beta **không** có clip; c2 đã thêm |

Hai nguồn cuối không khớp nhau, và lộ trình của PM vẫn ghi "hoặc quyết định loại khỏi Beta". Q1 (mục 9) đã chốt: clip bo góc là
điều kiện Beta. Clip theo path không nằm trong điều kiện Beta: SCOPE v2 không nêu.

### 1.2 Layer có hình đã phủ nhu cầu này chưa?

**Chưa, và theo quyết định hiện có thì không kịp Beta.**

| Câu hỏi | Trả lời | Bằng chứng |
|---|---|---|
| Kiểu đã có? | Có, nhưng ngoài crate không dựng được | `LayerShape` (`display_list/layer.rs`), `LayerPrimitive` (`display_list/layer.rs`); hàm dựng `pub(crate)` |
| Đã vẽ? | Chưa cắt góc bo. WP-LAYER b4 vẽ lớp nhưng chỉ cắt theo hộp của hình | nhánh `Layer` trong `Gpu::add_list` (`gpu/draw.rs`), `Gpu::add_layer` (`gpu/draw/layer.rs`) |
| Bước nào vẽ hình? | b5, sau b4 (PR #199, còn mở, chỉ lớp không hình) | `changes/WP-LAYER.md` mục 5 |
| Khi nào ứng dụng dùng được? | Cuối b8, công khai một đợt | `changes/WP-LAYER.md` 3.1 |
| Có thuộc Beta? | Không | ADR 0019 mục 9: "WP-LAYER, WP-BLUR và mọi WP sau chúng thuộc 0.2.x (Q2), không chặn Beta" |
| ADR 0019 có nhận việc clip bo góc? | Không, ghi ngoài phạm vi | `docs/adr/0019-effects-api.md:8`: "clip bo góc/path cho `ClipGroup`" |

Về hình ảnh, Layer b5 **sẽ** cắt được nội dung theo góc bo, và ở mép còn đúng hơn (2.2). Giá là một target và một pass cho mỗi vùng.
Khi thiếu ngân sách, Layer lùi về cắt vuông (ADR 0019 QĐ-8).

## 2. Phương án

| | A. `ClipShape::RoundedRect` | B. Chỉ dùng Layer | C. Hoãn sau Beta |
|---|---|---|---|
| Cách làm | Shader nhân độ phủ của clip vào từng lệnh | Ứng dụng bọc nội dung trong `LayerPrimitive` có hình | Giữ clip vuông |
| API mới | Một biến thể, một hàm dựng, một hằng | Không thêm gì ngoài API lớp | Không |
| Việc còn lại tới khi dùng được | c0–c4 (mục 5): S, M, L, M, S | b4 (#199), b5–b8: bốn bước M nữa | 0 |
| Bộ nhớ mỗi vùng 400×300 dp ở 1,5x | 256 B | 1.080.000 B, cộng một pass | 0 |
| Thiếu ngân sách | Chỉ thiếu khi hết chỗ cho 256 B | Dễ gặp hơn; góc thành vuông | — |
| Mép khi nhiều hình đục chồng nhau | Sai có giới hạn (2.2) | Đúng | Cạnh cứng, góc vuông |
| Rủi ro chính | Chạm mọi pipeline và danh tính clip của damage | Kéo WP-LAYER vào đường găng Beta, trái quyết định Q1, Q2 của ADR 0019 | Phải sửa SCOPE v2; Panel và ScrollView bo góc bị lòi góc, ảnh bo góc không có |

### 2.1 Khuyến nghị: A

1. Là đường ngắn nhất tới điều kiện Beta mà không đổi thứ tự MSAA/PATH trước Layer đã chốt.
2. Hai cơ chế không thừa nhau. A dành cho cắt thường gặp (thẻ, danh sách cuộn, ảnh đại diện); Layer dành cho nhóm có opacity,
   hiệu ứng, hoặc cần mép đúng tuyệt đối.
3. A trả lời luôn câu ADR 0013 QĐ-7 để ngỏ: ảnh bo góc là ảnh đặt trong clip bo góc. `ImagePrimitive` không cần `corner_radius`.
4. Pipeline ghép có clip của c2 cho cùng công thức `o · M · C` mà b5 cần, nên b5 có thể không phải viết `layer.wgsl`. Đây là gợi ý
   cho WP-LAYER, không phải thay đổi của WP này.

Stencil bị loại theo spike: ở 1 mẫu cạnh cứng (sai số lớn nhất 0,469, còn độ phủ là 0,040), và mọi pass cần thêm attachment.

Số của spike (RTX 5060, cảnh tổng hợp xấu nhất, 200 quad lớn; chỉ để so tương đối): ở 3840×2160, 1 mẫu, không clip 3,25 ms; độ phủ
với 1, 4, 16 clip là 3,22, 6,74, 22,84 ms. Một clip gần như miễn phí, nhiều clip lồng thì đắt. Đó là lý do có trần 4 và luật bỏ
clip thừa (3.3).

### 2.2 Điểm yếu của A, nói trước

Độ phủ nhân vào **từng** lệnh. Ở pixel mép phủ 0,5, hai hình đục chồng nhau phủ 0,75 thay vì 0,5, và 0,25 màu của hình bên dưới
lộ ra. Chỉ dải khử răng cưa bị ảnh hưởng (khoảng một pixel); bên trong và bên ngoài đều đúng. Dễ thấy nhất khi nền thẻ và nội
dung tương phản mạnh, ví dụ hàng chọn màu trắng trên thẻ đỏ. `RectPrimitive` bo góc xếp chồng hôm nay cũng vậy. Tài liệu API phải
nêu điều này và chỉ sang Layer khi Layer công khai.

## 3. Thiết kế

### 3.1 API công khai (đã duyệt theo ủy quyền của chủ dự án: Q2)

Duyệt đúng ba mục: biến thể `ClipShape::RoundedRect`, hàm `ClipShape::rounded_rect`, hằng `MAX_ROUNDED_CLIP_DEPTH`, với chữ ký dưới đây.

```rust
// display_list.rs
pub const MAX_ROUNDED_CLIP_DEPTH: usize = 4;

#[non_exhaustive]
pub enum ClipShape {
    Rect(Rect),                                              // không đổi: scissor, cạnh cứng
    #[non_exhaustive]
    RoundedRect { rect: Rect, radius: f32 },                 // mới: cạnh và góc khử răng cưa
}
impl ClipShape {
    pub fn rounded_rect(rect: Rect, radius: f32) -> Self;    // không trả Result, không panic; bán kính NaN thành 0
}
// ClipGroup::new giữ chữ ký; Error::InvalidClip thêm một lý do: quá MAX_ROUNDED_CLIP_DEPTH
```

- Chỉ cộng thêm: enum đã `#[non_exhaustive]`, nên mã ngoài crate đã phải có nhánh `_`. macon-ui cần xem lại các nhánh `_` đó khi
  nâng `rev`, vì hình mới sẽ rơi vào đấy.
- Biến thể cũng `#[non_exhaustive]`, để sau này thêm bán kính riêng từng góc mà không phá API. Vì vậy phải có hàm dựng.
- `rounded_rect` không trả lỗi và không panic với mọi đầu vào. `ClipGroup::new` vẫn là chỗ duy nhất kiểm hình (hữu hạn, cạnh
  dương) như với `Rect`; hàm dựng giữ nguyên `rect` sai để `new` báo. Bán kính là `radius.max(0.0).min((w.min(h) / 2.0).max(0.0))`,
  **không** dùng `f32::clamp`: nó panic khi cận trên âm (`w = -2`) hoặc NaN (`w = h = NaN`).
- `LayerShape::rounded_rect` (`display_list/layer.rs`) trả `Result`, còn hàm này trả `Self`: `ClipGroup::new` đằng nào cũng phải
  kiểm `Rect`, nên chỉ giữ một chỗ báo lỗi.
- Rustdoc phải nói: hình sai bị từ chối ở `ClipGroup::new`; clip bán kính 0 vẫn tính vào trần; trần có thể **tăng** ở bản sau;
  gặp `Err` vì quá trần thì ứng dụng lùi về `ClipShape::Rect`. macon-ui phải có đường lùi đó.
- Trần giữ ở 4. 8 hình vẫn vừa bước 256 B với bản ghi hôm nay (176 B) nhưng không còn vừa khi thêm bốn bán kính (272 B); tăng
  trần sau không phá API.
- Trần 4 kiểm lúc dựng, đi xuyên `Segment`, `Clip` và `Layer`, đặt lại ở `Viewport`, đúng như `DisplayList::max_clip_depth`
  (`display_list.rs`). Từ c2 mã thật đọc `DisplayList::clip_depths`, trả cả hai độ sâu; `max_clip_depth` chỉ còn trong test.
  Bộ vẽ không bao giờ gặp clip quá trần, nên không có đường lùi im lặng. `MAX_CLIP_DEPTH`
  (`display_list.rs`) vẫn tính cả hai loại.

### 3.2 Hợp đồng hình ảnh

| Mã | Luật |
|---|---|
| **V1** | Mặt nạ `M = clamp(0,5 − d, 0, 1)`, `d` là khoảng cách có dấu tới mép tại tâm pixel, cùng biểu thức `outer_cover` của `rect.wgsl`. Thẻ và clip cùng `rect`, cùng bán kính thì có cùng mép |
| **V2** | Cạnh thẳng **không** làm tròn về lưới, khác `ClipShape::Rect`. Bán kính 0 trên lưới pixel vật lý cho đúng ảnh và đúng số byte của `Rect` cùng vùng (3.3 bước 1); ngoài lưới thì cạnh mượt |
| **V3** | Đầu ra premultiplied nhân cả RGBA với `M`. Đúng cho mọi loại lệnh vì mọi pipeline dùng cùng blend |
| **V4** | Clip bo góc lồng nhau: lấy `M` **nhỏ nhất**, không nhân. Giao với clip chữ nhật vẫn là scissor |
| **V5** | Scissor của clip bo góc là hộp ngoài (`floor`/`ceil`, bảng "Số học" ở 3.3). Với `d` tính bằng `f64`, mọi pixel ngoài hộp có `M = 0`. Với `f32` của shader, `M` ngoài hộp có thể dương nhưng nhỏ hơn 1/64; scissor bỏ các pixel đó, nên kết quả vẫn là 0 như khi tính bằng `f64`. Bảo đảm này dựa vào scissor đúng; adapter lọt scissor xem 7.4 |
| **V6** | Ở 4 mẫu, `M` tính một lần tại tâm pixel và áp cho mọi mẫu. Ngoài sai lệch vốn có của path, 1 và 4 mẫu cho cùng mép clip. Không đúng trên adapter lọt scissor ở 4 mẫu, xem 7.4 |
| **V7** | List không có clip bo góc: cùng byte ảnh, cùng số pipeline, buffer, lượt vẽ như trước |
| **V8** | Hình có một trong `\|x\|, \|y\|, w, h, \|x + w\|, \|y + h\|` vượt 2^15 px (miền số của bóng, WP-SHADOW): chỉ cắt theo hộp ngoài, góc vuông, không có bản ghi. Đúng 2^15 vẫn trong miền. Có tài liệu, không đếm |

Vì sao V4 lấy nhỏ nhất: hai clip trùng hoặc chung cạnh là ca thường gặp (danh sách bo góc nằm khít trong thẻ bo góc). Phép nhân làm
mép mỏng đi mỗi lần lồng. Ở hai clip đặt bất kỳ, tích tốt hơn một chút ở trung bình và tốt hơn rõ ở sai số lớn nhất (mục 6).

Ví dụ của V5: hình `x = -5268,18994140625`, `w = 8191,18994140625`, `y = 0`, `h = 10`, bán kính 0. Cạnh phải đúng bằng 2923, nên
pixel có tâm `(2923,5; 5,5)` nằm ngoài hộp, nhưng `x + w/2` bị làm tròn và `f32` cho `M = 2^-12`. Phép làm tròn lấy theo mô hình
(sau từng phép tính); GPU có thể gộp phép tính nên số cụ thể có thể khác.

### 3.3 Từ list tới lượt vẽ (CPU)

Tham số `clip: PixelRect` của `Gpu::add_list` và các hàm con đổi thành `ClipState { scissor: PixelRect, set: ClipSetId }`.

**Số học.** Một hình clip ở pixel là đúng năm số `f32` `x, y, w, h, r`: tích `dp · scale` làm tròn một lần, như `rect_instance_filled`
(`gpu/instance.rs`), tràn thì kẹp về số hữu hạn lớn nhất. Một hàm `clip_px` trong `gpu/clip.rs` tính năm số này. Scissor, luật
trên lưới, V8, luật bỏ hình thừa, danh tính damage, `content_bounds` và bản ghi cho shader đều đọc chúng, không chỗ nào tính lại từ dp.
Mục này là nơi duy nhất định nghĩa số học; các mục khác chỉ dẫn về đây.

| Phép | Kiểu số | Ghi chú |
|---|---|---|
| Cạnh phải, cạnh dưới | `f64(x) + f64(w)`, `f64(y) + f64(h)` | Không cộng bằng `f32`: `10 + 1,0000001192092896` tròn thành 11, hộp thiếu một cột |
| Hộp ngoài | `floor` gốc, `ceil` cạnh phải/dưới, ở `f64`; đổi `as i64` (bão hoà) | |
| Luật trên lưới (bước 1) | so chính xác trên bốn `f32` `x, y, w, h` và `r == 0` | Không xét cạnh đã cộng, không có dung sai |
| Miền V8 | `f64`, `<= 2^15` | `32767 + 1,001` vượt miền, dù cộng bằng `f32` cho đúng 32768 |
| Bỏ hình thừa (bước 3) | `f64`, nới 1/64 px | |
| Trừ gốc target lớp (mục 4) | `f32`, sau khi mọi quyết định ở trên đã xong | Sai số đo được ở mục 6, dưới phần nới |
| Mặt nạ `M` | `f32` trong shader, từ `x, y, w, h, r` | Cùng thứ tự phép tính với `rect.wgsl` |
| Danh tính damage, so với bản ghi cuối | bit của năm số `f32` | `-0` khác `0` chỉ gây vẽ thừa |

Gặp nhóm `RoundedRect`:

1. `scissor' = scissor ∩ hộp ngoài`. Rỗng thì bỏ cả nhóm, như clip chữ nhật hôm nay. **Hình trên lưới:** `r = 0` và
   `x, y, w, h` đều là số nguyên thì hình là đúng một scissor, hộp ngoài trùng với `PixelRect::from_clip`: không thêm vào tập, đi
   thẳng tới bước 3. **Hình ngoài miền V8** cũng vậy, nhưng góc thành vuông. Nhóm vẫn tính vào `MAX_ROUNDED_CLIP_DEPTH`, vì lúc
   dựng chưa biết scale.
2. Tập hình = các hình của clip cha cộng hình này (trừ hai loại vừa nêu).
3. **Bỏ hình thừa:** hình bị bỏ khi tâm bốn pixel góc của `scissor'` đều sâu hơn mép ít nhất `0,5 + 1/64` px. Đủ, vì tập điểm sâu ít
   nhất 0,5 px của một hình bo góc là tập lồi; 1/64 bù sai số `f32` của shader. Riêng luật này không bỏ được hình trên lưới khi
   scissor trùng hình (tâm pixel góc sâu đúng 0,5), nên bước 1 phải xét trước.
4. Tập rỗng thì `ClipSetId::NONE`: các lệnh bên trong đi đúng đường không clip. Ngược lại thêm một bản ghi 256 B, trừ khi bằng bản
   ghi cuối.

Gặp nhóm `Rect`: thu scissor rồi làm lại bước 3 và 4. Nhờ vậy hàng nằm giữa danh sách cuộn, có clip riêng không chạm góc, không
trả phí shader.

- `Batch` (`gpu/batch.rs`) thêm `clip: ClipSetId`. `BatchPlan::push` (`gpu/batch.rs`) chỉ gộp khi cả scissor và `clip` bằng nhau.
- Bản ghi tính vào `LayerBuild::used` (`gpu/draw.rs`) và `BuiltLayer::used` (`gpu/draw.rs`), ngân sách
  instance và `FrameStats::instance_bytes`. Không vừa thì hình của nhóm đó chỉ cắt theo hộp ngoài, tập clip bo góc
  bên ngoài vẫn giữ (nó đã có bản ghi), `over_budget += 1` và góp vào `drop_mark` (`gpu/context.rs`). Nhờ đó khung thiếu **và** khung ngay sau nó
  đều vẽ toàn khung; danh tính clip không đổi nên damage một mình sẽ để ảnh góc vuông ở lại (T14).
- Nội dung viewport bắt đầu với `NONE`; clip ngoài cắt quad ghép của viewport.
- `content_bounds` (`gpu/layer_bounds.rs`) dùng cùng hộp ngoài, nên biên lớp vẫn bảo thủ.

### 3.4 Shader và pipeline (GPU)

- `gpu/clip.wgsl` mới: `@group(2) @binding(0) var<uniform>` gồm `rects: array<vec4<f32>, 4>` (`x, y, w, h`), `radii: vec4<f32>`,
  `count: vec4<u32>` (96 B, bước 256 B, dynamic offset), hàm `rounded_clip_mask(p)` và entry `fs_clipped`.
- Mỗi pipeline của `encode_pass` (`gpu/draw.rs`) có thêm **biến thể có clip**, theo số mẫu, tạo lười ở lượt vẽ đầu tiên cần nó.
  Pipeline và WGSL hiện có **không đổi một byte**: đó là lý do V7 đúng theo cách dựng.
- Nguồn của biến thể sinh lúc tạo pipeline: `clipped_source(wgsl, entry)` biến entry fragment cũ thành hàm thường (WGSL không cho
  gọi entry point) rồi nối `clip.wgsl`. Hàm chịu được cả `\n` lẫn `\r\n`, và test đòi thay đúng một chỗ ở mỗi shader.
- `clip.wgsl` có hàm khoảng cách tên riêng để không trùng với `rect.wgsl` khi ghép module; test so thân hai hàm.
- Nhóm bind của clip là 2, không phải 1 như bản đầu của kế hoạch: pipeline ảnh (WP-IMG i2) đã dùng group 0 cho texture và group 1
  cho sampler. Pipeline dùng ít nhóm hơn để trống ô giữa: `create_rect_pipeline` (`gpu/pipeline.rs`) khai
  `[None, None, Some(clip)]`. wgpu 31 nhận trên Vulkan (llvmpipe, home1); DX12 và trình duyệt chưa chạy.

**Vòng đời tài nguyên.** Theo đúng mẫu của buffer paint (`Gpu::paint_bind_group` (`gpu/draw.rs`)), không thêm cơ chế tái sử dụng:

| Tài nguyên | Tạo | Sống tới | Tính vào |
|---|---|---|---|
| `Vec` bản ghi của lớp | khi dựng list | hết `encode_pass`, như các `Vec` instance khác | `used`; lớp viewport nằm trong `pending_instance` tới khi khung submit |
| Uniform buffer: **một** mỗi pass có tập khác rỗng, `số bản ghi × 256` B | `encode_pass`, bằng `create_buffer_init` | handle thả ở cuối `encode_pass`; encoder rồi wgpu giữ tới khi GPU xong khung | `buffers_created` + 1, `instance_bytes` |
| Bind group: **một** mỗi buffer đó, cửa sổ 96 B, mỗi lượt vẽ một dynamic offset | cùng lúc với buffer | như buffer | không đếm |
| Bind group layout và pipeline có clip | lười, ở lượt đầu cần | cùng `Gpu`; mất device thì tạo lại cùng `Gpu` | bộ đếm pipeline của test |

- Không ghi đè buffer của khung trước và không giữ buffer qua khung, nên không có tranh chấp với khung GPU chưa vẽ xong và không có
  luật thu hồi riêng. Giá là một buffer và một bind group mỗi pass có clip mỗi khung, như paint hôm nay.
- Bước 256 B là giá trị mặc định của `min_uniform_buffer_offset_alignment`; c2 kiểm 256 chia hết cho giới hạn thật của device.
- Ba giới hạn kiểm riêng cho mỗi bản ghi mới, trong một hàm thuần của `gpu/clip.rs` (T18); hỏng cái nào cũng xử lý như thiếu
  ngân sách (3.3): kích thước `số bản ghi × 256` nhân có kiểm tràn ở `u64`; kích thước đó `<= max_buffer_size`; offset của bản ghi
  cuối, `(số bản ghi − 1) × 256`, đổi được sang `u32` (`u32::try_from`). Giới hạn đầu không kéo theo giới hạn cuối:
  `max_buffer_size` là `u64`, và bản ghi thứ `2^24 + 1` có offset `2^32`.
- Khung bị bỏ trước submit (atlas glyph đầy, `Gpu::discard_frame` (`gpu/context.rs`)) thả buffer cùng encoder, lần vẽ lại tạo mới.

### 3.5 Damage: chỗ dễ sai nhất

Hôm nay danh tính clip của một segment chỉ là bốn số nguyên của scissor: `Clip` (`damage.rs`), so bằng `same_clip`
(`damage.rs`). Đổi bán kính mà giữ nguyên hộp thì segment được coi là không đổi, damage thiếu và ảnh cũ còn lại.

- `Clip` thành `{ box: [u32; 4], shape: u32 }`. Ba chỗ so (`DamageTracker::enter` (`damage.rs`),
  `DamageTracker::reuse_in_place` (`damage.rs`), `Diff::pair` (`damage.rs`)) đều đi qua phép so này.
- `shape` là số do `ClipInterner` của `DamageTracker` cấp cho **giá trị** tập hình sau khi bỏ hình thừa, so đủ bit của các số `f32` ở
  3.3 (không kết luận theo hash). 0 là không clip.
- Số sống qua khung, vì nhánh dùng lại giữ `Child` của khung cũ.
- **Ngưỡng của bảng chỉ xét ở đầu khung**, không phải giới hạn cứng. Đầu khung mà bảng có từ `ngưỡng` mục trở lên thì xoá bảng, bỏ
  bản ghi khung trước và vẽ toàn khung. Trong khung, bảng được vượt ngưỡng: xoá giữa khung sẽ cho hai tập khác nhau cùng một số.
- Số là `u32`, bắt đầu từ 1. Hết số (bảng đã có `u32::MAX` mục) mà gặp tập mới thì không xoá giữa khung và không dùng lại số:
  nhóm đó lùi về scissor như thiếu ngân sách (3.3: `over_budget`, `drop_mark`). Ngưỡng kẹp ở `u32::MAX`, nên đầu khung sau xoá
  bảng. Cỡ bảng không tới được mức này trên máy thật; quy định để mã không tràn hay quay vòng.
- `ngưỡng = min(max(1.024, 2 × số mục sau khung gần nhất dựng bảng từ rỗng), u32::MAX)`, phép nhân bão hoà (1.024 là đề xuất). Nếu cố định 1.024, một cảnh tĩnh có
  hơn 1.024 tập sẽ vẽ toàn khung ở mọi khung.
- Lệnh rời không cần sửa: `loose_eq` (`damage.rs`) đã so `ClipShape`.

### 3.6 KHÔNG làm

Clip theo path, bán kính riêng từng góc, clip dưới phép xoay, `corner_radius` cho ảnh, hit-test theo góc bo (việc của macon-ui),
đổi cách làm tròn của `ClipShape::Rect`.

## 4. Phụ thuộc và thứ tự

| Việc khác | Đụng ở đâu | Đề xuất |
|---|---|---|
| WP-LAYER b4 (#199, mở) | `add_list`, `LayerBuild`, `layer_bounds` | **Không** nằm trên đường găng: c1 không chờ #199; bên merge sau rebase. Khi hai bên gặp nhau: tập hình trừ gốc của target lớp (3.3, "Số học"); lớp có target bắt đầu với `NONE` và quad ghép mang clip ngoài; lớp làm phẳng hoặc lùi giữ clip của cha |
| WP-IMG i1, i2 | `add_list`, `BatchKind`, pipeline mới | Ảnh trước. c1 đưa `ClipState` qua cả lá ảnh; c2 phủ thêm pipeline ảnh |
| WP-IMG i3 | `damage.rs`, cũng là tệp c1 sửa | i3 merge **trước** khi bắt đầu c1; hai bước **không** chạy song song |
| WP-LAYER b5 | Mặt nạ hình | Có thể dùng lại pipeline ghép có clip của c2. Chủ của b5 quyết |
| WP-PATH-PERF2 | `gpu/path.rs`, pipeline path | Cùng làn `gpu/draw.rs`: không làm song song |

**Thứ tự đã quyết** (Q5): WP-IMG i1 → i2 → i3 → WP-CLIP c1 → c2. c0 làm được ngay vì không đụng sản phẩm. #199 merge khi đạt, ở
bất kỳ điểm nào.

Phát hiện thêm: ADR 0019 QĐ-8 cho lớp có hình lùi về cắt **vuông**. Có WP này thì có thể lùi về clip bo góc. Đó là đổi ADR, để
WP-LAYER nêu, không làm ở đây.

## 5. Các bước

Mỗi bước một PR, test đỏ trước, cổng đầy đủ của CLAUDE.md mục 2. Cỡ gồm test: S < 300 dòng, M 300–700, L > 700.

- [x] **c0 (S), không đổi sản phẩm.** Lưu sha256 và bộ đếm của bộ A/B `rt1_ab` trên `main`. Thêm tham chiếu CPU `graphics/clip_ref.rs`
  (`cfg(test)`, `f64`): V1, V4, V5 và phép ghép từng lệnh. Tạo golden CPU cho T09, gồm ca xấu của 2.2 (hàng trắng trên thẻ đỏ);
  PM duyệt ảnh, và golden này phải được xem trước c2 (Q4: Opus xem theo ủy quyền). Xong khi T01 xanh.
  Cảnh đã chọn: `clip_{1x,1_25x,1_5x,2x}.png`, 216 × 112 dp, 3 × 2 ô 72 × 56 dp, trang `(235, 236, 240)`. Ô 0 thẻ trắng bán
  kính 10; ô 1 danh sách cuộn bán kính 8, một hàng có clip `Rect`; ô 2 hai clip lồng chung ba cạnh, bán kính 12; ô 3 góc nửa cạnh
  (tròn 24 dp, viên thuốc 12 × 24 dp); ô 4 hàng trắng trên thẻ đỏ `(214, 40, 40)`, bán kính 12 (ca xấu); ô 5 cùng hai màu trên nền
  `(24, 26, 32)`, clip bán kính 0 lệch lưới. Nguồn: `golden_scene` trong `graphics/clip_ref.rs`. Gốc A/B: `changes/WP-CLIP-baseline.md`.
- [ ] **c1 (M), phần CPU, chưa đổi hành vi.** `ClipState`, `ClipSet`, `ClipSetId`, luật bỏ hình thừa trong `gpu/clip.rs`; `Batch.clip`;
  `ClipInterner` và `Clip` mới trong `damage.rs`; phép kiểm giới hạn buffer (3.4). Chưa có hình nào tạo ra tập khác rỗng. Xong khi
  T02–T05, T16 và T18 xanh, A/B lệch 0 byte. Bắt đầu sau i3. c1 đổi tham số clip của mọi hàm lá, đúng loại thay đổi đã làm #199
  trượt ngưỡng +2 %, nên **đo P2 ngay ở c1**, trên bản không `cfg(test)`, không đợi c4.
  **Đã làm** (2026-12-23), sau i2 (#251) nhưng trước khi i3 merge, theo lệnh giao việc: bên merge sau rebase. Phần chưa nối vào bộ vẽ nằm ở
  `gpu/clip/rounded.rs` (một `expect(dead_code)` cho cả mô-đun, c2 gỡ), bảng số ở `damage/clips.rs`. Bộ vẽ truyền `ClipState` qua mọi
  hàm lá nhưng `set` luôn là `NONE`. `MAX_ROUNDED_CLIP_DEPTH` còn là `pub(crate)`. Lá ảnh
  (`add_image`) cũng nhận `ClipState`. T02–T05, T16, T18 đỏ trên khung hàm rỗng rồi xanh. A/B `rt1_ab` với `main` ở `4e0bd392`
  trên home1: 164/164 tệp giống từng byte. Việc c2 phải làm khi nối: `Primitive::Segment` đưa số của `DamageTracker::clip_shape` vào
  `enter` (c1 luôn đưa `NONE`), và nhóm `Rect` gọi `enter_rect`.
  **Đăng ký P2 trước khi đo** (2026-12-23): bộ `changes/WP-MSAA-perf` (ABBA kèm A', bản release, llvmpipe, home1), A = nhánh c1,
  B = `main` ở `4e0bd392`, **một** lượt 12 vòng. Số xét: p50 `encode_ns` của `viewports` M = 0 (400 hình, không viewport)
  và pha `encode` của `overhead` mức `Timings` (lưới 12.000 ô chữ). Đạt khi trung vị A/B của cả hai ≤ +2 %, mỗi số có ít nhất 8 vòng
  sạch và IQR của A/A' nằm trong ±2 %; không đủ phân giải thì ghi "không kết luận". Không đo lại để chọn số.
  **P2 CHƯA ĐO.** Lượt duy nhất (`clip-c1-perf`, 2026-12-23) bị dừng từ bên ngoài (SIGTERM, mã 143) lúc còn chờ tải dưới 0,30, trước
  vòng đầu: không có số nào. Không tự chạy lại vì phép đo giữ khoá độc quyền của home1. Ô c1 để trống tới khi có P2.
  **Sửa đăng ký trước khi đo** (theo soát #306, 2026-12-23): A = commit merge của #306, B = cha thứ nhất của nó; cảnh, số vòng và ngưỡng giữ
  nguyên; đo P7 cùng lượt. Hạn: trước khi merge c2. Vượt ngưỡng thì c2 không merge.
  **Sửa đăng ký lần hai, trước khi đo** (theo soát #313, 2026-12-23; chưa có số nào). Thay A và B ở trên, vì #313 chứa trọn c1:
  **A = `27f45e8f`** (đầu nhánh c2), **B = `e62036d4`** (`main` đã gộp vào A). Đạt thì tính cho cả c1 và c2.
  Một lượt duy nhất, 12 vòng, bằng `changes/WP-CLIP-perf/prepare.sh` (lịch, bench và vòng sạch của `changes/WP-MSAA-perf`).
  P2: ngưỡng và cảnh như trên. P7 cùng vòng, cùng thứ tự: phép dò `changes/WP-CLIP-perf/probe.py` (chỉ chèn vào cây đo), bản
  release của test thư viện, 10.000 segment một hình ở gốc, mọi nhánh được dùng lại; số của một lần chạy là trung vị 301 khung
  của `begin` + `enter` + `finish`. P7 đạt khi trung vị A/B ≤ +5 %, cùng điều kiện phân giải như P2 (≥ 8 vòng sạch ở A/B và
  A/A', IQR của A/A' trong ±2 %). Đủ phân giải mà vượt ngưỡng là **trượt**: c2 không merge, đo thêm c1 riêng. Không đủ phân
  giải là **không kết luận**: được merge, #307 để mở, c4 đo lại.
  **Đã đo** (2026-12-23, `clip-p2-measure`, một lượt, 12 vòng): **P2 không kết luận, P7 không kết luận**. Số thô:
  `changes/WP-CLIP-perf.md`. Không vòng nào bị loại vì tải (`tải_ngoài` ≤ 0,106 lõi); vòng bị loại đều vì hai lần cùng loại
  chênh > 3 %.

  | Số đo | Ngưỡng | Vòng sạch A/B, A/A' (cần ≥ 8) | Trung vị A/B, vòng sạch | Trung vị A/B, chưa lọc (chỉ báo) | Kết luận |
  |---|---:|---:|---:|---:|---|
  | P2 `viewports` M = 0 `encode_ns` | +2 % | 3, 4 | −2,20 % | +0,56 % | không kết luận |
  | P2 `overhead` `Timings` pha `encode` | +2 % | 1, 0 | −0,50 % | −0,72 % | không kết luận |
  | P7 so damage 10.000 segment | +5 % | 1, 2 | +3,46 % | **+7,43 %** | không kết luận |

  P7 cần để ý ở c4: chưa lọc, A chậm hơn B 7,43 % (dải −11,40..+22,83), trên ngưỡng, còn A/A' là +0,63 % (dải
  −13,28..+12,82). Trung vị các lần chạy: A 0,102 ms, A' 0,099 ms, B 0,093 ms. Số của một tiến trình rơi vào vài mức cách nhau
  tới khoảng 25 % (0,090 đến 0,116 ms) ở cả ba cây, nên phép dò một tiến trình mỗi lần chạy không đủ phân giải. Đây không
  phải bằng chứng đạt, cũng không phải bằng chứng trượt. c4 đo lại cả P2 và P7, #307 để mở; thiết kế phép đo phải sửa và đăng
  ký trước (P7: nhiều tiến trình mỗi lần chạy).
- [ ] **c2 (L), vẽ và công khai cùng lúc.** `clip.wgsl`, `clipped_source`, biến thể của mọi pipeline, nối `add_list` và `encode_pass`;
  API ở 3.1. Điều kiện xem golden c0: Opus xem theo ủy quyền ngày 2026-12-23 và chấp nhận.
  Sửa các `match` và `let ClipShape::Rect(..) =` không còn đầy đủ (`gpu/draw.rs`, `gpu/layer_bounds.rs`, test). Tài liệu cùng
  PR: rustdoc của `ClipShape`/`ClipGroup` (gồm 2.2 và các ý rustdoc của 3.1), `SDK.md`, `ARCHITECTURE.md`, `RELEASE_NOTES.md` (cả
  danh sách còn thiếu cho Beta), `RELEASE_ALPHA_BETA.md` (Q1), CODEMAP. Xong khi T06–T14 và T17 xanh.
  **Đã làm** (2026-12-23). T06, T07, T09, T10, T11, T13, T14, T17 đỏ trước khi nối (T09 lệch tới 228/255) rồi xanh; T08, T12 và P6 là test canh, xanh từ
  đầu. Golden c0 giữ nguyên, ảnh GPU nằm trong 3/255. Khác kế hoạch: nhóm bind 2 (3.4); thiếu ngân sách vẫn giữ clip bo góc bên ngoài
  (3.3); T09 và T12 trên adapter lọt scissor (7.4). `Stage::Clip` thêm vào test tiêm lỗi GPU.
  A/B `rt1_ab` với `main` ở `e62036d4` trên home1 (2026-12-23): 164/164 tệp (ảnh và bộ đếm) giống từng byte. Ảnh cũng bằng gốc c0;
  tệp `.stats` khác gốc c0 vì WP-IMG i3 thêm trường vào `FrameStats`.
  Ô này để trống tới khi merge. **Điều kiện merge** (Opus, 2026-12-23): #269 đã vào `main`, P2 và P7 đã đo, một lượt Opus soát riêng.
  Điều kiện "#306 đã vào `main`" bỏ: #313 chứa trọn c1.
- [ ] **c3 (M), ngẫu nhiên và đột biến.** T15 và bộ đột biến `changes/WP-CLIP-mutations/run.py` theo mẫu của WP-SHADOW. Xong khi mọi
  đột biến ở 7.2 bị bắt.
- [ ] **c4 (S), đo.** Ghi cảnh, số lượt và ngưỡng **trước** khi đo (P2 ghi trước lượt đo ở c1). Đo mục 8 trên home1, P2 đo lại
  trên bản cuối. Số ms GPU chờ RTX (#116), không chặn merge.
  **P2 và P7 đã đo, đều đạt** (2026-12-23 và 24, `docs/research/beta-budgets.md` phần 3 và 5).
  **P4 đã đo, đạt** (2026-12-24, +5,98 %, KTC +5,29..+6,43 %); **P5 chưa đo**, đã đăng ký và có công cụ, chờ chạy trên RTX:
  `docs/research/clip-p4-p5.md`.

Dừng sau c0 hoặc c1 không để lại API hay hành vi mới.

## 6. Mô hình tham chiếu

<!-- gen:model -->
```text
hộp ngoài, hình nhỏ: 4000 hình; ngoài hộp: f64 0 pixel khác 0, f32 lớn nhất 0.0000000
hộp ngoài, hình tới 2^15 px: 20000 hình; ngoài hộp: f64 0 pixel khác 0, f32 3709 pixel khác 0, lớn nhất 0.0010
hộp ngoài, ca biên cố định: 6 ca, f64 cho 0, f32 cho 0.0009765625 hoặc 0.0002441406
số học: 24 ca cố định đúng hộp và số bản ghi; 4000 hình quanh lưới, 2004 trên lưới, đều có hộp bằng hộp của `Rect`
bỏ clip thừa: 1555/4000 ca được bỏ, 0 ca bỏ nhầm (mặt nạ tính bằng f32)
hình tới 2^15 px: 2838/20000 ca được bỏ, 0 pixel bỏ nhầm; sai số f32 của mặt nạ tối đa 0.0014, sau khi trừ gốc lớp 0.0041 (phần nới 0.0156)
bán kính 0 trên lưới: 2001 hình, 0 pixel khác scissor, 0 bản ghi clip; không có luật chuyển thành scissor: 2001 bản ghi
hai clip trùng nhau, 1783 pixel mép (567 có min bằng 0 hoặc 1), sai số so diện tích thật: min trung bình 0.014, lớn nhất 0.243; tích trung bình 0.109, lớn nhất 0.271
hai clip chung cạnh, 1313 pixel mép (382 có min bằng 0 hoặc 1), sai số so diện tích thật: min trung bình 0.015, lớn nhất 0.180; tích trung bình 0.070, lớn nhất 0.277
hai clip bất kỳ, 697 pixel mép (215 có min bằng 0 hoặc 1), sai số so diện tích thật: min trung bình 0.020, lớn nhất 0.341; tích trung bình 0.016, lớn nhất 0.226
damage: 11664 cặp khung (đủ), 4000 chuỗi 12 khung (ngẫu nhiên), 3 ca cố định: 0 chuỗi để ảnh cũ
đột biến 'chỉ so scissor (mã hôm nay)': 2610 chuỗi để ảnh cũ
đột biến 'chỉ so hình trong cùng': 287 chuỗi để ảnh cũ
đột biến 'xoá bảng mà không vẽ toàn khung': 13 chuỗi để ảnh cũ
đột biến 'cấp số lại mỗi khung': 1304 chuỗi để ảnh cũ
bảng số, cảnh tĩnh 1.100 tập, 10 khung: xoá 0 lần; đột biến 'ngưỡng cố định 1.024': 9 lần
ngân sách đủ và thiếu xen kẽ: 1001 chuỗi, 0 chuỗi để ảnh cũ
đột biến 'không góp vào drop_mark': 874 chuỗi để ảnh cũ
đột biến 'chỉ khung thiếu vẽ toàn khung': 812 chuỗi để ảnh cũ
đột biến 'chỉ khung sau vẽ toàn khung': 815 chuỗi để ảnh cũ
mép phủ 0,5, 1 hình đục chồng nhau: phủ 0.500, màu bị che lộ 0.000
mép phủ 0,5, 2 hình đục chồng nhau: phủ 0.750, màu bị che lộ 0.250
mép phủ 0,5, 3 hình đục chồng nhau: phủ 0.875, màu bị che lộ 0.375
một vùng 400x300 dp ở 1,5x: target của Layer 1080000 B, bản ghi clip 256 B
```
<!-- /gen -->

- Phần số học kiểm bảng ở 3.3 bằng phản ví dụ cố định (cả hai trục) và hình ngẫu nhiên quanh lưới. "Mặt nạ `f32`" là mô phỏng làm
  tròn sau từng phép tính, chưa phải kết quả của GPU thật.
- Phần ngân sách kiểm T14 trên cùng mô hình damage: khung thiếu làm **mọi** nhóm bo góc lùi về scissor, không xét thiếu một phần.
- Phần damage kiểm luật 3.5 **trên mô hình thu nhỏ và các chuỗi đã xét**; không phải chứng minh, và không nói gì về mã Rust. Mô hình
  có chín dãy clip ngoài (gồm clip lồng và clip làm hình ngoài thành thừa), ba dãy clip trong, segment lồng một tầng, nhánh dùng
  lại, 0 đến 2 segment và bảng ba mục. Mọi cặp hai khung của một segment được xét đủ; chuỗi 12 khung là mẫu ngẫu nhiên. Hai ca cố
  định: chỉ bán kính của hình ngoài đổi mà scissor giữ nguyên; bảng bị xoá rồi cấp lại đúng số cũ cho tập khác. Không có thứ tự
  vẽ, khoá trùng, hay lớp. Con số của đột biến chỉ cho thấy phép kiểm bắt được lỗi, không phải tần suất ngoài thực tế.
- "Diện tích thật" lấy 16×16 mẫu mỗi pixel. "Pixel mép" là pixel có tâm cách mép vùng giao dưới √½ px, kể cả khi mặt nạ đoán 0
  hoặc 1. Ngoài dải đó cả hai cách ghép đều đúng nên không tính vào trung bình.
- `model.py` kiểm mỗi neo mã trong văn bản còn được khai báo trong tệp nó nêu, ở bất cứ dòng nào (đã che comment, chuỗi bằng `tools/rust_scan.py`; `Kiểu::tên` phải
  nằm trực tiếp trong khối của `Kiểu`), không xác minh chữ ký hay hành vi. Neo tới tệp `.md` được in ra
  là không kiểm.
- `mut_model.py` chạy mỗi ca trong một tiến trình có hạn 300 s; quá hạn thì giết tiến trình và tính là lỗi. Một ca treo giả kiểm chính
  cơ chế này ở mỗi lượt chạy.
- Cần Python 3.8 trở lên. Có bất kỳ lỗi nào thì `--write` thoát 1 và không ghi.
- Mô hình không có GPU, chữ, hay thứ tự lượt vẽ.

## 7. Kiểm chứng

### 7.1 Test

| Mã | Test | Bước | Loại | Khẳng định |
|---|---|---|---|---|
| T01 | `clip_ref_matches_hand_cases` | c0 | CPU | cạnh ở 10,3: tâm 9,5 cho `M = 0`, tâm 10,5 cho 0,7; hai clip trùng nhau bằng một clip |
| T02 | `rounded_clip_outer_box_covers_the_mask` | c1 | CPU | V5 ở bốn scale, hình ngẫu nhiên và các ca biên `f32` của mô hình: `f64` cho 0, `f32` cho dưới 1/64 ở mọi pixel ngoài hộp. `x = 10`, `w = 1,0000001192092896`: hộp tới 12, không phải 11 |
| T03 | `redundant_rounded_clips_are_dropped_exactly` | c1 | CPU | clip bị bỏ thì `M == 1` (`f32`) ở mọi pixel của scissor; tập rỗng cho `NONE`. `(0,0,10,10)` bán kính 0, scissor trùng hình: `NONE`, 0 bản ghi, scissor bằng của `Rect`; lệch lưới 0,25 px, bán kính 2, hoặc `x = 10`, `w = 1,0000001192092896` (cạnh phải `f32` là 11) thì còn một bản ghi; `x = 0,8` dp ở 1,25x thì trên lưới |
| T04 | `clip_sets_split_and_merge_batches` | c1 | CPU | cùng scissor khác tập thì tách; hai nhóm liền nhau cùng tập thì gộp |
| T05 | `clip_interner_reset_forces_a_full_frame` | c1 | CPU | khung đầu 1 tập (ngưỡng 1.024); khung N từ 1.023 lên 1.025 mục: không xoá, damage bình thường; đầu khung N+1: xoá, vẽ toàn khung; khung N+2 trở lại bình thường. Cảnh tĩnh 1.100 tập: không khung nào sau khung đầu phải vẽ toàn khung. Tập chỉ khác `+0`/`-0` có hai số. Hàm thuần cấp số và tính ngưỡng ở biên: bảng `u32::MAX − 1` mục cấp được `u32::MAX`, bảng `u32::MAX` mục thì không cấp; `2 × 2^31` cho ngưỡng `u32::MAX` |
| T06 | `clipped_sources_replace_exactly_one_entry` | c2 | CPU | mọi shader, `\n` và `\r\n`; hàm khoảng cách giống `rect.wgsl` |
| T07 | `rounded_clip_rejects_bad_shapes_and_depth` | c2 | CPU | `rounded_rect` không panic với mọi tổ hợp: `w`, `h` âm, 0, NaN, `±∞` (từng cạnh và cả hai); `x`, `y` NaN, `±∞`; bán kính âm, 0, NaN, `±∞`. `ClipGroup::new` từ chối mọi rect không hữu hạn hoặc cạnh ≤ 0, như với `Rect`. Trên rect hợp lệ: bán kính âm, 0, NaN, `-∞` thành 0; `+∞` thành nửa cạnh ngắn; tầng 4 được, tầng 5 lỗi, kể cả khi xuyên `Segment` |
| T08 | `lists_without_rounded_clips_are_unchanged` | c2 | GPU | V7: A/B 0 byte lệch, bộ đếm bằng nhau, 0 pipeline có clip |
| T09 | `rounded_clip_goldens` | c2 | GPU, `tests/clip.rs` | thẻ, danh sách cuộn, clip lồng, góc nửa cạnh, hàng trắng trên thẻ đỏ; 1x, 1,25x, 1,5x, 2x; ≤ 3/255 |
| T10 | `every_primitive_kind_is_clipped` | c2 | GPU | hình, gradient, bóng ngoài và trong, chữ, emoji, path, ảnh, viewport: ngoài góc là nền, trong là nội dung |
| T11 | `rounded_clip_matches_a_rounded_rect_edge` | c2 | GPU | V1: hình phủ kín trong clip bằng `RectPrimitive` bo góc cùng cỡ, ≤ 1/255. Thêm ca mặt nạ dương ngoài hộp (7.4): clip `x = y = 4`, `w = h = 32763,994140625`, bán kính 0, target nhỏ; mô hình cho `M = 2^-10` ở cột `x = 3` và hàng `y = 3` |
| T12 | `zero_radius_on_grid_equals_rect_clip` | c2 | GPU | V2: 0 byte lệch, `instance_bytes` bằng nhau, 0 pipeline có clip (nhờ 3.3 bước 1; phần CPU ở T03) |
| T13 | `radius_change_damages_an_unchanged_segment` | c2 | GPU | cùng `Arc`, cùng hộp, khác bán kính: damage khác rỗng; ảnh giữ `R` bằng ảnh vẽ mới từng byte |
| T14 | `rounded_clip_over_budget_is_reported` | c2 | GPU | thiếu đúng 1 byte: offscreen trả `Error::Budget`, `over_budget == 1`; đủ byte thì `Ok`. Có `R`, cảnh **tĩnh** có clip bo góc, ngân sách đủ → thiếu → đủ → đủ (thiếu cả sau khi `Gpu::admit` đã thả `R`): `Ok`, `Err`, `Ok`, `Ok`; ảnh khung 3 và 4 bằng ảnh vẽ mới từng byte (góc bo trở lại); khung 2 và 3 vẽ toàn khung, khung 4 damage rỗng |
| T15 | `random_rounded_clips_match_the_cpu_reference` | c3 | GPU | ≥ 2.000 cảnh màu đặc, 1 và 4 mẫu (4 mẫu theo 7.4), ≤ 3/255; giữ `R` bằng vẽ mới |
| T16 | `rounded_clips_outside_the_domain_use_the_box` | c1 | CPU | V8 trên cả hai trục, theo bảng ca của mô hình: đúng ±2^15 còn bản ghi; vượt ở `x`, chỉ ở `w`, chỉ ở `x + w` (`32767 + 1,001`), chỉ sau khi nhân scale 2, và tích tràn `f32`: 0 bản ghi, scissor đúng bằng hộp ngoài, không panic |
| T17 | `clip_buffers_do_not_accumulate` | c2 | GPU | 300 khung liên tiếp, bán kính đổi mỗi khung, 3 tập, một viewport có clip: mỗi khung thêm đúng 2 buffer so với cùng cảnh không clip, `instance_bytes` thêm đúng 256 B mỗi bản ghi; từ khung 2, `gpu_bytes_held` không tăng và không tạo pipeline. Ngân sách vừa đủ cho một khung thì cả 300 khung `Ok` |
| T18 | `clip_buffer_limits_are_checked` | c1 | CPU | 3.4, hàm thuần, không cấp phát: đúng `max_buffer_size` được, hơn một bản ghi thì không; `2^24` bản ghi được (offset cuối `2^32 − 256`), `2^24 + 1` thì không dù `max_buffer_size = u64::MAX`; số bản ghi làm tích tràn `u64` thì không, không panic |

`tests/clip.rs` đã có trong `GPU_TESTS`, nên không phải sửa CI.

### 7.2 Đột biến phải bị bắt

| Đột biến | Test bắt |
|---|---|
| Nhân mặt nạ thay vì lấy nhỏ nhất | T01, T15 |
| Hộp ngoài làm tròn như `PixelRect::from_clip` (`gpu/clip.rs`) | T02, T09 |
| Bỏ clip khi góc chỉ sâu 0 px | T03 |
| Quên luật hình trên lưới (3.3 bước 1) | T03, T12 |
| Xét lưới trên cạnh đã cộng `f32`, hoặc cộng cạnh bằng `f32` | T02, T03, T16 |
| Bỏ kiểm miền V8, hoặc bỏ một vế của nó | T16 |
| Lùi vì ngân sách mà không góp `drop_mark` | T14 |
| Giữ bản ghi của khung trước, hoặc một buffer mỗi bản ghi | T17 |
| Xoá bảng giữa khung, hoặc ngưỡng cố định | T05 |
| Gộp lượt chỉ theo scissor | T04, T15 |
| Danh tính damage chỉ theo hộp | T13 |
| Xoá bảng mà không vẽ toàn khung | T05 |
| Bỏ một trong ba giới hạn buffer ở 3.4 | T18 |
| Cấp số tràn hoặc ngưỡng quay vòng | T05 |
| `rounded_rect` dùng `f32::clamp` | T07 |
| Một pipeline quên biến thể có clip | T10 |
| Viewport con thừa kế clip ngoài | T10, T15 |
| Chỉ nhân alpha, quên RGB | T09, T11 |

### 7.3 Điều dễ vấp nhất với người dùng

1. Đổi bán kính trong hoạt ảnh mà nội dung giữ nguyên: phải thấy ngay ở khung sau (T13).
2. Danh sách bo góc nằm khít trong thẻ bo góc: mép không mỏng đi (T01, T15).
3. Clip ở toạ độ lẻ, màn hình 125 %: mép khớp với nền thẻ (T09, T11).
4. Clip cao hoặc rộng 0 khi thu gọn: `Err` lúc dựng, như `Rect` hôm nay; tài liệu nhắc bỏ nhóm (T07).
5. Emoji và chữ chạm góc: bị cắt mượt, không lòi (T10).

### 7.4 Adapter lọt scissor ở 4 mẫu

llvmpipe LLVM 15.0.7 (home1) lem một hàng trên và một cột trái của scissor ở 4 mẫu; WARP và llvmpipe LLVM 22.1.2 của CI đúng
(`docs/RELEASE_NOTES.md:82`). Áp quy tắc `changes/WP-MSAA.md` 3.9, không nới dung sai chung:

- Mỗi test GPU chạy phần 1 mẫu và đòi đúng **trước**, trên mọi adapter.
- Phần 4 mẫu hỏi phép dò `tests/common/scissor_probe.rs`, không hỏi tên adapter. `Clean`: chạy thật. `KnownLeak`: chỉ ca mà **scissor**
  là thứ cắt được bỏ, in một dòng `SKIPPED-CAPABILITY: msaa-scissor-leak`, và phần lệch phải chỉ nằm ở hàng trên và cột trái. `Other`: đỏ.
- Ca mà **mặt nạ** cắt (hình bo góc còn trong tập) không được bỏ. Pixel lem nhận màu nguồn nhân `M` của chính nó, và theo V5
  `M` ngoài hộp **không chắc bằng 0**. Phần lớn hình cho đúng 0, pixel lem vẫn là nền. Ca mặt nạ dương của T11 thì không: ở
  `Clean`, hàng `y = 3` và cột `x = 3` đúng từng byte bằng nền; ở `KnownLeak`, mỗi kênh của chúng nằm giữa nền và phép ghép với
  độ phủ `2^-9` (biên gấp đôi số của mô hình), sai thêm tối đa 1/255. Target là sRGB nên trên nền tối `2^-10` đã là khoảng 3 mức:
  không được đòi các pixel này bằng nền. Đây là dự kiến, chưa chạy; c2 kiểm bằng T11 trên home1. Nếu sai thì báo PM, không nới
  ngưỡng.

| Test | Có phần 4 mẫu | Trên adapter `KnownLeak` |
|---|---|---|
| T09, T10, T11 | có | chạy đủ; T09 không xét hàng kề trên và cột kề trái của clip `Rect` |
| T12 | có | chạy đủ: hai bên so đều chỉ có scissor nên lem giống hệt nhau |
| T13, T14, T17 | không | — |
| T15 | có | cảnh có scissor cắt (nhóm `Rect`, hình trên lưới, hình V8) bỏ phần 4 mẫu, cảnh còn lại chạy |

V6 chỉ coi là đã kiểm khi có ít nhất một adapter `Clean` chạy đủ phần 4 mẫu, tức job GPU của CI.

## 8. Ngân sách (đề xuất, chưa đo)

| Mã | Hạng mục | Ngưỡng | Kiểm ở |
|---|---|---|---|
| P1 | Khung không có clip bo góc: ảnh, pipeline, buffer, lượt vẽ | bằng `main` | T08, CI |
| P2 | Khung không có clip bo góc: `encode_ns`, bản không `cfg(test)` | trung vị ≤ +2 % so với `main` | c1, rồi c4; home1 |
| P3 | Mỗi tập clip còn tác dụng | 256 B; 0 target, 0 pass thêm | bộ đếm, CI |
| P4 | 200 thẻ bo góc, mỗi thẻ 10 lệnh: `encode_ns` | ≤ +10 % so với cùng cảnh dùng `ClipShape::Rect` | c4, home1 |
| P5 | 20 vùng 400×300 dp ở 1,5x, 1080p, một clip: GPU | ≤ 0,1 ms thêm | RTX, nợ #116 |
| P6 | `size_of::<Primitive>()` | không tăng | test, CI |
| P7 | So damage 10.000 segment không đổi (`Child` lớn thêm) | ≤ +5 % | c4, home1 |

Home1 từng không phân giải được mức 2 % ở WP-SHADOW. P2 không kết luận được thì ghi "không kết luận", không ghi "đạt".

## 9. Quyết định

Năm câu dưới đây **quyết theo ủy quyền của chủ dự án** (2026-12-22: chủ dự án giao Opus review và duyệt). Đây không phải lời trực tiếp
của chủ dự án.

| # | Câu hỏi | Quyết định | Điều kiện, lý do |
|---|---|---|---|
| **Q1** | "Clip" của điều kiện Beta có gồm clip bo góc không? | **Có** | SCOPE v2 nêu đích danh; Layer không thay được vì không thuộc Beta. Sửa `RELEASE_ALPHA_BETA.md` mục 0 và danh sách còn thiếu trong `RELEASE_NOTES.md` |
| **Q2** | API công khai ở 3.1? | **Duyệt** đúng ba mục, một bán kính cho cả bốn góc | Cộng thêm, không phá API; biến thể `#[non_exhaustive]` nên thêm bốn bán kính sau được |
| **Q3** | Trần 4 clip bo góc lồng nhau, quá thì `Err` lúc dựng? | **Có** | Người viết thấy lỗi ngay, bộ vẽ không lùi im lặng. Rustdoc theo 3.1 |
| **Q4** | Chấp nhận mép lộ màu khoảng 1 px ở 2.2? | **Chấp nhận** | Opus xem golden c0, gồm ca xấu, theo ủy quyền ngày 2026-12-23: chấp nhận (không phải lời trực tiếp của chủ dự án). Tài liệu chưa chỉ sang Layer khi Layer chưa công khai |
| **Q5** | Thứ tự việc? | WP-IMG i1 → i2 → i3 → WP-CLIP c1 → c2; #199 **không** nằm trên đường găng | #199 không thuộc Beta và đang trượt ngưỡng đo, không để hai điều kiện Beta chờ nó. i3 và c1 cùng sửa `damage.rs`: không song song |

## 10. Chưa kiểm

- `[None, None, Some(layout)]` chạy được trên DX12 và trên trình duyệt (3.4).
- Độ khựng khi biến thể pipeline được tạo ở khung đầu tiên có clip bo góc. Gradient và bóng đã theo cách này.
- Chi phí shader trên cảnh thật và trên GPU tích hợp. Spike chỉ đo RTX 5060 và WARP; WARP rất chậm (một clip: 144 ms so với 17,4 ms ở
  1280×800), nên cảnh test phải nhỏ.
- Phần nối với #199 viết theo nhánh đang mở; phải đọc lại khi nhánh đó merge.
