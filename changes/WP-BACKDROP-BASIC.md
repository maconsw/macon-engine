# WP-BACKDROP-BASIC: công khai mờ nền cơ bản

- **Trạng thái:** kế hoạch, chờ duyệt. Chưa có mã. Viết 2026-12-26 trên cây `aef04b39` (cây gộp Layer, #379).
- **Nguồn quyết định:** chủ dự án, 2026-12-26: "đồng ý, mở mờ nền cơ bản trước". Đổi Q-K1 của `WP-BACKDROP.md` (cũ: đợi `gl6`).
- **Có:** mờ nền, bão hoà, độ sáng, màu phủ, bo góc, clip, opacity. **Chưa có:** khúc xạ, hạt, viền sáng.
- **Đích:** menu và bảng nổi của macon-ui#154 (bán kính 10–16, phủ 50–60 %, tự về nền đặc khi không làm được), **mờ thật trên
  cửa sổ thật**. macon-engine#489 (Mica/Acrylic của hệ điều hành) là việc khác.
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
    /// Color used when the blur cannot run; always drawn opaque. `None`: `tint` with alpha 1.
    pub fallback: Option<Color>,
    // `noise`, `highlight`: pub(crate), not drawn yet.
}

/// A rounded panel with a blurred background and its own content. **Experimental.**
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropPanel { /* private */ }

