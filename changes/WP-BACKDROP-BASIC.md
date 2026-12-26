# WP-BACKDROP-BASIC: công khai mờ nền cơ bản

- **Trạng thái:** kế hoạch đã soát đối kháng 2026-12-26 (mục 6). Chưa có mã. Mã đối chiếu là cây `aef04b39` (cây gộp Layer, #379).
- **Nguồn quyết định:** chủ dự án, 2026-12-26: "đồng ý, mở mờ nền cơ bản trước". Đổi Q-K1 của `WP-BACKDROP.md` (cũ: đợi `gl6`).
- **Có:** mờ nền, bão hoà, độ sáng, màu phủ, bo góc, clip, opacity. **Chưa có:** khúc xạ, hạt, viền sáng.
- **Đích:** menu, modal và tooltip của macon-ui#154 (bán kính 10–16, phủ 50–60 %, viền 1 px, tự về nền đặc khi không vẽ được hoặc khi
  hệ điều hành tắt hiệu ứng trong suốt; đối chiếu ở 1.3), **mờ thật trên cửa sổ thật**. macon-engine#489 (Mica/Acrylic của hệ điều hành) là việc khác.
- Tag Beta `v0.1.0-beta.1` đã phát hành. Điều kiện "Thời điểm" của ADR 0019 mục 12.6 đã thoả; các điều kiện đo của mục đó còn nguyên.
- Thuật toán, công thức ghép và sai số giữ theo `WP-BACKDROP.md` và ADR 0019 mục 12. Tệp này chỉ cắt phạm vi và xếp lại thứ tự.

## 1. Phạm vi

### 1.1 API công khai (phác thảo, chưa biên dịch)

Một hàm và một kiểu tấm. `LayerPrimitive`, `Effect`, `Primitive::Layer` vẫn nội bộ: bên trong, tấm là một lớp có hình và một
`EffectEntry::Backdrop`. Nhờ vậy ứng dụng chỉ dựng được tổ hợp engine đã vẽ đúng.

```rust
/// Blurs what is already drawn behind a panel, then covers it with a tint. **Experimental.**
///
/// `#[non_exhaustive]`: build it with [`BackdropFilter::css`] or [`BackdropFilter::new`] and `with_*`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct BackdropFilter {
    /// Standard deviation of the blur, in dp. The CSS `blur()` radius is this same number.
    pub sigma: f32,
    /// Saturation factor; 1 leaves colors unchanged. Clamped to `[0, MAX_BACKDROP_GAIN]`.
    pub saturation: f32,
    /// Brightness factor; 1 leaves colors unchanged. Clamped like `saturation`.
    pub brightness: f32,
    /// Color laid over the blurred background.
    pub tint: Color,
    /// Color used when the blur cannot run; always drawn opaque. `None`: `tint` with alpha 1, which is
    /// black for the default transparent tint. Set this or `tint` for every panel.
    pub fallback: Option<Color>,
    // `noise`, `highlight`: pub(crate), not drawn yet.
}

/// A rounded panel with a blurred background and its own content. **Experimental.**
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropPanel { /* private */ }

impl BackdropPanel {
    /// Fails with [`Error::InvalidEffect`] when `rect` is not finite or is empty, when a color is not finite, or when
    /// `content` holds a viewport or another panel. Push those after this panel instead.
    pub fn new(rect: Rect, filter: BackdropFilter, content: impl Into<Arc<DisplayList>>) -> Result<Self, Error>;
    /// Corner radius in dp, clamped to half of the shorter side. Default 0.
    pub fn rounded(self, radius: f32) -> Self;
    /// Opacity of the whole panel (background and content together), clamped to `[0, 1]`. Default 1.
    pub fn with_opacity(self, opacity: f32) -> Self;
}

impl DisplayList {
    /// Adds a panel on top of everything pushed so far; it blurs exactly that. **Experimental.**
    pub fn push_backdrop(&mut self, panel: BackdropPanel);
}

/// Panels blurred in one frame. Later ones get their solid fallback color.
pub const MAX_BACKDROPS: usize = 8;
// FrameStats: `pub backdrops: u32` — panels whose blur really ran in this frame.
```

- **Mặc định:** bão hoà 1, độ sáng 1, `tint` trong suốt, `fallback` `None`. Kẹp dùng nguyên mã đã có ở
  `graphics/effect/entry.rs`; NaN ở hệ số thành mặc định, NaN ở màu là lỗi.
- **Tấm rỗng là lỗi:** `LayerShape::rounded_rect` đã từ chối rộng hoặc cao `<= 0`. Menu có hoạt ảnh mở từ 0 thì ứng dụng bỏ tấm ở khung đó.
- **`MAX_BACKDROPS`:** ADR 0019 mục 4.1 ghi `usize`, mã hôm nay là `u32` nội bộ. `bb9` công khai `usize` theo ADR.
- **Cho #154:** `BackdropFilter::css(10.0..=16.0)` với `tint` alpha 0,5–0,6. Viền 1 px là một `RectPrimitive` trong nội dung.
  Bóng ngoài đẩy **trước** tấm. Khi người dùng tắt hiệu ứng trong suốt của hệ, macon-ui tự vẽ nền đặc; engine phải báo thiết lập đó (1.3).
- **Mở rộng sau không phá:** hạt và viền sáng thêm bằng `with_noise`, `with_highlight` và mở hai trường đang `pub(crate)`; kiểu đã
  `#[non_exhaustive]`. Cho phép viewport/tấm lồng sau này chỉ là nới lỗi thành `Ok`. Khi API lớp mở, `push_backdrop` giữ nguyên.
- **Vì sao từ chối viewport và tấm lồng trong nội dung:** bộ vẽ hôm nay **bỏ** chúng khỏi nội dung lớp (`Nesting::draws`,
  `gpu/layer_bounds.rs:72`; vẽ được ở `L-b6`). Mất nội dung im lặng là không chấp nhận được. Cách thay: đẩy viewport hay menu con
  **sau** tấm, ở gốc. Hình, chữ, ảnh, path, nhóm quad, ô 3D, clip, segment đều được.
