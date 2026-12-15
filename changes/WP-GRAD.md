# WP-GRAD: tô gradient cho hình chữ nhật (kế hoạch, BƯỚC 0)

ADR 0019 (QĐ-1 "Gradient", QĐ-2, QĐ-8 hàng paint, QĐ-9, QĐ-10, QĐ-11, 4.1, 4.2, mục 6, 7, 8 X1/X4, 8.1 ĐO-RAM/ĐO-WEBGPU,
R-2), ADR 0018 QĐ-7, ADR 0015 QĐ-4/QĐ-6/QĐ-8; `ENGINE-FX-PLAN.md` mục 4.1 hàng WP-GRAD; `docs/research/odo-webgpu.md`,
`docs/research/odo-ram-before.md`. Mốc: `origin/main` `ee57869` (sau E-D3a). Nhánh `feat/wp-grad`.

**Trạng thái: GRAD-a ĐÃ LÀM, chờ review/merge (mục 9). GRAD-b chưa làm.** PM duyệt kế hoạch 2026-12-15: `Option<Arc<Paint>>`
theo quy tắc tự chọn (2.1), chia GRAD-a/GRAD-b (G-3), G-12 trộn premultiplied, chỉ `effects_skipped` (G-4), không trường
công khai cho byte paint hay lý do lùi (G-5, G-14); G-1..G-18 còn lại duyệt như đề xuất. Mục 0–8 dưới đây là kế hoạch
như đã duyệt (số trong đó là số "tính" lúc viết); số đo và chỗ làm khác kế hoạch ở mục 9.

## 0. Quyết định đã có, không đổi trong WP này

- Q12 (A): `RectPrimitive` bỏ `Copy`, mang paint; `fill` là màu lùi khi có paint; `with_paint(Solid(c))` chuẩn hoá
  thành `fill = c`, `paint = None` (QĐ-2). Q19: toạ độ gradient tuyệt đối (cùng hệ với `rect`). Q20: paint lùi đếm
  vào `effects_skipped`.
- Phương án lùi (QĐ-8): tô `fill` cùng hình, cùng viền; quad của chính hình không vừa thì bỏ hình như hôm nay.
- Chủ dự án 2026-12-15: WebGPU **Core**, chưa hỗ trợ Compatibility; GIỮ storage buffer; không chuyển sang
  uniform/texture; kiểm giới hạn thật của device lúc chạy, lùi theo QĐ-8.
- Đánh giá chính xác trong fragment, không texture ramp (kế hoạch).
- Dung sai golden gradient ≤ 3/255 (mục 6).

## 1. Mâu thuẫn và chỗ ADR không nói (nêu, không chặn)

| # | Chỗ | Vấn đề | Đề xuất trong kế hoạch này |
|---|---|---|---|
| G-1 | ADR 4.2 (`paint: Option<Paint>`), R-2 ("đổi sang `Option<Box<..>>`") | Inline làm `Primitive` phình (ĐO-RAM trước: `RectPrimitive` 60 + `Option<Paint>` 56 > 112). R-2 nêu `Box`, nhưng `Box<Paint>::clone` **cấp phát**, trái lý do chọn (A) ở QĐ-2 ("`clone` không cấp phát"). | `Option<Arc<Paint>>` (mục 2.1). Chủ dự án chọn; quy tắc tự chọn đề xuất ở mục 2.1. |
| G-2 | ADR 7 bước 1 ("thêm `.clone()` là đủ", làm TRƯỚC khi phá) | Trên kiểu còn `Copy`, `.clone()` bị clippy `clone_on_copy` báo; với `-D warnings` (engine; macon-ui nếu cũng dùng) bước 1 không làm được như chữ. | Engine: sửa người gọi **trong cùng commit** bỏ `Copy`. macon-ui: bước 1 phải đổi cấu trúc (dựng lại giá trị, không chép) hoặc làm cùng PR bump `rev`. PM báo làn macon-ui. |
| G-3 | ADR mục 9 + mục 7 bước 2 ("không công khai `with_paint` trước khi vẽ được") | Cách chia PM gợi ý (GRAD-a: API + display list + buffer + CPU; GRAD-b: shader + golden) công khai API và phá `Copy` trước khi vẽ được. | Chia khác (mục 6). |
| G-4 | QĐ-10 (`effects_degraded`, `effects_skipped` ở `Diagnostics` và `FrameStats`) | Gradient không có bậc hạ. ADR mục 9: mỗi WP thêm đúng phần nó dùng. | Thêm **chỉ** `effects_skipped` (cả hai struct); `effects_degraded` để WP-LAYER/WP-BLUR. PM xác nhận. |
| G-5 | QĐ-10 không có bộ đếm byte paint; mục 6 đòi đo bộ nhớ buffer paint "bằng bộ đếm xác định" | Thiếu trường công khai cho số đó. | Cộng byte paint vào `FrameStats::instance_bytes` và `bytes_uploaded` (sửa rustdoc), thêm bộ đếm `pub(crate)` `paint_bytes`, `paint_gradients`, `paint_stops` để test đặt giá trị chính xác. Trường công khai riêng là cộng thêm ngoài Q20: chỉ thêm nếu PM muốn. |
| G-6 | `FrameStats::buffers_created` ghi "buffer INSTANCE" | Buffer paint là loại mới. | Đếm buffer paint vào `buffers_created`, sửa rustdoc ("instance và paint"). |
| G-7 | QĐ-8: trần `MAX_FRAME_PAINT_STOPS` "của khung" | Bộ vẽ encode và submit từng lớp riêng (lớp chính, mỗi viewport: `draw_layer` trong `add_list`), nên một buffer cho cả khung không dựng được trước khi encode lớp con. | Buffer paint **mỗi lớp** (lớp có gradient), trần đếm **cộng dồn cả khung** (mọi lớp). Dedupe trong một lớp. |
| G-8 | QĐ-8 "hoặc ngân sách": ngân sách nào, và thứ tự với thang ADR 0015 QĐ-4 (thả `R` trước hay lùi paint trước) | ADR không nói. | Byte paint tính vào ngân sách instance (kế hoạch: "tính vào ngân sách instance"), xin chỗ qua **cùng** phép nhận chỗ với quad (`admit(Item::Rect, ..)`; có thể thả `R` như mọi instance). Không vừa quad + paint nhưng vừa quad ⇒ lùi; không vừa quad ⇒ bỏ hình như hôm nay. |
| G-9 | QĐ-8 "phần tử lùi ghi `quality_used`, thử lại theo QĐ-15" | Cơ chế QĐ-15 chưa có trên `main`. | Lùi **vì ngân sách** (phụ thuộc trạng thái ngoài list) đi như hình bị bỏ: góp vào `drop_mark` ⇒ damage toàn khung, `R` Cũ, nên khi ngân sách đủ lại thì khung sau vẽ đủ. Lùi vì **trần stop** hay **device không hỗ trợ** là tất định theo list/device: không đánh dấu. |
| G-10 | PM: golden "1 stop" | API từ chối < 2 stop (`StopTable::new`, `Error::InvalidGradient`). | Kiểm lỗi dựng; ca tương đương "2 stop cùng màu" vẽ ra màu đặc đúng. |
| G-11 | `sample` (CPU, `f64`, pha 0 khi `|t| ≥ 2^53`) | Shader `f32` không tái tạo được ngữ nghĩa này ở toạ độ cực lớn. ADR không nói miền đúng của GPU. | Định nghĩa **miền chính xác** (mục 2.6): ≤ 3/255 khi `|t| ≤ 2^12` trên vùng so; ngoài miền: hữu hạn, không NaN, `Clamp` cho đúng màu đầu mút; `Repeat`/`Reflect` gần đúng. Ghi rustdoc. |
| G-12 | Viền + gradient ở dải khử răng cưa | WP-ALPHA QĐ 1 trộn viền/nền ở alpha **thẳng** rồi mới nhân. Gradient ra **premultiplied**; trộn thẳng phải chia alpha (không xác định khi `a = 0`). | Pipeline paint trộn ở **premultiplied** (`mix(B·a_B, G, inner)`, rồi × độ phủ ngoài). Khác đường màu đặc **chỉ** ở dải viền/nền khi alpha hai bên khác nhau; trong nền (`inner = 1`) trùng công thức màu đặc. PM chọn (a) premultiplied (đề xuất) hay (b) thẳng như WP-ALPHA. |
| G-13 | "thiếu storage buffer ở fragment" | Engine xin `Limits::default()` (8); adapter không đạt thì **tạo device** đã lỗi trước đó. Nhánh lùi "device không hỗ trợ" chỉ chạm được khi engine xin giới hạn thấp hơn (vd. web sau này). | Vẫn cài, kiểm `device.limits()` thật lúc tạo pipeline paint; test bằng móc chỉ-test xin device với `max_storage_buffers_in_fragment_stage = 0` (device thật, giới hạn thật). |
| G-14 | PM: "lỗi có tên" | QĐ-9: lúc vẽ không thêm loại lỗi khung; `Error::InvalidEffect` chỉ cho lớp. | Không biến thể `Error` mới. Lý do lùi là enum nội bộ có tên `PaintFallback { FrameStopCap, Budget, Unsupported }`, đếm theo lý do ở bộ đếm `pub(crate)` (test đọc); công khai chỉ `effects_skipped`. Công khai lý do cần quyết định mới (NÊU, không sửa ADR). |
| G-15 | CLAUDE.md: test GPU tích hợp mới thêm một dòng `GPU_TESTS`; PM: không đổi `.github` | Hai quy tắc xung đột nếu thêm tệp `tests/` mới. | Test GPU công khai đặt làm module con của `tests/offscreen.rs` (đã có trong `GPU_TESTS`): `tests/offscreen/paint.rs`. Đột biến cần móc `cfg(test)` nên ở test thư viện `src/gpu/paint_tests.rs`. Test GPU trong thư viện chạy ở cổng home1 và cả trên lavapipe của CI (job `gpu-linux`, bước `cargo test -p macon-engine --lib`; bản trước của dòng này ghi sai là "chỉ chạy `--test`", sửa ở grad-r1). |
| G-16 | Mục 5 kế hoạch: "không cấp phát CPU thêm mỗi khung (bộ đếm)" | `unsafe_code = "forbid"` áp cho mọi target (cả test, ví dụ) nên không viết được allocator đếm. | Bằng chứng tất định thay thế (mục 4.6) + đo ngoài bằng `valgrind --tool=dhat` trên home1 nếu có (chưa kiểm có cài). |
| G-17 | R-2 chỉ nói `paint` | WP-SHADOW thêm hai `Option<BoxShadow>` (tính: `BoxShadow` 32 B, `Option` 36 B mỗi trường): `RectPrimitive` khoảng 72 + 72 = 144 > 112 ⇒ `Primitive` sẽ phình ở WP-SHADOW dù paint đã bọc. | Báo trước để chủ dự án quyết luôn cách bọc bóng (vd. một `Option<Arc<RectEffects>>`) ở WP-SHADOW; ngoài phạm vi WP này. |
| G-18 | Dedupe "gradient dùng chung (Arc)" | ADR không định nghĩa khoá. | Khoá = (con trỏ `Arc` của bảng stop, loại, spread, hình học đã đổi sang pixel). Hai gradient cùng nội dung ở hai `Arc` khác nhau **không** gộp (ghi rustdoc). |