impl BackdropPanel {
    /// Fails with [`Error::InvalidEffect`] when `rect` or a color is not finite, or when `content` holds a viewport
    /// or another panel. Push those after this panel instead.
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
- **Cho #154:** `BackdropFilter::css(10.0..=16.0)` với `tint` alpha 0,5–0,6. Viền 1 px là một `RectPrimitive` trong nội dung.
  Bóng ngoài đẩy **trước** tấm. Khi người dùng tắt hiệu ứng trong suốt của hệ, macon-ui tự vẽ nền đặc.
- **Mở rộng sau không phá:** hạt và viền sáng thêm bằng `with_noise`, `with_highlight` và mở hai trường đang `pub(crate)`; kiểu đã
  `#[non_exhaustive]`. Cho phép viewport/tấm lồng sau này chỉ là nới lỗi thành `Ok`. Khi API lớp mở, `push_backdrop` giữ nguyên.
- **Vì sao từ chối viewport và tấm lồng trong nội dung:** bộ vẽ hôm nay **bỏ** chúng khỏi nội dung lớp (`Nesting::draws`,
  `gpu/layer_bounds.rs:72`; vẽ được ở `L-b6`). Mất nội dung im lặng là không chấp nhận được. Cách thay: đẩy viewport hay menu con
  **sau** tấm, ở gốc. Hình, chữ, ảnh, path, nhóm quad, ô 3D, clip, segment đều được.

### 1.2 Ca chạy thật và ca lùi

| Ca | Kết quả |
|---|---|
| Tấm ở gốc cửa sổ hoặc offscreen, kể cả trong `ClipGroup` (chữ nhật, bo góc) và segment | Mờ thật |
| Hai tấm chồng nhau ở gốc (menu con trên menu) | Mờ thật; tấm sau thấy tấm trước |
| Đang kéo đổi cỡ cửa sổ | Mờ thật nếu cấp được `R` cỡ mới (Q-K13) |
| Tấm ngoài màn hình, hoặc opacity 0 | Không vẽ, không tính vào 8, không giữ `R` |
| Tấm nằm trong nội dung viewport | Nền đặc, nội dung vẫn vẽ |
| Từ tấm thứ 9 | Nền đặc |
| Không cấp được `R`; thiếu bộ nhớ sau bậc 1/8; vượt cạnh texture; vừa OOM thật | Nền đặc |

- Nền đặc nghĩa là: đúng hình bo góc, đúng clip, đúng opacity, nội dung đủ. Không bao giờ mất tấm.
- **"Bề mặt không cho" không còn là ca lùi trên cửa sổ:** bề mặt thiếu `COPY_DST` thì dùng đường blit đã có.
- **Ứng dụng biết đã lùi:** `FrameStats::backdrops` nhỏ hơn số tấm thấy được đã đẩy; `effects_skipped` tăng 1 mỗi tấm lùi. Ứng dụng
  không cần phản ứng, ảnh đã đúng.

## 2. Cửa sổ thật

### 2.1 Đã có và còn thiếu

`WP-BACKDROP.md` (C-K7, R-K7) viết rằng cửa sổ chưa có `R`. Điều đó **đã cũ**: PR #454 đưa `R` vào cửa sổ sau cờ nội bộ
`damage_rendering` (tắt), gồm chép, blit và bề mặt `PostMultiplied` (`gpu/scene_output.rs`). Phần còn thiếu:

| Chỗ | Hôm nay | Phải thành |
|---|---|---|
| `scene_output.rs` `draw_to_surface`, `begin_window_scene` | rẽ theo cờ | rẽ theo cờ **hoặc** khung có tấm |
| `retained.rs` `begin_frame` | `scene_reads = false` cứng | số tấm > 0 |
| `retained.rs` `link` | đăng ký sổ khi cờ bật | đăng ký cả khi khung đọc cảnh |
| `retained/policy.rs` `select` | đổi cỡ luôn đi D | khung có tấm thử cấp `R` cỡ mới |
| `draw.rs` `debug_assert!` "không cờ thì không `R`" | nổ khi `R` còn giữ | cho phép `R` Cũ khi cờ tắt |
| `K_SCENE = 60` khung | cửa sổ đứng yên thì giữ `R` mãi | thêm hạn 1 giây (2.3) |

### 2.2 Quy tắc

- Khung có tấm: vẽ toàn khung lên `R` (đường F), rồi chép hoặc blit ra bề mặt. Khung ngay sau khung có tấm cũng coi là hỏng toàn bộ.
  Vì vậy không cần tính damage theo vùng thu của tấm.
- Khung không có tấm, cờ tắt: đi D **ngay**, kể cả khi `R` còn giữ.
- Không cấu hình lại bề mặt để xin `COPY_DST` khi mở menu: việc đó có thể khựng hoặc nháy. Dùng blit.
- `R` cấp **trước** khi dựng khung và không bị bỏ giữa khung khi còn tấm đọc nó (Q-K14).

### 2.3 Giá

| Khoản | Số | Nguồn |
|---|---|---|
| `R` | 8,3 MB (1080p), 14,7 MB (1440p), 33,2 MB (4K) | 4 byte mỗi pixel; đo cấp thật 8,8–8,9 và 33,4–33,5 MB |
| Menu 320×400 dp, bán kính 10 / 16, scale 1 | 1,40 / 1,59 MB | mô hình `WP-BACKDROP-model` |
| Menu đó, bán kính 16, scale 2 | 3,06 MB | như trên |
| Modal 640×480 dp, bán kính 16 | 3,25 MB | như trên |
| Vẽ qua `R` thay vì thẳng, RTX 5060 | +0,04 tới +0,06 ms (1080p), +0,09 tới +0,19 ms (4K), p50 | `gpu-ed4-matrix.log`, đường chép, không gồm present |
| Blit so với chép, RTX 5060 | chênh trong ±0,03 ms ở 1280×800 và 1440p | `gpu-ed4a-window-scene.log`, đường P |
| Riêng ba pass mờ, bốn bảng phủ kín, RTX 5060 | 0,20 ms (1080p, σ 24), 0,30 ms (1440p, σ 24) | ADR 0019 mục 12.3 |

- Lời giao việc nêu khoảng 0,3 ms cho đường qua `R`. Log trên cho hiệu nhỏ hơn. Tôi không tìm thấy nguồn của 0,3 ms nên giữ nó làm **trần dè
  dặt**, chưa coi là số đo.
- Bảng chưa gồm target nội dung của tấm (tối đa 4 byte mỗi pixel của tấm) và attachment MSAA.
- **Khung không có tấm không tốn gì:** cùng byte ảnh, cùng số pass, cùng bộ đếm, 0 byte `R`, 0 pipeline mới. Ngoại lệ có hạn: sau khi
  đóng menu, `R` còn giữ tới 60 khung **hoặc 1 giây**, tuỳ mốc nào đến trước. Khi cửa sổ đứng yên, engine tự thức đúng một lần để thả
  (`maintenance_deadline` đã có), không vẽ lại.
- Khi menu mở, mọi khung vẽ đủ. Con trỏ nhấp nháy hay terminal đang chạy phía sau đều trả giá F cộng chuỗi mờ mỗi khung.

## 3. Các bước

### 3.1 Điều kiện vào

#379 đã merge. `L-b5` (mặt nạ hình), `bl5` (chuỗi mờ `Down/H/V`), `h2`, `h3` (bộ lọc và sai số half-float) đã merge. `bk0` D-1 (chép hộp con đúng
byte) và D-5 (cắt pass 4 mẫu) có kết quả. `bk0` D-4 không cần: chỉ đọc từ `R`.