- **`Primitive::Layer`** là biến thể `#[doc(hidden)]` của enum công khai, nhưng ngoài crate không dựng được. Trạng thái đó giữ nguyên.

### 1.2 Ca chạy thật và ca lùi

| Ca | Kết quả |
|---|---|
| Tấm ở gốc cửa sổ hoặc offscreen, kể cả trong `ClipGroup` (chữ nhật, bo góc) và segment | Mờ thật |
| Hai tấm chồng nhau ở gốc (menu con trên menu) | Mờ thật; tấm sau thấy tấm trước |
| Đang kéo đổi cỡ cửa sổ | Mờ thật nếu cấp được `R` cỡ mới (Q-K13) |
| Tấm ngoài màn hình, hoặc opacity 0 | Không vẽ, không tính vào 8, không giữ `R` |
| Tấm nằm trong nội dung viewport | Nền đặc, nội dung vẫn vẽ; không tính vào 8, không giữ `R` |
| Từ tấm thứ 9 | Nền đặc |
| Không cấp được `R`; thiếu bộ nhớ sau bậc 1/8; vượt cạnh texture; đang chờ sau OOM thật | Nền đặc |

- Nền đặc nghĩa là: đúng hình bo góc, đúng clip, đúng opacity, nội dung đủ. Không bao giờ mất tấm.
- **Một ngoại lệ:** target nội dung cũng không cấp được. Khi đó nội dung vẽ thẳng, opacity nhân vào từng hình, và nội dung cắt theo hộp
  bao thay vì theo góc bo (ADR 0019 QĐ-8, hàng "Cả `Layer`"). Nền vẫn bo góc. Tấm trong viewport luôn đi đường này, vì lớp trong
  viewport chưa có target (`L-b6`).
- **"Bề mặt không cho" không còn là ca lùi trên cửa sổ:** bề mặt thiếu `COPY_DST` thì dùng đường blit đã có.
- **Ứng dụng biết đã lùi:** `FrameStats::backdrops` nhỏ hơn số tấm thấy được đã đẩy. `effects_skipped` tăng 1 mỗi tấm lùi, tăng 2 ở
  ngoại lệ trên (quy tắc đếm của QĐ-8). Ứng dụng không cần phản ứng.

### 1.3 Đối chiếu yêu cầu của macon-ui#154

Đọc issue và bình luận ngày 2026-12-26.

| Yêu cầu | Chỗ đáp ứng |
|---|---|
| Mờ nền phía sau menu, modal, tooltip; không phải mờ nội dung của chính lớp | `push_backdrop` (1.1). Tooltip là một tấm như menu, tính vào `MAX_BACKDROPS` |
| Bán kính khoảng 10–16 | `BackdropFilter::css(10.0..=16.0)`; R-5 đo ở 10 và 16 |
| Phủ nền 50–60 % | `tint` alpha 0,5–0,6 |
| Viền 1 px | `RectPrimitive` trong nội dung tấm (`bb6`). Engine không có tham số viền riêng |
| Tự về nền đặc khi không vẽ được | Engine tự làm, mọi hàng lùi của 1.2 (`bb3`, `bb6`) |
| Tự về nền đặc khi hệ điều hành tắt hiệu ứng trong suốt | **Còn thiếu:** engine chưa báo thiết lập này. Bước `bb-os` dưới đây |

**Bước `bb-os`: engine báo thiết lập "hiệu ứng trong suốt" của hệ điều hành.**

- **Vì sao ở engine:** mã riêng của hệ điều hành chỉ được nằm trong module `platform` của engine. Hôm nay engine chỉ báo theme sáng/tối
  (`Context::system_theme`), nên macon-ui không có cách biết để vẽ nền đặc.
- **Việc:** thêm một giá trị đọc được từ `Context` và một sự kiện khi nó đổi, theo mẫu `system_theme`/`SystemThemeChanged`; `InputScript` của
  headless giả lập được. "Không biết" là một giá trị riêng (`None`), và ứng dụng coi như hiệu ứng đang bật.
- **Chia việc:** engine chỉ báo, không tự đổi tấm. macon-ui thấy "tắt" thì vẽ hình đặc thay cho `push_backdrop`, và vẽ lại khi có sự kiện.
- **Test chính:** giá trị có từ sự kiện đầu tiên; sự kiện chỉ phát khi giá trị đổi; kịch bản headless. Kiểm tay trên Windows: tắt/bật khi cửa
  sổ đang mở.
- **Chưa quyết:** tên API (chủ dự án duyệt trước khi viết mã). **Chưa kiểm:** cách đọc và nghe thay đổi trên từng hệ điều hành; hệ nào chưa làm
  thì trả `None`.
- **Thứ tự:** độc lập với `bb1`–`bb9`, không chặn công khai `push_backdrop`. **Chặn việc đóng macon-ui#154.** Không cần sửa ADR nào ở mục 4.

## 2. Cửa sổ thật

### 2.1 Đã có và còn thiếu

`WP-BACKDROP.md` (C-K7, R-K7) viết rằng cửa sổ chưa có `R`. Điều đó **đã cũ**: PR #454 đưa `R` vào cửa sổ sau cờ nội bộ
`damage_rendering` (tắt), gồm chép, blit và bề mặt `PostMultiplied` (`gpu/scene_output.rs`). Phần còn thiếu:

| Chỗ | Hôm nay | Phải thành |
|---|---|---|
| Đếm tấm trước khung | `backdrop_count` đếm cả tấm ẩn, ngoài màn hình, trong viewport | lượt duyệt thuần, chỉ chạy khi `backdrop_count > 0`, trả số tấm **sẽ đọc cảnh**; mọi hàng dưới dùng số này |
| `scene_output.rs` `draw_to_surface` | rẽ theo cờ | rẽ theo cờ **hoặc** khung có tấm đọc cảnh |
| `scene_output.rs` `begin_window_scene` | rẽ theo cờ; chạy trước mọi đường trả sớm | chạy cả khi `R` còn giữ hoặc khung có tấm đọc cảnh |
| `scene_output.rs` `settle_window_scene` | rẽ theo cờ, nên khung có tấm bị lỗi vẫn để `R` Hợp lệ | chốt mọi khung đã đi qua `R`, kể cả khi cờ tắt |
| `retained.rs` `begin_frame` | `scene_reads = false` cứng | số tấm đọc cảnh > 0 |
| `retained.rs` `link`, `unlink_if_unused` | đăng ký sổ khi cờ bật | đăng ký khi khung đọc cảnh, **trước** khi chọn đường; hủy ngay khi `R` đã thả |
| `retained/policy.rs` `select` | đổi cỡ luôn đi D | khung có tấm thử cấp `R` cỡ mới |
| `draw.rs:897` `debug_assert!` "không `output` thì không `R`" | nổ khi `R` còn giữ | cho phép `R` Cũ khi cờ tắt; phần giữ của `R` vẫn tính vào ngân sách |
| `K_SCENE = 60` khung | cửa sổ đứng yên thì giữ `R` mãi | thêm hạn 1 giây (2.3) |
| `context.rs` `maintenance_deadline`, `maintain_idle` | chỉ biết byte chờ GPU của pool | gộp thêm hạn thả `R`; tới hạn thì thả, không xin khung |

- **Đăng ký sổ chia lại hạn mức:** thêm một cache `GpuLayer` làm hạn mức của pool viewport giảm (chú thích ở `Retained::link`). Vì vậy mở
  menu có thể đuổi texture viewport rảnh. Chấp nhận khi tấm đang mở; đóng menu và thả `R` xong thì hạn mức phải về như cũ (có test).
- **Bề mặt `PostMultiplied`:** đích trung gian được nhận chỗ trước, `yield_scene` thả `R` nếu thiếu. Khi đó tấm lùi đặc, khung không hỏng.

### 2.2 Quy tắc

- Khung có tấm đọc cảnh: vẽ toàn khung lên `R` (đường F), rồi chép hoặc blit ra bề mặt. Khung ngay sau đó cũng coi là hỏng toàn bộ.
  Vì vậy không cần tính damage theo vùng thu của tấm. Cờ bật và không có gì đổi thì vẫn đi C (ADR 0015 QĐ-9).
- Khung không có tấm đọc cảnh, cờ tắt: đi D **ngay**, kể cả khi `R` còn giữ.
- Không cấu hình lại bề mặt để xin `COPY_DST` khi mở menu: việc đó có thể khựng hoặc nháy. Dùng blit.
- `R` cấp **trước** khi dựng khung và không bị bỏ giữa khung khi còn tấm đọc nó (Q-K14).

### 2.3 Giá

| Khoản | Số | Nguồn |
|---|---|---|
| `R` | 8,3 MB (1080p), 14,7 MB (1440p), 33,2 MB (4K) | tính, 4 byte mỗi pixel |
| Menu 320×400 dp, bán kính 10 / 16, scale 1 | khoảng 1,4 / 1,6 MB | `WP-BACKDROP-model/model.py`; đổi vài phần trăm theo vị trí trên lưới 8 px |
| Menu đó, bán kính 16, scale 2 | 3,06 MB | như trên |
| Modal 640×480 dp, bán kính 16 | khoảng 3,3 MB | như trên |
| Vẽ qua `R` thay vì thẳng, RTX 5060, p50 | +0,04 tới +0,06 ms (1080p), +0,09 tới +0,19 ms (4K) | `gpu-ed4-matrix.log`, ba cảnh, Vulkan và DX12 |
| Blit so với chép, RTX 5060 | chênh trong ±0,03 ms ở 1280×800 và 1440p | `gpu-ed4a-window-scene.log`, chỉ đường P |
| Riêng ba pass mờ, bốn bảng phủ kín, RTX 5060 | 0,20 ms (1080p, σ 24), 0,30 ms (1440p, σ 24) | ADR 0019 mục 12.3 |

- Hai log nằm ở kho PM (`macon-engine/results/`), không ở repo này. Số `done` là thời gian từ lúc bắt đầu tới khi GPU xong, không phải
  timestamp GPU, và không gồm present. Đường F **qua blit** chưa có số: `bb4` thêm, R-4 đo.
- Lời giao việc nêu khoảng 0,3 ms cho đường qua `R`. Không có số đo nào cho nó; nó chỉ được dùng làm trần của R-4.
- Bảng chưa gồm target nội dung của tấm (tối đa 4 byte mỗi pixel của tấm) và attachment MSAA.
- **Khung không có tấm không tốn gì:** cùng byte ảnh, cùng số pass, cùng bộ đếm, 0 byte `R`, 0 pipeline mới. Ngoại lệ có hạn: sau khi
  đóng menu, `R` còn giữ tới 60 khung **hoặc 1 giây** (cả hai là đề xuất, chưa đo), tuỳ mốc nào đến trước. Khi cửa sổ đứng yên, engine thức một lần để thả, không vẽ
  lại. Offscreen không có vòng lặp nên thả ở lần `render` kế tiếp.
- Khi menu mở, mọi khung vẽ đủ. Con trỏ nhấp nháy hay terminal đang chạy phía sau đều trả giá F cộng chuỗi mờ mỗi khung.

### 2.4 Sau OOM thật

Quyết định và lý do ở 5.2. Luật (câu 3 ở mục 4):