## 2. Thiết kế

### 2.1 API công khai (theo ADR 4.2, khác ở kiểu trường: G-1)

```rust
// display_list.rs
#[derive(Debug, Clone, PartialEq)]          // bỏ Copy (Q12)
#[non_exhaustive]
pub struct RectPrimitive {
    pub rect: Rect,
    /// Màu nền khi `paint` là `None`; khi có `paint` là màu lùi.
    pub fill: Color,
    pub corner_radius: f32,
    pub border: Option<Border>,
    /// Gradient của nền. `Arc`: `clone` của hình không cấp phát. `Some(Paint::Solid(c))` gán thẳng
    /// được xử lý lúc vẽ như `fill = c` (không lỗi, không đếm).
    pub paint: Option<Arc<Paint>>,
}
impl RectPrimitive {
    // new / rounded / bordered / effective_* giữ chữ ký (kể cả `const fn`; mục 3 "chưa kiểm").
    /// `Paint::Solid(c)` ⇒ `fill = c`, `paint = None`; gradient ⇒ `paint = Some(Arc::new(..))`, `fill` giữ nguyên.
    #[must_use] pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
}
```

- Không đổi `graphics::gradient` (kiểu `Paint`, `LinearGradient`, `RadialGradient`, `GradientStop`, `Spread` đã công
  khai). Tài liệu mô-đun `gradient.rs` sửa câu "chưa có đường vẽ GPU". Không thêm hằng công khai:
  `MAX_FRAME_PAINT_STOPS` là hằng nội bộ (4.1).
- **Box hay Arc (dựa ĐO-RAM).** Số đo "trước": `RectPrimitive` 60, `Primitive` 112, `Option<Paint>` 56,
  `Option<Box<Paint>>` 8. Số **tính** (chưa đo, padding theo căn 8): inline ⇒ `RectPrimitive` ≈ 120 ⇒ `Primitive`
  ≥ 120; `Box`/`Arc` ⇒ `RectPrimitive` ≈ 72 ⇒ `Primitive` có thể giữ 112. `Box` và `Arc` cùng 8 B; khác nhau ở
  `clone`: `Box` cấp phát một `Paint` mới, `Arc` chỉ tăng bộ đếm. Đề xuất `Arc`.
- **Quy tắc tự chọn đề xuất** (để khỏi thêm một lượt dừng): đo ba biến thể bằng snippet ĐO-RAM (tệp tạm, không commit);
  nếu `size_of::<Primitive>()` với `Option<Arc<Paint>>` = 112 thì làm `Arc`; nếu không thì DỪNG, báo số cho chủ dự án.

### 2.2 Buffer paint (mỗi lớp, chỉ đọc ở fragment)

WGSL: `@group(0) @binding(0) var<storage, read> paint_words: array<u32>;`. Mảng `u32` có stride 4 B (không có quy
tắc căn 16 B của struct trong storage), nên 20 B/stop đạt đúng. Số thực đọc bằng `bitcast<f32>` (bit chính xác, không
lo flush số dưới chuẩn khi tải).

| Phần | Từ (4 B) | Nội dung |
|---|---|---|
| Header tuyến tính | 4 | `Ax, Ay, t0, k`: `t = (dot(p, A) + t0) · k`, `p` là tâm pixel vật lý (grad-r1; trước là `Ax, Ay, t0, 0`) |
| Header xuyên tâm | 4 | `Cx, Cy, s, k`: `t = length(p · s − C) · k` (grad-r1; trước là `Cx, Cy, inv_r, 0`) |
| Stop `i` (sau header) | 5 | `offset, r, g, b, a`: màu Linear RGB **premultiplied** lấy nguyên từ `StopTable::premultiplied` (cùng số CPU dùng) |

- Một gradient `n` stop = 16 + 20n B. Mục 6 ADR: 1.000 gradient 8 stop = 176.000 B ≈ 0,168 MiB (tính). Trường hợp
  xấu nhất ở trần (65.536 stop, gradient 2 stop): 1.835.008 B (`odo-webgpu.md`), ≪ 128 MiB binding.