### 3.2 Bảng bước

Mười bước, `bb0`–`bb9`, mỗi bước một PR. Chưa bước nào trước `bb9` đổi API công khai hay đổi ảnh của ứng dụng hiện có.

| Bước | Việc | Test chính | Đột biến phải bị bắt | Xong khi | Cần |
|---|---|---|---|---|---|
| **bb0** | PR ADR theo mục 4 | kiểm tài liệu | — | chủ dự án duyệt câu chữ | — |
| **bb1** | Kế hoạch pass: cắt pass gốc tại mỗi tấm, `Copy` có gốc đích, cờ tiếp nối (`bk4` rút gọn, chỉ gốc `R`) | kế hoạch một đoạn bằng bản cũ; chép hộp con đúng byte | PK-23 | 0 đổi bộ đếm ở khung không tấm | #379, D-1 |
| **bb2** | `R` theo khung cho cửa sổ và offscreen (bảng 2.1), thả theo giờ | cờ tắt vẫn có `R` khi có tấm; đổi cỡ; ba ca không bỏ `R` giữa khung; đứng yên 1 giây thì 0 byte | PK-14, 28, 29; BB-1..BB-4 | khung không tấm cùng byte, cùng bộ đếm với trước | #379 |
| **bb3** | Nền đặc cho **mọi** ca lùi, hạng, trần 8, tấm trong viewport, `backdrops` | mỗi hàng lùi của 1.2 một test ảnh; 9 tấm | PK-11, 13; BB-5 | mọi hàng lùi xanh | bb2 |
| **bb4** | Bộ đo: cảnh, bộ đọc log, `MAX_TIMED_PASSES` 16 → 32 | bộ đọc log có test, từ chối log thiếu ô | mỗi ô log một đột biến | chạy khô được trên home1 | #379 |
| **bb5** | Tấm trơn mờ thật ở gốc, có opacity (`bk6`) | ảnh GPU trong khoảng của tham chiếu CPU; tấm đứng yên khi nền trượt; mép cửa sổ | PK-2, 4, 5, 6, 9, 10, 21, 22, 25 | G-K2 xanh **và lượt RTX (3.5) đạt trước khi merge** | bb1, bb3, bb4, `bl5`, `h2`, `h3`, tag Beta |
| **bb6** | Nội dung, opacity cả nhóm, clip bo góc; kiểu `BackdropPanel` còn `pub(crate)` | opacity 0, 0,5, 1; chữ và ảnh trong tấm; từ chối viewport/tấm lồng | PK-3; BB-6 | ảnh chạy và ảnh lùi có cùng nội dung | bb5, `L-b5` |
| **bb7** | Gốc 4 mẫu (`Msaa::X4`, `Auto`): cắt pass, ghi mẫu đồng nhất | path phía sau tấm; tấm đồng nhất giữ nguyên biên | PK-24, 31 | ảnh biên sẵn cho chủ dự án | bb6, D-5 |
| **bb8** | Ngân sách, OOM thật, mất GPU; ngẫu nhiên; kit đột biến gộp | thang bậc 1–1/8; OOM rồi khung sau lùi; 500 cảnh GPU, 20.000 kế hoạch CPU | BB-7 và chạy lại toàn bộ danh sách | 0 đột biến sống sót | bb6 |
| **bb9** | Công khai: API 1.1, `SDK.md`, ghi chú phát hành, CODEMAP, ví dụ menu | doctest; `Effect`/lớp vẫn không lộ | — | điều kiện 3.6 | bb0, bb7, bb8 |