1. OOM thật ở khung có tấm chạy thật: thả `R` ngay nếu cờ tắt, và mọi tấm lùi đặc.
2. Lần thử thứ `n` cách lần OOM trước `min(0,5 s × 2^(n−1), 8 s)`, theo đồng hồ của `crate::time`. Dùng lại hằng `T_RETRY_MIN`,
   `T_RETRY_MAX`, `N_RETRY_MAX` của `gpu/effect_budget.rs`, không thêm số mới.
3. Lần thử là khung kế tiếp được xin sau hạn. Engine **không** tự xin khung để thử.
4. Sau 6 lần hỏng liên tiếp, chỉ thử lại khi ngân sách, cỡ cửa sổ hoặc GPU đổi.
5. `n` về 0 khi tấm đã **mờ thật** ít nhất 8 giây không OOM, tính từ khung thử sạch đầu tiên. Về 0 ngay sau một khung sạch thì máy thiếu bộ
   nhớ sẽ nháy mỗi 0,5 giây. Thời gian chờ ở nền đặc không tính: từ `n = 5` hạn chờ đã là 8 giây, nên tính cả nó thì `n` về 0 trước mỗi
   lần thử và trần 6 lần của luật 4 không bao giờ tới.
6. Khung thử bỏ qua số khung chờ của `R` (`RETRY_AFTER_FRAMES = 8`). Số đó chỉ giảm ở khung muốn `R`, nên không bỏ qua thì tám khung
   đầu sau hạn vẫn lùi.

Bị sổ từ chối (không phải OOM thật) không vào luật này: tấm lùi ở khung đó và khung sau thử lại bình thường.

## 3. Các bước

### 3.1 Điều kiện vào

- #379 đã merge vào `main`. Ngày 2026-12-26 trên máy chủ: chưa, còn là bản nháp.
- `h2` (định dạng target), `h3` (pipeline mờ theo định dạng): **chưa làm** (`WP-BACKDROP-HALF-FLOAT-STEPS.md`). Trước đây bị chặn bởi tag
  Beta, nay làm được ngay. `h3` cần `h2`, không cần #379.
- `bl5`: phần vẽ pass mờ đã ở `main` (`WP-BLUR.md` 11.6). Còn thiếu `NodeEffects` và bộ đếm pass, chờ #379.
- `L-b5`: hàm mặt nạ đã ở `main`. Còn thiếu phần lùi có hình của lớp, chờ #379. Chỉ `bb6` cần.
- `bk0`: D-1 làm trong `bb1`, D-5 làm đầu `bb7`. D-3 thay bằng bộ đo của `bb4`. D-4 không cần vì chỉ đọc từ `R`.

### 3.2 Bảng bước

Mười bước, `bb0`–`bb9`, mỗi bước một PR, cộng bước độc lập `bb-os` (1.3). Trừ `bb-os`, chưa bước nào trước `bb9` đổi API công khai hay đổi ảnh của ứng dụng hiện có.

| Bước | Việc | Test chính | Đột biến phải bị bắt | Xong khi | Cần |
|---|---|---|---|---|---|
| **bb0** | PR ADR theo mục 4 | kiểm tài liệu | — | chủ dự án duyệt câu chữ | — |
| **bb1** | D-1 trước: chép hộp con đúng byte. Rồi kế hoạch pass: cắt pass gốc tại mỗi tấm, `Copy` có gốc đích, cờ tiếp nối (`bk4` rút gọn, chỉ gốc `R`) | kế hoạch một đoạn bằng bản cũ; chép hộp con đúng byte ở hai định dạng | PK-23 | 0 đổi bộ đếm ở khung không tấm | #379 |
| **bb2** | `R` theo khung cho cửa sổ và offscreen (bảng 2.1), thả theo giờ | cờ tắt vẫn có `R` khi có tấm; khung lỗi rồi khung sau; đổi cỡ; `PostMultiplied` thiếu chỗ; ba ca không bỏ `R` giữa khung; tấm ẩn không cấp `R`; hạn mức viewport về như cũ; đứng yên 1 giây thì 0 byte và 0 khung | PK-14, 28, 29; BB-1..BB-4, BB-8, BB-9 | khung không tấm cùng byte, cùng bộ đếm với trước | #379; câu 4, 5 đã duyệt |
| **bb3** | Nền đặc của **tấm trơn** cho mọi ca lùi, hạng, trần 8, đường vẽ mới cho tấm trong viewport, `backdrops` | mỗi hàng lùi của 1.2 một test ảnh; 9 tấm; tấm trong viewport không chiếm hạng | PK-11, 13; BB-5 | mọi hàng lùi xanh với tấm trơn | bb1, bb2; câu 6 đã duyệt |
| **bb4** | Bộ đo: cảnh, F qua blit, khung đầu mở menu, cặp sai số của card, bộ đọc log, `MAX_TIMED_PASSES` 16 → 32 | bộ đọc log có test, từ chối log thiếu ô | mỗi ô log một đột biến | chạy khô được trên home1 | #379 |
| **bb5** | Tấm trơn mờ thật ở gốc, có opacity, clip chữ nhật (`bk6`) | ảnh GPU trong khoảng của tham chiếu CPU; tấm đứng yên khi nền trượt; mép cửa sổ; có và không có clip cho cùng pixel | PK-2, 4, 5, 6, 9, 10, 21, 22, 25 | G-K2 xanh **và lượt RTX (3.5) đạt trước khi merge** | bb3, bb4, `bl5`, `h3` |
| **bb6** | Nội dung cho ca chạy **và** ca lùi, opacity cả nhóm, clip bo góc (3.3); kiểu `BackdropPanel` còn `pub(crate)` | opacity 0, 0,5, 1; chữ và ảnh trong tấm; nội dung trong tấm ở viewport; target nội dung bị từ chối; từ chối viewport/tấm lồng; tấm vắt qua góc bo của `ClipGroup` | PK-3; BB-6, BB-10 | ảnh chạy và ảnh lùi có cùng nội dung | bb5, `L-b5`; câu 7, 8 đã duyệt |
| **bb7** | D-5 trước: pass 4 mẫu cắt đôi bằng từng byte pass liền. Rồi gốc 4 mẫu (`Msaa::X4`, `Auto`): cắt pass, ghi mẫu đồng nhất | path phía sau tấm; tấm đồng nhất giữ nguyên biên | PK-24, 31 | ảnh biên sẵn cho chủ dự án | bb6 |
| **bb8** | Ngân sách, luật sau OOM (2.4), mất GPU; ngẫu nhiên; kit đột biến gộp | thang bậc 1–1/8; sáu luật của 2.4 với đồng hồ giả; 500 cảnh GPU, 20.000 kế hoạch CPU | BB-7, BB-11, BB-12 và chạy lại toàn bộ danh sách | 0 đột biến sống sót | bb6; câu 3 đã duyệt |
| **bb9** | Công khai: API 1.1, `SDK.md`, ghi chú phát hành, CODEMAP, ví dụ menu | doctest; `Effect`/lớp vẫn không lộ | — | điều kiện 3.6 | bb0, bb7, bb8 |