- **Header tính trên CPU bằng `f64`** rồi đổi `f32`, ở hệ pixel vật lý của lớp: tuyến tính `A = d / (scale · |d|²)`,
  `t0 = −dot(start · scale, A)`; `Repeat` lấy `t0 mod 1`, `Reflect` lấy `t0 mod 2` (giữ đúng pha của `sample`, quy tắc
  `|t| ≥ 2^53` ⇒ pha 0 như CPU), `Clamp` kẹp `t0` vào `±2^100`. Xuyên tâm: `C = center · scale` kẹp `±2^40`,
  `inv_r = 1/(radius · scale)` kẹp `≤ 2^100`. Mọi phép trong shader vì vậy hữu hạn với `p` trong đích (≤ 2^15 px).
  **Sửa ở grad-r1 (mục 10):** kẹp riêng từng số làm sai tỉ lệ (tâm `1e20`, bán kính `1e19` cho `t ≈ 1e-7` thay vì
  10); thay bằng chia mọi số hạng cho cùng một luỹ thừa của 2 (`k`, `s`), không kẹp riêng số nào.
  Đặt gốc ở `(0, 0)` của lớp và rút `t0` theo chu kỳ giữ sai số `f32` nhỏ (mục 2.6).
- **Instance** (64 B, giữ `BYTES_PER_QUAD`): `loc0 rect f32x4`, `loc1 paint u32x4 = [header_word, stop_count,
  kind | spread << 1, 0]`, `loc2 border f32x4`, `loc3 params f32x4` (bán kính, viền, cỡ đích như hôm nay). Thuộc tính
  nguyên (`Uint32x4`) đọc bit chính xác, `@interpolate(flat)`. Instance mang offset + count như kế hoạch; header không
  lặp count.
- **Dedupe** trong lớp: `HashMap` khoá G-18 → `header_word`. Tạo lười khi gặp gradient đầu tiên (`HashMap::new`, `Vec::new`
  không cấp phát), nên lớp không gradient không cấp phát gì thêm.
- **Trần** `MAX_FRAME_PAINT_STOPS = 65_536` (nội bộ, `gpu/paint.rs`): cộng số stop **mới tải** (gradient đã dedupe không
  cộng) của mọi lớp trong khung. Gradient làm tổng vượt trần ⇒ lùi (theo thứ tự vẽ, tất định). Trần byte hiệu lực mỗi
  lớp = `min(byte của trần, max_storage_buffer_binding_size, max_buffer_size)` của `device.limits()`.
- **Hỗ trợ của device** (đọc một lần khi tạo `Gpu`): `max_storage_buffers_in_fragment_stage ≥ 1` và
  `max_storage_buffer_binding_size ≥ 16 + 20 · MAX_GRADIENT_STOPS`. Không đạt ⇒ không tạo pipeline paint, mọi gradient
  lùi với lý do `Unsupported` (G-13).
- Mỗi lớp có gradient: một `create_buffer_init` (`STORAGE`) + một bind group mỗi khung, như buffer instance hôm nay
  (tạo mỗi khung). Lớp không gradient: không buffer, không bind group.

### 2.3 Shader và pipeline

- **Pipeline riêng** `paint_rect` (`BatchKind::PaintRect`), không nhánh trong `fs_main` của `rect.wgsl`. Mã nguồn module
  = `concat!(include_str!("rect.wgsl"), include_str!("paint_rect.wgsl"))`: dùng lại `rounded_box_distance` và
  `CORNERS`, entry mới `vs_paint`/`fs_paint`, struct instance riêng. `rect.wgsl` và pipeline màu đặc **không đổi một
  byte**, nên đường không paint giữ nguyên shader, layout (không bind group), instance.
- Đổi lại: hình màu đặc và hình gradient xen kẽ làm **gãy lượt vẽ** (giữ thứ tự lớp). Đo ở cảnh trộn (mục 5).
  Phương án đã cân nhắc, không chọn: một pipeline có nhánh (đổi shader và layout của mọi hình, phải bind buffer giả khi
  không có paint, rủi ro cho cổng "không chậm hơn main").
- Pipeline paint tạo **lười** ở khung đầu tiên có gradient (khung đó tốn thêm biên dịch shader một lần); ứng dụng không
  dùng gradient không trả gì. Lỗi validation lúc tạo rơi vào error scope của khung (như mọi tài nguyên).
- **Đánh giá trong `fs_paint`** (`p = @builtin(position).xy`, tâm pixel, trùng `(x + 0,5)` của golden CPU):
  1. `t` theo header (2.2). 2. Spread: `Clamp` ⇒ `clamp(t, 0, 1)`; `Repeat` ⇒ `t − floor(t)`; `Reflect` ⇒
  `m = t − 2·floor(t/2)`, `m > 1 ⇒ 2 − m` (cùng `rem_euclid` của CPU). 3. Chọn stop đúng như `StopTable::color_at`:
  `t < off₀` ⇒ màu 0; `next` = số stop có `off ≤ t` (quét tuyến tính ≤ 32, dừng ở stop đầu `off > t`; offset không giảm
  nên đây đúng là `partition_point`); `next > last` ⇒ màu cuối; còn lại nội suy `a = next − 1`, `b = next`,
  `f = (t − off_a)/(off_b − off_a)` (`off_b > off_a` như CPU, nên không chia 0; hai stop trùng offset cho chuyển cứng,
  tại đúng offset lấy stop sau). 4. Nội suy trên màu **premultiplied tuyến tính** đã tải: cùng không gian, cùng số với
  CPU.
- **Ghép hình** (G-12, đề xuất (a)): có viền: `B = (border.rgb · border.a, border.a)`,
  `c = mix(B, G, inner_cover) · outer_cover`; không viền (`border_width = 0`): `c = G · outer_cover` (đường màu đặc
  dùng `border = fill` cho việc này; với gradient không có "màu viền bằng nền" nên rẽ nhánh theo `border_width`, đồng
  nhất trên cả instance). Trả `c` (premultiplied). Trong nền (`inner_cover = 1`) và không viền, công thức trùng đường
  màu đặc với `fill` thay bằng `G`. Blend: hằng `BLEND` premultiplied của WP-ALPHA, không đổi.
- **Clip, bo góc:** scissor của lượt vẽ như hôm nay; SDF bo góc và viền dùng chung hàm với `rect.wgsl`.
- **sRGB:** đích `Rgba8UnormSrgb`, phần cứng mã hoá; golden CPU mã hoá bằng `linear_to_srgb8`. Sai số mong đợi
  ≤ 1/255 ngoài dải chuyển cứng.
- **WebGPU (ADR 0018 QĐ-7):** chỉ dùng storage buffer chỉ đọc ở fragment (Core cho 8), `bitcast`, `floor`, `length`,
  vòng lặp có cận; thuộc tính nguyên `flat`. Kiểm bằng naga của wgpu lúc tạo pipeline (native) và job `wasm` (chỉ biên
  dịch Rust). **Chưa chạy trên trình duyệt** (chờ E-W1).

### 2.4 Tích hợp `draw.rs`

`Primitive::Rect(rect)` khi có gradient (sau chuẩn hoá `Solid`):
1. Pipeline paint không có (`Unsupported`) ⇒ lùi.
2. Mã hoá (hoặc tìm dedupe) gradient ⇒ `new_bytes` (0 nếu dedupe), `new_stops`.
3. `frame_stops + new_stops > MAX_FRAME_PAINT_STOPS` hoặc vượt trần byte lớp ⇒ lùi `FrameStopCap`.
4. Xin chỗ `Demand::instance(quad + new_bytes)` qua cùng đường với hình hôm nay (`admit` khi `R` sống, `headroom` khi
   không). Không vừa ⇒ thử `Demand::instance(quad)`: vừa ⇒ lùi `Budget`; không vừa ⇒ bỏ hình như hôm nay
   (`rects_dropped`, `over_budget`), **không** đếm `effects_skipped`.