Đột biến mới: **BB-1** `draw_to_surface` chỉ nhìn cờ. **BB-2** khung không tấm vẫn đi F khi `R` còn giữ. **BB-3** bỏ hạn 1 giây.
**BB-4** cấu hình lại bề mặt khi mở tấm. **BB-5** tấm trong viewport bị bỏ. **BB-6** nội dung có viewport được nhận rồi mất.
**BB-7** sau OOM thật vẫn thử mờ ở khung kế tiếp.

### 3.3 Song song

- `bb0` và `bb4` chạy cùng mọi bước. `bb1` ∥ `bb2` (khác tệp chính). `bb7` ∥ `bb8`.
- **Đường găng: 6 bước mã nối tiếp:** `bb2 → bb3 → bb5 → bb6 → (bb7 hoặc bb8) → bb9`.
- Lượt RTX nằm ở nhánh `bb5`, trước khi merge, vì ADR 0019 mục 12.6 buộc vậy. Trượt thì biết sớm, chưa tốn `bb6`–`bb9`.

### 3.4 Bỏ khỏi đường găng

| Bỏ | Vì sao an toàn | Trở lại khi |
|---|---|---|
| `L-b6`, `bl8`, phần lồng của `bk8` | API từ chối viewport/tấm trong nội dung; tấm trong viewport lùi đặc | mở API lớp |
| `L-b8`, `bl9`, `bk10` (damage từng vùng) | khung có tấm và khung kế tiếp luôn vẽ đủ | bật damage cho khung có tấm |
| `bl6` (`DropShadow`) | `BackdropPanel` không nhận hiệu ứng nội dung | mở `Effect` |
| `L-b7`, `bl7`, `bk9` bản đủ | dùng thang bậc thuần đã có của `bk3`; `bb8` thử phần dùng tới | mở API lớp |
| `L-b9`, `L-b10`, `bl10`, `bl11`, `bk11` (`B_eff`) | thay bằng luật đơn giản ở mục 4, câu 3 | trước khi mở API lớp |
| `L-b11`–`b13`, `bl12`–`bl14`, `bk12`–`bk14` | `bb4`, `bb8` làm bản hẹp cho đúng tổ hợp công khai | mở API lớp/`Effect` |
| `gl*`, `rf*` | hạt, viền sáng, khúc xạ không có trong API | WP riêng |

Các bước này là **nợ còn nguyên**, không phải bỏ hẳn. Chúng vẫn chặn việc mở `Effect` và `LayerPrimitive`.

### 3.5 Cổng đo, đăng ký trước

Trượt R-1 hoặc R-2: **không merge `bb5`**, mở lại ADR 0019. Trượt cổng khác: **không công khai**. Không nới số nào.

**home1 (tất định):**

- H-1: cảnh không tấm, trước và sau mỗi bước: cùng sha256 ảnh, cùng số pass, batch, buffer, byte, pipeline.
- H-2: byte `R`, bản chép và target mờ bằng đúng mô hình. Sau 1 giây đứng yên: 0 byte `R`.
- H-3: ảnh GPU nằm trong khoảng 8 bit của tham chiếu CPU ở mọi pixel-kênh (G-K2).

**RTX 5060, đúng một lượt trên nhánh `bb5`, Vulkan và DX12, 1080p và 1440p (4K chỉ báo số):**

| Cổng | Đo | Ngưỡng |
|---|---|---|
| R-1 | sai số ảnh ở opacity 0,75 và 1, kèm cặp sai số sRGB/half-float của card | trong khoảng của tham chiếu (Q4, ADR 0019 12.6) |
| R-2 | bốn bảng phủ kín trừ cảnh nền tương ứng (N-K1) | ≤ 1,5 ms (1080p), ≤ 2,5 ms (1440p), p50 |
| R-3 | khung không tấm, trước và sau, xen kẽ ABBA | chênh p50 ≤ nhiễu A/A của cùng lượt |
| R-4 | F qua chép và F qua blit so với D, không tấm mờ | ≤ 0,3 ms p50 ở 1440p |
| R-5 | cảnh #154: một menu 320×400, bán kính 10 và 16; một modal 640×480 (tấm trơn) | chỉ báo số |
| R-6 | khung đầu mở menu (cấp `R` và pipeline) | chỉ báo p50 và lớn nhất; trên 8 ms thì hỏi chủ dự án |

