# WP-GRAD: tô gradient cho hình chữ nhật (kế hoạch, BƯỚC 0)

ADR 0019 (QĐ-1 "Gradient", QĐ-2, QĐ-8 hàng paint, QĐ-9, QĐ-10, QĐ-11, 4.1, 4.2, mục 6, 7, 8 X1/X4, 8.1 ĐO-RAM/ĐO-WEBGPU,
R-2), ADR 0018 QĐ-7, ADR 0015 QĐ-4/QĐ-6/QĐ-8; `ENGINE-FX-PLAN.md` mục 4.1 hàng WP-GRAD; `docs/research/odo-webgpu.md`,
`docs/research/odo-ram-before.md`. Mốc: `origin/main` `ee57869` (sau E-D3a). Nhánh `feat/wp-grad`.

**Trạng thái: GRAD-a đã merge (PR #129, mục 9–11). GRAD-b đã merge (PR #130, mục 12–15).** PM duyệt kế hoạch 2026-12-15: `Option<Arc<Paint>>`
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

**Chưa làm / chưa kiểm (GRAD-b và ngoài phạm vi; damage/`R` khi chỉ đổi stop: đã kiểm ở mục 11; phần GRAD-b đã làm ở
mục 12, còn lại ở mục 12 "Chưa kiểm"):** ngẫu nhiên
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

## 12. Kết quả GRAD-b (2026-12-15)

Nhánh `feat/wp-grad-b` từ `origin/main` `94f8de6` (đã có GRAD-a). Không đổi API công khai, không đổi mã vẽ ở các commit
của mục này (tới `8c15578`, `src/` chỉ thêm test; mục 14 sau đó sửa shader `paint_rect.wgsl` ở `05372be`), không đổi `Cargo.toml`/`Cargo.lock`/`.github`/ADR. **Commit:** `73ca9f2` Test gradient rects on 2,000 random
GPU cases · `4e19337` Test damage when stop counts and paints change · `9c1e2a1` Add a gradient mode to frame_report ·
`f468001` Refresh the code map for GRAD-b · `83c6df4` Test that solid frames create no paint resources · `8c15578`
Refresh the code map for the paint resource test · commit tài liệu này. Mọi lệnh cargo chạy trên home1 qua `remote-check.sh`
(llvmpipe 15.0.7 cho cả bộ vẽ "default" và "software").

### 12.1 Ngẫu nhiên GPU ≥ 2.000 ca (4.3)

Test `paint::random::random_gradient_rects_match_the_cpu_reference` (`tests/offscreen/paint_random.rs`, module con của
`tests/offscreen/paint.rs`, nên thuộc `offscreen` đã có trong `GPU_TESTS`; không thêm dòng CI). Seed cố định
`0x5eed_0019_67ad_0b01` (in khi đỏ cùng scale, chỉ số ca, các hình của ca; lúc viết mục này, ở `73ca9f2`, tối đa 8 pixel
lệch đầu tiên; `14c2b3c` (mục 14) in mọi pixel lệch; từ mục 15 in tổng, tóm tắt theo vùng và chi tiết có giới hạn). 500 ca mỗi
scale × 4 scale (1; 1,25; 1,5; 2) = 2.000 ca, một `render` mỗi scale: mỗi ca một ô 24 × 24 dp trên canvas 600 × 480 dp
(biên ô rơi đúng biên pixel ở cả 4 scale), 375 ô ở lớp chính, 125 ô trong một viewport (lớp thứ hai, buffer paint riêng).
So MỌI pixel của ô (gồm dải khử răng cưa, viền, nền) với tham chiếu CPU dựng lại phép ghép của `paint_rect.wgsl`
(`shape_color` của `paint.rs`: SDF bo góc, viền trộn premultiplied G-12, màu từ `sample`), dung sai 3/255.

- Miền (rustdoc `RectPrimitive`, mục "Gradient"): 2..32 stop (hai offset liền kề trùng hoặc cách ≥ 0,05, bảo đảm theo
  cấu tạo: `k ≤ 21` offset phân biệt là `k` điểm gốc trên `[0, 1 − (k − 1) · 0,05]`, dồn đầu/cuối/rải, cộng `j · 0,05`;
  mỗi stop sau lặp offset trước với xác suất 1/5; bất biến kiểm lại trên stop thực tế của mỗi gradient; một phần ba
  số stop có alpha), `Clamp`/`Repeat`/`Reflect`, tuyến tính và xuyên tâm; nhóm "gần" (70 %):
  gốc cách tâm ô tới `min(200, 6L)` dp, `L` 10..100 (tuyến tính) hay 5..300 (xuyên tâm); nhóm "xa" (30 %): như nhóm 2 của
  rustdoc (`|O|` log-đều `[1e3, 1e20]`, tuyến tính tới `1e19`, `|O| / L` trong `[0,2; 9]`, hướng bất kỳ). Pixel có `t`
  (`f64`) cách điểm gián đoạn dưới `1e-4 · (1 + |t|)` bị loại, pixel có `|t| > 9` không so (cả hai đếm).
- Hình: cạnh 6..20 dp, vị trí lẻ (không khớp lưới pixel), bo góc và/hoặc viền (alpha viền ngẫu nhiên). Một phần tư số
  ca có hình thứ hai chồng lên: gradient khác với mọi stop trong suốt (trộn premultiplied lên gradient), hoặc CÙNG gradient
  (`Arc::clone`, hay `Paint` chép sang `Arc` mới: cùng bảng stop, cùng hình học), tức dedupe trúng.
- Byte paint mỗi khung (`instance_bytes` trừ cùng cảnh không gradient) bằng đúng số tính từ dedupe (gradient dùng chung
  không cộng) ở cả 4 khung; `effects_skipped` 0.
- Mỗi ca phải có mẫu gradient (pixel chạm hình gradient VÀ được so), đếm theo từng ca: ca có 0 mẫu bị bỏ và sinh lại
  từ cùng luồng seed trước khi vẽ (tối đa 64 lần liền, quá thì lỗi kèm seed, scale, chỉ số ca); khi so, ca có 0 mẫu
  là lỗi. 2.000 là số ca CÓ mẫu (kiểm `>= 2.000`), cùng ngưỡng tổng cũ (≥ 400.000 pixel có gradient).
- **Kết quả** (sau sửa Codex gradb-r1, mục 13; lượt cổng `gradb-fix1-gate2-1215`, `--nocapture`): 2.000 ca hợp lệ (ít
  nhất 72 mẫu gradient mỗi ca; 2 ca sinh lại vì 0 mẫu), 2.523 hình (583 ca "xa", 335 ca dùng chung gradient, 188 ca
  gradient trong suốt chồng), 2.537.100 pixel so (1.005.454 có gradient), 900 loại vì sát điểm gián đoạn (0,035 %),
  0 ngoài `|t| <= 9`, **lệch tối đa 2/255**, 10,7 s trong lượt cổng (debug, llvmpipe; cả test 2.000 ca chạy mọi lần,
  không có cờ env giảm số ca: dưới ngân sách ~60 s của CI). Trước sửa (bộ sinh offset cũ, chưa đếm theo ca; lượt
  `gradb-t1-1215`): 2.537 hình, 2.536.939 pixel so (986.654 có gradient), 869 loại, 192 ngoài `|t| <= 9`, lệch tối đa
  2/255, 4,2 s.
- Khác kế hoạch: một bộ vẽ (phần mềm) thay vì hai (trên home1 và CI cả hai là llvmpipe/lavapipe); nhóm "gần" đặt gốc
  quanh ô (`|O|` tới khoảng 1.000 dp) thay vì `O` trong `[900, 1100]²` của nhóm 1 rustdoc, vì vùng so trên GPU chỉ là
  canvas 600 × 480 dp. Rustdoc và `docs/SDK.md` không đổi (vẫn nêu nhóm 1, 2 theo mô hình CPU, đúng với bằng chứng).

### 12.2 Damage/`R` (4.2 cuối)

Test thư viện `offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged` (lavapipe, đích 128 × 64,
scale 1; bộ vẽ có `R` qua `with_retained_target(true)` và bộ vẽ cờ tắt), hai cách đặt như
`stop_only_changes_are_damaged` (lệnh rời ở gốc; mỗi hình một segment). Tám khung kế nhau: đổi SỐ stop 3 → 5, 5 → 2,
bỏ gradient của A (tô `fill`), thêm lại, hình màu đặc B thành gradient và ngược lại, thêm cả một hình gradient D (segment
mới) và bớt nó. Mỗi khung: ảnh của bộ vẽ có `R` (đi F) bằng TỪNG BYTE ảnh của bộ vẽ cờ tắt (dựng lại từ đầu), hai bộ vẽ
báo cùng damage, damage không rỗng và không toàn khung, mọi pixel đổi nằm trong damage và trong quad của đúng hình đổi.
Qua ở lượt đầu (không lỗi mã). Đổi chỉ giá trị stop đã có từ grad-r2 (mục 11).
**P/C: chưa kiểm** (E-D3a chưa có đường P/C, `PathCaps::default()`; chờ E-D3b). Điều P sẽ dựa vào (damage phủ mọi
pixel đổi) được kiểm trực tiếp ở cả hai test.

### 12.3 Đột biến (4.4)

Bộ vá: [`WP-GRAD-mutations/run.py`](WP-GRAD-mutations/run.py) (trong repo từ mục 13). Bảng đầy đủ, gồm chuỗi thay thế
cũ → mới, lệnh `--exact` của từng oracle và kết quả thật của lượt nền và từng lượt đột biến:
[`WP-GRAD-mutations.md`](WP-GRAD-mutations.md). Cách làm: vá mã nguồn bằng thay chuỗi (mỗi chỗ vá đúng một lần khớp),
chạy riêng từng oracle DỰ KIẾN (`--exact`, `MACON_REQUIRE_GPU=1`), khôi phục; chạy trong bản sao
`~/macon-build/<lượt>` trên home1 (ngoài repo; `remote-check` xoá `target`; tới lượt `gradb-fix1-mut-1215` kit còn tự xoá
mã nguồn của bản sao ở cuối lượt, bỏ từ mục 15: kit không xoá gì, và phân loại từng lần chạy, xem mục 15).
Oracle dự kiến ghi trong kit TRƯỚC khi chạy; lượt nền xanh trước.

- Lượt đầu `gradb-mut-1215` (kit bản trước, ngoài repo lúc đó; 14 oracle nền): 20/20 đột biến bị bắt, `KIT_STATUS=0`.
- Lượt lại sau sửa Codex gradb-r1 `gradb-fix1-mut-1215` (cây `f13039d`, kit trong repo, thêm oracle tích hợp
  `paint::frame_stop_cap_is_exact_for_a_two_stop_gradient` cho D16a và D16b; 15 oracle nền xanh): **20/20 đột biến bị
  bắt, 46/46 lần chạy oracle dự kiến đều đỏ** (`KIT_STATUS=0`, `REMOTE_EXIT=0`); đỏ vì khẳng định (lệch ảnh hay giá
  trị), không lần nào đỏ vì lỗi biên dịch hay validation shader, mỗi lần đúng một test chạy.
- Lượt lại sau sửa Codex gradb-r2 `gradb-r2-mut1` (cây `46bee5d`, sau sửa shader mục 14; kit mới phân loại từng lần chạy,
  mục 15): 15 oracle nền `PASS`; **46/46 lần chạy oracle dự kiến `KILLED`** (đúng test đó đỏ, luồng test panic tại một dòng
  `assert*!` của macon-engine), 0 `SURVIVED`/`BUILD_ERROR`/`TIMEOUT`/`INFRA_ERROR`, 0 lỗi vá; `KIT_STATUS=0`,
  `REMOTE_EXIT=0`. Bảng ở `WP-GRAD-mutations.md` sinh từ log lượt này.

| # | Đột biến | Oracle dự kiến (đều đỏ) | Ghi chú |
|---|---|---|---|
| D1 | `Repeat` làm như `Clamp` (shader) | golden, ngẫu nhiên | |
| D2 | `Reflect` làm như `Repeat` | golden, ngẫu nhiên | |
| D3 | chuyển cứng lấy stop trước (`>=` thay `>`) | ca thêm, ngẫu nhiên | kế hoạch ghi "golden ô 2": sai, xem dưới |
| D4 | đảo thứ tự stop khi mã hoá | `linear_gradient_encodes…`, mô hình CPU ngẫu nhiên, golden | |
| D5 | tải màu thẳng, nhân alpha sau nội suy | `linear_gradient_encodes…`, golden, ngẫu nhiên | |
| D6 | nội suy trong sRGB (đổi màu stop sang sRGB, mix, đổi lại) | golden, ngẫu nhiên | |
| D7 | `Clamp` bỏ kẹp `t` | ca thêm | kế hoạch ghi "golden ô 0": sai, xem dưới |
| D8 | `header_word` lệch 1 từ | `paint_instance_keeps…`, golden, ngẫu nhiên | |
| D9 | stride stop 4 từ thay 5 (shader) | golden, ngẫu nhiên | |
| D10 | `count − 1` (shader) | golden, ngẫu nhiên | kế hoạch ghi "ô 2 (6 stop)": xem dưới |
| D11 | hình học tuyến tính không chia `scale` | `linear_gradient_encodes…`, mô hình CPU ngẫu nhiên, golden, ngẫu nhiên | |
| D12 | tâm pixel lệch 0,5 | golden, ngẫu nhiên | |
| D13 | xuyên tâm dùng khoảng cách bình phương | golden, ngẫu nhiên | |
| D14 | khoá dedupe bỏ hình học (header) | `dedupe_needs_the_same_arc…` | tương đương qua API công khai, xem dưới |
| D15 | lùi vẽ trong suốt thay `fill` | `device_without_storage…`, `gradients_over_the_frame_stop_cap…`, `gradient_over_budget…` | |
| D16a | trần lệch một, thấp (`>=`: 65.535) | `frame_cap_allows_exactly_the_cap`, `fallback_reasons…`, `gradients_over_the_frame_stop_cap…`, `frame_stop_cap_is_exact…` | |
| D16b | trần lệch một, cao (65.537) | `frame_cap_allows_exactly_the_cap`, `frame_stop_cap_is_exact…` | tích hợp từ mục 13, xem dưới |
| D17 | viền bị gradient đè ở dải viền (`mix(.., 1.0)`) | ca thêm (ô 7 bo góc + viền), ngẫu nhiên | |
| D18 | damage: `loose_eq` bỏ `paint` | `stop_only_changes_are_damaged`, `stop_count_and_gradient_presence…` | thêm ngoài kế hoạch |
| D19 | trần stop không đặt lại đầu khung | `fallback_reasons…`, `gradients_over_the_frame_stop_cap…` | thêm ngoài kế hoạch |

"golden" = `paint::gradient_rects_match_the_cpu_golden_at_every_scale`, "ca thêm" =
`paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale`, "ngẫu nhiên" = test 12.1, "mô hình CPU ngẫu nhiên" =
`gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases`.

**Oracle của kế hoạch 4.4 sai (sửa dự kiến TRƯỚC lượt chạy, theo phân tích mã):**
- D3: `>=` chỉ khác `>` khi `t` ĐÚNG bằng một offset. Golden loại đúng các pixel nằm trên điểm gián đoạn, nên không pixel
  golden nào phân biệt được. Ca thêm ô 1 có hai stop trùng ở offset 0 và `Clamp`: pixel trước điểm đầu có `t` kẹp ĐÚNG về 0,
  bản đột biến dừng ở stop đầu, nội suy `0/0` (NaN; ảnh ra màu nền thay vì lục).
- D7: bỏ kẹp chỉ đổi màu khi có NHIỀU stop trùng ở một đầu (với `t` ngoài `[0, 1]`, chọn stop cho màu stop đầu thay vì stop
  cuối của nhóm trùng); mọi trường hợp khác cho cùng màu vì phép chọn stop tự bão hoà hai phía. Golden ô 0 không có stop
  trùng; ca thêm ô 1 (trùng ở 0) bắt (đỏ thay lục).
- D10: ô 2 có stop cuối cùng màu với stop kề trước (lam 0,7 và lam 1,0) nên `count − 1` không đổi màu ô đó; các ô 2 stop
  (ô 0, 1, 3–6) bắt.
- D14 (tương đương ở mức ảnh): qua API công khai, hai hình chung bảng stop (`Arc` của bảng) chỉ có khi chép CÙNG một
  gradient (`clone`), nên cùng hình học; trong một lớp `scale` không đổi, nên header luôn trùng. Khoá có header hay không
  không đổi gì thấy được; chỉ test đơn vị (cùng `Arc`, khác `scale`) bắt. Giữ hình học trong khoá vẫn đúng (phòng sau này
  có API dựng gradient chung bảng stop).
- D16b: mọi gradient có ≥ 2 stop. Với fixture CŨ (`gradients_over_the_frame_stop_cap…`: tổng đã đúng bằng trần 65.536),
  gradient kế tiếp đưa tổng lên ≥ 65.538, vượt cả trần lệch một, nên fixture đó không phân biệt 65.536 với 65.537; lượt
  đầu chỉ test đơn vị `frame_cap_allows_exactly_the_cap` (thêm đúng 1 stop) bắt. Kết luận đó chỉ đúng với fixture ấy
  (Codex gradb-r1): qua API công khai, tổng 65.535 rồi thêm gradient 2 stop đạt đúng 65.537 và phân biệt được bằng
  `effects_skipped`. Test tích hợp mới `paint::frame_stop_cap_is_exact_for_a_two_stop_gradient` làm đúng như vậy
  (2.047 × 32 + 30 + 2 = 65.536 vẽ hết; 2.047 × 32 + 31 + 2 = 65.537 lùi đúng gradient 2 stop cuối, ảnh bằng ảnh
  `fill`) và bắt cả D16a lẫn D16b ở lượt `gradb-fix1-mut-1215`.

Khác kế hoạch 4.4 ở cách làm: đột biến bằng vá mã nguồn trong bản sao (như grad-r1/r2), KHÔNG thêm móc `cfg(test)` vào
crate (không đổi mã vẽ); oracle gồm cả test tích hợp `tests/offscreen/paint*.rs`, không chỉ test thư viện.

### 12.4 Số đo (mục 5; home1, llvmpipe 15.0.7; **lavapipe/llvmpipe không phải số ms của GPU thật**)

Lượt home1 `gradb-perf-1215`, script [`WP-GRAD-perf/run.sh`](WP-GRAD-perf/run.sh) (trong repo từ mục 13, bản đã chạy là
bản ở `f13039d`; mục 15 sửa script sau đó; lúc chạy
chép vào `.bench/run.sh` cùng hai cây `git archive` lúc gửi, xoá ngay sau): dựng release ba bản, so ảnh, chờ loadavg, chạy
[`E-D3a-fix2-perf/bench.sh`](E-D3a-fix2-perf/bench.sh) nguyên văn (24 vòng, xoay 6 hoán vị, `taskset -c 24-27`,
`LP_NUM_THREADS=4`, mỗi lần `frame_report overhead --software --rounds 2`), tách số bằng
[`E-D3a-fix2-perf/parse.py`](E-D3a-fix2-perf/parse.py), rồi `frame_report gradient --software` của A trên cùng lõi.

**(a) Đường không paint, ABBA.** A = nhánh này; B = `git archive ee57869` (main TRƯỚC GRAD-a: cái giá của WP-GRAD lên
đường không paint là A so với B); C = `git archive 94f8de6` (main hiện tại, đã có GRAD-a; mã engine trùng A, chỉ khác test
và `frame_report`, nên A/C là sàn nhiễu A/A). "main" của yêu cầu đọc là main trước paint vì main hiện tại đã chứa GRAD-a
(so A với nó chỉ đo nhiễu); cả hai so sánh đều có dưới đây. loadavg 1 phút lúc bắt đầu đo 0,27 (`< 0,30`, đạt điều kiện);
sau lượt đo 2,49 (gồm chính 4 luồng llvmpipe của bench). 24/24 vòng đủ ba bản.

A / B (nhánh / main trước GRAD-a):

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng chậm hơn | trung vị ms A / B |
|---|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | +0.65 | -2.65..+3.19 | -6.04..+4.68 | 13/24 | 32.203 / 32.031 |
| render:Counters | 24 | +0.58 | -2.02..+3.24 | -6.23..+4.93 | 15/24 | 32.561 / 32.356 |
| render:Timings | 24 | +0.77 | -0.85..+1.78 | -12.39..+5.01 | 15/24 | 32.657 / 32.561 |
| render:GpuTimings | 24 | +1.38 | -0.14..+2.79 | -7.63..+6.47 | 17/24 | 30.470 / 29.951 |
| encode:Timings | 24 | +0.87 | -2.32..+4.60 | -8.23..+19.73 | 14/24 | 3.183 / 3.150 |
| encode:GpuTimings | 24 | +2.08 | -0.47..+7.30 | -9.45..+15.52 | 18/24 | 2.862 / 2.808 |

C / B (main hiện tại / main trước GRAD-a; cùng mã engine với A):

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng chậm hơn | trung vị ms C / B |
|---|---:|---:|---:|---:|---:|---:|
| render:Off | 24 | +0.20 | -2.24..+1.07 | -5.00..+9.64 | 13/24 | 31.882 / 32.031 |
| render:Counters | 24 | +1.51 | -0.29..+2.65 | -4.76..+12.42 | 17/24 | 32.800 / 32.356 |
| render:Timings | 24 | -0.47 | -2.27..+2.45 | -6.11..+14.84 | 11/24 | 32.433 / 32.561 |
| render:GpuTimings | 24 | +1.09 | -1.60..+2.62 | -7.94..+14.66 | 16/24 | 30.050 / 29.951 |
| encode:Timings | 24 | +0.33 | -0.80..+4.04 | -8.46..+13.70 | 15/24 | 3.150 / 3.150 |
| encode:GpuTimings | 24 | +1.46 | -3.00..+6.44 | -10.26..+16.33 | 14/24 | 2.835 / 2.808 |

A / C (cùng mã engine, sàn nhiễu; tính từ bảng từng vòng của cùng lượt, cùng công thức với `parse.py`):

| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng chậm hơn |
|---|---:|---:|---:|---:|---:|
| render:Off | 24 | +0.73 | -2.09..+2.87 | -11.84..+5.75 | 16/24 |
| render:Counters | 24 | -0.32 | -2.64..+1.29 | -12.74..+8.54 | 10/24 |
| render:Timings | 24 | +0.23 | -2.56..+2.19 | -11.15..+7.48 | 12/24 |
| render:GpuTimings | 24 | +1.22 | -0.58..+3.65 | -14.38..+5.88 | 16/24 |
| encode:Timings | 24 | -0.47 | -4.57..+3.30 | -8.43..+14.19 | 10/24 |
| encode:GpuTimings | 24 | +0.68 | -1.64..+4.05 | -13.91..+9.19 | 13/24 |

Số thô từng vòng (ms, A / B / C; thứ tự vòng theo `parse.py --rows`):

| vòng | thứ tự | render:Off | render:Counters | render:Timings | render:GpuTimings | encode:Timings | encode:GpuTimings |
|---|---|---|---|---|---|---|---|
| 0 | ABC | 33.045 / 32.642 / 31.779 | 33.417 / 31.948 / 32.432 | 31.703 / 32.668 / 32.501 | 30.437 / 29.742 / 30.037 | 2.999 / 3.189 / 3.136 | 2.784 / 2.775 / 2.897 |
| 1 | BCA | 32.478 / 32.044 / 30.711 | 32.543 / 31.795 / 32.421 | 32.375 / 32.237 / 31.864 | 30.363 / 29.582 / 29.214 | 3.179 / 3.053 / 3.131 | 2.913 / 2.803 / 2.732 |
| 2 | CAB | 32.162 / 30.723 / 30.898 | 32.074 / 31.780 / 32.114 | 33.406 / 33.103 / 31.360 | 30.433 / 29.473 / 30.064 | 3.285 / 3.041 / 3.049 | 2.761 / 2.667 / 2.837 |
| 3 | ACB | 32.496 / 31.685 / 32.518 | 32.949 / 31.492 / 32.082 | 31.932 / 31.699 / 32.320 | 30.503 / 29.477 / 29.889 | 2.846 / 2.909 / 3.072 | 2.962 / 2.826 / 2.834 |
| 4 | BAC | 31.973 / 31.663 / 31.864 | 32.578 / 32.109 / 33.117 | 32.723 / 32.161 / 32.023 | 29.593 / 29.684 / 29.725 | 3.135 / 3.128 / 3.138 | 2.940 / 2.842 / 2.794 |
| 5 | CBA | 32.829 / 31.834 / 31.676 | 31.795 / 32.709 / 33.472 | 32.362 / 32.929 / 32.123 | 30.415 / 30.047 / 30.998 | 3.106 / 3.195 / 3.235 | 2.830 / 2.811 / 2.870 |
| 6 | ABC | 32.316 / 33.300 / 32.258 | 32.870 / 33.049 / 33.658 | 32.858 / 32.292 / 33.306 | 30.514 / 29.120 / 31.417 | 3.264 / 3.114 / 3.286 | 2.930 / 2.698 / 2.820 |
| 7 | BCA | 31.609 / 33.642 / 32.933 | 33.447 / 33.438 / 33.179 | 33.391 / 33.122 / 32.161 | 31.072 / 31.645 / 30.004 | 3.220 / 3.172 / 3.016 | 2.809 / 2.728 / 2.835 |
| 8 | CAB | 32.245 / 32.145 / 31.301 | 33.102 / 32.624 / 32.380 | 33.279 / 32.979 / 30.963 | 30.547 / 30.574 / 29.283 | 3.259 / 3.177 / 2.949 | 2.879 / 2.944 / 2.643 |
| 9 | ACB | 31.149 / 32.224 / 35.332 | 32.012 / 32.634 / 36.686 | 32.560 / 31.910 / 36.644 | 29.272 / 29.817 / 34.187 | 3.236 / 3.059 / 3.478 | 2.797 / 2.793 / 3.249 |
| 10 | BAC | 31.745 / 31.928 / 31.738 | 32.144 / 32.123 / 32.519 | 32.590 / 31.035 / 32.239 | 30.535 / 29.887 / 30.424 | 3.002 / 2.997 / 2.974 | 2.655 / 2.845 / 2.671 |
| 11 | CBA | 32.609 / 33.103 / 31.870 | 33.228 / 32.145 / 30.615 | 33.550 / 32.521 / 31.821 | 31.076 / 29.187 / 29.898 | 3.436 / 3.287 / 3.009 | 3.044 / 2.635 / 2.998 |
| 12 | ABC | 33.283 / 32.157 / 33.085 | 33.477 / 32.438 / 32.925 | 33.340 / 33.347 / 32.949 | 30.389 / 30.302 / 30.555 | 3.043 / 3.238 / 3.209 | 2.806 / 3.006 / 2.874 |
| 13 | BCA | 33.005 / 31.853 / 32.101 | 33.906 / 32.313 / 33.221 | 33.808 / 33.071 / 32.603 | 30.553 / 30.090 / 30.110 | 3.284 / 3.221 / 3.215 | 2.837 / 2.834 / 2.857 |
| 14 | CAB | 32.350 / 31.151 / 31.478 | 31.906 / 32.749 / 33.085 | 32.852 / 32.865 / 32.138 | 30.215 / 29.601 / 29.971 | 3.219 / 3.115 / 3.228 | 2.769 / 2.763 / 2.883 |
| 15 | ACB | 31.355 / 32.017 / 32.014 | 31.803 / 32.577 / 32.714 | 32.870 / 32.547 / 33.016 | 30.810 / 30.774 / 30.585 | 3.477 / 2.904 / 3.088 | 2.978 / 3.139 / 2.927 |
| 16 | BAC | 31.216 / 31.874 / 31.911 | 31.196 / 31.510 / 33.115 | 31.870 / 32.275 / 33.692 | 30.796 / 29.298 / 30.427 | 3.017 / 3.065 / 3.268 | 3.023 / 2.636 / 2.811 |
| 17 | CBA | 33.010 / 31.925 / 31.752 | 32.854 / 31.618 / 32.887 | 32.414 / 32.246 / 33.618 | 30.081 / 30.072 / 29.266 | 3.124 / 3.276 / 3.298 | 2.900 / 2.866 / 2.801 |
| 18 | ABC | 31.855 / 32.963 / 31.316 | 31.359 / 32.670 / 31.524 | 32.007 / 33.387 / 32.097 | 30.653 / 30.430 / 28.951 | 2.956 / 3.221 / 3.228 | 3.043 / 2.838 / 2.787 |
| 19 | BCA | 31.071 / 32.280 / 33.150 | 32.282 / 34.426 / 33.255 | 30.733 / 35.079 / 33.681 | 29.302 / 31.723 / 30.829 | 3.027 / 3.280 / 3.115 | 2.846 / 3.085 / 2.801 |
| 20 | CAB | 32.461 / 31.167 / 31.894 | 32.771 / 32.209 / 33.051 | 32.844 / 32.239 / 32.365 | 30.915 / 29.040 / 29.383 | 3.350 / 3.024 / 3.017 | 2.818 / 2.526 / 2.805 |
| 21 | ACB | 31.403 / 32.225 / 32.595 | 31.651 / 33.428 / 32.494 | 32.342 / 32.576 / 33.301 | 30.799 / 30.016 / 31.009 | 3.205 / 3.004 / 3.162 | 3.015 / 2.804 / 3.044 |
| 22 | BAC | 31.959 / 31.460 / 31.684 | 32.624 / 31.384 / 32.248 | 32.777 / 31.965 / 33.008 | 30.217 / 31.354 / 28.863 | 3.148 / 3.214 / 3.225 | 2.674 / 2.953 / 2.650 |
| 23 | CBA | 31.203 / 32.189 / 32.282 | 32.475 / 32.400 / 32.356 | 31.951 / 32.988 / 33.226 | 29.584 / 30.106 / 31.327 | 3.187 / 3.214 / 3.281 | 2.966 / 2.676 / 3.068 |

Kết luận (a): p50 `render` ở cả bốn mức của A so với main trước GRAD-a: trung vị +0,58..+1,38 %, đạt ngân sách
"≤ +2 % p50" ở số trung vị; `encode:GpuTimings` +2,08 %. Nhưng sàn nhiễu A/A (A/C, cùng mã engine) có trung vị tới +1,22 %
và IQR rộng 4–8 điểm phần trăm, nên máy này KHÔNG phân giải được 2 % (như E-D3a fix2 đã ghi): số trên chỉ nói "không thấy
chậm hơn sàn nhiễu", không chứng minh ≤ 2 %. Không nới ngân sách. Bằng chứng chính vẫn tất định: shader `rect.wgsl`,
pipeline màu đặc và instance không đổi một byte; khung không gradient tạo đúng một buffer instance, không pipeline, không
buffer paint (test 12.5); **ảnh y hệt**: `examples/screenshot --software` của A và B ở scale 1; 1,5; 2 bằng nhau từng byte
(`cmp`; sha256 `46b86bb0…`, `5c5ba35c…`, `d8cd69bd…`).

**(b) Chế độ `gradient` mới của `examples/frame_report.rs`** (mức `GpuTimings`, 5 khung khởi động, 200 khung đo; GPU =
timestamp của khung, ghép với khung nguồn theo `GpuSample::attempt_id`; CPU = `encode_ns + upload_ns`; ms; **llvmpipe
4 luồng: lavapipe/llvmpipe không phải ms GPU thật**). Lượt home1 `gradb-fix1-perf-1215` (sau sửa Codex gradb-r1, mục 13;
cây `f13039d`): `cargo build --release --locked -p macon-engine --example frame_report && nproc && cat /proc/loadavg &&
LP_NUM_THREADS=4 taskset -c 24-27 ./target/release/examples/frame_report gradient --software && cat /proc/loadavg`
(28 lõi; loadavg 1 phút 6,25 lúc bắt đầu, 3,66 lúc cuối: máy có tải khác, lượt này KHÔNG chờ loadavg như (a)).

| cảnh | đích | lượt vẽ | byte instance | khung lùi | GPU p50 | GPU p95 | GPU p99 | n GPU | CPU p50 | CPU p95 | n CPU |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 hình màu đặc | 1920x1080 | 1 | 64 | 0 | 6.801 | 7.351 | 8.559 | 200 | 0.045 | 0.056 | 200 |
| 1 gradient tuyến tính 2 stop | 1920x1080 | 1 | 120 | 0 | 71.531 | 75.243 | 79.715 | 200 | 0.060 | 0.081 | 200 |
| 1 gradient tuyến tính 8 stop | 1920x1080 | 1 | 240 | 0 | 86.298 | 89.703 | 94.044 | 200 | 0.062 | 0.089 | 200 |
| 1 gradient xuyên tâm 8 stop | 1920x1080 | 1 | 240 | 0 | 86.243 | 92.252 | 100.028 | 200 | 0.062 | 0.087 | 200 |
| 1.000 hình màu đặc | 1920x1080 | 1 | 64000 | 0 | 10.009 | 13.050 | 13.428 | 200 | 0.225 | 0.266 | 200 |
| 1.000 hình gradient 8 stop | 1920x1080 | 1 | 240000 | 0 | 93.147 | 110.740 | 118.929 | 200 | 0.633 | 0.764 | 200 |
| 1.000 hình bàn cờ màu đặc/gradient | 1920x1080 | 976 | 152000 | 0 | 78.142 | 91.935 | 94.630 | 200 | 1.240 | 1.567 | 200 |
| 1 hình màu đặc | 2560x1440 | 1 | 64 | 0 | 11.981 | 12.802 | 15.301 | 200 | 0.065 | 0.078 | 200 |
| 1 gradient tuyến tính 2 stop | 2560x1440 | 1 | 120 | 0 | 127.196 | 134.142 | 139.204 | 200 | 0.088 | 0.110 | 200 |
| 1 gradient tuyến tính 8 stop | 2560x1440 | 1 | 240 | 0 | 153.059 | 160.543 | 164.437 | 200 | 0.088 | 0.105 | 200 |
| 1 gradient xuyên tâm 8 stop | 2560x1440 | 1 | 240 | 0 | 153.947 | 162.328 | 166.359 | 200 | 0.088 | 0.106 | 200 |
| 1.000 hình màu đặc | 2560x1440 | 1 | 64000 | 0 | 15.861 | 20.375 | 21.402 | 200 | 0.243 | 0.303 | 200 |
| 1.000 hình gradient 8 stop | 2560x1440 | 1 | 240000 | 0 | 162.309 | 179.993 | 187.709 | 200 | 0.709 | 0.817 | 200 |
| 1.000 hình bàn cờ màu đặc/gradient | 2560x1440 | 976 | 152000 | 0 | 123.093 | 141.537 | 146.712 | 200 | 1.206 | 1.359 | 200 |

Mẫu GPU: chỉ mẫu có `attempt_id` thuộc 200 khung đo được tính; 70 mẫu của khung khởi động bị loại (14 cảnh × 5); chương
trình vẽ thêm tối đa 8 khung không đo nếu chưa có mẫu của khung đo cuối, lượt này cần 0 khung (offscreen đọc ảnh về nên
mẫu của khung đo cuối đã về ngay trong khung đó); n = 200 mẫu GPU và 200 mẫu CPU mỗi cảnh. `khung lùi` (số khung đo có
`effects_skipped > 0`, kiểm trên TỪNG khung đo) 0 ở mọi cảnh; chương trình in "Không cảnh nào có khung lùi hay thiếu mẫu
GPU". Bản trước sửa (lượt `gradb-perf-1215`, gom mọi mẫu trả về và chỉ đọc `effects_skipped` của khung cuối) cho số
khác −3,2..+0,7 % ở p50 GPU (13/14 cảnh trong ±1,2 %; lệch nhất là 1 hình màu đặc 1080p 7,023 → 6,801 ms; vd. 1
gradient 2 stop 1080p 71,957 → 71,531 ms), cùng lượt vẽ và byte instance.
Ngân sách mục 5 (1 gradient toàn màn hình ≤ 0,05 ms 1080p / ≤ 0,08 ms 1440p; 1.000 hình 8 stop ≤ 0,25 / ≤ 0,4 ms) CHỈ
nghiệm thu trên GPU thật: **không tuyên bố đạt hay không đạt; RTX là nợ #116.** Ghi nhận trên llvmpipe (không suy ra GPU
thật): một gradient toàn màn hình tốn khoảng 10 lần hình màu đặc cùng cỡ (72 so với 7 ms ở 1080p; 8 stop 86 ms); byte
instance khớp mục 9 (1.000 × 8 stop: 64.000 + 176.000).