5. Lùi ⇒ instance màu đặc của `fill` (đúng `rect_instance` hôm nay), `effects_skipped += 1` (`Diagnostics` và
   `FrameStats` của lần thử), bộ đếm lý do nội bộ += 1; **không** cộng `over_budget`, offscreen không `Err` (M-7).
   `Budget` cộng thêm vào `drop_mark` (G-9).
6. Không lùi ⇒ ghi byte paint (nếu mới), ghi instance paint, `plan.push(BatchKind::PaintRect, 1, clip)`.

`LayerBuild::used()`/`BuiltLayer::used()` gồm byte paint (để mọi lần xin chỗ sau và bộ chọn đường E-D3 thấy). Damage:
biên quad như hình màu đặc; đổi gradient đổi `PartialEq` của hình nên damage đi đường so nội dung sẵn có, không thêm gì.
`encode_layer`: tạo buffer paint + bind group nếu lớp có byte paint; lượt `PaintRect` đặt pipeline paint, bind group 0.

### 2.5 Tương tác với WP-ALPHA

Đầu ra premultiplied tuyến tính, blend `PREMULTIPLIED_ALPHA_BLENDING`, giá trị xoá và đổi ở biên offscreen không đổi.
Gradient trong suốt một phần trên đích offscreen trong suốt được đọc về theo hợp đồng WP-ALPHA (chia alpha trên CPU);
test so ở kênh alpha và ở RGB với `a ≥ 0,25` (lượng tử 8 bit phóng đại khi chia alpha nhỏ).

### 2.6 Độ chính xác

- `t` sai số tuyệt đối khoảng `ulp(|dot(p, A)| + |t0|)` (vài `1e-5` ở `p` ≤ 4096 px, gradient ≥ 10 px): ≪ 1/255 trên
  đoạn nội suy. Pixel có điểm gián đoạn (chuyển cứng, chỗ nối của `Repeat`) nằm trong sai số đó có thể lệch hẳn màu: test
  ngẫu nhiên **loại** pixel mà khoảng cách (theo `t` tính `f64`) tới một điểm gián đoạn < `ε_t = 1e-4·(1 + |t|)`, đếm số
  pixel bị loại và khẳng định < 1 % (mục 4.3).
- Miền chính xác (G-11): `|t| ≤ 2^12` trên vùng so và `|p − C| ≤ 2^16` px. Ngoài miền: hữu hạn, `Clamp` đúng màu đầu
  mút khi `t` xa `[0, 1]` hơn sai số, `Repeat`/`Reflect` cho một màu của gradient (không hứa đúng pha).

## 3. Phá API và di chuyển (đã duyệt ở Q12)

**Thứ tự** (ADR 7 bước 2): ĐO-RAM "sau" (3 biến thể, tệp tạm) → chọn kiểu trường (2.1) → **một commit** thêm `paint`,
`with_paint`, bỏ `Copy`, sửa mọi người gọi trong repo; các commit sau trong cùng WP làm gradient vẽ được trước khi merge.

**Người dùng trong repo dựa vào `Copy`** (grep, chưa biên dịch; danh sách đủ chỉ có sau `cargo check --all-targets`
trên home1, sẽ ghi vào báo cáo):

| Chỗ | Cách dùng | Sửa |
|---|---|---|
| `src/damage/model.rs:342` | `Item::Rect(r) => list.push_rect(*r)` | `r.clone()` |
| `src/offscreen.rs:1164`, `:1176` | đẩy cùng `rect` vào hai list, 200.000 lần | `rect.clone()` |
| `tests/hardening_repro.rs:179`, `tests/hardening_repro2.rs:168-170`, `tests/qa_p5_budget.rs:169` | `push_rect(one)` trong vòng lặp | `one.clone()` |
| `src/display_list.rs:93-99` | rustdoc hứa "thêm trường (vd. `Paint`) không phá mã"; ví dụ `compile_fail` liệt kê trường | sửa lời hứa; `compile_fail` vẫn đúng (struct literal vẫn cấm) |
| `examples/*.rs` | chỉ dựng tại chỗ (`push_rect(RectPrimitive::new(..))`) | không cần sửa (theo grep) |

Chưa kiểm: `const fn rounded/bordered(mut self)` khi `Self` có trường `Arc` (không bị huỷ trong hàm nên dự kiến vẫn
biên dịch). Nếu không biên dịch, bỏ `const` là phá API nhỏ thêm: DỪNG, báo PM.

**macon-ui** (ngoài repo, ADR 1.4): `src/widgets/tabs.rs:1130` (`painter.rect(*r)`), `tests/engine_contract.rs:177-211`
(chú thích "`RectPrimitive` là `Copy`" phải đổi), `tests/canvas.rs:209`, `tests/scroll.rs:1351`, `tests/tabs.rs:348`.
Lưu ý G-2. Bump `rev` + `engine-compat` theo ADR 7.

**Hướng dẫn di chuyển** (vào `docs/RELEASE_NOTES.md`, mục "Breaking", không nhắc số ADR vì `check_user_docs.py`):
- `RectPrimitive` không còn `Copy`. Chỗ chép ngầm (`*r` từ `&RectPrimitive`, dùng lại một biến sau khi truyền theo giá
  trị) đổi thành `.clone()`. `clone` không cấp phát (paint nằm sau `Arc`).
- Trường mới `paint: Option<Arc<Paint>>`; tô gradient bằng `with_paint(gradient)`. `fill` khi đó là màu lùi (nên đặt
  màu đại diện, vd. màu stop đầu). Toạ độ gradient tính trong cùng hệ toạ độ với `rect`.
- `Diagnostics::effects_skipped`, `FrameStats::effects_skipped` (mới).
- `docs/SDK.md`: mục "Gradient" (ví dụ ADR 5.1 bỏ phần bóng), giới hạn (≤ 32 stop, trần mỗi khung, phương án lùi).

## 4. Kế hoạch kiểm

### 4.1 CPU (mọi máy, không GPU)
- **API (X1, phần paint):** `with_paint(Solid(c))` ⇒ `fill == c`, `paint == None`; `with_paint(Linear)` giữ `fill`;
  `clone` cùng `Arc` (`Arc::ptr_eq`); `PartialEq` khác khi chỉ đổi stop.
- **Mã hoá buffer** (`gpu/paint.rs`, hàm thuần): byte chính xác cho một gradient tuyến tính và một xuyên tâm biết trước
  (header 16 B, stop 20 B, little-endian, `bitcast`); dedupe theo G-18 (cùng `Arc` + cùng hình học ⇒ một header; cùng
  `Arc`, khác `start` ⇒ hai); trần: gradient làm tổng **đúng bằng** 65.536 ⇒ vẽ, thêm một stop ⇒ lùi; thứ tự lùi tất định.
- **Mô hình đọc buffer** (Rust `f32`, cùng thuật toán với `fs_paint`, đọc đúng mảng `u32` do bộ mã hoá sinh) so với
  `LinearGradient::sample`/`RadialGradient::sample` trên ≥ 2.000 ca ngẫu nhiên (PRNG tự viết, seed cố định, in seed và
  chỉ số ca khi lỗi): khoá bố cục buffer và header độc lập với GPU, chạy ở mọi job CI.

### 4.2 Golden GPU (lavapipe, `tests/offscreen/paint.rs`)
- **8 ô của golden CPU sẵn có** (`tests/golden/cpu/gradient_{1x,1_25x,1_5x,2x}.png`): mỗi ô là một `RectPrimitive` 40×24 dp
  đặt ở vị trí ô, gradient dịch theo gốc ô (toạ độ tuyệt đối, Q19), nền `rgb(0,1; 0,1; 0,1)`. Ở cả 4 scale, biên ô rơi
  đúng biên pixel (40 × 1,25 = 50, 24 × 1,25 = 30 …), nên ảnh GPU so thẳng với PNG đã lưu ≤ 3/255, **0 pixel ngoài
  dung sai** (có chuyển cứng, alpha, Repeat, Reflect, xuyên tâm). Lệch ở pixel gián đoạn thì báo, không nới dung sai.