### 3.6 Điều kiện công khai

1. H-1..H-3 và R-1..R-4 đạt; 0 đột biến sống sót.
2. Kiểm tay trên cửa sổ Windows thật, cờ damage tắt: mở/đóng menu, kéo cỡ, đổi scale, thu nhỏ rồi mở lại, mất GPU. Tấm **mờ thật**
   (`backdrops == 1`), không nháy.
3. Chủ dự án xem ảnh menu, modal và biên MSAA (Q-K15).
4. PR ADR của `bb0` đã merge. Tag Beta đã có.
5. Rustdoc ghi rõ Experimental. Web, Android, Apple: chỉ ghi "biên dịch được, chưa chạy thử".

## 4. Câu ADR phải sửa

Nhánh này **không** sửa ADR. `bb0` sửa đúng các câu dưới.

**Câu 1. ADR 0019 mục 9, "Phụ thuộc kỹ thuật không đổi", điểm (5).**

- Cũ: "(5) WP-BACKDROP cần chuỗi mờ (WP-BLUR) và `R` cho backdrop ở gốc cấp cao nhất (K6; E-D3/WP-SCENE);"
- Mới: "(5) WP-BACKDROP cần chuỗi mờ (WP-BLUR `bl5`) và `R` cho backdrop ở gốc cấp cao nhất (K6; E-D3/WP-SCENE); bản cơ bản (tấm ở gốc,
  `BackdropPanel`) được công khai trước phần còn lại của WP-LAYER, WP-BLUR và trước WP-GLASS (chủ dự án, 2026-12-26);"

**Câu 2. ADR 0019 mục 4.4, hai trường của `BackdropFilter`.**

- Cũ: "`pub noise: f32,          // biên độ hạt [0, 1]`" và "`pub highlight: f32,      // độ sáng viền trong [0, 1]; 0 = không viền`"
- Mới: "`pub(crate) noise: f32,   // biên độ hạt [0, 1]; công khai khi WP-GLASS vẽ được`" và
  "`pub(crate) highlight: f32, // độ sáng viền trong [0, 1]; công khai khi WP-GLASS vẽ được`"
- Thêm ngay sau: "`glass`, `with_noise`, `with_highlight` cũng `pub(crate)` tới lúc đó. Trước khi `LayerPrimitive` công khai, đường công khai
  duy nhất là `DisplayList::push_backdrop(BackdropPanel)`."

**Câu 3. ADR 0019 mục 8.2, bảng "Phân công WP", hàng `WP-BACKDROP, WP-REFRACT`, cột Phạm vi.**

- Cũ: "Không cài lại; target mới (bản chép/mờ backdrop, vùng thu nới) đi qua cùng `B_eff`"
- Mới: "Không cài lại; target mới (bản chép/mờ backdrop, vùng thu nới) đi qua cùng `B_eff`. Riêng bản cơ bản công khai trước `B_eff`: sau OOM
  thật ở khung có backdrop, mọi backdrop lùi màu đặc 60 khung rồi thử lại một lần; mỗi lần thử hỏng nhân đôi số khung chờ, tối đa 3.840;
  thử được thì về 60. `B_eff` thay luật này trước khi `LayerPrimitive` công khai"

**Câu 4. ADR 0015 QĐ-9 (quy tắc tồn tại của `R`).**

- Cũ: "với `K_SCENE = 60` khung (đề xuất, chưa đo) để không tạo/thả `R` liên tục khi một bảng kính hiện/ẩn."
- Mới: "với `K_SCENE = 60` khung (đề xuất, chưa đo) để không tạo/thả `R` liên tục khi một bảng kính hiện/ẩn. Khi cờ damage rendering tắt, `R`
  cũng hết được muốn sau `T_SCENE = 1 s` (đề xuất, chưa đo) kể từ khung đọc cảnh cuối; vòng lặp sự kiện thức một lần để thả, không vẽ lại."