Đột biến mới:

- **BB-1** `draw_to_surface` chỉ nhìn cờ. **BB-2** khung không tấm vẫn đi F khi `R` còn giữ. **BB-3** bỏ hạn 1 giây.
- **BB-4** cấu hình lại bề mặt khi mở tấm. **BB-5** tấm trong viewport bị bỏ. **BB-6** nội dung có viewport được nhận rồi mất.
- **BB-7** sau OOM thật vẫn thử mờ ở khung kế tiếp. **BB-8** `settle_window_scene` chỉ nhìn cờ. **BB-9** đếm cả tấm ẩn khi hỏi có cần `R`.
- **BB-10** nhân độ phủ clip vào kết quả ghi thay. **BB-11** một khung sạch, hoặc thời gian chờ ở nền đặc, đưa `n` về 0. **BB-12** giữ chờ 8 khung của `R` sau hạn.

### 3.3 Tấm trong clip bo góc

Lệnh ghép chạy thật **ghi thay**, không trộn. Mặt nạ clip bo góc có sẵn (`fs_clipped`, `gpu/clip.wgsl`) nhân màu ra với độ phủ `c`.
Ghép hai thứ đó thì nền ở góc clip bị xoá thành đen trong suốt. `bb6` thêm biến thể riêng của `fs_backdrop`:

`out_c = c · out + (1 − c) · B`, với `B` đọc từ bản chép nền.

`c = 0` trả đúng `B`, `c = 1` trả đúng `out`. Biến thể `fs_backdrop_solid` trộn src-over nên dùng `fs_clipped` như các lệnh khác. Trước
`bb6`, tấm trong clip bo góc lùi đặc.

### 3.4 Song song và phần bỏ khỏi đường găng

- `bb0`, `bb4`, `h2`, `h3` chạy cùng mọi bước. `bb1` ∥ `bb2` (khác tệp chính). `bb7` ∥ `bb8`.
- **Đường găng: 6 bước mã nối tiếp:** `bb2 → bb3 → bb5 → bb6 → (bb7 hoặc bb8) → bb9`. `h2 → h3` phải xong trước `bb5`.
- Lượt RTX nằm ở nhánh `bb5`, trước khi merge, vì ADR 0019 mục 12.6 buộc vậy. Trượt thì biết sớm, chưa tốn `bb6`–`bb9`.

| Bỏ | Vì sao an toàn | Trở lại khi |
|---|---|---|
| `L-b6`, `bl8`, phần lồng của `bk8` | API từ chối viewport/tấm trong nội dung; tấm trong viewport lùi đặc | mở API lớp |
| `L-b8`, `bl9`, `bk10` (damage từng vùng) | khung có tấm và khung kế tiếp luôn vẽ đủ | bật damage cho khung có tấm |
| `bl6` (`DropShadow`) | `BackdropPanel` không nhận hiệu ứng nội dung | mở `Effect` |
| `L-b7`, `bl7`, `bk9` bản đủ | dùng thang bậc thuần đã có của `bk3`; `bb8` thử phần dùng tới | mở API lớp |
| `L-b9`, `L-b10`, `bl10`, `bl11`, `bk11` (`B_eff`) | thay bằng luật 2.4 | trước khi mở API lớp |
| `L-b11`–`b13`, `bl12`–`bl14`, `bk12`–`bk14` | `bb4`, `bb8` làm bản hẹp cho đúng tổ hợp công khai | mở API lớp/`Effect` |
| `gl*`, `rf*` | hạt, viền sáng, khúc xạ không có trong API | WP riêng |

Các bước này là **nợ còn nguyên**, không phải bỏ hẳn. Chúng vẫn chặn việc mở `Effect` và `LayerPrimitive`.

### 3.5 Cổng đo, đăng ký trước

Trượt R-1 hoặc R-2: **không merge `bb5`**, mở lại ADR 0019. Trượt cổng khác: **không công khai**. Không nới số nào.

**home1 (tất định):**

- H-1: cảnh không tấm, trước và sau mỗi bước: cùng sha256 ảnh, cùng số pass, batch, buffer, byte, pipeline.
- H-2: byte `R`, bản chép và target mờ bằng đúng mô hình. Sau 1 giây đứng yên: 0 byte `R`.
- H-3: ảnh GPU nằm trong khoảng 8 bit của tham chiếu CPU ở mọi pixel-kênh (G-K2). Ở opacity 1 kiểm khoảng của **từng pass**; khoảng
  cộng dồn cả chuỗi chỉ là cổng ở opacity 0,75 (ADR 0019 12.6).

**RTX 5060, đúng một lượt trên nhánh `bb5`, Vulkan và DX12, 1080p và 1440p (4K chỉ báo số).** Mỗi ô: 200 khung sau 5 khung khởi động. Chỉ được
chạy lại khi bộ đọc log từ chối log; số xấu không phải lý do chạy lại.