- **Ca thêm** (tham chiếu tính tại chỗ bằng `sample` + ghép như `golden_cpu.rs`, 4 scale): 32 stop; stop trùng vị trí
  ở giữa và ở hai đầu; mọi stop cùng offset (hàm bậc); stop không phủ `[0, 1]`; gradient rất ngắn (`|d|` = 1e-3 dp) và
  bán kính rất nhỏ; 2 stop cùng màu (thay "1 stop", G-10) ⇒ khớp ảnh màu đặc cùng màu ≤ 1/255 (hai pipeline
  khác nhau nên không đòi bằng tuyệt đối); alpha trên đích trong suốt (2.5); hình bo góc + viền (tham chiếu CPU: SDF
  cùng công thức `rect.wgsl`, trộn theo G-12); toạ độ cực lớn (ngoài miền, 2.6: chỉ kiểm hữu hạn, `Clamp` đúng đầu mút).
- **Phương án lùi (X4):** (a) trần stop: list có gradient vượt trần ⇒ ảnh bằng ảnh cùng list mà các hình đó có
  `paint = None` (`max_channel_diff == Some(0)`), `effects_skipped` đúng số, `Ok`; (b) ngân sách: đặt `ResourceBudget`
  vừa quad không vừa paint ⇒ như (a), `over_budget` không tăng, offscreen `Ok`; nới ngân sách ⇒ khung sau có gradient,
  với `R` bật thì ảnh bằng vẽ mới từ đầu (G-9); (c) device không hỗ trợ (móc chỉ-test xin giới hạn 0, test thư viện)
  ⇒ như (a), pipeline paint không được tạo.
- **Bộ đếm bộ nhớ:** 1.000 hình × 8 stop, 1.000 `Arc` khác nhau ⇒ byte paint = 176.000 đúng; cùng một gradient ⇒ 176;
  một lớp viewport có gradient ⇒ hai buffer paint, `buffers_created` đúng giá trị.
- **Damage và `R`:** chỉ đổi stop của một hình trong segment ⇒ damage = biên hình đó; ảnh đường P/F bằng vẽ toàn khung.

### 4.3 Mô hình tham chiếu ngẫu nhiên GPU (≥ 2.000 ca)
4 scale × ≥ 500 ca; mỗi ca một hình khớp lưới pixel trên một canvas lớn (nhiều ca mỗi lần `render`). Ngẫu nhiên: loại,
spread, 2..32 stop (có trùng, có alpha, có offset dồn ở đầu/cuối), hình học (gồm ngắn, dài, chéo, tâm ngoài hình). So
mọi pixel phủ đủ với `sample` ≤ 3/255, loại pixel gần điểm gián đoạn theo 2.6 (đếm, < 1 %). Lỗi ⇒ in seed, chỉ số ca,
tham số, pixel đầu tiên lệch.

### 4.4 Đột biến (≥ 12, test thư viện `src/gpu/paint_tests.rs`, mỗi đột biến phải làm ít nhất một oracle đỏ)
Móc `cfg(test)` theo luồng như `retained::policy::Mutation`: đột biến shader thay đoạn WGSL lúc tạo pipeline paint (tạo
lười nên đặt trước khung đầu), đột biến mã hoá trong `gpu/paint.rs`. Test lặp mọi đột biến và ghi oracle bắt được.

| # | Đột biến | Oracle dự kiến bắt |
|---|---|---|
| D1 | `Repeat` làm như `Clamp` | golden ô 3, 6; ngẫu nhiên |
| D2 | `Reflect` làm như `Repeat` | golden ô 4, 7 |
| D3 | chuyển cứng lấy stop trước (`<` thay `≤`) | golden ô 2 (biên vùng), ca stop trùng |
| D4 | đảo thứ tự stop khi mã hoá | golden, mô hình CPU |
| D5 | nội suy không premultiplied (tải màu thẳng, nhân alpha sau) | golden ô 1, 7 |
| D6 | nội suy trong sRGB (không đổi tuyến tính) | golden ô 0, 3 |
| D7 | `Clamp` bỏ kẹp `t` | golden ô 0 (ngoài đoạn) |
| D8 | `header_word` lệch 1 từ (4 B) | mọi golden |
| D9 | stride stop 4 từ thay 5 | ca ≥ 3 stop |
| D10 | `count − 1` | ô 2 (6 stop), ca 32 stop |
| D11 | hình học không nhân `scale` | golden ở 1,25×, 1,5×, 2× |
| D12 | tâm pixel lệch 0,5 | golden (cạnh chuyển cứng), ngẫu nhiên |
| D13 | xuyên tâm dùng khoảng cách bình phương | ô 5–7 |
| D14 | khoá dedupe bỏ hình học | ca dedupe (cùng `Arc`, khác `start`) |
| D15 | lùi vẽ trong suốt thay `fill` | X4 (a) |
| D16 | trần lệch một (cho 65.537) | ca biên trần |
| D17 | viền bị gradient đè ở dải viền | ca bo góc + viền |

### 4.5 Cổng
Lệnh cổng của PM trên home1 qua `remote-check.sh` (tên lượt duy nhất, `touch` worktree trước mỗi lượt), sinh lại
`docs/CODEMAP.*`.

### 4.6 Không cấp phát thêm khi không dùng paint (G-16)
Tất định: lớp không gradient ⇒ `paint_bytes = 0`, không buffer/bind group paint (`buffers_created` của cảnh mẫu bằng
giá trị trước WP), pipeline paint chưa tạo, `Vec`/`HashMap` paint dung lượng 0. Đo ngoài (nếu home1 có valgrind): `dhat`
trên `frame_report overhead` hai độ dài khung, bản nhánh và `main`, so số khối cấp phát mỗi khung.

## 5. Ngân sách và số đo

| Mục | Ngân sách (ADR 6, kế hoạch) | Cách đo trong WP | Ghi chú |
|---|---|---|---|
| 1 gradient toàn màn hình | ≤ 0,05 ms (1080p) / ≤ 0,08 ms (1440p) | chế độ `gradient` mới của `examples/frame_report.rs`, mức `gpu` (timestamp), p95 200 khung sau 5 khung | **lavapipe chỉ để đúng/sai và bộ đếm; "lavapipe không phải số ms của GPU thật"**. RTX: nợ #116 |
| 1.000 hình gradient 8 stop | ≤ 0,25 / ≤ 0,4 ms | như trên | như trên |
| Bộ nhớ buffer paint | ≤ 20 B/stop + 16 B/gradient; 1.000 × 8 ≈ 0,17 MiB | bộ đếm `paint_bytes` (4.2) | tất định, cổng CI |
| Đường không paint | ≤ +2 % p50 so với `main`, ảnh y hệt | ABBA ≥ 24 vòng, `changes/E-D3a-fix2-perf/bench.sh` (A = nhánh, B = `main` qua `git archive`), `taskset`, `LP_NUM_THREADS=4`, chỉ chạy khi loadavg < 0,30; ảnh: PNG của `examples/screenshot` hai bản `cmp` bằng nhau; golden hiện có không đổi | như các lượt đo sạch trước |
| Cảnh trộn | không ngân sách | số lượt vẽ và ms của lưới xen kẽ màu đặc/gradient | đo cái giá của pipeline riêng (2.3) |
| ĐO-RAM | chỉ báo số | snippet nguyên văn của `odo-ram-before.md` + `Option<Arc<Paint>>`, ba biến thể, cảnh "nửa hình có gradient 8 stop dùng chung" (heap theo `Arc` duy nhất) | cột "Sau" trong `odo-ram-before.md` |