**Câu 5. ADR 0017 QĐ-9.1.**

- Cũ: "`K_SCENE = 60` khung là số đề xuất của ADR 0015, chưa đo, chốt bằng đo."
- Mới: "`K_SCENE = 60` khung là số đề xuất của ADR 0015, chưa đo, chốt bằng đo; khi cờ tắt còn hạn `T_SCENE = 1 s` của ADR 0015 QĐ-9, mốc
  nào đến trước thì áp dụng."
- Cũ (hàng của bảng trạng thái): "Tắt cờ damage rendering, **và** không còn pass đọc cảnh trong `K_SCENE` khung gần nhất (sửa bởi ADR 0015
  mục 9.2, điểm 2b)"
- Mới: "Tắt cờ damage rendering, **và** không còn pass đọc cảnh trong `K_SCENE` khung gần nhất hoặc trong `T_SCENE` gần nhất (sửa bởi ADR 0015
  mục 9.2, điểm 2b)"

**Câu 6, chỉ khi chủ dự án đồng ý câu hỏi 3 ở mục 5.2. ADR 0019 mục 12.6, gạch "Thời điểm".**

- Cũ: "**Thời điểm:** mã nối vào bộ vẽ chỉ merge sau tag Beta."
- Mới: "**Thời điểm:** mã nối vào bộ vẽ được merge trước tag Beta khi chưa API công khai nào gọi tới nó; công khai chỉ sau tag Beta."

**Không cần sửa:** ADR 0019 mục 9 "**Không** công khai kiểu mà engine chưa vẽ được…" (được tôn trọng); ADR 0017 QĐ-9.2 đã cho cờ tắt và có
backdrop đi F. Ngoài ADR, `bb0` ghi quyết định mới vào hàng Q-K1 của `WP-BACKDROP.md` và sửa C-K7, R-K7 đã cũ.

## 5. Rủi ro và câu hỏi

### 5.1 Rủi ro

| Rủi ro | Giảm bằng |
|---|---|
| Khựng ở khung mở menu đầu tiên (cấp `R`, tạo pipeline) | R-6; nếu lớn, tạo pipeline sớm là việc thêm |
| Nền động phía sau menu mở làm khung đắt liên tục | ghi trong rustdoc; R-2 là trần |
| 33 MB `R` ở 4K vượt ngân sách của máy yếu | lùi đặc, có test; `R` tính trong `ResourceBudget` |
| `bl5`, `h2`, `h3`, `L-b5` chậm | `bb1`–`bb3` làm trước được |
| Số blit và chép đo trên đích giả, không gồm present | kiểm tay 3.6; R-4 |
| Lượt RTX đo tấm trơn, chưa có target nội dung (`bb6`) | thêm một target và một pass vẽ, giống lớp thường (N-1/N-2 của #379, đang đo); byte và số pass kiểm trên home1 |
| Chỉ RTX 5060 được đo; Intel, AMD, di động chưa | Experimental; nêu rõ trong ghi chú phát hành |

### 5.2 Câu cần chủ dự án

1. **Dùng `push_backdrop(BackdropPanel)` thay vì chờ API lớp?** Khuyến nghị: **đồng ý**. Chờ thì kéo lại `L-b6`–`L-b13` và `bl6`–`bl14`.
2. **Hoãn `B_eff`, dùng luật chờ 60 khung ở mục 4 câu 3?** Khuyến nghị: **đồng ý**. `B_eff` là hạng mục chủ dự án từng ghi bắt buộc cho
   WP-LAYER/WP-BLUR; nó vẫn bắt buộc trước khi mở API lớp.
3. **Cho merge `bb5`–`bb8` trước tag Beta?** ADR hiện buộc chờ tag. Khuyến nghị: **đồng ý** (câu 6): trước `bb9` ứng dụng không gọi tới
   được mã này, và điều kiện đo RTX giữ nguyên. Không đồng ý thì đường găng đứng ở `bb5` tới khi có tag.

Ảnh menu, modal và biên MSAA sẽ gửi chủ dự án xem ở 3.6, trước `bb9`.