| Cổng | Đo | Ngưỡng |
|---|---|---|
| R-0 | cặp sai số đọc và ghi sRGB/half-float của card, đo **trước** R-1 | có số cho cả hai backend |
| R-1 | sai số ảnh ở opacity 0,75 và 1, target mờ 8 bit **và** `Rgba16Float`; khoảng như H-3 | `Rgba16Float`: ≤ 3 mã khi `d = 1`, ≤ 8 mã khi `d > 1`; khoảng rộng ≤ 24 mã. 8 bit chỉ báo số |
| R-2 | bốn bảng phủ kín trừ cảnh nền tương ứng (N-K1), timestamp GPU, gồm chép nền, đoạn cắt và chép `R` | ≤ 1,5 ms (1080p), ≤ 2,5 ms (1440p), **p95** |
| R-3 | khung không tấm, trước và sau, xen kẽ ABBA | chênh p50 ≤ nhiễu A/A của cùng lượt |
| R-4 | F qua chép và F qua blit so với D, không tấm mờ | ≤ 0,3 ms p50 ở 1440p; báo thêm p95 |
| R-5 | cảnh #154: một menu 320×400, bán kính 10 và 16; một modal 640×480 (tấm trơn) | chỉ báo số |
| R-6 | khung đầu mở menu (cấp `R` và pipeline) | chỉ báo p50 và lớn nhất; trên 8 ms thì hỏi chủ dự án |

R-2 dùng p95 vì ADR 0019 mục 6 đặt ngân sách theo p95. Bản trước của kế hoạch ghi p50, tức là nới cổng.

### 3.6 Điều kiện công khai

1. H-1..H-3 và R-0..R-4 đạt; 0 đột biến sống sót.
2. Kiểm tay trên cửa sổ Windows thật, cờ damage tắt: mở/đóng menu, kéo cỡ, đổi scale, thu nhỏ rồi mở lại, mất GPU. Tấm **mờ thật**
   (`backdrops == 1`), không nháy.
3. Chủ dự án xem ảnh menu, modal và biên MSAA (Q-K15).
4. PR ADR của `bb0` đã merge.
5. Rustdoc ghi rõ Experimental. Web, Android, Apple: chỉ ghi "biên dịch được, chưa chạy thử".

## 4. Câu ADR phải sửa

`bb0` là PR gồm tệp này và ADR đã sửa đúng tám câu dưới cùng các câu trỏ đi kèm (cuối mục), cho chủ dự án duyệt. Mỗi ADR thêm một dòng lịch sử. Mã của một bước chỉ merge khi câu nó dựa vào đã
duyệt (cột "Cần" ở 3.2).

**Câu 1. ADR 0019 mục 9, "Phụ thuộc kỹ thuật không đổi", điểm (5).**

- Cũ: "(5) WP-BACKDROP cần chuỗi mờ (WP-BLUR) và `R` cho backdrop ở gốc cấp cao nhất (K6; E-D3/WP-SCENE);"
- Mới: "(5) WP-BACKDROP cần chuỗi mờ (WP-BLUR `bl5`) và `R` cho backdrop ở gốc cấp cao nhất (K6; E-D3/WP-SCENE); bản cơ bản (tấm ở gốc,
  `BackdropPanel`) được công khai trước phần còn lại của WP-LAYER, WP-BLUR và trước WP-GLASS (chủ dự án, 2026-12-26);"

**Câu 2. ADR 0019 mục 4.4, hai trường của `BackdropFilter`.**

- Cũ: "`pub noise: f32,          // biên độ hạt [0, 1]`" và "`pub highlight: f32,      // độ sáng viền trong [0, 1]; 0 = không viền`"
- Mới: "`pub(crate) noise: f32,   // biên độ hạt [0, 1]; công khai khi WP-GLASS vẽ được`" và
  "`pub(crate) highlight: f32, // độ sáng viền trong [0, 1]; 0 = không viền; công khai khi WP-GLASS vẽ được`"
- Thêm một gạch ngay sau khối mã: "`glass`, `with_noise`, `with_highlight` cũng `pub(crate)` tới lúc đó. Trước khi `LayerPrimitive` công khai, đường công khai
  duy nhất là `DisplayList::push_backdrop(BackdropPanel)`."

**Câu 3. ADR 0019 mục 8.2, bảng "Phân công WP", hàng `WP-BACKDROP, WP-REFRACT`, cột Phạm vi.**

- Cũ: "Không cài lại; target mới (bản chép/mờ backdrop, vùng thu nới) đi qua cùng `B_eff`"
- Mới: "Không cài lại; target mới (bản chép/mờ backdrop, vùng thu nới) đi qua cùng `B_eff`. Riêng bản cơ bản công khai trước `B_eff`: sau OOM
  thật ở khung có backdrop chạy, mọi backdrop lùi màu đặc; lần thử `n` cách lần OOM trước `T_RETRY(n) = min(0,5 s × 2^(n−1), 8 s)` theo
  đồng hồ, ở khung kế tiếp được xin sau hạn (không hẹn đánh thức, khác ADR 0015 QĐ-15); sau `N_RETRY_MAX = 6` lần hỏng liên tiếp chỉ thử
  khi ngân sách, cỡ cửa sổ hoặc device đổi; `n` về 0 khi backdrop đã chạy thật ít nhất 8 s không OOM, tính từ khung thử sạch đầu tiên (thời
  gian chờ ở màu lùi không tính). `B_eff` thay luật này trước khi `LayerPrimitive` công khai"

**Câu 4. ADR 0015 QĐ-9 (quy tắc tồn tại của `R`).**