## 6. Chia WP (đề xuất) và điểm dừng

Cách chia PM gợi ý vướng G-3. Đề xuất:

- **GRAD-a (vẽ được, đủ để merge):** ĐO-RAM ba biến thể → chọn kiểu trường (quy tắc 2.1) → commit phá API → bộ mã
  hoá + mô hình CPU (4.1) → pipeline/shader → tích hợp `draw.rs` + phương án lùi + `effects_skipped` → golden 8 ô × 4
  scale + ca thêm + X4 + bộ đếm bộ nhớ (4.2) → `SDK.md`, `RELEASE_NOTES.md`, CODEMAP. Ước lượng 1,5 ngày.
- **GRAD-b (gia cố, không đổi API):** ngẫu nhiên GPU ≥ 2.000 ca (4.3), đột biến ≥ 12 (4.4), damage/`R` (4.2 cuối), ABBA
  đường không paint, `dhat`, số ms lavapipe, cảnh trộn. Ước lượng 1 ngày.

Nếu PM muốn một WP: cùng thứ tự, một nhánh. Điểm dừng bắt buộc: sau ĐO-RAM nếu quy tắc 2.1 không thoả.

## 7. Commit dự kiến (GRAD-a; nhỏ, tiếng Anh, mệnh lệnh)

1. `Correct the WebGPU compatibility storage note` (đã có, `60e0572`)
2. `Add the WP-GRAD plan` (tài liệu này)
3. `Record the RAM sizes after adding paint` (`odo-ram-before.md`, cột "Sau")
4. `Add paint to RectPrimitive and drop Copy` (+ sửa người gọi; tạm thời mọi gradient lùi về `fill`)
5. `Count paint fallbacks in effects_skipped`
6. `Encode gradients into a per-layer paint buffer`
7. `Draw gradient rects with a paint pipeline`
8. `Test gradient rects against the CPU golden`
9. `Test the gradient fallbacks`
10. `Document gradients and the RectPrimitive break`
11. `Regenerate the code map`

## 8. Chưa kiểm (đến thời điểm viết kế hoạch)
- Mọi số `size_of` "sau" (chỉ tính). `const fn` với trường `Arc`. Danh sách đủ người gọi dựa vào `Copy`.
- Giới hạn và hành vi trên trình duyệt (Core/Compat), WARP, RTX; WGSL trên trình duyệt.
- Có `valgrind`/`dhat` trên home1 hay không.
- Đặc tả W3C 16/11/2026: số Core 8/8, Compatibility 0/4 lấy từ chủ dự án, người viết chưa đọc trực tiếp.

## 9. Kết quả GRAD-a (2026-12-15)

**Commit** (trên `21a65e7`): `e178b7f` Record the RAM sizes after adding paint · `70d99f5` Add paint to RectPrimitive and
drop Copy · `eb2e741` Count paint fallbacks in effects_skipped · `2d3a310` Encode gradients into a per-layer paint buffer ·
`e52a831` Draw gradient rects with a paint pipeline · `d4e2555` Test gradient rects against the CPU golden · `a34a8b6`
Test the gradient fallbacks inside the crate · commit tài liệu này · commit CODEMAP.

**ĐO-RAM "sau"** (đo trên home1, rustc 1.100.1, bảng đủ ở `docs/research/odo-ram-before.md`): `Option<Arc<Paint>>` ⇒
`RectPrimitive` 72, `Primitive` 112, `Option<Primitive>` 112; inline `Option<Paint>` ⇒ 120/120; `Option<Box<Paint>>` ⇒
72/112. Quy tắc 2.1 thoả (`Primitive` = 112) ⇒ chọn `Arc`, không dừng. `const fn new/rounded/bordered` vẫn biên dịch với
trường `Arc` (mục 3 "chưa kiểm": đã kiểm). Người gọi dựa vào `Copy` trong repo: đúng bảng mục 3, `cargo clippy
--all-targets` không thấy chỗ nào khác (ví dụ không phải sửa).

**Số đo tất định** (test, lavapipe trên home1):
- Byte paint: 1.000 hình × 8 stop, 1.000 bảng khác nhau ⇒ `instance_bytes` thêm đúng 176.000 B (= 16 + 20·8 mỗi gradient);
  cùng một gradient ⇒ thêm 176 B. Ngân sách mục 5 (≤ 20 B/stop + 16 B/gradient) đạt đúng bằng.
- Buffer: lớp toàn màu đặc 1 buffer; lớp toàn gradient 2 (instance gradient + paint); lớp chính và viewport đều có
  gradient ⇒ mỗi lớp thêm đúng 2 so với cùng cảnh màu đặc.
- Trần stop: tổng đúng 65.536 ⇒ vẽ, 0 lùi; thêm 3 hình ⇒ `effects_skipped` 3, ảnh bằng ảnh cùng list với `paint = None`
  (`max_channel_diff == Some(0)`).
- Golden 8 ô × 4 scale so với `tests/golden/cpu/gradient_*.png`: mọi pixel được so lệch tối đa 1/255 (dung sai 3/255).
- Mô hình CPU đọc buffer (4.1): 2.000 ca × 8 điểm, seed `0x5eed_0019_67ad_0001`, 15.972 điểm so, 28 loại (0,18 %) vì
  gần điểm gián đoạn; ≤ 3/255.

**Chỗ làm khác kế hoạch (ruling của người làm, PM xem):**
1. **Pixel nằm đúng chỗ nối `Repeat` trong golden.** Ở 1,25×, 4 pixel của ô 3 (`(157,27)`, `(161,20)`, `(165,13)`,
   `(169,6)`, đều trên đường `7i + 4j = 157`) có `t` (tính `f64`) nằm ĐÚNG trên chỗ nối: golden CPU và GPU làm tròn về hai
   phía, lệch cả một màu. Không nới dung sai: test loại đúng các pixel có `t` nằm trên điểm gián đoạn (sai khác
   `<= 1e-9` theo `f64`) và GHIM số pixel bị loại theo scale là `[0, 4, 0, 0]`; mọi pixel khác ở cả 4 scale trong dung sai
   3/255 (0 pixel ngoài). Kế hoạch 4.2 ghi "lệch ở pixel gián đoạn thì báo": đây là báo cáo đó.
2. **Trộn viền theo `border.is_some()`, không theo `border_width > 0`** (2.3). Đường màu đặc dùng màu viền cho dải khử
   răng cưa khi `border` là `Some`, kể cả độ dày bị kẹp về 0; rẽ nhánh theo `is_some` giữ đúng ngữ nghĩa đó, nên trong nền,
   trên viền và cạnh ngoài công thức trùng màu đặc; khác chỉ ở dải viền/nền khi alpha hai bên khác nhau (G-12, ghi ở
   rustdoc `RectPrimitive` và `docs/SDK.md`).
3. **Không có bộ đếm `pub(crate)` `paint_bytes`/`paint_gradients`/`paint_stops`** (G-5): byte paint đã cộng vào
   `FrameStats::instance_bytes` (công khai, tất định), test so hiệu với cảnh màu đặc nên không cần bộ đếm riêng. Bộ đếm
   lý do lùi `PaintFallback` là `pub(crate)` như G-14, đọc qua `Gpu::paint_fallbacks` (chỉ `cfg(test)`).
4. **Test thư viện ở `src/offscreen/paint_tests.rs`**, không phải `src/gpu/paint_tests.rs` (G-15): hai test (device
   không hỗ trợ, lý do lùi + `drop_mark`) cần móc chỉ-test lúc xin device (`OffscreenRenderer::request_no_storage_buffers`,
   `cfg(test)`) và đọc bộ đếm của `Gpu` bên trong `OffscreenRenderer`, chỉ thấy được từ module con của `offscreen`.