**(c) Cảnh trộn** (lưới 40 × 25 vẽ theo hàng, bàn cờ theo `(cột + hàng) % 2`): 976 lượt vẽ thay 1. Trong một hàng hai
hình liền nhau khác loại; số cột chẵn nên ô cuối hàng và ô đầu hàng kế cùng loại (24 chỗ nối như vậy), nên thứ tự vẽ có
975 lần đổi loại, tức 976 lượt vẽ, không phải 1.000. Cái giá đo được nằm ở CPU: `encode + upload` p50 1,24 ms (1080p) /
1,21 ms (1440p), so với 0,63 / 0,71 ms toàn gradient và 0,23 / 0,24 ms toàn màu đặc (cùng 1.000 hình). GPU của cảnh trộn
(78,1 / 123,1 ms) nằm giữa toàn màu đặc và toàn gradient trên llvmpipe; chi phí lượt vẽ trên GPU thật chưa đo (#116).

**(d) dhat: không kiểm.** home1 không có valgrind (`which valgrind` không thấy, lượt `gradb-probe-1`). Bằng chứng thay
thế (tất định, 4.6): 12.5.

### 12.5 Không cấp phát thêm khi không dùng paint (4.6, phần tất định)

Test mới `offscreen::paint_tests::frames_without_gradients_create_no_paint_resources`: ba khung cảnh không gradient, mỗi
khung đúng 1 buffer instance (`ResourceStats::buffers_created`), pipeline gradient chưa tạo, 0 lần lùi theo cả ba lý do,
`effects_skipped` 0; đối chứng cùng bộ vẽ, cảnh có gradient: thêm 3 buffer, có pipeline. Cùng với test sẵn có
`empty_layer_does_not_allocate` (`Vec`/`HashMap` paint dung lượng 0) và `paint_buffer_bytes_are_exact` (lớp màu đặc 1
buffer). Số khối cấp phát CPU mỗi khung (dhat) chưa đo.

### 12.6 Cổng

Lượt home1 `gradb-gate-1215` trên cây `8c15578` + tài liệu này (chưa commit lúc chạy; chỉ khác mục 12), lệnh cổng đầy đủ
của PM, thêm `-- --nocapture` cho `cargo test` để in số đo: `cargo fmt --check && cargo clippy --workspace --all-targets
--locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo
test --workspace --locked -- --nocapture && python3 tools/check_boundaries.py && python3 -m unittest discover -s tools -p
test_*.py && python3 tools/generate_codemap.py --check && python3 tools/check_user_docs.py && RUSTFLAGS="-D warnings" cargo
check -p macon-engine --target wasm32-unknown-unknown --locked`. Kết quả: `REMOTE_EXIT=0`; 37 nhóm test 0 failed
(thư viện 801 passed, 12 ignored; `offscreen` 41 passed gồm test ngẫu nhiên 2.000 ca: cùng số đo 12.1, 8,5 s trong lượt
cổng), doctest 17 passed; `check_boundaries` OK, 282 test công cụ OK, CODEMAP khớp, `check_user_docs` OK, `cargo check`
wasm32 với `-D warnings` qua. Các dòng `panicked` và `error[E0639]`/`E0004` trong log là của test `should_panic` và doctest
`compile_fail` (đúng mong đợi). Lượt trước: `gradb-t1-1215` (clippy + test gradient), `gradb-mut-1215` (12.3),
`gradb-perf-1215` (12.4).

### 12.7 Chưa kiểm (sau GRAD-b)

- GPU thật (RTX: nợ #116; WARP), trình duyệt/WebGPU, cửa sổ thật. Ngân sách ms mục 5: chưa nghiệm thu.
- Đường P/C của `R` (chưa có, E-D3b): ảnh P/C khi đổi gradient.
- `dhat`/số khối cấp phát CPU mỗi khung (home1 không có valgrind).
- "≤ +2 % p50" ở độ phân giải 2 %: sàn nhiễu home1 rộng hơn (12.4 a).
- Ngẫu nhiên GPU chỉ trên canvas 600 × 480 dp: pixel trong `[0, 4096)²` px với gốc gần (nhóm 1 rustdoc) chỉ ở mô hình CPU;
  stop cách nhau dưới 0,05; scale ngoài 4 scale đã chọn.

## 13. Sửa Codex gradb-r1 (2026-12-15)

Review Codex `gradb-r1` (không chặn: 3 nên sửa, 4 nhỏ, đều mức test/bench/tài liệu). Kiểm từng mục bằng mã trước khi sửa:
cả 7 mục đúng, không bác bỏ mục nào. Không đổi hành vi engine (`src/` không đổi), không đổi API, `Cargo.toml`/`Cargo.lock`/
`.github`/ADR. **Commit:** `6363279` Generate random stop offsets with a guaranteed gap · `9c42d2d` Require gradient
samples in every random case · `f3a50d1` Test the frame stop cap at 65,535 plus two stops · `e22ff13` Fix the
frame_report mode count and checkerboard note · `89d2859` Match gradient GPU samples to their measured frames ·
`2ddebd6` Keep the GRAD-b mutation kit in the change notes · `f13039d` Keep the GRAD-b bench script in the change notes ·
`0407586` Record the GRAD-b mutation table and run log · commit tài liệu này.

| # | Mức | Phát hiện | Sửa |
|---|---|---|---|
| 1 | nên sửa | 2.000 ca là số in cố định; chỉ có ngưỡng tổng ≥ 400.000 pixel có gradient, nên một ca có 0 mẫu vẫn được tính | `paint_random.rs`: đếm mẫu gradient (pixel chạm hình gradient VÀ được so) theo TỪNG ca; ca 0 mẫu sinh lại từ cùng luồng seed trước khi vẽ (quá 64 lần liền: lỗi kèm seed, scale, chỉ số ca); lúc so, ca 0 mẫu là lỗi; in và kiểm `>= 2.000` ca hợp lệ (12.1) |
| 2 | nên sửa | `frame_report gradient` gom mọi mẫu GPU trả về (mẫu trễ có thể của khung khởi động, mẫu khung đo cuối có thể chưa về); cột `lùi` chỉ của khung cuối | ghép mẫu theo `GpuSample::attempt_id` (API có sẵn), chỉ lấy mẫu của 200 khung đo, vẽ thêm tối đa 8 khung không đo để thu mẫu trễ; `khung lùi` đếm trên từng khung đo, in cảnh báo kèm cảnh và số khung nếu có lùi hay thiếu mẫu. Đo lại (b) (12.4) |
| 3 | nên sửa | bộ vá đột biến ngoài repo, không đối chiếu được | kit vào repo [`WP-GRAD-mutations/run.py`](WP-GRAD-mutations/run.py) (thêm chế độ `--report`), bảng sinh từ log thật [`WP-GRAD-mutations.md`](WP-GRAD-mutations.md); chạy lại trên home1 (12.3) |
| 4 | nhỏ | `(offsets[i-1] + 0.05).min(1.0)` có thể cho cặp 0,98 → 1,0 và đẩy offset dồn đầu ra khỏi khoảng | sinh `k ≤ 21` offset phân biệt với khoảng cách bảo đảm theo cấu tạo, rồi lặp offset để tạo chuyển cứng; kiểm bất biến trên stop thực tế (12.1) |
| 5 | nhỏ | kết luận D16b chỉ đúng với fixture bắt đầu ở 65.536 | test tích hợp mới 65.534 + 2 / 65.535 + 2; bắt D16a và D16b; kết luận cũ giới hạn vào fixture cũ (12.3) |
| 6 | nhỏ | hai đường tuyệt đối theo máy tác giả | thay bằng đường tương đối trong repo; script đo (a) vào repo [`WP-GRAD-perf/run.sh`](WP-GRAD-perf/run.sh) (nguyên văn bản đã chạy, ở `f13039d`; mục 15 sửa lại script, bản mới chưa chạy) |
| 7 | nhỏ | "Ba chế độ" nhưng liệt kê bốn; chú thích bàn cờ nói hai hình liền nhau luôn khác loại | "Bốn chế độ"; mô tả bàn cờ theo thứ tự vẽ thật (975 lần đổi loại, 976 lượt vẽ); nhãn cảnh "xen kẽ" đổi thành "bàn cờ" |

**Lượt home1** (mọi lệnh cargo qua `remote-check.sh`, llvmpipe 15.0.7):

- `gradb-fix1-gate2-1215` (cây `f13039d`): lệnh cổng đầy đủ của PM, thêm `-- --nocapture` cho `cargo test` để in số đo
  (như 12.6): `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings &&
  RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace
  --locked -- --nocapture && python3 tools/check_boundaries.py && python3 -m unittest discover -s tools -p test_*.py &&
  python3 tools/generate_codemap.py --check && python3 tools/check_user_docs.py && RUSTFLAGS="-D warnings" cargo check
  -p macon-engine --target wasm32-unknown-unknown --locked`. Kết quả: `REMOTE_EXIT=0`; 37 nhóm test 0 failed (thư viện
  801 passed, 12 ignored; `offscreen` 42 passed, thêm test trần 65.535 + 2; test ngẫu nhiên: số đo 12.1), doctest 17
  passed; ranh giới OK, 282 test công cụ OK, CODEMAP khớp, `check_user_docs` OK, wasm32 qua. Dòng `error[E0639]`/`E0004`
  và `panicked` trong log là của doctest `compile_fail` và test `should_panic` (đúng mong đợi). Lượt `gradb-fix1-gate-1215`
  bị dừng giữa chừng (thời hạn chờ cục bộ quá ngắn), không dùng kết quả.
- `gradb-fix1-mut-1215` (cây `f13039d`): bộ đột biến, `KIT_STATUS=0` (12.3, bảng đầy đủ ở `WP-GRAD-mutations.md`).
- `gradb-fix1-perf-1215` (cây `f13039d`): đo (b) lại (12.4).

**Chưa kiểm thêm sau sửa:** như 12.7. Riêng mục 2: offscreen đọc ảnh về trong `render` nên ở lượt này mẫu GPU của mỗi
khung về ngay trong khung đó (0 khung vẽ thêm); đường mẫu về trễ thật sự (cửa sổ, GPU chậm hơn CPU) của chế độ
`gradient` chưa chạy, chỉ có logic ghép theo `attempt_id`. Lượt cổng đầy đủ `gradb-fix1-final-1215` đã chạy xanh trên `f6b6f4d` (REMOTE_EXIT=0).

## 14. Lỗi Windows của CI #130: sửa gốc ở shader paint (2026-12-15)

**Triệu chứng.** CI #130, job `check (windows-latest)` (adapter WARP): `offscreen` 41 passed, 1 failed, đúng một test
`random_gradient_rects_match_the_cpu_reference`. Ca 208, scale 1,25, hàng 248: pixel lệch kênh B 5/255 so với tham chiếu
CPU (dung sai 3/255); log in 8 pixel x 251..258 (giới hạn 8 của test lúc đó, run `49498233596` dưới đây), mô hình snap
dự đoán 11 (x 251..261). Mọi test khác của `offscreen` (golden GRAD-a 4 scale, golden `shapes_*`, viewport)
xanh trên WARP; trên lavapipe (home1, job Linux) test này xanh.

**Nguyên nhân (PM duyệt kết luận (1)-(4) của lượt chẩn đoán `wp-grad-b-win`, commit `14c2b3c` in mọi pixel lệch).**
Rasterizer D3D snap đỉnh về lưới fixed point 16.8 (1/256 px). `fs_paint` lấy toạ độ so với tâm hình từ varying `local`
nội suy giữa các đỉnh, nên trên WARP `local` lệch tới 1/512 px mỗi trục so với tâm pixel thật, trong khi lavapipe và tham
chiếu CPU dùng đúng tâm pixel. Lệch đó đổi độ phủ SDF tới √2/512 ≈ 0,0028. Ca 208 rơi đúng chỗ kẹp của độ phủ trong (nối
viền-nền) với kênh B rất tối: ở đoạn tuyến tính của sRGB (giá trị tuyến tính ≤ 0,0031) một đơn vị tuyến tính đáng
255 · 12,92 ≈ 3.300 byte, nên lệch phủ nhỏ thành 5/255. Mô hình CPU "snap 1/256" (lab `pm/tmp/ci130/model.py`, ngoài repo)
dự đoán đúng 11 pixel đó và không pixel nào ở 3 scale còn lại. Màu gradient không bị ảnh hưởng (đã tính theo
`in.position.xy`).

**Sửa (phương án A; không chọn B = nới dung sai).** Chỉ `gpu/paint_rect.wgsl` (pipeline paint, `vs_paint`/`fs_paint`):
`PaintOut` bỏ varying `local` (mọi `@location` còn lại là `flat`); `fs_paint` tính
`local = in.position.xy - (in.rect.xy + half_size)`, cùng phép và thứ tự với tham chiếu CPU
(`px - (x + w · 0,5)`). Toạ độ này không phụ thuộc vị trí đỉnh sau rasterizer. `rect.wgsl`, pipeline màu đặc, instance,
layout không đổi.

**Giả định (ghi cả ở comment shader).** `position.xy` cùng hệ toạ độ với `rect` (pixel vật lý của đích, gốc trên-trái):
pass không gọi `set_viewport` (viewport là cả đích), `params.zw` là cỡ đích (`physical`; viewport con vẽ vào texture có
đúng cỡ `physical` của nó), 1 mẫu mỗi pixel (`position.xy` là tâm pixel). Thêm viewport/offset của pass, MSAA hay sample
shading thì phải xem lại.

**Đường màu đặc (`rect.wgsl`)** có cùng phụ thuộc snap đỉnh trên D3D (≤ 1/512 px mỗi trục, không nhìn thấy); không đổi
trong WP này (kế hoạch 2.3 cam kết `rect.wgsl` không đổi một byte; đổi shader dùng chung là phạm vi mới). Đề xuất một
WP/issue riêng nếu muốn. Theo cùng mô hình, ở đoạn tuyến tính của sRGB (mép gần như trong suốt trên nền tối, hay chỗ nối
viền-nền với kênh rất tối) đường màu đặc trên WARP có thể lệch vài byte so với lavapipe ở vài pixel; các golden màu đặc
hiện có (`shapes_*`, viewport, dung sai 3/255) xanh trên WARP ở CI #130. Test ngẫu nhiên gradient không đi đường
`rect.wgsl`: mọi hình của nó có `paint` (cả hình đầu lẫn hình chồng); lượt `solid_main` (cùng hình, bỏ `paint`) chỉ dùng để
đếm byte instance, không so ảnh. Nên bản sửa này đủ cho test đó, không cần đụng `rect.wgsl`.

**Test không cần adapter.** `gpu::pipeline::tests::paint_fragment_reads_no_interpolated_varying` đọc văn bản
`paint_rect.wgsl` (bỏ comment): mọi `@location` của `PaintOut` phải `flat`; `fs_paint` không đọc `in.local` và phải tính
SDF từ `in.position.xy - (in.rect.xy + half_size)`. Giới hạn: test giữ hình dạng của bản sửa, không chứng minh nó đúng trên
WARP. lavapipe không snap đỉnh kiểu này, nên trên home1 shader cũ cũng xanh (lượt B dưới đây); chỉ CI Windows xác nhận thật.
Không giữ mô hình snap làm test trong repo: nó chỉ chứng minh công thức mới không có đỉnh trong phép tính, điều test văn bản
đã giữ trực tiếp.

**Lượt home1 `gradb-win2-ab1`** (một lượt; cây A = cây sửa chưa commit, nội dung như `6fc6e3a`; B = `git archive 14c2b3c`
chép tạm vào `.ab/` ngoài git, xoá sau lượt; llvmpipe; bộ kiểm `pm/tmp/gradb-win2/` ngoài repo):

| Kiểm | Kết quả |
|---|---|
| M0: test văn bản trên A | `1 passed` |
| M1 (đột biến): `paint_rect.wgsl` cũ (varying `in.local`) | đỏ: `PaintOut có varying nội suy (phụ thuộc snap đỉnh): @location(0) local: vec2<f32>,`, rc 101 |
| M2 (đột biến): thêm trường `flat local`, `fs_paint` dùng lại `in.local` | đỏ: `fs_paint đọc varying \`in.local\``, rc 101 |
| `cargo test --test offscreen -- --test-threads=1` (A và B, `MACON_REQUIRE_GPU=1`, `MACON_UPDATE_GOLDEN=1`) | A 42 passed, B 42 passed |
| Dòng `MEASURED` B → A | chỉ 5 dòng của test ngẫu nhiên đổi, và chỉ ở phân bố 0/1 trong vùng (vd. scale 1x nối viền-nền `{0:6302 1:1776}` → `{0:6298 1:1780}`); lệch tối đa từng vùng và toàn bộ (2/255) không đổi. Golden GRAD-a 4 scale (`gradient_*`), `extra_*`, `large_*`, `translucent_*`, `flat *`: y hệt (lệch tối đa 1/255; 0/255 với `flat`) |
| Ảnh GPU A vs B (RGBA thô của mọi `render`, 161 ảnh, vá dump chỉ trên bản sao home1) | đường không paint: mọi ảnh y hệt byte (`shapes_*`, viewport, chữ, 4 ảnh `solid_main` của test ngẫu nhiên); ảnh có gradient lệch nhau ≤ 1/255: golden GRAD-a 22 pixel / 8 ảnh, ngẫu nhiên 771 pixel / 4 ảnh (2.537.100 pixel so), các test paint khác ≤ 4 pixel |
| PNG golden ghi lại bằng `MACON_UPDATE_GOLDEN` (`cmp`) | 7 tệp được ghi lại (`shapes_*` 3, `text_*` 3, `viewport_1x`): A và B y hệt byte. So với tệp đã commit, 6 tệp (`shapes_*`, `text_*`) khác byte ở CẢ A lẫn B, nên không do sửa này (golden ghi trên máy khác; lượt cổng không đặt `MACON_UPDATE_GOLDEN` so với tệp đã commit trong dung sai) |

**Xác nhận trên WARP (CI Windows, PR #130; đọc bằng `gh run list/view --repo maconsw/macon-engine --branch
feat/wp-grad-b`, sự kiện `pull_request`, tức CI chạy commit ghép nhánh với `main`):**

| Run | Đầu nhánh | Job `check (windows-latest)` | `offscreen` |
|---|---|---|---|
| `49498233596` | `aafb202` (trước sửa và trước `14c2b3c`: test còn giới hạn 8 pixel trong thông báo) | `152381712192`: **failure** | `41 passed; 1 failed`: đúng `random_gradient_rects_match_the_cpu_reference`, scale 1,25, ca 208, hàng 248, kênh B GPU 2 / tham chiếu 7 (lệch 5/255); thông báo panic liệt kê 8 pixel (x 251..258, đúng giới hạn 8); mô hình snap dự đoán 11 (x 251..261) |
| `49514064968` | `c1246cf` (sau sửa `05372be`) | `152435994273`: **success** | `42 passed; 0 failed` (gồm test ngẫu nhiên 2.000 ca và golden GRAD-a 4 scale), dung sai 3/255 giữ nguyên; log không có dòng `SKIPPED` |

Job Windows không đặt `MACON_REQUIRE_GPU` (env của job `check` trong `ci.yml` không có biến này), nhưng test ngẫu nhiên
không bị bỏ qua: log run xanh có `test paint::random::random_gradient_rects_match_the_cpu_reference ... ok` và không có
`SKIPPED`, log run đỏ có ảnh GPU thật lệch. Các job khác của run `49514064968` (ubuntu, lavapipe, wasm32, boundaries,
cargo-deny) đều success.

**Chưa kiểm:** GPU thật (RTX, nợ #116), trình duyệt/WebGPU; đường màu đặc (`rect.wgsl`) trên WARP ngoài các golden hiện có
(xanh ở cả hai run trên); WARP chỉ chạy một lần sau sửa (run `49514064968`), chưa lặp để xem có dao động giữa các lần chạy.

**Cổng:** lượt home1 `gradb-win2-gate1` trên cây `6fc6e3a` + mục 14 này (chưa commit lúc chạy; chỉ khác tài liệu), lệnh
cổng đầy đủ của PM, không lọc: `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings &&
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked
&& python3 tools/check_boundaries.py && python3 -m unittest discover -s tools -p test_*.py && python3
tools/generate_codemap.py --check && python3 tools/check_user_docs.py && RUSTFLAGS="-D warnings" cargo check -p
macon-engine --target wasm32-unknown-unknown --locked`. Kết quả: `REMOTE_EXIT=0`; 37 nhóm test 0 failed (thư viện 802
passed, 12 ignored, thêm 1 test văn bản shader; `offscreen` 42 passed), doctest 46 + 17 passed (hai nhóm); ranh giới OK, 282 test công cụ
OK, CODEMAP khớp, `check_user_docs` OK, wasm32 qua. Dòng `check_user_docs: 1 vi phạm` trong log nằm giữa lượt `unittest`
(test của công cụ), không phải lượt kiểm thật.

## 15. Sửa Codex gradb-r2 (2026-12-15)

Review Codex `gradb-r2` (2 chặn, 3 nên sửa, 1 nhỏ; đều ở công cụ, test, tài liệu). Kiểm từng mục bằng mã và log CI trước
khi sửa: cả 6 mục đúng, không bác bỏ mục nào. Không đổi shader hay mã engine (`src/` không đổi), không đổi API,
`Cargo.toml`/`Cargo.lock`/`.github`/ADR. **Commit:** `ad19b76` Stop the mutation kit deleting its working copy ·
`077e630` Classify mutation runs and restore files in finally · `ed47343` Isolate and fail fast in the GRAD-b bench
script · `46bee5d` Cap the random test's mismatch log lines · commit bảng đột biến và commit tài liệu này.

| # | Mức | Phát hiện | Sửa |
|---|---|---|---|
| 1 | chặn | `run.py` xoá mọi mục của thư mục hiện tại (kể cả `.git`) chỉ vì đường dẫn chứa `/macon-build/`, cả khi `main()` lỗi | bỏ hẳn thao tác xoá khỏi kit (kit không cần thư mục làm việc riêng: vá tại chỗ rồi khôi phục); dọn bản sao là việc của launcher (`remote-check` xoá `target`, quét bản sao cũ); kit từ chối chạy nếu thư mục hiện tại có `.git` (checkout hay worktree) |
| 2 | chặn | mục 14 ghi "Chưa kiểm: chạy thật trên WARP" | mục 14 ghi kết quả CI Windows: run `49514064968` (đầu nhánh `c1246cf`), job `check (windows-latest)` `152435994273` success, `offscreen` 42 passed, dung sai 3/255; run đỏ trước sửa `49498233596`; phần còn chưa kiểm ghi lại |
| 3 | nên sửa | kit gán `KILLED` cho mọi mã thoát khác 0 (cả khi test không chạy, lỗi biên dịch); `subprocess.run` không timeout; khôi phục ngoài `finally`; vá nhiều bước lỗi giữa chừng để lại tệp đã vá | mỗi lần chạy một loại: `KILLED` chỉ khi exit 101, đúng test đó chạy và `FAILED`, luồng test panic tại dòng `assert*!` của macon-engine (đọc dòng nguồn ở cây đang vá); riêng `SURVIVED`, `BUILD_ERROR` (lỗi rustc hay panic validation wgpu/naga), `TIMEOUT` (mặc định 1.800 s, giết cả nhóm tiến trình), `INFRA_ERROR` (không chạy, `SKIPPED`, panic ngoài khẳng định, mã thoát lạ); nền phải `PASS`. Kiểm mọi điểm vá (đúng một lần khớp, theo thứ tự) trong bộ nhớ TRƯỚC khi ghi, lỗi vá là `PATCH_ERROR` không đụng tệp; khôi phục bản gốc trong bộ nhớ ở `finally`, đọc lại để kiểm, cuối lượt so mọi tệp với bản đầu lượt. Chế độ `--report` lấy loại từ log. Chạy lại: 46/46 `KILLED` (12.3) |
| 4 | nên sửa | `WP-GRAD-perf/run.sh` dùng chung tên tệp dưới `/tmp` và `rm` theo glob chung; lỗi bench, parser, `taskset` hay ảnh khác vẫn có thể thoát 0 | thư mục tạm riêng mỗi lượt (`mktemp -d`, `trap` xoá đúng thư mục đó); `set -euo pipefail`; bench lỗi thoát 7 (sau khi in log); in `ABBA_STATUS=DONE/SKIPPED`; cuối lượt thoát 5 nếu `SCREENSHOTS_SAME=0`, 6 nếu ABBA bị bỏ qua, 0 chỉ khi ảnh giống hệt và ABBA đã đo |
| 5 | nên sửa | test ngẫu nhiên giữ một `String` cho mỗi pixel lệch và in hết (tới hàng triệu dòng) | vẫn so MỌI pixel và đếm đủ; mỗi scale in tổng pixel/ca lệch và số pixel lệch theo vùng; chi tiết tối đa 16 pixel mỗi ca và 200 dòng cả test (pixel và hình của ca); `MACON_RANDOM_FULL_DIAG=1` in hết. Điều kiện đỏ/xanh không đổi |
| 6 | nhỏ | mục 12 ghi "không đổi mã vẽ" và "tối đa 8 pixel lệch đầu tiên" như mô tả HEAD | gắn mốc commit: hai câu đúng tới `8c15578`/`73ca9f2`; ghi rõ `05372be` sửa shader, `14c2b3c` in mọi pixel, mục 15 giới hạn lại |

**Kiểm mục 5 trên home1** (lượt `gradb-r2-diag1`, cây `46bee5d`; trong bản sao vá tạm shader như đột biến D1 bằng `sed`,
chỉ để test đỏ diện rộng): `cargo clippy --workspace --all-targets --locked -- -D warnings` sạch; test ngẫu nhiên đỏ
(exit 101) ở cả hai chế độ, cùng tổng: 117.451 pixel lệch trong 431 ca (1x 13.763 / 104 ca, 1,25x 21.811 / 115, 1,5x
27.926 / 106, 2x 53.951 / 106) và cùng tóm tắt theo vùng. Chế độ thường: 205 dòng `LỆCH` (4 dòng tổng, 200 dòng chi tiết,
1 dòng nhắc biến môi trường), 376 dòng cả đầu ra. `MACON_RANDOM_FULL_DIAG=1`: 117.886 dòng `LỆCH` (= 117.451 pixel + 431
ca + 4 dòng tổng), 117.920 dòng cả đầu ra.

**Kiểm kit cục bộ (chỉ Python, không cargo):** 20 đột biến đều vá được ở HEAD (mọi điểm vá đúng một lần khớp); hàm phân
loại cho đúng loại trên 11 đầu ra dựng tay (KILLED với đường dẫn `/` và `\`, PASS, SURVIVED, lỗi rustc, timeout, test
không chạy, panic không phải `assert`, panic trong crate khác, panic validation, mã thoát lạ). Tệp kiểm để ngoài repo.

**Chưa kiểm:** `WP-GRAD-perf/run.sh` bản mới chưa chạy (chỉ `bash -n`; số đo 12.4 là của bản ở `f13039d`); nhánh
`TIMEOUT`/`BUILD_ERROR`/`INFRA_ERROR` của kit chỉ kiểm bằng đầu ra dựng tay (lượt thật không có ca nào); RTX, trình
duyệt/WebGPU, đường màu đặc trên WARP ngoài golden hiện có (như mục 14).

**Cổng:** lượt home1 `gradb-r2-gate1` trên cây `46bee5d` + bảng đột biến và mục 15 này (chưa commit lúc chạy; chỉ khác
tài liệu), lệnh cổng đầy đủ của PM, không lọc: `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D
warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test
--workspace --locked && python3 tools/check_boundaries.py && python3 -m unittest discover -s tools -p test_*.py &&
python3 tools/generate_codemap.py --check && python3 tools/check_user_docs.py && RUSTFLAGS="-D warnings" cargo check -p
macon-engine --target wasm32-unknown-unknown --locked`. Kết quả: `REMOTE_EXIT=0`; 37 nhóm test 0 failed (thư viện 802
passed, 12 ignored; `offscreen` 42 passed), doctest 46 + 17 passed; ranh giới OK, 282 test công cụ OK, CODEMAP khớp,
`check_user_docs` OK, wasm32 qua. Dòng `check_user_docs: 1 vi phạm` trong log nằm giữa lượt `unittest` (test của công
cụ); cảnh báo `unused workspace dependency macon-engine` của manifest có sẵn (không đổi `Cargo.toml`).