- Cũ: "với `K_SCENE = 60` khung (đề xuất, chưa đo) để không tạo/thả `R` liên tục khi một bảng kính hiện/ẩn."
- Mới: "với `K_SCENE = 60` khung (đề xuất, chưa đo) để không tạo/thả `R` liên tục khi một bảng kính hiện/ẩn. Khi cờ damage rendering tắt, `R`
  cũng hết được muốn sau `T_SCENE = 1 s` (đề xuất, chưa đo) kể từ khung đọc cảnh cuối; vòng lặp sự kiện thức một lần để thả, không vẽ lại."

**Câu 5. ADR 0017 QĐ-9.1.**

- Cũ: "`K_SCENE = 60` khung là số đề xuất của ADR 0015, chưa đo, chốt bằng đo."
- Mới: "`K_SCENE = 60` khung là số đề xuất của ADR 0015, chưa đo, chốt bằng đo; khi cờ tắt còn hạn `T_SCENE = 1 s` của ADR 0015 QĐ-9
  (cũng đề xuất, chưa đo), mốc nào đến trước thì áp dụng."
- Cũ (hàng của bảng "bỏ `R`"): "Tắt cờ damage rendering, **và** không còn pass đọc cảnh trong `K_SCENE` khung gần nhất (sửa bởi ADR 0015
  mục 9.2, điểm 2b)"
- Mới: "Tắt cờ damage rendering, **và** đã hết `K_SCENE` khung hoặc hết `T_SCENE` kể từ pass đọc cảnh cuối, mốc nào đến trước (sửa bởi ADR 0015
  mục 9.2, điểm 2b, và ADR 0015 QĐ-9, sửa 22)"
- Thêm một hàng vào bảng đó: "Cờ tắt và khung có backdrop chạy gặp OOM thật | Backdrop lùi tới hạn thử lại (ADR 0019 mục 8.2), nên không ai đọc
  `R`"

**Câu 6. ADR 0019 QĐ-5 và QĐ-8, backdrop trong viewport.**

- QĐ-5, gạch "Chọn đường và `R`", thêm vào cuối: "Bản cơ bản (`BackdropPanel`) chưa chạy backdrop trong viewport: nó dùng phương án lùi, không tính
  là pass đọc cảnh và không chiếm hạng của `MAX_BACKDROPS`, tới khi WP-BACKDROP `bk8` xong."
- QĐ-8, hàng `Backdrop`, cột "Khi nào lùi". Cũ: "**Mọi backdrop:** vượt `MAX_BACKDROPS`; thiếu tài nguyên sau bậc `1/8`". Mới: "**Mọi backdrop:** vượt
  `MAX_BACKDROPS`; thiếu tài nguyên sau bậc `1/8`; đang chờ thử lại sau OOM thật (8.2). **Trong viewport, tới khi `bk8` xong:** luôn lùi"

**Câu 7. ADR 0019 QĐ-9 bảng 1, thêm một hàng.**

- Mới: "`BackdropPanel::new`: `rect` không hữu hạn hoặc rộng/cao `<= 0`; màu không hữu hạn (như hàng `BackdropFilter`); nội dung có viewport hoặc
  tấm khác, kể cả qua `Clip`/`Segment` | `Error::InvalidEffect`. Hai ca nội dung được nới thành `Ok` khi engine vẽ được lớp lồng"

**Câu 8. ADR 0019 QĐ-3 bước 4, pass ghép của lớp có `Backdrop`, điểm (2).**

- Cũ: "ghi; scissor = hộp hình ∩ clip tổ tiên."
- Mới: "ghi; scissor = hộp hình ∩ clip tổ tiên. Clip tổ tiên bo góc có độ phủ `c`: ghi `c · out + (1 − c) · B`, không nhân `c` vào `out`."

**Câu trỏ đi kèm (không thêm quyết định, chỉ để các chỗ khác không trái tám câu trên):**

- Câu 3: ADR 0019 QĐ-9 bảng 2 (b) và ADR 0015 QĐ-15 nói engine tự hẹn khung `QualityRetry`; cả hai thêm ngoại lệ trỏ về 8.2.
- Câu 4, 5: `T_SCENE` vào danh sách số chưa đo của ADR 0015 và ADR 0017. ADR 0017 QĐ-9.1, hàng "Lỗi scope" của bảng "→ Cũ", trừ ca OOM
  thật đã có hàng riêng ở bảng "bỏ `R`".
- Câu 1: ADR 0019 QĐ-3, gạch "Gốc 4 mẫu", ghi ảnh được xem ở `bk8` và M-V3 trước khi công khai. Bản cơ bản công khai trước hai mốc đó, nên
  chủ dự án xem ảnh ở `bb7` (điều kiện 3 của 3.6).
- Câu 2: 4.4 trỏ tới phác thảo chữ ký ở 1.1.

**Không cần sửa:**

- ADR 0019 mục 12.6 "Thời điểm": tag đã có, nên câu đó đã thoả.
- ADR 0019 mục 9 "**Không** công khai kiểu mà engine chưa vẽ được…": được tôn trọng.
- ADR 0017 QĐ-9.2: đã cho cờ tắt và có backdrop đi F, và cho khung đổi cỡ thử cấp `R`.

Ngoài ADR, `bb0` ghi quyết định mới vào hàng Q-K1 của `WP-BACKDROP.md` và sửa C-K7, R-K7 đã cũ.

## 5. Rủi ro và quyết định

### 5.1 Rủi ro