5. **Chia commit.** Commit 4 (`70d99f5`) chỉ thêm trường; bộ vẽ chưa đọc `paint` nên mọi gradient tô `fill` (đúng ý
   "tạm thời lùi về `fill`", nhưng chưa đếm). Commit 5 (`eb2e741`) chỉ thêm đường ống bộ đếm (`Diagnostics`, `FrameStats`,
   mốc lần thử); việc đếm thật vào cùng commit 7 (`e52a831`) với pipeline. Commit 6 dùng `#[allow(dead_code)]` tạm, gỡ ở
   commit 7. Commit 8/9 đổi tên: "Test gradient rects against the CPU golden" gồm cả test lùi/bộ đếm công khai (X4 a, b;
   bộ đếm bộ nhớ); "Test the gradient fallbacks inside the crate" là phần test thư viện.
7. **Lùi vì trần stop CŨNG góp vào `drop_mark`** (khác G-9 đã duyệt; tìm ra ở review cuối nhánh). Tiền đề của G-9 ("trần
   stop tất định theo list") chỉ đúng cho CẢ list; damage lại tính theo nhánh (segment không đổi dùng lại nguyên bản
   ghi theo `Arc`). Lùi hay không phụ thuộc số stop các hình TRƯỚC đã tải trong cả khung, nên gradient trong một segment
   không đổi đổi giữa `fill` và gradient khi segment khác đổi mà damage không phủ (test
   `stop_cap_fallback_in_an_unchanged_segment_is_damaged`: đỏ trước khi sửa, `full` là `None` dù ảnh của nhánh đổi).
   Sửa: khung có lùi vì trần là "thiếu" như lùi vì ngân sách (toàn khung, khung sau `PreviousDropped`, `R` Cũ). Cái
   giá: cảnh chạm trần không có damage một phần (cảnh cực đoan, ≥ 65.536 stop mỗi khung). Lùi vì device vẫn không đánh
   dấu (chỉ phụ thuộc từng hình và device). PM xem lại G-9.
8. **Bộ đếm `effects_skipped` của `FrameStats`** tính hiệu với mốc đặt ở đầu lần thử (như `buffers_created`), nên có ở mức
   `Counters` trở lên, bằng 0 ở `Off`.

**G-2, báo làn macon-ui:** macon-ui ghim rev engine cũ; khi nâng rev phải sửa các chỗ chép `RectPrimitive` (danh sách mục
3: `src/widgets/tabs.rs:1130`, `tests/engine_contract.rs:177-211` gồm chú thích "`RectPrimitive` là `Copy`",
`tests/canvas.rs:209`, `tests/scroll.rs:1351`, `tests/tabs.rs:348`; theo grep lúc lập kế hoạch, chưa biên dịch). Đã ghi ở
`docs/RELEASE_NOTES.md`. PM mở issue macon-ui.

**G-17, báo trước WP-SHADOW:** `RectPrimitive` hiện 72 B, `Primitive` 112 B (đo). Thêm hai `Option<BoxShadow>` trực tiếp
(tính: khoảng 36 B mỗi trường) đưa `RectPrimitive` lên khoảng 144 B > 112 ⇒ `Primitive` phình. Cần quyết cách bọc bóng
(vd. một `Option<Arc<RectEffects>>`) ở WP-SHADOW.

**Chưa làm / chưa kiểm (GRAD-b và ngoài phạm vi; damage/`R` khi chỉ đổi stop: đã kiểm ở mục 11):** ngẫu nhiên
GPU ≥ 2.000 ca (4.3); đột biến ≥ 12 (4.4); ABBA đường không paint, `dhat`, số ms lavapipe, cảnh trộn (mục 5); RTX/WARP (nợ #116); trình duyệt/WebGPU; cửa sổ thật. `effects_degraded` không thêm (G-4). Đường không paint:
bằng chứng hiện có là tất định (shader `rect.wgsl` và pipeline màu đặc không đổi một byte, `buffers_created` của cảnh màu
đặc = 1, golden sẵn có qua cổng), chưa có số đo thời gian.

## 10. Sửa sau review Codex grad-r1 (2026-12-15)

**CHẶN: kẹp độc lập hai số liên quan (xác nhận bằng mã, sửa theo gốc).** Header xuyên tâm cũ kẹp tâm (pixel) về `±2^40`
nhưng `inv_r` vẫn tính từ bán kính gốc: tâm `(1e20, 0)`, bán kính `1e19`, `Clamp` cho `t ≈ 1,1e-7` (stop đầu) thay vì
`t ≈ 10` (stop cuối). Rà đường tuyến tính: cùng loại lỗi có thật, `Ax`, `Ay`, `t0` kẹp riêng về `±2^100`; chạm được khi
`|A| > 2^100` px⁻¹, tức scale nhỏ hơn khoảng `2^−25` (`|d| >= 2^−75` dp do `LinearGradient::new` đòi `|d|²` hữu hạn,
dương trong `f32`); khi đó hướng `A` bị xoay, đường `t = 0` lệch (ca `start = 0`, `d = (2e-3, −1e-3)`, scale `1e-30`).
Kẹp `t0` riêng thì vô hại ở scale thường (`|dot(p, A)| < 2^100` nên dấu giữ). `Repeat`/`Reflect`: `t0` rút theo chu kỳ
trong `f64` là chính xác, không có lỗi cùng loại; ngoài pha `2^53` vẫn là "không hứa pha".

Sửa: không kẹp riêng số nào. Header tuyến tính `A·2^−e, t0·2^−e, k = 2^min(e,64)` với `t = (dot(p, A) + t0)·k`; xuyên
tâm `C·s, s, k` với `s = 2^−m`, `k = min(2^m / r, 2^64)`, `t = length(p·s − C)·k`. Chia cho luỹ thừa của 2 là chính
xác, nên với hình học thường (`e = m = 0`) `t` trùng từng bit công thức cũ: golden 8 ô × 4 scale vẫn lệch tối đa 1/255,
vẫn ghim `[0, 4, 0, 0]` pixel nối `Repeat` (không nới). Khi `k` chạm trần, `t` cả lớp co theo một tỉ lệ dương (giữ dấu
và đường/điểm `t = 0`), nên `Clamp` vẫn đúng đầu mút trừ pixel cách đường/điểm đó dưới `2^−64` px (suy luận trong
`gpu/paint.rs`, không phải đo). Byte mỗi gradient không đổi (16 + 20n; 1.000 × 8 = 176.000 B), `Primitive` vẫn 112 B.

**Test mới** (mô hình CPU đọc buffer như shader; GPU lavapipe):
- `large_center_and_radius_match_cpu_sample`: 10 cặp tâm/bán kính (`1e20/1e19`, `1e20/2e19`, `1e12/1e11`, `1e6/1e5`,
  thêm 4 cặp `t` không nguyên và 2 cặp trong bán kính `t ≈ 0,33`, `0,4`) + 3 tuyến tính có điểm đầu xa, × 3 spread × 4
  scale × 64 điểm trên `[0, 4096)²` px: 9.184 điểm so, 800 loại (chỗ nối `Repeat`: cả `Repeat` của 3 ca `t` nguyên, và
  cột đầu của `1e6/1e5`), lệch tối đa 1/255.
- `buffer_model_matches_cpu_sample_far_from_the_origin` (seed `0x5eed_0019_67ad_0002`, 2.000 ca × 8 điểm): `|O|` log-đều
  `[1e3, 1e20]` dp (tuyến tính `[1e3, 1e19]`), `|O| / L` trong `[0,2; 9]`: 15.837 điểm so, 17 loại (0,11 %, gần điểm
  gián đoạn), 146 ngoài `|t| <= 9` (không so), lệch tối đa 1/255. Mô hình gần cũ giữ nguyên: 15.972 so, 28 loại.
- `huge_geometry_keeps_the_clamp_end` (4 ca ngoài miền: scale `1e-30`, scale `1e30` với tâm `1e20`, bán kính `1e-30`):
  đúng đầu mút ở 272 điểm. `huge_radial_center_is_scaled_with_the_radius`: byte header. `headers_stay_finite…` thêm scale
  `1e-30`, `1e30`.
- GPU `large_center_and_radius_match_the_cpu_reference` (`tests/offscreen/paint.rs`, 8 ô toạ độ tuyệt đối, 4 scale, bộ
  vẽ phần mềm và mặc định, cả hai là llvmpipe trên home1): mọi pixel ≤ 3/255, đo được 1/255, 0 pixel loại.

**Đột biến** (bộ ở `pm/tmp/grad-r1-mut/run.py`, ngoài repo, lượt home1 `grad-r1-fix-a`): kẹp tâm riêng như bản cũ ⇒ đỏ
4 test CPU (`huge_radial…`, `large_center…`, `far_from_the_origin`, `huge_geometry…`) và test GPU (2.880 pixel lệch tới
182/255 ở 1×); kẹp `A`, `t0` riêng như bản cũ ⇒ đỏ `huge_geometry…` (lệch đầu mút). 3/3 bị bắt. Ở lượt đó
`huge_radial…` còn đỏ cả ở bản gốc vì chính test so `k` với `1e19` thay vì giá trị `f32` của bán kính (đã sửa, cổng sau
xanh); nên với đột biến tuyến tính chỉ tính `huge_geometry…`, và đột biến xuyên tâm làm `huge_radial…` đỏ ở dòng `s`, trước
dòng lỗi đó.

**NÊN SỬA: miền ghi trong tài liệu.** Rustdoc `RectPrimitive` và `docs/SDK.md` nay nêu đúng ba nhóm hình học đã kiểm,
điều kiện stop (offset khác nhau liền kề cách ≥ 0,05), điều kiện loại trừ (`1e-4 · (1 + |t|)` quanh điểm gián đoạn) và
nói rõ ngoài các nhóm đó chưa kiểm. Không mở rộng sang stop sát hơn 0,05: tài liệu không còn nêu miền đó.

**NHỎ: chú thích CI.** Job `gpu-linux` có bước `cargo test -p macon-engine --lib` (lavapipe, `MACON_REQUIRE_GPU=1`), nên
test GPU trong thư viện có chạy trên CI. Đã sửa `src/offscreen/paint_tests.rs` và dòng G-15; rà `docs/SDK.md`,
`docs/RELEASE_NOTES.md`, `changes/`: không còn chỗ lặp khẳng định cũ.

**Cổng** (home1, lượt `grad-r1-fix-gate-b`, lệnh cổng đầy đủ của PM, thêm `-- --nocapture` cho `cargo test` để in số
đo): `REMOTE_EXIT=0`; 37 nhóm test 0 failed, doctest 17 passed; `check_boundaries`, 282 test công cụ, CODEMAP,
`check_user_docs` OK; `cargo check` wasm32 với `-D warnings` qua.

**Chưa kiểm:** GPU thật (RTX/WARP), trình duyệt; GPU lavapipe chỉ phủ vùng 160 × 48 dp (miền `[0, 4096)²` px chỉ ở mô
hình CPU); stop cách nhau dưới 0,05; scale ngoài `{1; 1,25; 1,5; 2}` trong miền sai số (scale cực trị chỉ kiểm đầu mút).

## 11. Sửa sau review Codex grad-r2 (2026-12-15)

**NÊN SỬA: damage/`R` khi chỉ đổi stop (đã kiểm, không có lỗi; thêm test).** Kiểm mã trước: damage so phần rời bằng
`loose_eq` (`damage.rs`, so `Primitive` bằng `==`) và nội dung segment bằng `DisplayList ==`; cả hai dùng `PartialEq`
derive của `RectPrimitive`, gồm `paint`. `Arc<Paint>` so THEO GIÁ TRỊ (`Paint` không `Eq` nên `Arc` không có lối tắt con
trỏ), `StopTable` so cả bảng stop. Vậy đổi màu/offset stop làm phần rời (hoặc nội dung segment) khác ⇒ có damage; cùng nội
dung ở hai `Arc` khác con trỏ là KHÔNG đổi (hành vi đã chọn, ghim bằng test).

Test mới `offscreen::paint_tests::stop_only_changes_are_damaged` (lavapipe; bộ vẽ có `R` và bộ vẽ cờ tắt; đích 128 × 64,
scale 1). Ba hình A (gradient 3 stop), B (màu đặc), C (gradient); khung kế nhau chỉ đổi stop của A (cùng số stop, cùng
hình học, cùng `fill`): đổi màu, đổi offset, đổi cả hai, về lại gốc. Hai cách đặt: lệnh rời ở gốc, và mỗi hình một segment
(mọi `Arc` dựng lại mỗi khung). Mỗi khung: ảnh của bộ vẽ có `R` (đi F) bằng từng byte ảnh vẽ thẳng; hai bộ vẽ báo cùng
damage. Mỗi khung đổi stop: damage không rỗng, không toàn khung; ảnh khác khung trước, chỉ trong quad của A, và mọi pixel
đổi nằm trong damage; với segment, damage đúng bằng biên của A (`quad_box(rect_raster_quad(..))`); ở gốc damage là biên
cả phần rời (phủ thừa B, C: đúng mô hình "phần rời so cả khối" của `damage.rs`). Khung cùng nội dung, mọi `Arc` khác con
trỏ (kiểm `!Arc::ptr_eq`): damage rỗng (`px` 0, 0 hình), ảnh không đổi.

Giới hạn: E-D3a chưa có đường P/C (`PathCaps::default()`), nên ảnh của `R` chưa phụ thuộc damage; ý "ảnh `R` bằng ảnh vẽ
lại" ở đây chỉ xác nhận đường F. Điều P sẽ dựa vào (damage phủ mọi pixel đổi) được kiểm trực tiếp.

Lần chạy đầu, test đỏ vì giả định SAI của chính test (không phải lỗi mã): (1) ở gốc tôi đòi damage không chạm B, C, trong
khi mô hình tính biên cả phần rời; (2) với segment tôi so với quad raster, quên `PAD_PX` mà `quad_box` nới. Sửa test theo
mô hình, không đổi mã.

**Đột biến** (bản sao worktree ngoài repo, đã xoá sau khi chạy): `loose_eq` bỏ `paint` của `RectPrimitive` trước khi so.
Lượt home1 `grad-r2-mut1-1215`: đỏ ở "gốc: đổi màu stop: damage rỗng dù gradient đổi". Lượt `grad-r2-mut3-1215` (cùng đột
biến, test chỉ chạy nhánh segment): đỏ ở "segment: đổi màu stop: damage rỗng dù gradient đổi". Cả hai đường bị bắt.

**NHỎ: tài liệu đo.** `docs/research/odo-ram-before.md`: câu "`Paint` chưa là trường của `RectPrimitive`" nay ghi rõ là
lúc đo "trước" và nêu trường hiện tại `pub paint: Option<Arc<Paint>>`; dòng kiểu thành phần gắn nhãn "trước thay đổi";
câu mở đầu "trước khi bỏ `Copy`" sửa thành "trước khi commit thay đổi" (số "sau" đo trên thay đổi chưa commit đã bỏ `Copy`,
như mục "Số "sau"" ghi). `docs/research/odo-webgpu.md`: "Engine hiện chưa dùng storage buffer nào" và "chưa có số đo cho
lượt vẽ chạy thật hay layout dữ liệu gradient" gắn mốc "lúc đo, trước WP-GRAD", kèm trạng thái hiện tại. Số đo không đổi.