| Rủi ro | Giảm bằng |
|---|---|
| Khựng ở khung mở menu đầu tiên (cấp `R`, tạo pipeline) | R-6; nếu lớn, tạo pipeline sớm là việc thêm |
| Nền động phía sau menu mở làm khung đắt liên tục | ghi trong rustdoc; R-2 là trần |
| 33 MB `R` ở 4K vượt ngân sách của máy yếu | lùi đặc, có test; `R` tính trong `ResourceBudget` |
| Mở menu làm giảm hạn mức viewport, viewport rảnh bị đuổi | chỉ đăng ký khi cần, hủy ngay khi thả; test ở `bb2` |
| Cửa sổ đứng yên sau OOM giữ nền đặc tới khung kế tiếp | ảnh vẫn đúng; đổi lại engine không tự vẽ khi thiếu bộ nhớ |
| Tấm đang lùi vẫn cần target nội dung, nên vẫn có thể OOM | vòng lặp đã dừng tự vẽ khi lỗi lặp lại (`surface_stalled`); `bb8` thử ca này |
| Quên `fallback` với `tint` trong suốt cho nền đen | rustdoc của trường; ví dụ menu đặt `tint` |
| `h2`, `h3`, `bl5`, `L-b5` chậm | `bb1`–`bb4` làm trước được |
| Câu ADR duyệt chậm chặn `bb2` | gửi `bb0` trước; viết mã song song, chỉ chờ lúc merge |
| Số blit và chép đo trên đích giả, không gồm present | kiểm tay 3.6; R-4 |
| Lượt RTX đo tấm trơn, chưa có target nội dung và clip bo góc (`bb6`) | thêm một target và một pass vẽ, giống lớp thường; byte và số pass kiểm trên home1 |
| Chỉ RTX 5060 được đo; Intel, AMD, di động chưa | Experimental; nêu rõ trong ghi chú phát hành |

### 5.2 Quyết định

Chủ dự án giao Opus quyết các câu kỹ thuật (2026-12-26). Không còn câu nào chờ trả lời, trừ việc duyệt chữ ADR ở mục 4.

1. **Dùng `push_backdrop(BackdropPanel)`, không chờ API lớp.**
   - API lớp phải vẽ đúng mọi tổ hợp: lồng, damage, `B_eff`. Nó kéo lại `L-b6`–`L-b13` và `bl6`–`bl14`.
   - Kiểu tấm hẹp chỉ cho dựng tổ hợp engine đã vẽ đúng, nên hợp với luật "không công khai thứ chưa vẽ được".
   - Không mất đường lui: khi API lớp mở, hàm này giữ nguyên và chỉ là lối tắt.
2. **Hoãn nối `B_eff`: đồng ý.**
   - `B_eff` cần khung thử lại của `L-b9`, tức cần cả `L-b8`. Nó tìm mức ngân sách vừa đủ cho nhiều lớp.
   - Ở đây có nhiều nhất 8 tấm và luôn có nền đặc đúng, nên bật hoặc tắt cả nhóm là đủ.
   - `B_eff` vẫn bắt buộc trước khi mở API lớp.
3. **Luật chờ 60 khung: bác, thay bằng chờ theo thời gian (2.4).**
   - ADR 0015 QĐ-15 đã quy định `T_RETRY` "theo đồng hồ thật, không theo số khung".
   - 60 khung là 0,4 giây ở 144 Hz, nhưng dài vô hạn khi cửa sổ đứng yên.
   - Hằng 0,5 giây, 8 giây và 6 lần đã có trong ADR và trong mã. Khi `B_eff` thay vào, nhịp thử không đổi.
4. **Câu "merge trước tag Beta": bỏ.** Tag đã phát hành.

Ảnh menu, modal và biên MSAA sẽ gửi chủ dự án xem ở 3.6, trước `bb9`.

## 6. Kết quả soát 2026-12-26

Bản `e81d986d` **chưa đạt**. Bản này sửa các điểm sau và **đạt để giao việc**. Soát bằng đọc mã, ADR, log và chạy lại mô hình byte; không chạy
cargo.

| Lỗi của bản trước | Sửa ở |
|---|---|
| Tấm trong clip bo góc sẽ xoá nền ở góc clip | 3.3, câu 8, BB-10 |
| Khung có tấm bị lỗi vẫn để `R` Hợp lệ khi cờ tắt (`settle_window_scene`) | 2.1, BB-8 |
| Không nói cách biết trước khung có tấm nào đọc cảnh; `backdrop_count` đếm cả tấm ẩn | 2.1, BB-9 |
| Ghi hạn đánh thức thả `R` là "đã có"; mã chỉ có hạn của pool | 2.1 |
| Không nêu việc đăng ký `R` chia lại hạn mức viewport | 2.1, 5.1 |
| Chờ sau OOM tính theo khung, trái ADR 0015 QĐ-15; bỏ sót chờ 8 khung của `R` | 2.4, câu 3, BB-7, BB-11, BB-12 |
| R-2 dùng p50 thay p95; R-1 thiếu hai định dạng, trần mã, cổng từng pass và phép đo sai số card | 3.5 |
| `bb3` hứa vẽ nội dung khi chưa có bước nào vẽ nó | `bb3` chỉ tấm trơn, nội dung ở `bb6` |
| `bb3` thiếu phụ thuộc `bb1`; `bb2`, `bb3`, `bb6`, `bb8` không chờ câu ADR chúng dựa vào | 3.2 |
| D-1, D-5 là điều kiện vào nhưng không bước nào nhận | `bb1`, `bb7` |
| Thiếu ba câu ADR: viewport, lỗi của `BackdropPanel::new`, clip bo góc | câu 6, 7, 8 |
| Ba chỗ còn chờ tag Beta | đầu tệp, 3.2, 3.6, mục 4 |

**Kiểm thêm ở `bb0`:** đã đọc ui#154 và đối chiếu ở 1.3; thiếu tín hiệu "tắt hiệu ứng trong suốt", thêm bước `bb-os`. Câu 5 viết lại hàng bỏ `R` để rõ là
mốc nào đến trước (chữ cũ đọc được thành phải hết cả hai mốc). #379 trên máy chủ chưa merge.

**Soát PR `bb0` (2026-12-26):** luật 5 của 2.4 và câu 3 cũ tính 8 giây từ lần OOM cuối, nên thời gian chờ tự xoá bộ đếm và trần 6 lần vô hiệu; đã
sửa. Thêm các câu trỏ ở cuối mục 4.
