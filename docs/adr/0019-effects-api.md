# ADR 0019 — API hiệu ứng công khai: paint, bóng, lớp và hiệu ứng lớp

- **Trạng thái:** **Chấp nhận — 2026-12-14.** Chủ dự án chấp nhận Q1–Q24 (mục 10) theo cột khuyến nghị, gồm các câu đã đề xuất duyệt trước đó (Q1, Q2, Q6, Q10, Q12, Q14, Q15, Q18, Q21, Q22). Nguồn: chủ dự án trả lời trong phiên PM, 2026-12-14. M-25: hạ ngân sách sau OOM thật ghi vào WP-LAYER/WP-BLUR theo chủ dự án (8.2). **Quyết định của chủ dự án 2026-12-14 (sửa 8):** chấp nhận M-5, M-7, M-9 (đã ghi vào ADR 0017 QĐ-8) và cơ chế `B_eff` của 8.2 (hệ số hạ chỉ có hiệu lực sau nghiệm thu thực tế); Q1 chốt: MSAA/PATH đi trước WP-LAYER/WP-BLUR, Beta không trễ vì Blur (mục 9). Chữ ký vẫn là đề xuất cho tới khi từng WP freeze: **không** chữ ký nào được freeze cùng ADR này, mọi chữ ký Rust trong ADR này là **đề xuất**. Các tham số số (ms, MiB, `MAX_*`, preset `glass`, `α`, …) vẫn là **đề xuất, chưa đo** (mục 6, 8.1).
- **Ngày:** 2026-12-14
- **Phạm vi:**
  - API công khai để ứng dụng (và macon-ui) yêu cầu: tô gradient cho hình chữ nhật, bóng ngoài/bóng trong giải tích của hình chữ nhật bo góc, lớp (`Primitive::Layer`) với độ mờ cả nhóm và danh sách hiệu ứng (`Blur`, `DropShadow`, `Backdrop`, `ColorMatrix`, `Noise`, `Refraction`), preset kính `BackdropFilter::glass(..)`.
  - Với mỗi kiểu: chữ ký đề xuất, ngữ nghĩa (đơn vị dp, quy ước σ), giới hạn, lỗi, **phương án lùi bắt buộc** (ADR 0015 QĐ-6, QĐ-10, QĐ-15), bộ đếm, nhóm API theo ADR 0018 QĐ-13, ví dụ dùng.
  - **Ngoài phạm vi:** cài đặt GPU (pass, shader, pool, kế hoạch pass: ADR 0015 QĐ-7..QĐ-15 và các WP của `ENGINE-FX-PLAN`), `render_to_texture` (ADR 0013 4.3, xem Q21), bản đồ dịch chuyển bằng texture cho `Refraction` (`with_displacement`, hoãn: QĐ-7, Q23), clip bo góc/path cho `ClipGroup`, biến đổi hình học (transform), hiệu ứng tuỳ biến do ứng dụng viết shader, và `Primitive::Path`. Path (tô, nét, `Paint` trên path, lỗi lúc vẽ) được mô tả ở kế hoạch `changes/WP-PATH.md` (3.1, 3.8, 3.15; chưa có mã): `PathPrimitive` theo mẫu `RectPrimitive` (`color` là màu lùi khi có `paint`); path không vẽ được thì bị bỏ và đếm `Diagnostics::paths_dropped`, gradient lùi về `color` thì đếm `effects_skipped`; offscreen trả `Error::Budget` khi thiếu ngân sách hoặc lưới quá lớn.
- **Liên quan:** ADR 0013 (Texture API, **Chấp nhận** 2026-12-14), ADR 0015 (hợp đồng tài nguyên GPU và hạ tầng đích vẽ dùng chung, **Chấp nhận** 2026-12-14), ADR 0017 (Retained UI và Incremental Rendering, **Chấp nhận** 2026-12-13), PR #101 (E-D1: `Primitive::Segment`, `SegmentKey`, `MAX_SEGMENT_DEPTH`, kẹp độ sâu lúc dựng; **đã merge** vào `main` ở `4254b50`, QĐ-3 và QĐ-4 dựa trên nó), ADR 0018 (Web platform, **Chấp nhận** 2026-12-14; đã merge vào `main` qua PR #100 ở `0ca9067`, văn bản trùng bản `9c2e8f5` đã đọc lúc soạn).
- **Số hiệu:** 0019. ADR 0015 (phạm vi, dòng "API hiệu ứng công khai là ADR sau (kế hoạch PM gọi là ADR 0018)") và ADR 0013 mục 4.3 ("ENGINE-FX-PLAN của PM gọi là ADR 0018") nhắc ADR này bằng số cũ 0018; số 0018 đã cấp cho ADR Web platform (PR #100), bản ADR 0018 ghi số 0019 giữ cho ADR này. Xem mục 11, mâu thuẫn M-1.
- **Nguồn kế hoạch:** `ENGINE-FX-PLAN.md` của PM (ngoài repo, 2026-12-13): hàng ADR-FX (mục 4.0), mục 4.1–4.8, 5, 6, 8 (D-1..D-12).
- **Mốc mã đã đọc:** `main` tại `2e8abfa` (sửa 3: đối chiếu lại các dòng trích ở QĐ-9 bảng 2 và mục 8.1 trên `main` `0fd09a6`). Sửa 5: QĐ-3 (độ sâu), QĐ-4 và các chỗ nhắc E-D1 đối chiếu với `main` `4254b50` (PR #101 đã merge: `display_list.rs`, `gpu/draw.rs`, `changes/E-D1.md`); các dòng trích khác giữ mốc cũ. Đường dẫn không ghi gốc nằm trong `crates/macon-engine/src/`. macon-ui đọc ở `origin/main` `275cdd8` của repo macon-ui (chỉ đọc bằng `git show`/`git grep`, không biên dịch).
- Người viết **không** chạy cargo, GPU hay test nào để soạn ADR. Mọi khẳng định về hành vi là đọc mã. Mọi số ms/MiB ở đây là **ngân sách đề xuất** hoặc **số tính**, không phải số đo. Điều chưa kiểm ghi ở mục "Chưa kiểm".

---

## 1. Bối cảnh — hiện trạng (đã đọc mã ở `2e8abfa`)

### 1.1 Display list

- `Primitive` là `#[non_exhaustive]` với bốn biến thể `Rect`, `Text`, `Viewport`, `Clip` (`display_list.rs:290-301`). Tài liệu mô-đun ghi rõ "CHƯA hỗ trợ: … gradient, đổ bóng, clip bo góc/path, blur, độ trong suốt cho cả nhóm" (`display_list.rs:9-10`).
- `RectPrimitive` derive `Clone, Copy, PartialEq` và `#[non_exhaustive]` (`display_list.rs:53-54`), trường công khai `rect`, `fill: Color`, `corner_radius`, `border: Option<Border>` (`:55-64`). Hàm dựng `new`, `rounded`, `bordered` nhận và trả `self` theo giá trị (`:66-89`). Giá trị hiệu dụng được **kẹp**, NaN thành 0, không lỗi (`effective_corner_radius`, `effective_border_width`, `:96-105`).
- Tài liệu `RectPrimitive` hứa: "để thêm trường sau này (vd. `Paint` ở E5.6) không phá mã người dùng" (`display_list.rs:38-40`). Lời hứa này **chỉ đúng khi trường mới là `Copy`** (mục 1.2).
- `ClipGroup` dựng bằng `ClipGroup::new(shape, content) -> Result<Self, Error>`, kiểm hình và độ sâu lồng ngay khi dựng (`display_list.rs:215-246`), trần `MAX_CLIP_DEPTH = 16` (`:24`). Trường riêng tư, đọc bằng getter (`:207-213`, `:248-256`). `ClipShape` chỉ có `Rect`, cạnh cứng bằng scissor (`:188-194`).
- `DisplayList` derive `Clone, Default, PartialEq` (`display_list.rs:308`). Toạ độ trong `ClipGroup` là toạ độ của cha; toạ độ trong `ViewportPrimitive::content` là cục bộ (`:173`).
- Trong crate có `match` đầy đủ trên `Primitive` (vd. `DisplayList::has_text`, `display_list.rs:358-365`; `Gpu::add_list`, `gpu/draw.rs:198-322`): thêm biến thể phải sửa các chỗ này. `max_clip_depth` chỉ nhìn `Primitive::Clip`, các biến thể khác cho 0 (`display_list.rs:346-355`).
- Không có transform trong display list: dp đổi sang pixel vật lý bằng cách nhân `scale` (`gpu/instance.rs:36-40`; `gpu/target.rs:5-7` làm tròn lên kích thước).
- `Primitive::Image` (ADR 0013 QĐ-7) **chưa** có trên `main`. `Primitive::Segment` và `SegmentKey` (ADR 0017 QĐ-7) có trên `main` từ PR #101 (E-D1, merge ở `4254b50`); QĐ-3 (độ sâu) và QĐ-4 (khoá cache) dựa trên chúng. Các ý khác của mục 1.1 và số dòng của chúng mô tả `2e8abfa`, trước E-D1: trên `4254b50`, `Primitive` có thêm biến thể `Segment` và các dòng của `display_list.rs` đã dời; chưa đối chiếu lại từng dòng trích của mục 1.1.

### 1.2 Paint và gradient

- `Paint` là enum công khai `#[non_exhaustive]` `{ Solid(Color), Linear(LinearGradient), Radial(RadialGradient) }`, derive `Clone, PartialEq`, **không `Copy`** (`graphics/gradient.rs:325-335`). Chưa primitive nào dùng.
- `LinearGradient`/`RadialGradient` derive `Clone, PartialEq` (`graphics/gradient.rs:174`, `:251`); bảng stop dùng `Arc<[..]>` (`:69-74`), nên `clone` rẻ (tăng bộ đếm tham chiếu, không cấp phát) nhưng **không** `Copy` được.
- Dựng gradient trả `Result<_, Error::InvalidGradient>` (`graphics/gradient.rs:184-209`, `:261-286`). Toạ độ gradient là dp (`:173`, `:250`). Trần `MAX_GRADIENT_STOPS = 32` (`:31`). Nội suy trong Linear RGB premultiplied (`:3-6`), có bộ nội suy chuẩn CPU `sample` (`:240-247`, `:317-322`).
- `Color` là sRGB, alpha thẳng, `Copy` (`geometry.rs:59-71`). `Point`, `Size`, `Rect` là `Copy` (`geometry.rs:4-23`).

### 1.3 Lỗi, chẩn đoán, số đo

- `Error` là `#[non_exhaustive]` (`error.rs:31-33`), có `InvalidClip` (`:53`), `InvalidGradient` (`:59`), `InvalidSize` (`:47`); **không** có biến thể cho hiệu ứng.
- `Diagnostics` là bộ đếm **cộng dồn từ khi tạo** (`resource.rs:84`), `Copy`, `#[non_exhaustive]` (`resource.rs:95-113`); hình bị bỏ vì ngân sách instance đếm `rects_dropped` và `over_budget` (`gpu/draw.rs:202-206`).
- `FrameStats` là số của **một** lần thử khung, `Copy`, `#[non_exhaustive]` (`profile.rs:157-168`), đã có `passes: u32` (`profile.rs:184`) và tiền lệ một bộ đếm có ở cả hai nơi với nghĩa "tính hiệu trong lần thử" (`buffers_created`, `profile.rs:189-191`). Đọc bằng `Context::frame_stats` (`runtime/context.rs:127`) và `OffscreenRenderer::last_frame_stats` (`offscreen.rs:227`).
- Đồng hồ: `runtime/time.rs` đã có trait `Clock` tách khỏi `Instant::now()` (`runtime/time.rs:4-17`); ADR 0018 QĐ-2 đặt `Instant` dùng chung ở đó.

### 1.4 Người dùng bên ngoài đang dựa vào `RectPrimitive: Copy`

- macon-ui `origin/main` `275cdd8`:
  - `crates/macon-ui/tests/engine_contract.rs:177-185`: gọi `plain.rounded(6.0)` (lấy `self` theo giá trị) rồi vẫn dùng `plain`, kèm chú thích "`RectPrimitive` là `Copy`: giá trị gốc không đổi"; `:190-211` dùng lại `base` nhiều lần.
  - Mã thư viện: `crates/macon-ui/src/widgets/tabs.rs:1130` `Primitive::Rect(r) => painter.rect(*r)` (chép ra khỏi tham chiếu).
  - Test: `crates/macon-ui/tests/canvas.rs:209`, `tests/scroll.rs:1351`, `tests/tabs.rs:348` (`Primitive::Rect(r) => … *r`).
- Trong engine: `tests/hardening_repro.rs:177-179`, `tests/hardening_repro2.rs:168-170`, `tests/qa_p5_budget.rs:167-169` đẩy cùng một `RectPrimitive` trong vòng lặp.
- Bỏ `Copy` làm các chỗ trên không biên dịch. Danh sách đầy đủ chỉ có khi biên dịch thử (**chưa kiểm**).

### 1.5 Ràng buộc kế thừa (không bàn lại)

| # | Ràng buộc | Nguồn |
|---|---|---|
| K1 | Một hạ tầng đích vẽ (`TargetPool` + `FramePlan`); mọi pass hiệu ứng đi qua nó, không đường vẽ riêng | ADR 0015 QĐ-7 |
| K2 | Bên trong engine: màu tuyến tính, alpha premultiplied, blend premultiplied | ADR 0015 QĐ-8 |
| K3 | Thiếu tài nguyên **mà sổ/pool biết trước khi cấp** thì hạ chất lượng, rồi phương án lùi, đếm `effects_degraded`/`effects_skipped`, khung không lỗi. Lỗi GPU **sau** cấp phát (OOM thật, validation, mất device) đi theo bảng lỗi khung của ADR 0015 QĐ-6 và ADR 0018 QĐ-9, **không** được hứa `Ok` (QĐ-9) | ADR 0015 nguyên tắc 4, QĐ-6, QĐ-10; ADR 0018 QĐ-9 |
| K4 | Phương án lùi tối thiểu: shadow ⇒ không bóng; blur lớp ⇒ nội dung không mờ; backdrop/glass ⇒ nền tint đặc cùng hình; refraction ⇒ glass không khúc xạ | ADR 0015 QĐ-6 |
| K5 | Bậc hạ chất lượng blur `1 → 1/2 → 1/4 → 1/8`; chất lượng thực tế ghi vào bản ghi khung và khoá cache; thử lại khi đến hạn | ADR 0015 QĐ-10, QĐ-15 |
| K6 | Backdrop đọc texture cảnh `R`; khung có backdrop và `a > 0` vẽ toàn khung | ADR 0015 QĐ-9 |
| K7 | Không compute shader cho hiệu ứng ở giai đoạn này | ADR 0015 QĐ-10, Q11 |
| K8 | Kiểu `wgpu`/`winit` không lộ ở API công khai; `runtime` không import `gpu` | CLAUDE.md mục 3; `tools/check_boundaries.py` |
| K9 | Mọi API công khai mới được xếp vào một nhóm (đồng bộ / bất đồng bộ / chỉ native); thứ liên quan kết quả GPU có hình dạng bất đồng bộ ngay từ đầu | ADR 0018 QĐ-13 |
| K10 | Mã mới không thêm `Instant::now`, `SystemTime`, `std::thread`, `pollster`, `std::fs`, `std::env`, `std::process` ngoài seam tương ứng; thời gian lấy từ `runtime::time` | ADR 0018 mục 3, QĐ-2 |
| K11 | Cổng CI chỉ dùng bộ đếm tất định; thời gian chỉ đo trên máy dev có giám sát | ADR 0017 QĐ-16 |
| K12 | Struct/enum công khai mới là `#[non_exhaustive]`, dựng bằng `new`/`with_*`; thêm biến thể/trường là cộng thêm; phá API đi theo chuỗi G0 | CLAUDE.md mục 3; ADR 0013 K12 |
| K13 | Texture của ứng dụng là `TextureHandle` với trạng thái `Pending/Ready/Failed`; `Failed` hay handle chết thì bỏ khi vẽ, không lỗi khung. **Hiện không hiệu ứng nào của ADR này dùng texture** (bản đồ dịch chuyển hoãn, QĐ-7); ràng buộc giữ cho lúc thêm lại | ADR 0013 QĐ-5, QĐ-6 |

---

## 2. Nguyên tắc

1. **Dữ liệu thuần, dựng đồng bộ.** Mọi kiểu ở đây là dữ liệu trong `DisplayList`; không có lời gọi nào chờ GPU. Lỗi chỉ ở bước dựng (dữ liệu sai về cấu trúc); giá trị số ngoài miền được **kẹp**, như `RectPrimitive` hôm nay.
2. **Một đơn vị: dp. Một quy ước độ mờ: σ.** Mọi khoảng cách là dp trong cùng hệ toạ độ của primitive; mọi độ mờ lưu bằng độ lệch chuẩn σ (dp). Quy đổi sang "bán kính blur" kiểu CSS chỉ ở hàm dựng có tên rõ (`css`).
3. **Mỗi hiệu ứng có phương án lùi xác định, có tài liệu, có test.** Phương án lùi là một phần của API, không phải chi tiết cài đặt.
4. **Không lộ cài đặt.** Không kiểu `wgpu`, không định dạng texture, không số pass, không tham số kernel trong API.
5. **Tất định.** Cùng display list, cùng scale, cùng ngân sách ⇒ cùng ảnh (trong dung sai của WP) và cùng bộ đếm. Nhiễu không dùng đồng hồ hay số ngẫu nhiên của hệ thống.

---

## 3. Quyết định

### QĐ-1 — Đơn vị, toạ độ, σ

- **Khoảng cách** (offset, spread, bevel, thickness, bán kính): dp, cùng hệ toạ độ với primitive chứa nó (toạ độ của cha với `RectPrimitive` và nội dung `Layer`; cục bộ trong viewport như hôm nay). Đổi sang pixel vật lý bằng `× scale`, **không làm tròn** (hình và bóng vẽ bằng SDF nên vị trí lẻ pixel hợp lệ, như `gpu/instance.rs:36-40`).
- **σ** (độ lệch chuẩn Gaussian): dp. `σ_px = σ_dp × scale`.
  - `σ_px < SIGMA_IDENTITY_PX` (đề xuất 0,25 px, chốt ở WP-BLUR bằng golden) ⇒ **bước làm mờ** bị bỏ (không pass mờ, không đếm `effects_skipped`). Chỉ `Blur` khi đó là phép đồng nhất hoàn toàn. Các hiệu ứng khác giữ phần còn lại: `DropShadow` vẫn là bóng sắc dịch `offset`; `Backdrop` vẫn áp bão hoà, độ sáng, tint, hạt; `BoxShadow` vẽ như bóng sắc (cạnh SDF khử răng cưa như hình), và một bóng sắc có `offset`/`spread` khác 0 vẫn nhìn thấy. Điều kiện duy nhất để bỏ một `BoxShadow` ở mục 4.2. **ĐỀ NGHỊ, chưa quyết (chờ quyết cùng `bl6` của WP-BLUR; tới khi đó câu chữ trên giữ nguyên hiệu lực):** đổi "`DropShadow` vẫn là bóng sắc dịch `offset`" thành "`DropShadow` vẫn là bóng sắc dịch `offset`, lấy mẫu song tuyến; khi `0 < σ_px < SIGMA_IDENTITY_PX`, trên mỗi trục phần lẻ pixel `r` của `offset` được thay bằng `m'(r, σ_px)` để ảnh không nhảy khi σ qua ngưỡng; σ = 0 hoặc `r = 0` thì không đổi". Công thức `m'` và số đo: `changes/WP-BLUR.md` 11.8.
  - σ kẹp vào `[0, MAX_EFFECT_SIGMA_DP]` (đề xuất 64 dp, Q17); NaN ⇒ 0.
  - **Trần pixel cho blur qua chuỗi hạ mẫu** (`Blur`, `DropShadow`, `Backdrop`): sau khi đổi sang pixel, `σ_px` kẹp tiếp vào `MAX_BLUR_SIGMA_PX` (hằng nội bộ, đề xuất 256 px = 64 dp ở scale 4, Q17), nên ở scale ≤ 4 không σ hợp lệ nào bị kẹp thêm. Kẹp là giới hạn, như kẹp σ theo dp: không lỗi, không đếm `effects_degraded`/`effects_skipped` (không phải thiếu tài nguyên, thử lại không đổi được gì), ghi vào rustdoc. `BoxShadow` tính giải tích, không qua chuỗi hạ mẫu, không chịu trần này. Cách chọn độ phân giải cho σ lớn ở QĐ-8.
  - Bán kính ảnh hưởng (để mở rộng biên) của một bước làm mờ là `3σ` ở dạng cơ sở; tầm thật ở pixel và cách cộng nhiều bước: QĐ-12.
- **Quy đổi CSS**, chỉ trong hàm dựng tên `css`: `box-shadow` và `drop-shadow()` dùng "blur radius" `b` với `σ = b / 2`; `filter: blur(r)` và `backdrop-filter: blur(r)` dùng `σ = r`. Hai quy ước khác nhau của CSS là lý do lưu σ thay vì "bán kính".
- **Gradient:** toạ độ `start`/`end`/`center`/`radius` là dp **cùng hệ toạ độ với `rect`** (tuyệt đối trong list), như `LinearGradient::sample` đang định nghĩa (`graphics/gradient.rs:236-247`), nên golden CPU hiện có dùng lại được. Phương án "tương đối với `rect`" để ở Q19.
- **Màu:** `Color` sRGB alpha thẳng ở API; bên trong tuyến tính premultiplied (K2).

### QĐ-2 — `RectPrimitive`: paint, bóng ngoài, bóng trong

**Vấn đề:** `Paint` không `Copy` (1.2) nhưng `RectPrimitive` là `Copy` và macon-ui dựa vào đó (1.4). Thêm trường `Paint` là **phá API**, trái lời hứa ở `display_list.rs:38-40`.

| | **(A) `RectPrimitive` bỏ `Copy`, thêm `paint: Option<Paint>`** | (B) Giữ `RectPrimitive: Copy`; gradient ở biến thể mới `Primitive::Fill(FillPrimitive)` | (C) Paint "intern": `PaintId` `Copy` tham chiếu bảng paint của list |
|---|---|---|---|
| API | Một kiểu hình chữ nhật; `with_paint` đúng tên kế hoạch | Hai cách vẽ cùng một hình; bóng/viền phải lặp lại ở kiểu mới | Thêm bảng paint, vòng đời id, lỗi id sai |
| Phá API | **Có**: mất `Copy` (sửa: thêm `.clone()`; test macon-ui 1.4) | Không | Không |
| Chi phí | `clone` rẻ (`Arc`, 1.2); kích thước `Primitive` có thể tăng (**chưa kiểm** `size_of`) | Không | Phức tạp nhất |

**Khuyến nghị (A)** (Q12), đi theo chuỗi G0 (thêm → chuyển người gọi → phá → bump `rev`; ADR 0013 K12) **trước Beta**, khi số người dùng còn là hai repo. Lý do: một kiểu duy nhất cho hình chữ nhật, bóng và viền gắn với hình; `clone` không cấp phát. (B) là phương án lùi nếu chủ dự án không muốn phá trước Beta.

Ngữ nghĩa:
- **`fill` giữ nguyên tên và kiểu** (`Color`). Khi `paint` là `None`, hình tô `fill` như hôm nay. Khi có `paint`, `fill` **không** được vẽ mà là **màu lùi** của paint (QĐ-8). `with_paint(Paint::Solid(c))` chuẩn hoá thành `fill = c`, `paint = None`, nên chỉ có một cách biểu diễn màu đặc.
- **Paint chỉ áp cho nền**; viền vẫn là `Border { width, color }`.
- **Bóng ngoài** (`shadow`): ngữ nghĩa CSS `box-shadow` không `inset`. Hình bóng là rect bo góc dịch `offset`, nới `spread` mỗi cạnh (âm thì co), bán kính `max(0, r + spread)` (CSS có công thức riêng khi `r < |spread|`; khác biệt này **chưa so**, ghi vào tài liệu), mờ Gaussian σ, màu `color`. Bóng **bị cắt bỏ trong vùng của chính hình** (không vẽ dưới hình), như CSS, nên hình nền trong suốt vẫn không thấy bóng của chính nó. Vẽ ngay trước nền của hình, cùng vị trí trong thứ tự vẽ.
- **Bóng trong** (`inner_shadow`): ngữ nghĩa CSS `inset`. Vẽ ngay sau hình, cắt theo vùng bên trong viền (không viền: cả hình); hình "lỗ" là rect co `spread`, bán kính `max(0, r − spread)`, dịch `offset`.
- **Đúng tối đa MỘT bóng ngoài và MỘT bóng trong mỗi hình** (`Option`, Q14). Nhiều bóng: thêm hình trong suốt chỉ mang bóng (ví dụ ở mục 5). Danh sách bóng (`with_shadows`) **không** thuộc ADR này; muốn thêm thì cần quyết định mới của chủ dự án.
- Tính **giải tích** trong shader, không texture (kế hoạch WP-SHADOW); không cần `Layer`.

### QĐ-3 — `Primitive::Layer(LayerPrimitive)`

- **Lớp** là một nhóm lệnh được vẽ như **một ảnh**, rồi ghép vào cha **một lần** với `opacity` (FX2, FX3). Lớp mang hình (`shape`, tuỳ chọn), danh sách hiệu ứng và gợi ý cache.
- **Nội dung:** `Arc<DisplayList>` (như `SegmentPrimitive` của ADR 0017 QĐ-7: dùng lại giữa các khung không clone, nhận "không đổi" bằng `Arc::ptr_eq` rồi `PartialEq`). Toạ độ nội dung là toạ độ của cha (như `ClipGroup`, khác viewport).
- **Hình (`shape`):** `LayerShape::RoundedRect { rect, radius }` (`#[non_exhaustive]`, về sau thêm squircle/path). Có hình thì: (1) nội dung bị cắt theo hình **có khử răng cưa** (mặt nạ SDF, áp như ở thứ tự dựng ảnh bên dưới, khác `ClipShape::Rect` cạnh cứng); (2) hình là vùng của backdrop/refraction (QĐ-5, QĐ-7). Không có hình thì vùng của lớp là **biên nội dung** (engine tính, hình chữ nhật, không bo) và nội dung không bị cắt. **`Backdrop` và `Refraction` bắt buộc có hình** (lỗi khi dựng, QĐ-9), như kế hoạch 4.5 ("trên lớp có hình"): vùng nền của chúng không được phụ thuộc vào nội dung.
- **Mặt nạ `M` của hình** (sửa 8, theo review Codex r5; nguồn duy nhất của `M` trong ADR này): `d(p)` là khoảng cách có dấu từ tâm pixel `p` vào tới mép hình (`d = −SDF(p)`, dp, dương bên trong), `d_px = d × scale`. Dạng tham chiếu: `M(p) = clamp(d_px(p) + 0,5, 0, 1)`, tức dải khử răng cưa là `d_px ∈ [−0,5 px, +0,5 px]`: `M = 1` khi `d_px ≥ 0,5`; `M = 0` khi `d_px ≤ −0,5`; ở giữa `M = d_px + 0,5`, nên tâm pixel nằm ngay **ngoài** mép (`−0,5 < d_px < 0`) vẫn có `0 < M < 0,5`. **Bất biến:** `M(p) = 0` khi và chỉ khi độ phủ của pixel bằng 0 (`d_px ≤ −0,5`); mọi phép theo hình (lấy mẫu tầng nền, khúc xạ QĐ-7, ghép QĐ-3 bước 4) xét theo `M`, **không** theo dấu của `d`. WP-LAYER được thay dạng dải (vd. smoothstep) nếu golden cần, với điều kiện giữ dải `[−0,5 px, +0,5 px]`, đơn điệu và bất biến trên.
- **Thứ tự dựng ảnh của lớp** (cố định, không phụ thuộc thứ tự trong danh sách hiệu ứng ngoài bước 3). Tầng nền `N` và ảnh nội dung `C` được giữ **riêng** tới bước 4; nội dung **không bao giờ** vẽ lên tầng nền:
  1. **Tầng nền (backdrop)** `N`: nếu lớp có `Backdrop` (và tuỳ chọn `Refraction`): thu những gì đã vẽ **phía sau** lớp trong cùng gốc backdrop (QĐ-5) vào target tạm (pass đầu của chuỗi mờ đọc thẳng gốc; sửa 12: trước đây "chép vùng thu nếu gốc không phải `R`", nay không chép vùng thu ở gốc nào, QĐ-5), hạ mẫu và làm mờ σ trên target tạm riêng của backdrop (độ phân giải `d` theo QĐ-8). Các phép theo từng pixel của `BackdropFilter` (bão hoà, độ sáng, tint, hạt, viền sáng) và độ lệch của `Refraction` được tính khi lấy mẫu `N` ở bước 4, không cần target riêng. Không có `Backdrop` ⇒ không có tầng nền lọc: công thức bước 4 đặt `N := B` (nền gốc, không đổi), không target. **Không** đặt `N` trong suốt: với công thức bước 4, `N = 0` sẽ xoá nền gốc trong hình.
  2. **Nội dung** `C`: vẽ vào **target nội dung** riêng của lớp, khởi đầu trong suốt, rồi cắt theo hình nếu có: `C = M × nội dung` với `M` là mặt nạ SDF của hình (không hình thì `M = 1`). Phép nhân `M` được làm khi `C` được đọc lần đầu (pass bộ lọc đầu tiên, hoặc pass ghép nếu không có bộ lọc), không cần pass riêng. Lớp không có nội dung (tấm kính trơn) ⇒ `C` trong suốt, không target.
  3. **Bộ lọc nội dung** (`Blur`, `ColorMatrix`, `DropShadow`, `Noise`) áp lần lượt **theo thứ tự danh sách** lên `C` (ping-pong giữa target nội dung và một target tạm cùng cỡ), cho `C'` (vd. `[Blur, DropShadow]` là bóng của nội dung đã mờ). `N` **không** là đầu vào của bước này, nên bộ lọc nội dung không bao giờ chạm tầng nền. `ColorMatrix`/`Noise` ở cuối danh sách được gộp vào bước 4 (QĐ-6) nhưng vẫn chỉ áp lên `C'`. Kết quả bộ lọc (mép mờ, bóng) được phép tràn ra ngoài hình, trong lề hiệu ứng; không cắt lại theo hình.
  4. **Ghép** (sửa 6, theo review Codex r3: bản trước ghi `L = C' over (M × N)` rồi blend src-over `L × opacity` lên cha; vì `N` lấy từ chính nền `B` của cha, nền bị chồng hai lần khi alpha của nền < 1). Ký hiệu, mọi đại lượng là RGBA **tuyến tính premultiplied** tại cùng một pixel của target cha (K2):
     - `B`: **nền gốc**, pixel của target cha ngay trước khi ghép lớp (những gì đã vẽ phía sau trong cùng gốc backdrop, QĐ-5); alpha bất kỳ trong `[0, 1]` (target lớp/viewport lồng khởi đầu trong suốt; đích offscreen có alpha, ADR 0015).
     - `N`: tầng nền đã lọc (bước 1; với `Refraction` là `N_Δ` của QĐ-7). Không có `Backdrop` ⇒ `N := B`. `Backdrop` lùi ⇒ `N := F`, màu lùi đặc (QĐ-5, QĐ-8).
     - `M ∈ [0, 1]`: mặt nạ SDF có khử răng cưa của hình, định nghĩa ở "Mặt nạ `M` của hình" trên (không hình ⇒ `M = 1`). `o ∈ [0, 1]`: `opacity` đã kẹp. `C'`: ảnh nội dung sau bước 3, alpha `a_C'`.

     **Công thức duy nhất** (mọi lớp ghép qua target, mọi alpha của `B` và `N`, mọi `M`, `o`, `C'`):

     `out = (1 − o) · B + o · (C' + (1 − a_C') · (M · N + (1 − M) · B))`

     Đọc là: trong vùng hình, tầng nền đã lọc **thay** nền gốc theo tỷ lệ `M` (nội suy `M · N + (1 − M) · B`, **không** phải `N over B`); `C'` phủ src-over lên nền đó; `opacity` nội suy giữa nền gốc `B` và kết quả. `out` được **ghi** (thay) vào target cha; **không** blend thêm lên `B`. Ghép xong là cắt theo clip của tổ tiên (scissor).
     - **Bất biến "lọc đồng nhất không đổi pixel":** `N = B` ⇒ `M · N + (1 − M) · B = B` với mọi `M`, nên `out = (o · C') over B`; thêm `C' = 0` ⇒ `out = B` với mọi `M`, mọi `o`, mọi alpha của `B`. Ca của review (tính tay): `B = N = (0, 0, 0, 0,5)`, `M = 1`, `o = 1`, `C' = 0` ⇒ `out = (0, 0, 0, 0,5)`; công thức cũ cho `N over B`, alpha `0,5 + (1 − 0,5) · 0,5 = 0,75`. Các ca số khác ở X19.
     - **Dạng tương đương cho cài đặt:** `out = S + (1 − A) · B` với `S = o · (C' + (1 − a_C') · M · N)` và `A = o · (a_C' + (1 − a_C') · M)`. Kênh alpha của `S` là `o · (a_C' + (1 − a_C') · M · a_N)`, **khác** `A` khi `a_N < 1` và `M > 0`. Blend src-over của pipeline dùng **cùng một** alpha nguồn cho hệ số nền và cho kênh alpha ghi ra, nên không biểu diễn được công thức này: đó là lý do pass ghép đọc `B` trong shader (dưới đây). (Dual-source blending làm được, nhưng theo hiểu biết của người viết là tính năng tuỳ chọn của WebGPU, chưa kiểm; không dựa vào.)
     - **Rút gọn khi `N` đục:** `a_N = 1` ở mọi pixel có `M > 0` ⇒ `M · N + (1 − M) · B = (M · N) over B` và `out = (o · (C' over (M · N))) over B`, trùng công thức src-over cũ. Hai trường hợp dùng rút gọn này, blend src-over premultiplied thường, **không** cần bản chụp `B̂`: (i) lớp **không** có `Backdrop` (`N := B` ⇒ `out = (o · C') over B`, đúng ghép nhóm thường); (ii) `Backdrop` lùi (`N := F`, `F` đặc theo QĐ-5). Lớp có `Backdrop` **chạy thật** thì không dùng rút gọn: alpha của `N` chỉ biết trên GPU (nền trong suốt một phần ở target lồng, ở đích offscreen, ở mép vùng thu).
     - **Pass ghép của lớp có `Backdrop` chạy thật** (cách thực hiện bắt buộc; chi tiết pipeline do WP-BACKDROP chọn): (1) **bản chụp `B̂`**: phần target cha trong hộp pixel của hình ∩ clip tổ tiên ∩ đích, độ phân giải đầy đủ, cùng định dạng, chép (`PassWork::Copy`, ADR 0015 QĐ-7) **trước** pass ghép. Target cha không đổi giữa lúc thu (bước 1) và lúc ghép (nội dung lớp vẽ vào target riêng), nên `B̂` đúng là `B`. Mọi gốc (`R`, lớp, viewport): thêm một pass chép và một target tạm cỡ hộp hình, vì không pass nào vừa đọc vừa ghi cùng target (ADR 0015 QĐ-7). Sửa 12 (2026-12-22, WP-BACKDROP Q-K7): trước đây gốc không phải `R` dùng bản chép vùng thu của QĐ-5 làm `B̂`; nay bản chép đó không còn, `B̂` luôn là bản chép hộp hình. (2) **Trong hộp hình:** pipeline **tắt blend** (ghi thay), fragment đọc `B` từ `B̂` đúng texel (không lọc), đọc `N`, `C'`, `M`, tính `out`, ghi; scissor = hộp hình ∩ clip tổ tiên. Clip tổ tiên bo góc có độ phủ `c`: ghi `c · out + (1 − c) · B`, không nhân `c` vào `out`. (3) **Ngoài hộp hình** (phần `C'` tràn ra: bóng, mép mờ): `M = 0` nên `out = (o · C') over B`, vẽ bằng blend src-over thường, không cần `B̂`. Cài đặt được phép cho `B̂` phủ cả vùng ghi và dùng một pipeline tắt blend cho cả hai phần (cùng kết quả). **Cấm** blend src-over `N`, hay ảnh chứa `N`, lên chính `B` (đột biến bị X19 bắt).
     - **Gốc 4 mẫu (MSAA)**, sửa 12 (2026-12-22; chủ dự án quyết 2026-12-21 cho V1, WP-BACKDROP Q-K15 (a)): trước đây ADR không nói tới gốc nhiều mẫu. Backdrop đọc nền **đã resolve** và pass ghép ghi **cùng** `out` lên mọi mẫu của pixel trong vùng ghép (hộp hình ∩ clip tổ tiên ∩ đích). **Giới hạn (ghi vào rustdoc và SDK):** trong vùng ghép, độ phủ theo từng mẫu của nền bị mất, nên primitive vẽ **sau** backdrop có biên cắt qua pixel đã có biên khử răng cưa thì trộn với giá trị đã resolve. Ca tính tay: nền 4 mẫu `[0, 0, 1, 1]`, backdrop đồng nhất, primitive sau phủ hai mẫu đầu bằng 1 ⇒ resolve 0,75, không có backdrop ⇒ 1 (lệch 0,25). Ca này có oracle riêng; ngoài vùng ghép ảnh vẫn đúng từng byte so với ảnh không có lớp (phần `C'` tràn ra ngoài hình so theo oracle riêng của nó, kế hoạch I-K17). Ảnh của ca này được xem ở bước `bk8` và M-V3 **trước** khi công khai (bản cơ bản `BackdropPanel`, sửa 18: chủ dự án xem ảnh ở bước `bb7` của `changes/WP-BACKDROP-BASIC.md`, trước khi công khai nó); viền không đạt thì dừng và thử riêng phương án ghép bằng hai lần blend, so cùng oracle; không nới golden. Không làm `B̂` 4 mẫu theo mặc định.
  - Hệ quả: `DropShadow` của nội dung đổ **lên** tầng nền (nằm trong `C'`, dưới nội dung, trên nền đã thay); `Blur` làm mờ nội dung mà không làm mờ thêm tầng nền (tầng nền chỉ mờ theo σ của `Backdrop`). Không có bộ lọc nội dung thì `C' = M × nội dung`; so với "vẽ nội dung lên tầng nền đã lọc rồi nội suy với `B` theo `M` một lần" chỉ khác ở dải khử răng cưa của mép hình (`0 < M < 1`): ở `M = 1` cả hai là `nội dung over N`, ở `M = 0` cả hai là `B` (trước `opacity`).
  - Số target của lớp (tất định, góp vào `targets_created`): target nội dung khi có nội dung; thêm một target tạm khi có bộ lọc nội dung chạy thành pass riêng; các target thu/mờ của backdrop khi có `Backdrop`; thêm target `B̂` khi lớp có `Backdrop` chạy thật, ở mọi gốc (bước 4; sửa 12: trước đây chỉ khi gốc là `R`). Cỡ chính xác và việc dùng lại target giữa các bước do `FramePlan` quyết (ADR 0015 QĐ-7), test đặt giá trị cho cảnh mẫu (X7, X12).
- **Clip của tổ tiên** chỉ áp ở bước 4 (như CSS: nội dung ngoài clip vẫn góp vào blur ở mép). Vùng target của lớp = biên `paint` của lớp (QĐ-12) **giao** với (clip tổ tiên ∩ đích) nới bằng lề **đối xứng** của cùng chuỗi (QĐ-12); nên một danh sách cuộn dài trong lớp mờ không tạo target lớn hơn vùng thấy cộng lề.
- **Lề hiệu ứng** (biên, damage, culling, cỡ cache và vùng thu): **chỉ** tính bằng hàm chung `effect_chain_bounds` của QĐ-12, **cộng dồn** tuần tự theo thứ tự danh sách (không lấy lề lớn nhất). Không chỗ nào khác được tự cộng `3σ` hay `offset`.
- **Lớp không cần target** (vẽ thẳng vào cha, kết quả như vẽ nội dung trực tiếp) khi và chỉ khi `opacity == 1`, không hiệu ứng, và không có hình hoặc hình là chữ nhật bán kính 0 trùng lưới pixel (đổi thành scissor). Quy tắc tất định, nên `targets_created` dự đoán được.
- **`opacity == 0`** ⇒ lớp không vẽ, không pass, không đếm `effects_skipped` (không phải lùi). Lớp **rỗng** (không nội dung **và** không hình) hoặc có vùng (sau lề hiệu ứng) nằm ngoài đích ⇒ không target (bộ đếm `layers_culled`). Lớp có hình mà không có nội dung (tấm kính trơn) **không** rỗng.
- **Lồng và độ sâu** (sửa theo nhận xét P1-2 của chủ dự án, 2026-12-14: bản trước chỉ đi xuyên `Clip`, bỏ sót `Primitive::Segment`, nên `Layer → Segment → Layer` lồng gián tiếp vượt được `MAX_LAYER_DEPTH`. Sửa 5: viết lại theo E-D1 **đã merge** ở `4254b50`; bản sửa 3 viết trên `46b1913` của PR #101, khi độ sâu segment còn kiểm **lúc vẽ**, nay không còn đúng).
  - **Hiện trạng trên `main` `4254b50`** (đọc mã, chưa chạy; `changes/E-D1.md` mục 2 "Trần độ sâu lồng, kẹp LÚC DỰNG"):
    - **Một trần lồng chung, kẹp lúc dựng.** `MAX_SEGMENT_DEPTH = 64` (`display_list.rs:67`, tài liệu `:30-66`) là trần độ sâu của **mọi** "lệnh lồng": `Segment`, `Clip` và `Viewport` **tính chung** một độ sâu; lệnh lồng nằm thẳng trong list có độ sâu 1, trong nội dung một lệnh lồng độ sâu `d` có độ sâu `d + 1`; nội dung viewport **không** tính lại từ 0. Điểm duy nhất định nghĩa quy tắc là `Primitive::nesting` (`:460-474`). Mỗi `DisplayList` lưu `depth` (luôn `<= MAX_SEGMENT_DEPTH`) và `too_deep`.
    - **Kẹp ở `DisplayList::push`**, đường **duy nhất** thêm lệnh (mọi `push_*` gọi nó, `:597-613`): lệnh vừa thêm làm list sâu hơn trần thì **chính lệnh đó được giữ**: `push` gọi `primitive.limit_content(MAX_SEGMENT_DEPTH - 1)` rồi vẫn thêm nó vào list (`:608-612`). Bên trong nó, mọi lệnh lồng ở độ sâu `MAX_SEGMENT_DEPTH + 1` (tính từ list đang dựng) bị bỏ cùng toàn bộ nội dung (`Primitive::limit_content`, `:476-496`; `DisplayList::limit_depth`, `:658-682`; segment dùng `Arc::make_mut`), không lỗi, không panic. Mỗi lệnh bị bỏ ở độ sâu đó cộng 1 vào `too_deep` của list trực tiếp chứa nó; các tầng sâu hơn bên trong nó bị bỏ theo, không đếm. Tài liệu của `MAX_SEGMENT_DEPTH` (`:40`) gọi lệnh bị đếm là "lệnh ngoài cùng vượt trần", nghĩa là ngoài cùng **trong số các lệnh vượt trần**, không phải lệnh vừa thêm. Trong một chuỗi lồng, phần bị bỏ là đầu **trong** (sâu) của chuỗi (sửa 7, theo review Codex r4; đối chiếu lại mã `display_list.rs` trên nhánh này, trùng `main` `4254b50` ở các dòng trích). Bộ vẽ **không** kiểm độ sâu: `add_list` cộng `too_deep` của mỗi list nó duyệt vào `Diagnostics::nested_too_deep` mỗi lần vẽ (`gpu/draw.rs:246-251`, `resource.rs:117`). `ViewportPrimitive::content` vẫn công khai (`display_list.rs:220`) nhưng bất biến vẫn giữ: nội dung là một `DisplayList` (tự giữ bất biến) và độ sâu của viewport được đọc từ `content.depth` **lúc `push`**; sau khi vào list, lệnh không sửa được từ ngoài.
    - **Trần clip riêng, lỗi lúc dựng, giữ nguyên:** `MAX_CLIP_DEPTH = 16` (`:28`), `ClipGroup::new` trả `Error::InvalidClip` (`:282-284`); `max_clip_depth` đi xuyên segment qua `clip_depth` lưu sẵn (`:368`, `:687-697`) và **không** đi vào viewport (viewport đặt lại độ sâu clip).
    - Hệ quả của bất biến: `Clone`, `Debug`, bộ vẽ, damage đệ quy không quá `MAX_SEGMENT_DEPTH + 1` tầng; huỷ (`Drop`, `:517`) và `==` (`:541`) không đệ quy; `has_text` (`:703`) và `iter_flat` (`:763`, trả nhóm clip và viewport nguyên khối) không đệ quy, đi qua `Primitive::nested` (`:451`).
  - **`Layer` gia nhập quy tắc đó, không thêm cơ chế riêng:**

    | Trần | Tăng ở | Đi xuyên (không tăng) | Đặt lại về 0 ở | Kiểm lúc | Vượt trần |
    |---|---|---|---|---|---|
    | lồng chung (`MAX_SEGMENT_DEPTH = 64`, E-D1) | `Segment`, `Clip`, `Viewport`, **`Layer`** | — | không ở đâu | dựng, **kẹp** trong `DisplayList::push` | lệnh vừa thêm được giữ; lệnh lồng ở độ sâu `MAX_SEGMENT_DEPTH + 1` bên trong nó bị bỏ cùng nội dung; `nested_too_deep` +1 mỗi lần vẽ cho mỗi lệnh bị bỏ ở độ sâu đó, tầng sâu hơn không đếm (như E-D1) |
    | clip (`MAX_CLIP_DEPTH = 16`) | `Clip` | `Segment`, **`Layer`** | `Viewport` (như `main`) | dựng (`ClipGroup::new`) | `Error::InvalidClip` (như nay) |
    | lớp (`MAX_LAYER_DEPTH`, đề xuất 8, Q17) | `Layer` | `Clip`, `Segment`, **`Viewport`** | không ở đâu | dựng (`LayerPrimitive::new`) | `Error::InvalidEffect` |

    - **Lồng chung:** `Primitive::nesting` của `Layer` là `1 + content.depth` như mọi lệnh lồng, và `limit_content` của `Layer` kẹp nội dung như segment (`Arc::make_mut`: chỗ khác dùng cùng `Arc` không đổi). `Primitive::nested` trả nội dung lớp, nên `has_text`, `Drop`, `==` đi qua lớp mà không đệ quy, và độ sâu đệ quy của `Clone`/`Debug`/bộ vẽ/damage vẫn `<= MAX_SEGMENT_DEPTH + 1` tầng (khác bản sửa 3: không còn cộng `MAX_CLIP_DEPTH + MAX_LAYER_DEPTH + MAX_SEGMENT_DEPTH`). Một tầng `add_list` vẽ lớp (lập target, pass hiệu ứng) có thể dùng nhiều stack hơn một tầng segment: số đo stack của E-D1 (khoảng 2,8 KiB mỗi tầng ở debug, `display_list.rs:50-53`) phải **đo lại** ở WP-LAYER với lớp xen giữa segment; nếu `MAX_SEGMENT_DEPTH` tầng segment có xen tối đa `MAX_LAYER_DEPTH` lớp (nhiều lớp hơn thì `LayerPrimitive::new` đã trả lỗi) không vừa stack 1 MiB thì WP-LAYER báo số, không tự hạ trần (trần là của E-D1).
    - **Clip:** lớp lưu `clip_depth` của nội dung lúc dựng (như segment, `:368`); `max_clip_depth` đọc nó, nên `Clip → Layer → Segment → Clip` có độ sâu clip 2.
    - **Lớp:** mỗi `DisplayList` lưu thêm `layer_depth` (số lớp lồng lớn nhất trên một đường, kể cả xuyên clip, segment và viewport), cập nhật trong `DisplayList::push` cùng chỗ với `depth` (và tính lại khi kẹp bỏ lệnh); clip và segment lưu sẵn giá trị của nội dung, viewport đọc `content.layer_depth` lúc `push` (cùng lý lẽ bất biến với `depth` của E-D1). `LayerPrimitive::new(content)` trả `Error::InvalidEffect` khi `1 + content.layer_depth > MAX_LAYER_DEPTH`. `SegmentPrimitive::new` vẫn không trả lỗi (giữ chữ ký trên `main`). Hệ quả: `Layer → Segment → Layer` có độ sâu lớp 2; `Layer → Viewport → Layer` cũng 2.
  - **Viewport không đặt lại độ sâu lớp** (đổi so với sửa 3, đúng chữ nhận xét P1-2 "đi xuyên Viewport"; Q24). Lý do bản sửa 3 đặt lại ("`content` công khai nên độ sâu lưu sẵn có thể sai sau khi gán") không còn đứng: E-D1 đã cho thấy độ sâu lưu trong `DisplayList` và đọc lúc `push` vẫn đúng dù `content` công khai, nên không cần phá API viewport. Đếm xuyên viewport cũng chặt hơn (tối đa `MAX_LAYER_DEPTH` lớp trên mọi đường, thay vì `2 × MAX_LAYER_DEPTH`). Trần clip vẫn đặt lại ở viewport như `main` (ADR này không đổi hành vi clip).
  - Lớp trong nội dung viewport được. Lớp sâu hơn trần lồng chung bị kẹp như mọi lệnh lồng (không lỗi), khác vượt `MAX_LAYER_DEPTH` (lỗi lúc dựng lớp): hai trần đo hai thứ khác nhau, như `MAX_CLIP_DEPTH` cạnh `MAX_SEGMENT_DEPTH` hôm nay.
- **Damage (ADR 0017 QĐ-8):** lớp là **khối nguyên** như viewport (ADR 0017 QĐ-10, ADR 0015 QĐ-13): mọi thay đổi trong nội dung, tham số hiệu ứng hay `opacity` làm hỏng **cả** biên `paint` của lớp (QĐ-12), cũ ∪ mới. Bổ sung này cho ADR 0017 QĐ-8 đã được chủ dự án chấp nhận 2026-12-14 và ghi vào ADR 0017 QĐ-8 (mục "Lớp và hiệu ứng"; mục 11, M-9).

### QĐ-4 — Gợi ý cache: `CacheHint`

- `CacheHint::None` (mặc định): engine không giữ kết quả lớp sang khung sau.
- `CacheHint::Retain(SegmentKey)`: ứng dụng báo lớp này ổn định và có định danh **`SegmentKey`** (kiểu của ADR 0017 QĐ-7, PR #101) do lớp UI cấp. **Không** có kiểu `LayerId` riêng (Q18). Engine **có thể** giữ kết quả theo `LayerKey` của ADR 0015 QĐ-11 (id + so đủ trường: nội dung, tham số hiệu ứng, scale, chất lượng thực tế QĐ-15, tập phụ thuộc texture), **chỉ** phần không phụ thuộc nền (dưới). Chỉ là gợi ý: hết hạn mức `GpuLayer` thì không cache, không lỗi.
- **Kết quả phụ thuộc nền KHÔNG được cache** (sửa 7, theo review Codex r4). Các trường của `LayerKey` chỉ mô tả **chính** lớp. Tầng nền `N` (QĐ-3 bước 1), `N_Δ` của `Refraction` (QĐ-7), bản chụp `B̂` và ảnh ghép `out` (bước 4) còn phụ thuộc **những gì đã vẽ phía sau** lớp trong gốc backdrop (QĐ-5). Nền có thể đổi trong khi mọi trường của khoá giữ nguyên (vd. danh sách cuộn phía sau một bảng kính đứng yên); một mục cache chứa các ảnh đó sẽ trả nền cũ, và việc vẽ toàn khung của QĐ-5 ("Damage") không làm mục cache mất hiệu lực. Quyết định:
  - Mục cache của lớp chỉ chứa **`C'`**, ảnh nội dung sau bộ lọc nội dung (bước 2–3). `N` không là đầu vào của bước 3, nên `C'` chỉ phụ thuộc các trường của khoá. Mục cache **không bao giờ** chứa `N`, `N_Δ`, `B̂` hay `out`.
  - Lớp có `Backdrop` (có hay không `Refraction`) trúng cache thì chỉ bỏ bước 2–3. Bước 1 (thu, làm mờ nền) và bước 4 (ghép với `B` của khung đang vẽ) vẫn chạy ở **mỗi** khung vẽ lớp đó. Lớp không `Backdrop` ghép `(o · C') over B` với `B` của khung đang vẽ, như mọi lớp.
  - **Lý do không thêm "phụ thuộc nền" vào khoá** (phương án đã cân nhắc: coi mục cache hợp lệ khi segment hay cờ damage của ADR 0017 QĐ-8 / E-D1 không chạm vùng thu `backdrop_read`). (i) Damage của một khung so với khung **ngay trước**, còn mục cache có thể ghi từ nhiều khung trước, nên phải cộng dồn damage theo từng mục. (ii) Pixel nền có thể đổi mà display list không đổi, qua các đường damage riêng: revision texture (ADR 0015 QĐ-13), thử lại chất lượng phần tử `deficient`, lùi theo ngân sách, đổi `B_eff` (8.2), backdrop khác nằm phía dưới. Thiếu một đường là trả ảnh cũ mà không báo. (iii) Lợi ích nhỏ: khung có backdrop và `a > 0` đã vẽ toàn khung (QĐ-5), bước 4 vẫn phải đọc `B` mới, nên khoá theo nền chỉ tiết kiệm bước 1 ở khung mà nền không đổi.
  - Quan hệ với ADR 0015 QĐ-11 ("cache kết quả backdrop chỉ hợp lệ khi vùng thu không bị damage"): câu đó là điều kiện **cần**. ADR này chặt hơn (không cache) nên không trái 0015 (M-26). Cache tầng nền theo damage là phần cộng thêm về sau, cần ADR hoặc WP riêng có test oracle.
  - Test: X20.
- WP-LAYER chỉ lưu trường; WP-FXCACHE mới dùng (kế hoạch 4.4, 4.8).
- **Một kiểu khoá cho segment và lớp** (Q18): `SegmentKey` dùng chung, nên một widget có thể dùng cùng giá trị khoá cho segment và lớp của nó. Hai không gian khoá vẫn tách nhau trong engine: khoá lớp chỉ so với khoá lớp (cache), khoá segment chỉ so với khoá segment (damage); trùng giá trị giữa một segment và một lớp không phải lỗi. `SegmentKey` đã có trên `main` (PR #101 merge ở `4254b50`), nên không cần `LayerId` tạm. Lưu ý: E-D1 coi khoá segment **trùng trong một mức** là lỗi hợp đồng nhẹ (khung đó vẽ toàn khung, đếm `duplicate_segment_keys`, `changes/E-D1.md` mục 2 "Khoá trùng"); quy tắc đó chỉ xét segment với segment, khoá của lớp không tham gia.

### QĐ-5 — Backdrop và gốc backdrop

- **`Effect::Backdrop(BackdropFilter)`**: tầng nền của lớp là ảnh **những gì đã vẽ phía sau** lớp, mờ σ, áp ma trận màu (bão hoà, độ sáng), phủ `tint`, cộng nhiễu hạt, viền sáng trong (tuỳ chọn); trong hình, nó **thay** nền gốc theo mặt nạ (nội suy theo `M`, không chồng lên nền gốc), theo công thức duy nhất của QĐ-3 bước 4.
- **Gốc backdrop** (theo ngữ nghĩa "Backdrop Root" của CSS Filter Effects 2): backdrop chỉ thấy nội dung đã vẽ trước nó **trong gốc gần nhất**. Gốc là: danh sách cấp cao nhất của khung (đọc `R`, ADR 0015 QĐ-9); **mỗi lớp tổ tiên cần target** (QĐ-3); **mỗi viewport** (đọc target của viewport). Hệ quả có tài liệu: một bảng kính nằm trong lớp có `opacity < 1` chỉ thấy nội dung của lớp đó, không thấy nền trang (như CSS). Muốn làm mờ dần một bảng kính, đặt `opacity` lên **chính** lớp có `Backdrop`.
- **Màu lùi `fallback` luôn đặc:** alpha của `fallback` được **ép về 1** (mọi giá trị, kể cả NaN), ở **hai nơi đọc trường**: `with_fallback` lúc dựng (mặc định của `new`/`glass` là dẫn xuất từ `tint`, `fallback = None`, 4.4 "Trạng thái màu lùi"), và bộ vẽ lúc lập kế hoạch lùi qua `effective_fallback()` (trường công khai có thể bị gán thẳng; cùng quy tắc kẹp lúc dựng và lúc vẽ ở mục 4). Sửa 12: `with_effects` cũng lưu bản đã ép, nên danh sách không bao giờ giữ alpha NaN (QĐ-9 bảng 1). Không dùng `Error::InvalidEffect`: `with_*` trả `Self`, không trả `Result`, và lúc vẽ không thêm loại lỗi khung (QĐ-9); lỗi dữ liệu chỉ ở bước dựng cấu trúc, còn giá trị số ngoài miền thì kẹp. Lý do ép thay vì cho alpha tuỳ ý: phương án lùi là "nền đặc" (K4), alpha < 1 làm lộ nội dung phía sau mà lúc lùi không được thu, nên ảnh phụ thuộc thứ không có. Ghi vào rustdoc. Test: X1 (dựng), X4 (vẽ).
- **Backdrop chồng backdrop** thấy bảng phía dưới (đã vẽ trước trong cùng gốc), như CSS.
- **Đọc gốc** (`R`, lớp, viewport), sửa 12 (2026-12-22; WP-BACKDROP Q-K7, PM quyết 2026-12-20, chủ dự án giữ và yêu cầu ghi ADR 2026-12-21): pass đầu của chuỗi mờ đọc **thẳng** target của gốc, không chép vùng thu. Pass vẽ của gốc được cắt tại mỗi backdrop chạy thật, nên lúc đọc không pass nào đang ghi gốc (vẫn giữ luật "không pass nào vừa đọc vừa ghi cùng target", ADR 0015 QĐ-7). Trước đây gốc không phải `R` phải chép vùng thu sang target tạm trước khi lấy mẫu. Bản chép duy nhất còn lại là `B̂` cỡ hộp hình (QĐ-3 bước 4). Backdrop lồng **không đọc** `R`.
- **Biên đọc của gốc**, sửa 12 (2026-12-22; chủ dự án quyết 2026-12-21, WP-BACKDROP Q-K4): trước đây ADR không định nghĩa. Gọi `T_P` là hộp target của gốc, `G_P` là vùng có thể có nội dung của gốc (`R`: đích; lớp: hình ∩ clip ∩ đích; viewport: hộp clip của viewport ∩ clip ∩ đích), `T_P ⊆ G_P`. Điểm đọc ngoài `G_P` được **kẹp cạnh** vào `G_P`; điểm (đã kẹp) trong `G_P` mà ngoài `T_P` đọc **0** (trong suốt), vì gốc không có nội dung ở đó. Gốc `R` có `T_P = G_P` nên luôn là kẹp cạnh.
- **Chọn đường và `R` (giữ nguyên ADR 0015 QĐ-9):** mọi backdrop, ở gốc hay lồng, được tính là "pass đọc cảnh" cho quy tắc tồn tại `R` và cho bộ chọn đường. Khung có backdrop vì vậy đi F (hoặc C khi `a = 0`), không đi D, trừ khi `R` không có vì ngân sách. Làm thế để không thêm ngoại lệ vào QĐ-9 (cái giá: `R` có thể được cấp dù chỉ có backdrop lồng; đếm được qua `backdrops` và `ResourceStats`). Khi `R` không có (đường D, phương án lùi của QĐ-9): backdrop ở **gốc cấp cao nhất** lùi; backdrop **lồng** vẫn chạy được vì gốc của nó là target lớp/viewport. Bản cơ bản (`BackdropPanel`) chưa chạy backdrop trong viewport: nó dùng phương án lùi, không tính là pass đọc cảnh và không chiếm hạng của `MAX_BACKDROPS`, tới khi WP-BACKDROP `bk8` xong.
- **Gốc bị lùi:** nếu lớp tổ tiên là gốc của một backdrop lồng mà chính lớp đó lùi (không có target, QĐ-8), backdrop lồng lùi theo (màu đặc), vì không còn gốc để đọc.
- **Trần:** `MAX_BACKDROPS` (đề xuất 8 mỗi khung, D-9 → Q9), mọi gốc. Sửa 12 (2026-12-22; chủ dự án quyết 2026-12-21, WP-BACKDROP Q-K5): trước đây trần đếm "mọi backdrop chạy thật trong khung"; nay xếp hạng theo thứ tự vẽ **tiền tố** của display list (lớp được đếm trước nội dung của nó), chỉ đếm backdrop **đủ điều kiện** (hộp ghép không rỗng, lớp không bị cull, gốc có target), và xếp **trước** khi xét ngân sách. 8 hạng đầu có quyền thử; từ hạng 9 dùng phương án lùi, đếm `effects_skipped`. Backdrop trong 8 hạng đầu lùi vì ngân sách thì **không** nhường chỗ cho hạng 9. Thứ tự vẽ là tất định nên tập bị lùi vì hạng tất định và không phụ thuộc kết quả thang ngân sách của các backdrop đã xếp hạng.
- **Damage:** ADR 0015 QĐ-9 áp nguyên: khung có ít nhất một backdrop và `a > 0` vẽ toàn khung (kể cả backdrop lồng, để thận trọng).

### QĐ-6 — Bộ lọc nội dung: `Blur`, `DropShadow`, `ColorMatrix`, `Noise`

- **`Blur`**: Gaussian σ trên ảnh nội dung (premultiplied, kẹp cạnh trong vùng target). Biên mở rộng theo QĐ-12. Cài đặt (kế hoạch WP-BLUR): tách hai pass, hạ độ phân giải `d` theo σ; API không lộ `d`.
- **`DropShadow`**: lấy kênh alpha của ảnh hiện tại, mờ σ, dịch `offset`, nhân `color` (cả alpha), ghép **dưới** ảnh. Không có `spread` (nới alpha của nội dung bất kỳ cần phép giãn hình thái, ngoài phạm vi; bóng có spread của hình chữ nhật dùng QĐ-2).
- **`ColorMatrix`**: ma trận 4×5 hàng chính (như `feColorMatrix`), áp lên **RGBA không nhân alpha, tuyến tính**, rồi kẹp `[0, 1]` và nhân alpha lại. **Pixel có alpha 0 giữ nguyên trong suốt** (khác `feColorMatrix`, nơi cột hằng số của hàng alpha tô được cả vùng lọc): nhờ vậy `ColorMatrix` không nở biên (QĐ-12) và ảnh không phụ thuộc cỡ target. Hàm dựng: `identity`, `saturate(s)`, `brightness(b)`, `contrast(c)`, `grayscale(g)`, `then(other)` (ghép). Phần tử không hữu hạn ⇒ ma trận đồng nhất.
  - **Định nghĩa chính xác** (theo nhận xét P2 của chủ dự án, 2026-12-14; Q22): với mỗi pixel premultiplied tuyến tính `(R, G, B, A)`: (1) `A = 0` ⇒ ra `(0, 0, 0, 0)`, dừng; (2) bỏ nhân alpha: `c = (R/A, G/A, B/A, A)`; (3) nhân ma trận 4×5 hàng chính (20 phần tử, cột thứ 5 là hằng số): `c'ᵢ = Σⱼ m[5i + j] · cⱼ + m[5i + 4]`; (4) kẹp từng kênh của `c'` vào `[0, 1]`; (5) nhân alpha lại: `(c'₀ · c'₃, c'₁ · c'₃, c'₂ · c'₃, c'₃)`. Tính bằng `f32` trong shader; tham chiếu CPU dùng `f64` cùng các bước.
  - **Miền hệ số**, sửa 16 (chủ dự án quyết 2026-12-21, WP-GLASS Q-G12): trước đây ADR không nói gì về hệ số hữu hạn lớn, vốn làm bước (3) tràn `f32`. Nay mọi phần tử hữu hạn kẹp vào `[−2^64, 2^64]`; kẹp, không lỗi. Phần tử trong miền giữ nguyên bit (trừ `−0`). `−0 => +0`: thêm so với Q-G12, Opus duyệt theo ủy quyền 2026-12-24, để `then` với `IDENTITY` giữ bit. Một hàm chuẩn hoá dùng chung cho hàm dựng và `with_effects`, kể cả khi gán thẳng trường `pub m`; có phần tử không hữu hạn thì cả ma trận về `IDENTITY`. Hợp đồng `then`: chuẩn hoá cả hai ma trận đầu vào trước khi nhân; nhân và cộng trung gian bằng `f64`, rồi kẹp vào cùng miền, ép `f32`, sau đó mới đổi `−0` thành `+0` (phép ép có thể sinh `−0`).
  - **Nhiều `ColorMatrix` liên tiếp trong danh sách: KHÔNG gộp.** Mỗi phần tử là một lượt đủ năm bước trên, có kẹp và nhân alpha riêng. Lý do: nhân hai ma trận trước bỏ mất phép kẹp ở giữa, nên ảnh khác khi kết quả trung gian ra ngoài `[0, 1]` (vd. `brightness(2)` rồi `brightness(0,5)` trên kênh 0,8: lần lượt cho 0,5; tích ma trận cho 0,8). Không gộp vẫn không thêm pass: các `ColorMatrix` cuối danh sách cùng chạy trong pass ghép, shader áp lần lượt (tối đa `MAX_EFFECTS_PER_LAYER` ma trận trong uniform).
  - **`then(next)`** là phép nhân ma trận **do ứng dụng chọn**: cho **một** `ColorMatrix` (một lần kẹp). Rustdoc ghi rõ `a.then(b)` khác `[a, b]` khi trung gian ra ngoài `[0, 1]`. Bão hoà và độ sáng của `BackdropFilter` (QĐ-5) là một ma trận tích như vậy (một lần kẹp).
  - Test: X16 (mục 8).
- **`Noise`**: hạt đơn sắc trung bình 0, biên độ `amount ∈ [0, 1]`, cộng vào RGB premultiplied theo tỷ lệ alpha (không đổi alpha, không tô vùng trong suốt). Giá trị hạt là hàm băm của `(toạ độ pixel vật lý tương đối với một gốc neo, seed)`. **Gốc neo** là góc trên-trái của hình lớp (nếu có) hoặc của biên nội dung **chưa cắt** theo clip tổ tiên, làm tròn về pixel nguyên; không phải góc của vùng target (vùng target bị clip tổ tiên cắt, nên hạt sẽ trượt khi bảng cuộn qua mép clip). Tất định, không đồng hồ, không RNG hệ thống (K10); hạt đi cùng lớp khi lớp di chuyển nguyên pixel, đứng yên khi nội dung phía sau cuộn (Q16).
- **Gộp pass:** `ColorMatrix` và `Noise` nằm **cuối** danh sách (sau mọi `Blur`/`DropShadow`) được gộp vào pass ghép, không thêm pass (kế hoạch WP-GLASS). Đứng trước một `Blur`/`DropShadow` thì chạy thành pass riêng (đếm `effect_passes`), để thứ tự danh sách luôn đúng nghĩa; khi đó chúng có phương án lùi riêng (QĐ-8).
- Tối đa `MAX_EFFECTS_PER_LAYER` bộ lọc nội dung (đề xuất 4, Q17); vượt ⇒ lỗi khi dựng (QĐ-9).

### QĐ-7 — `Refraction` (khúc xạ)

- **Tên công khai:** `Refraction` (D-6 → Q6). Tài liệu công khai **không** dùng cụm "Liquid Glass"; "liquid glass" chỉ được dùng như mô tả trong tài liệu nội bộ của PM.
- **Mô hình** (kế hoạch 4.7, chốt ở đây): nguồn dịch chuyển **chỉ là hình lớp** (SDF), không texture. Tấm kính lồi phẳng ở giữa, cong trong dải viền rộng `bevel`; tia nhìn vuông góc màn hình khúc xạ một lần qua lớp dày `thickness`, chiết suất `ior` (Snell, xấp xỉ góc nhỏ); độ lệch `Δ` dùng để lấy mẫu **tầng nền đã mờ** của `Backdrop` cùng lớp tại `p + Δ(p)`. `specular` = cường độ phản xạ gương (Fresnel Schlick + đèn hướng cố định).
- **Công thức `Δ`** (dp, cùng hệ toạ độ với hình; đổi sang pixel bằng `× scale`). Với điểm `p`:
  - `d(p)` = khoảng cách từ `p` vào tới mép hình (`d = −SDF(p)`, dương bên trong; cùng `d` với mặt nạ `M` của QĐ-3); `d⁺(p) = max(d(p), 0)`; `n̂(p)` = pháp tuyến hướng ra ngoài của mép gần nhất (`∇SDF` chuẩn hoá, xác định cả ở hai phía mép); `b` = `bevel` đã kẹp vào `[0, min(w, h)/2]`.
  - Độ dốc của hồ sơ: `g(d) = 2 · (1 − d/b)` khi `0 ≤ d < b`; `g(d) = 0` khi `d ≥ b`; `b = 0` ⇒ `g ≡ 0`. (Hồ sơ độ cao chuẩn hoá `s(t) = 1 − (1 − t)²`, `t = d/b`, có `s'(t) = 2(1 − t)`: dốc nhất ở mép, phẳng từ `d = b` vào trong.)
  - Độ lệch **cơ sở** (chưa kẹp): `Δ₀(p) = −thickness · (1 − 1/ior) · g(d⁺(p)) · n̂(p)` (hướng vào trong: kính lồi phóng to nền). Định nghĩa cho **mọi** `p` có `M(p) > 0`, kể cả phần dải khử răng cưa ngoài mép (`−0,5 < d_px < 0`): ở đó `d⁺ = 0` nên độ lệch bằng độ lệch tại mép (sửa 8: khúc xạ liên tục qua mép, không có đường nối giữa pixel mép trong và pixel phủ một phần ngoài mép).
  - **Độ lệch theo kênh** (sửa 5, theo nhận xét P2 của chủ dự án, dán 2026-12-14): với mỗi kênh `c ∈ {R, G, B}`, `Δ_c(p) = s_c · Δ₀(p)`, rồi kẹp độ dài `|Δ_c(p)| ≤ MAX_REFRACTION_OFFSET_DP` (kẹp **sau** khi nhân hệ số kênh, giữ hướng). Hệ số kênh `s_c = 1 + k_c · dispersion`, `(k_R, k_G, k_B) = (−K_DISP, 0, +K_DISP)`, `dispersion ∈ [0, 1]` (đã kẹp), `K_DISP ∈ (0, 1]` là hằng **nội bộ** chốt ở WP-REFRACT (giá trị dùng trong ví dụ: 0,5; chưa xem bằng mắt). Vì `K_DISP · dispersion ≤ 1` nên `s_c ≥ 0`: không kênh nào đổi hướng. `dispersion = 0` ⇒ `s_c = 1`, ba kênh cùng `Δ`. Đây là mô hình tuyến tính quanh `ior` (không phải ba `ior` riêng như bản trước ghi): độ lệch của kênh tỷ lệ với độ lệch cơ sở, nên biên tính được chính xác. Mặt nạ `M` của hình không lệch; alpha của mẫu `N` lấy tại điểm của kênh G (mục "Lấy mẫu").
  - **Biên `Δmax`** = max theo kênh `c ∈ {R, G, B}` của `sup |Δ_c(p)|` trên **mọi** điểm `p` được lấy mẫu, tức `M(p) > 0` (sửa 8: bản trước ghi `d(p) ≥ 0`). Vì `Δ₀` dùng `d⁺`, phần dải ngoài mép cho đúng giá trị tại mép, nên supremum không đổi so với tính trên `d ≥ 0`. Khi `b > 0`: `|g| ≤ 2`, đạt ở mép (`d = 0`, `g(0) = 2`), và `|n̂| = 1`, nên `sup_p |Δ₀(p)| = 2 · thickness · (1 − 1/ior)`. Khi `b = 0`: `g ≡ 0` nên `Δ₀ ≡ 0` (sửa 7, theo review Codex r4: bản trước không xét `b`, nên công thức cho số dương khi độ lệch thật bằng 0 và thu vùng nền thừa). `max_c s_c = 1 + K_DISP · dispersion` (kênh B). Do đó (dp; `thickness`, `ior`, `dispersion` đã kẹp, `b` là `bevel` đã kẹp như trên):
    `Δmax = 0` khi `b = 0`;
    `Δmax = min(MAX_REFRACTION_OFFSET_DP, (1 + K_DISP · dispersion) · 2 · thickness · (1 − 1/ior))` khi `b > 0`.
    Cả hai nhánh là supremum **chính xác**, không phải cận trên bảo thủ. `b = 0` gồm cả `bevel = 0` và hình suy biến (`min(w, h) = 0`).
    Trần `MAX_REFRACTION_OFFSET_DP` áp cho `Δmax` **đã gồm dispersion**, không cho `Δ₀`: kẹp `Δ₀` trước rồi nhân `s_B` có thể cho `|Δ_B|` tới `(1 + K_DISP) · MAX_REFRACTION_OFFSET_DP`, vượt trần và vượt vùng thu. `Δmax` là số **duy nhất** mà QĐ-12 cộng vào vùng đọc của `Backdrop` (không chỗ nào tính lại theo `ior` cơ sở).
  - **Giá trị dịch chuyển 0:** `Δ_c = 0` ở mọi kênh khi (i) `p` ở vùng phẳng giữa (`d ≥ bevel`); (ii) `thickness = 0`; (iii) `ior = 1`; (iv) `bevel = 0`. Lớn nhất ở mép (`d⁺ = 0`), gồm cả dải khử răng cưa ngoài mép.
  - **Lấy mẫu theo `M`, không theo dấu `d`** (sửa 8, theo review Codex r5: bản trước ghi "`d < 0`: không lấy mẫu, mặt nạ `M = 0`", trái với mặt nạ có khử răng cưa: tâm pixel ngay ngoài mép có `d < 0` mà độ phủ `> 0`). `M(p) > 0` ⇒ lấy mẫu `N_Δ(p)` với `Δ_c` ở trên, kể cả khi `d(p) < 0`; `M(p) = 0` (chỉ khi `d_px ≤ −0,5`) ⇒ không lấy mẫu, và số hạng `M · N_Δ` của QĐ-3 bước 4 bằng 0 nên giá trị của `N_Δ` ở đó không ảnh hưởng ảnh. Ở dải `d_px ∈ (−0,5, 0,5)` ảnh là `M · N_Δ + (1 − M) · B` (QĐ-3 bước 4) với `N_Δ` lấy ở độ lệch mép: nội suy liên tục từ nền gốc tới tầng nền khúc xạ. Mọi điểm lấy mẫu vẫn nằm trong vùng thu: pixel có `M > 0` có tâm cách hình dưới 0,5 px nên thuộc hộp pixel của hình (làm tròn ra ngoài, QĐ-12), và `|Δ_c| ≤ Δmax`.
  - **Lấy mẫu:** `dispersion > 0` ⇒ ba lần lấy mẫu `N` (tại `p + Δ_R`, `p + Δ_G`, `p + Δ_B`, lấy kênh tương ứng); `dispersion = 0` ⇒ một lần (ba kênh cùng điểm). Chi phí ở mục 6.
  - **Ghép (sửa 6):** khúc xạ chỉ đổi **chỗ lấy mẫu** của `N`, không có phép ghép riêng. Tầng nền khúc xạ `N_Δ(p) = (N(p + Δ_R).r, N(p + Δ_G).g, N(p + Δ_B).b, N(p + Δ_G).a)` (premultiplied), rồi kẹp từng kênh màu vào `[0, N_Δ.a]` để giữ premultiplied hợp lệ (ba điểm có alpha khác nhau chỉ khi nền không đục; nền đục thì phép kẹp không đổi gì; `dispersion = 0` thì ba điểm trùng nhau, `N_Δ(p) = N(p + Δ₀)`, không kẹp). Số hạng `specular`, như viền sáng của `BackdropFilter`, là một phần của tầng nền đã lọc (QĐ-3 bước 1). `N_Δ` thay `N` trong công thức duy nhất của QĐ-3 bước 4; `B` vẫn là nền gốc **tại `p`** (không lệch). Hệ quả: `Δ = 0` (vd. `thickness = 0`) ⇒ `N_Δ = N`, nên thêm `specular = 0` thì ảnh bằng backdrop trần (4.4); `Δ = 0`, bộ lọc đồng nhất, `specular = 0` ⇒ bất biến `out = B` của QĐ-3 giữ nguyên.
  - Ở góc bo có `bevel` lớn hơn bán kính góc, `n̂` đổi hướng đột ngột trên đường phân giác của góc nên có thể thấy đường nối; chấp nhận ở bản đầu, chốt bằng mắt ở M-V4 ("Chưa kiểm").
- **Bắt buộc có `Backdrop` trong cùng lớp** (khúc xạ là cách lấy mẫu tầng nền); thiếu ⇒ lỗi khi dựng (QĐ-9). Tối đa một `Refraction` mỗi lớp.
- **Bản đồ dịch chuyển bằng texture (`with_displacement`, FX12): HOÃN khỏi ADR này** (theo nhận xét P1-4 và khuyến nghị của chủ dự án, 2026-12-14). Lý do (đúng với văn bản): texture của ADR 0013 lưu **màu** `Rgba8UnormSrgb` **premultiplied** (ADR 0013 QĐ-3 (b)): khi lấy mẫu, phần cứng giải mã sRGB (phi tuyến) và kênh màu đã nhân alpha, nên R/G không phải số tuyến tính dùng làm vectơ được. Chờ ADR mở rộng Texture API có định dạng **dữ liệu tuyến tính** (vd. `Rgba8Unorm` không sRGB, không nhân alpha; ADR 0013 QĐ-3 đã để dành `create_texture_with` cho "RGBA8 tuyến tính"), với mã hoá đề xuất: **giữa thang là dịch chuyển 0**. Lưu ý cho ADR đó: ở 8 bit, `128/255 = 0,50196 ≠ 0,5`, nên công thức `(kênh − 0,5) × 2 × MAX_REFRACTION_OFFSET_DP` cho mã 128 một độ lệch khoảng 0,5 dp chứ không phải 0; phải giải mã theo mã nguyên, vd. `Δ = (mã − 128) / 127 × MAX_REFRACTION_OFFSET_DP` (mã 128 ⇒ đúng 0, kẹp mã 0 về 1). ADR mở rộng chốt. Cùng hoãn: damage theo revision của bản đồ và phụ thuộc cache (M-21), lùi khi handle chết (M-8). Khi thêm lại là cộng thêm (`Refraction` `#[non_exhaustive]`). Q23.
- **Giới hạn (ghi vào rustdoc):** chỉ khúc xạ nội dung **đã vẽ phía sau** trong cùng gốc backdrop, cùng khung; không thấy nội dung vẽ sau, không thấy ngoài đích; `|Δ_c| ≤ MAX_REFRACTION_OFFSET_DP` (đề xuất 64 dp) ở **mọi** kênh, kể cả khi có `dispersion`; ngoài vùng thu (do gốc backdrop hay đích cắt) thì kẹp cạnh (kéo màu; sửa 12: đúng theo "Biên đọc của gốc" ở QĐ-5); một lần khúc xạ, không phản xạ trong, không bóng đổ thật, không phải dò tia 3D; hoạt ảnh do ứng dụng đổi tham số mỗi khung, mỗi khung có refraction tốn như một khung có backdrop.

### QĐ-8 — Phương án lùi bắt buộc

| Hiệu ứng | Phương án lùi (ảnh khi không chạy được) | Khi nào lùi | Đếm |
|---|---|---|---|
| `RectPrimitive` paint gradient | Tô `fill` (màu lùi) cùng hình, cùng viền | Buffer paint của khung vượt trần (`MAX_FRAME_PAINT_STOPS`, đề xuất 65.536 stop, chưa đo) hoặc ngân sách. Quad của chính hình không vừa thì bỏ hình như hôm nay (`rects_dropped`, `gpu/draw.rs:202-206`) | `effects_skipped` (Q20: đếm paint chung với hiệu ứng) |
| Bóng ngoài/trong của hình | Không bóng; hình vẫn vẽ | Ngân sách instance cho quad bóng | `effects_skipped` |
| Cả `Layer` (không cấp được target lớp) | Vẽ nội dung thẳng vào cha; `opacity` nhân vào **từng** primitive (sai ở chỗ chồng nhau, có tài liệu); hình bo góc ⇒ cắt bằng scissor theo hình bao. Mọi bộ lọc nội dung của lớp bị bỏ (như hàng của chúng); `Backdrop` ⇒ màu lùi đặc trong hình (không cần target); `Refraction` lùi cùng | Không cấp được target lớp sau thang hạ (ADR 0015 QĐ-4) | 1 cho lớp **cộng** 1 cho mỗi hiệu ứng của lớp không chạy đủ (quy tắc đếm bên dưới) |
| `Blur` | Nội dung không mờ | Sau bậc `1/8` vẫn thiếu (ADR 0015 QĐ-10) | `effects_degraded` mỗi bậc; `effects_skipped` khi lùi |
| `DropShadow` | Không bóng | Như `Blur` | như `Blur` |
| `ColorMatrix` | Nội dung không đổi màu | Gộp trong pass ghép: chỉ khi cả lớp lùi. Pass riêng (QĐ-6): không cấp được target của pass đó | `effects_skipped` |
| `Noise` | Không hạt | Như `ColorMatrix` | `effects_skipped` |
| `Backdrop` (gồm preset `glass`) | Hình tô **màu lùi đặc** (`effective_fallback()`: dẫn xuất `tint` với alpha 1 khi `fallback = None`, hoặc màu đặt riêng; alpha luôn bị ép về 1, QĐ-5, 4.4), cùng hình, cùng mặt nạ SDF; nội dung lớp vẫn vẽ. Cùng công thức QĐ-3 bước 4 với `N := F`; `F` đặc nên rút về blend src-over thường, không cần `B̂` | **Ở gốc cấp cao nhất:** không có `R` (đường D, ADR 0015 QĐ-9). **Lồng:** lớp/viewport gốc của nó lùi hoặc không có target (QĐ-5). **Mọi backdrop:** vượt `MAX_BACKDROPS`; thiếu tài nguyên sau bậc `1/8`; đang chờ thử lại sau OOM thật (8.2). **Trong viewport, tới khi `bk8` xong:** luôn lùi | `effects_skipped`; bậc hạ: `effects_degraded` |
| `Refraction` | Backdrop không khúc xạ (glass thường) | Thiếu tài nguyên cho vùng thu mở rộng; backdrop của lớp đã lùi (khi đó cả hai lùi về màu đặc) | `effects_skipped` |

- **Quy tắc đếm `effects_skipped`** (để test đặt giá trị chính xác): +1 cho **mỗi** hiệu ứng (phần tử của danh sách, bóng của hình, paint gradient) không chạy ở dạng đầy đủ hay hạ mà dùng phương án lùi, **và** +1 cho lớp khi chính lớp lùi. Ví dụ: lớp có `Backdrop` + `Refraction` mà backdrop lùi ⇒ +2; lớp có `Blur` không cấp được target ⇒ +2 (lớp và `Blur`). Hiệu ứng bị bỏ vì là phép đồng nhất (QĐ-1), bóng bị bỏ theo điều kiện của 4.2, hoặc `opacity == 0` không đếm.

- Mỗi hàng có test "sổ/pool từ chối ⇒ ảnh phương án lùi, khung `Ok`" (kế hoạch mục 6 cổng 5): so với ảnh tham chiếu CPU của phương án lùi. "Khung `Ok`" chỉ áp cho từ chối **trước** cấp phát (QĐ-9 trường hợp (a)); lỗi GPU sau cấp phát không thuộc bảng này.
- Thứ tự hạ cho một lớp: hạ độ phân giải blur/backdrop trước (ADR 0015 QĐ-10), rồi lùi **từng hiệu ứng** theo thứ tự ngược độ tốn (Refraction → Backdrop → bộ lọc nội dung), cuối cùng mới lùi cả lớp.
- **Chất lượng `Full` của blur** là độ phân giải `d_σ` mà bộ lập kế hoạch chọn theo σ (kế hoạch WP-BLUR: `d ∈ {1,2,4,8}`, `σ/d ≤ 8 px`), **không** phải luôn `d = 1`. `Reduced(k)` = `d_σ × 2^k`, trần `1/8`. Khi `d_σ = 8` thì không còn bậc hạ: thiếu nữa là lùi. Đây là cách đọc ADR 0015 QĐ-10/QĐ-15 cho blur (mục 11, M-5). **Chủ dự án chấp nhận 2026-12-14:** `Full` = `d_σ`, chất lượng giảm tính từ mức `Full`, không vượt bậc `1/8`.
- **σ lớn hơn khả năng của `d ∈ {1,2,4,8}`:** `d_σ` = `d` nhỏ nhất trong `{1,2,4,8}` có `σ_px/d ≤ 8 px`; **không** `d` nào thoả (`σ_px > 64 px`, vd. σ = 64 dp ở scale 2 cho 128 px) ⇒ `d_σ = 8` và nhân Gaussian ở độ phân giải hạ có σ = `σ_px/8` lớn hơn 8 px (tối đa `MAX_BLUR_SIGMA_PX/8` = 32 px): thêm mẫu mỗi pass, không thêm pass, không thêm bậc `d`, không đổi trần `1/8` của ADR 0015 QĐ-10. Đó vẫn là `Full` (không đếm `effects_degraded`); như mọi `d_σ = 8`, không còn bậc hạ, thiếu tài nguyên thì lùi. Không chọn: (a) kẹp `σ_px` ở 64 px (bảng kính σ 20 dp đã bị kẹp ở scale 4, ảnh đổi theo scale ngay ở giá trị thường dùng); (b) thêm bậc `d = 16` (trái trần `1/8` của ADR 0015 QĐ-10); (c) lỗi khi dựng (σ hợp lệ theo dp, scale chỉ biết lúc vẽ, trái K3) (mục 11, M-24).
- **Định dạng trung gian (Q10):** 8 bit sRGB của đích như ADR 0015 QĐ-10. `Rgba16Float` cho target của chuỗi blur/backdrop **chỉ khi thực sự cần**, tức có **cả hai**: (1) bằng chứng dải màu: golden của cảnh mẫu (gradient tối, σ lớn, backdrop trên nền trơn) lệch tham chiếu CPU `f64` quá dung sai blur (Q4), **hoặc** kiểm tay (MC-GLASS) thấy dải; (2) bằng chứng nguyên nhân là lượng tử 8 bit: chạy lại cùng cảnh với `Rgba16Float` (bản thử, không merge) thì sai số về trong dung sai. Khi bật: byte gấp đôi tính vào sổ (ADR 0015 QĐ-4), biến thể pipeline theo định dạng; API không đổi.
  - **Sửa 17. Chấp nhận 2026-12-25: chủ dự án giao Opus soát, chấp nhận:** bật cho chuỗi mờ của `Backdrop` (#384): target của `Down`, `H`, `V` là `Rgba16Float` ở mọi σ và mọi bậc; `B̂`, `Cap`, target gốc và target nội dung giữ sRGB 8 bit của đích. `Blur`/`DropShadow` của nội dung giữ 8 bit cho tới khi có bằng chứng riêng. Trần 24 mã và Q4 không đổi. Bằng chứng, giá, điều chưa chứng minh và điều kiện trước khi merge mã: mục 12.
- Phần tử đã lùi hoặc hạ được ghi `quality_used` và thử lại theo ADR 0015 QĐ-15. Hạn thử lại dùng đồng hồ của `runtime::time` (K10).

### QĐ-9 — Lỗi

Một biến thể mới, cộng thêm: **`Error::InvalidEffect(String)`** (Q13). Lỗi **dữ liệu** chỉ ở bước dựng. Lúc vẽ, ADR này **không** thêm loại lỗi khung mới, nhưng cũng **không** hứa mọi khung có hiệu ứng đều `Ok`: lỗi GPU sau cấp phát đi theo bảng thứ hai dưới đây (sửa theo nhận xét P1-3 của chủ dự án, 2026-12-14; bản trước ghi "không có lỗi lúc vẽ", sai với ADR 0015 QĐ-6 hàng "OOM thật").

**Bảng 1 — lỗi dựng và giới hạn dữ liệu:**

| Tình huống | Kết quả |
|---|---|
| Số thực không hữu hạn hoặc ngoài miền trong tham số (σ, offset, spread, opacity, amount, ior, …) | **Kẹp**, NaN ⇒ giá trị trung tính (σ 0, opacity 0, ior 1, amount 0); **không lỗi** (như `RectPrimitive::effective_*`, `display_list.rs:96-105`, và `ImagePrimitive::with_opacity` của ADR 0013) |
| Phần tử ma trận màu không hữu hạn | Ma trận đồng nhất; không lỗi |
| **Màu của `DropShadow`** có kênh `r`, `g`, `b` hoặc `a` là NaN hoặc `±∞` (sửa 11, chủ dự án quyết 2026-12-20) | `Error::InvalidEffect` từ `LayerPrimitive::with_effects`; **không kẹp**. Hàm dựng `DropShadow::new`/`css` (trả `Self`) giữ màu; kênh hữu hạn giữ nguyên, kể cả ngoài `[0, 1]`. Lý do: màu không có giá trị trung tính để kẹp (NaN ⇒ 0 đổi màu bóng tuỳ tiện); `Color` so `==` theo `f32`, nên màu NaN làm lớp khác chính bản sao của nó: lớp "đổi" mỗi khung và damage tính lại mỗi khung; `±∞` không hỏng `==` nhưng cho NaN khi nhân premultiplied lúc vẽ. Chặn ở `with_effects` (cửa duy nhất vào danh sách hiệu ứng) giữ `==` ổn định. Tiền lệ: màu stop không hữu hạn ⇒ `InvalidGradient`. Đây là ngoại lệ của hàng đầu bảng này và của câu "kẹp như mọi `Color` của mục 4" (4.4, `effective_fallback`); màu `tint`/`fallback` của `BackdropFilter`: hàng dưới (sửa 12; trước đây "WP-BACKDROP quyết") |
| **Màu của `BackdropFilter`**: `tint` có kênh `r`, `g`, `b` hoặc `a` không hữu hạn, hoặc `fallback = Some(c)` có `r`, `g` hoặc `b` không hữu hạn (sửa 12, chủ dự án quyết 2026-12-21, WP-BACKDROP Q-K2) | `Error::InvalidEffect` từ `LayerPrimitive::with_effects`; **không kẹp** (trước đây: kẹp, giá trị để WP-BACKDROP chốt). Alpha của `fallback` không gây lỗi: luôn chuẩn hoá về 1, kể cả NaN (QĐ-5) |
| σ hợp lệ theo dp nhưng `σ_dp × scale` vượt khả năng của `d ∈ {1,2,4,8}` hoặc vượt `MAX_BLUR_SIGMA_PX` (scale chỉ biết lúc vẽ) | **Không lỗi**, không lùi, không đếm: `d_σ = 8` với nhân rộng hơn; trên `MAX_BLUR_SIGMA_PX` thì kẹp `σ_px` (QĐ-1, QĐ-8) |
| Hơn `MAX_EFFECTS_PER_LAYER` bộ lọc nội dung; hơn một `Backdrop` hoặc một `Refraction`; `Refraction` không có `Backdrop`; `Backdrop`/`Refraction` trên lớp không có hình | `Error::InvalidEffect` từ `LayerPrimitive::with_effects` (hình phải đặt bằng `with_shape` **trước**; `with_shape` không bỏ được hình, nên bất biến giữ được) |
| Lồng lớp vượt `MAX_LAYER_DEPTH`, kể cả lồng gián tiếp qua `Clip`/`Segment`/`Viewport` (QĐ-3) | `Error::InvalidEffect` từ `LayerPrimitive::new` |
| Lồng chung (segment, clip, viewport, lớp tính chung) sâu hơn `MAX_SEGMENT_DEPTH` (E-D1) | **Không lỗi**: kẹp lúc `DisplayList::push`, phần sâu hơn bị bỏ, `Diagnostics::nested_too_deep` mỗi lần vẽ (như `main`, QĐ-3) |
| Hình lớp không hữu hạn, rộng/cao `<= 0` | `Error::InvalidEffect` từ `LayerShape::rounded_rect` |
| `BackdropPanel::new`: `rect` không hữu hạn hoặc rộng/cao `<= 0`; màu không hữu hạn (như hàng `BackdropFilter`); nội dung có viewport hoặc tấm khác, kể cả qua `Clip`/`Segment` | `Error::InvalidEffect`. Hai ca nội dung được nới thành `Ok` khi engine vẽ được lớp lồng |
| Gradient sai | `Error::InvalidGradient` (đã có, `error.rs:59`) |
| Vượt ngân sách lúc vẽ **do sổ/pool từ chối trước cấp phát**, thiếu `R`, vượt `MAX_BACKDROPS` | **Không lỗi**: phương án lùi + đếm (QĐ-8); chi tiết ở bảng 2 trường hợp (a). Offscreen cũng **không** trả `Error::Budget` vì hiệu ứng lùi (khác primitive bị bỏ vì ngân sách hôm nay: `over_budget` tăng thì `render` trả lỗi, `offscreen.rs:417-419`): hiệu ứng lùi vẫn cho ảnh hợp lệ, nên **không** cộng `Diagnostics::over_budget`. Đây là ngoại lệ có chủ đích của ADR 0015 QĐ-4 bước 6 ("tài nguyên nhóm Khung ⇒ … `Error::Budget` (offscreen)"), áp riêng cho target hiệu ứng có phương án lùi (mục 11, M-7; **chủ dự án chấp nhận 2026-12-14**: thiếu ngân sách mà có phương án lùi hợp lệ thì offscreen trả `Ok`, GPU OOM thật vẫn trả lỗi, bảng 2 (c)). Tài liệu `over_budget` (`resource.rs:111`, "Trong các mục bị bỏ ở trên") sửa thành "trong `glyphs_dropped`…`rects_dropped`", và hai trường mới đặt **sau** nó |

- Vì sao không dùng `InvalidClip`/`InvalidGradient` cho lớp: thông điệp và nhánh `match` của ứng dụng nên phân biệt được nguồn lỗi; thêm biến thể vào enum `#[non_exhaustive]` là cộng thêm.

**Bảng 2 — tài nguyên hiệu ứng lúc vẽ: khung hiện tại (k) và trạng thái cho khung sau.** Chỉ trường hợp (a) cho khung `Ok`. Các dòng mã trích là `main` hiện tại (đọc mã, chưa chạy).

| # | Trường hợp | Phát hiện khi nào | Khung k | Sự kiện, chẩn đoán | Trạng thái cho khung sau |
|---|---|---|---|---|---|
| (a) | `MemoryLedger`/`TargetPool` **từ chối** (thang ADR 0015 QĐ-4), trước khi tạo tài nguyên GPU | CPU, lúc lập kế hoạch khung k | Hạ hoặc lùi theo QĐ-8; ảnh hợp lệ. Cửa sổ: `FrameOutcome::Success`. Offscreen: `Ok(ảnh)`, **không** cộng `over_budget` (M-7) | `effects_degraded`/`effects_skipped` trong `Diagnostics` và `FrameStats` của chính khung k; không sự kiện riêng | Phần tử ghi `quality_used ≠ Full` (`deficient`); thử lại theo ADR 0015 QĐ-15 (`budget_generation` đổi hoặc tới `T_RETRY`) |
| (b) | **Native, cửa sổ:** GPU báo OOM thật trong error scope của khung (tạo target hiệu ứng hay pass dùng nó) | Cuối khung k, đồng bộ (`with_frame_scopes`) | `present` đã gọi trước khi xét lỗi (`runtime/frame.rs:24-26`): khung k **có thể đã hiện**, phần hiệu ứng không xác định. Kết quả `FrameOutcome::ResourceExhausted`, `FrameAttemptOutcome::PresentedWithError` (`gpu/frame.rs:59-65`). **Không `Ok`** | `PlatformEvent::Frame` (`should_report`, `runtime/frame.rs:58-61`); `FrameStats` của lần thử mang kết quả lỗi. Bộ đếm `effects_*` của khung k là số **lúc lập kế hoạch**, không phản ánh lỗi GPU | Grant của tài nguyên tạo hỏng hoàn trả (ADR 0015 QĐ-4). Scope là của **khung** nên không biết hiệu ứng nào hỏng (như ADR 0018 QĐ-9 mục 7) ⇒ mọi phần tử hiệu ứng của khung k ghi `deficient`; khung kế tiếp vẽ toàn khung (ảnh đã hiện không tin được). Engine **không** vẽ lại ngay (`ResourceExhausted` không yêu cầu vẽ lại, `runtime/frame.rs:48-50`): yêu cầu một khung `QualityRetry` theo lịch QĐ-15, để không tạo vòng OOM (bản cơ bản `BackdropPanel` trước khi có `B_eff`: không yêu cầu khung nào, theo luật riêng ở 8.2, sửa 18). Ngân sách hiệu dụng `EffectTransient` của các khung sau bị hạ theo 8.2 (hạng mục bắt buộc của WP-LAYER/WP-BLUR, M-25) |
| (c) | **Offscreen:** OOM thật | Trong `render`, đồng bộ | `Err(Error::Budget("GPU out of memory: …"))` (`offscreen.rs:317`), không ảnh | Lỗi trả về | Như (b): phần tử `deficient`; lần `render` sau **lập kế hoạch lại theo tài nguyên còn lại** của sổ và ngân sách hiệu dụng đã hạ (8.2). **Không hứa `Ok`**: OOM có thể do loại tài nguyên khác, hoặc bộ nhớ vẫn thiếu ở mức đã hạ (8.2 có sàn), nên lần sau có thể lại `Err(Error::Budget)`; engine không tự thử lại trong một lệnh `render` |
| (d) | **Web:** OOM thật | **Bất đồng bộ**: khung k ở `Unconfirmed` tới khi scope trả (ADR 0018 QĐ-9 mục 2); tối đa N = 2 khung chưa xác nhận (mục 3) | Khung k đã submit, có thể đã hiện. Khung k+1 có thể **đã mã hoá** với cùng kế hoạch trước khi kết quả của k tới, và hỏng theo. `FrameAttemptOutcome::Failed(OutOfMemory)` (ADR 0018 QĐ-9 mục 6) của khung k tới **muộn** | `FrameStats` của khung k hoàn tất ở lượt vòng lặp sau, mang kết quả lỗi; bộ đếm `effects_*` vẫn là số lúc lập kế hoạch | Hạ/lùi (gồm hạ ngân sách hiệu dụng, 8.2) áp từ khung **đầu tiên được mã hoá sau khi** kết quả tới (muộn nhất k+2 với N = 2), không phải từ khung k: hiệu ứng bị bỏ ở khung **sau**. Khung k+1 lỗi thì báo riêng (và không hạ thêm, 8.2). Còn lại như (b) |
| (e) | **Validation** từ pass hay target hiệu ứng | Native: cuối khung, đồng bộ. Web: như (d) | Cửa sổ: `FrameOutcome::GpuError`, `PresentedWithError`. Offscreen: `Err(Error::Device("GPU validation error: …"))` (`offscreen.rs:318`). **Không `Ok`** | `PlatformEvent::Frame` | Là **lỗi cài đặt** (kế hoạch pass hay shader sai), không phải thiếu tài nguyên: **không** hạ chất lượng, **không** thử lại theo QĐ-15 (hạ không chữa được lỗi). Lỗi kế hoạch mà CPU tự phát hiện vẫn theo ADR 0015 QĐ-6 (`debug_assert`, bỏ nhóm, `effects_skipped`) |
| (f) | **Mất device** | Callback (`GpuHealth`, `runtime/frame.rs:27-29`); web: ADR 0018 QĐ-9 mục 5 | Như hôm nay: khung có thể vẫn báo `Success` nếu callback chưa chạy, khung sau báo lỗi. Offscreen: `Error::DeviceLost` (sửa 14) | Như hôm nay; web: `PlatformEvent::GpuLost`. **[Chấp nhận 2026-12-23, chưa có mã; ADR 0014 9.13]** Bỏ `GpuLost`, web dùng cùng tên với native: `Frame(GpuError(DeviceLost))`, `GpuRestored`, `GpuUnavailable` (ADR 0014 9.13, ADR 0018 QĐ-9 mục 5) | Target pool, cache lớp và `R` thành `Dead` (ADR 0015 QĐ-5). Hiệu ứng không có trạng thái riêng cần khôi phục: dựng lại từ `DisplayList` sau khi device được tạo lại |

- **Khung hiện tại và trạng thái cho khung sau là hai thứ khác nhau.** Bộ đếm `effects_*` của `FrameStats` (QĐ-10) là kết quả **lập kế hoạch** của lần thử; kết quả GPU của lần thử là `FrameAttemptOutcome`. Test không suy cái này từ cái kia. Một khung có thể vừa `effects_skipped = 0` vừa `PresentedWithError`.
- Mọi câu "khung `Ok`" khác trong ADR này (K3, QĐ-8, X4) chỉ áp cho trường hợp (a).
- **Kiểm chứng:** X15 (mục 8).

### QĐ-10 — Bộ đếm

- **`Diagnostics`** (cộng dồn, `resource.rs:84`): `effects_degraded`, `effects_skipped` như ADR 0015 QĐ-6/4.2; **không** thêm trường nào khác, trừ bốn bộ đếm của cơ chế hạ ngân sách hiệu dụng sau OOM thật (8.2): `effect_budget_lowerings`, `effect_budget_restores`, `effect_budget_probe_failures`, `effect_budget_floor_hits`.
- **`FrameStats`** (một lần thử): các trường của ADR 0015 QĐ-12/QĐ-15 (`passes` đã có, `targets_created`, `transient_peak_bytes`, `effect_passes`, `effects_cached`, `backdrop_full_redraws`, `effects_deficient`, `effects_retried`, `plan_rebuilds`, `resource_damage_rects`), cộng đề xuất của ADR này (Q20):
  - `effects_degraded`, `effects_skipped`: cùng nghĩa với `Diagnostics`, **tính trong lần thử** (tiền lệ `buffers_created`, `profile.rs:189-191`), để test đặt kỳ vọng mỗi khung mà không trừ hai ảnh chụp;
  - `layers` (lớp được ghép qua target), `layers_flattened` (lớp vẽ thẳng theo QĐ-3), `layers_culled` (rỗng/ngoài đích/`opacity == 0`);
  - `backdrops` (backdrop chạy thật), `shadows` (bóng giải tích đã vẽ, ngoài + trong);
  - `effect_budget_bytes: Option<u64>`, `effect_budget_probe: bool` (ngân sách hiệu dụng dùng cho lần thử và cờ khung thử nâng, 8.2).
- Mọi bộ đếm là tất định khi **mọi** đầu vào sau giống nhau: cảnh, scale, ngân sách và hạn mức `GpuLayer`, trạng thái pool/sổ/cache lớp từ các khung trước (như `FrameStats` đã ghi "cùng trạng thái cache", `profile.rs:160`), và đồng hồ dùng cho lịch thử lại (ADR 0015 QĐ-15). Test dùng đồng hồ giả và chuỗi khung cố định; dùng làm cổng CI (K11, kế hoạch mục 6 cổng 3).
- `pinned_over_quota_bytes` (ADR 0015 QĐ-14) cũng ở `FrameStats`; ADR này không đổi nó.

### QĐ-11 — Nhóm API (ADR 0018 QĐ-13) và quy tắc web

- **Mọi kiểu và hàm của ADR này thuộc nhóm Đồng bộ** ("dựng `DisplayList`"): dữ liệu thuần, không chờ GPU, như nhau trên native và web.
- **Không có API nào trả kết quả GPU.** Kết quả của hiệu ứng (chạy đủ, hạ, lùi) chỉ thấy qua bộ đếm. Bộ đếm của QĐ-10 sinh ở bước lập kế hoạch trên CPU nên có cùng lúc với các bộ đếm khác của `FrameStats`; lỗi GPU của khung (OOM thật, validation, mất device) đi theo `FrameAttemptOutcome` như mọi khung, và trên web tới bất đồng bộ (ADR 0018 QĐ-9); hệ quả cho khung hiện tại và khung sau ở QĐ-9 bảng 2. Không có bản `*_blocking` nào.
- Không hiệu ứng nào của ADR này đọc texture của ứng dụng (bản đồ dịch chuyển đã hoãn, QĐ-7), nên không dùng hợp đồng `Pending/Ready/Failed` của ADR 0013.
- **Không thêm API Native-only.**
- Mã cài đặt tuân K10: không `Instant::now` (hạn thử lại lấy từ `Clock` của `runtime::time`), nhiễu không dùng RNG hệ thống, không luồng, không đọc tệp.
- Shader WGSL phải hợp lệ trên WebGPU (ADR 0018 QĐ-7). Gradient đọc stop từ storage buffer chỉ đọc trong fragment (kế hoạch WP-GRAD): giới hạn storage buffer mỗi stage của WebGPU **chưa kiểm** so với `Limits::default()` của wgpu; phải kiểm **trước** WP-GRAD (mục 8.1, ĐO-WEBGPU).

### QĐ-12 — Biên cộng dồn của chuỗi hiệu ứng: một hàm `effect_chain_bounds`

**Vấn đề** (nhận xét P1-1 của chủ dự án, 2026-12-14; đúng với bản trước, dòng "Lề hiệu ứng" của QĐ-3): bản trước liệt kê lề của từng hiệu ứng mà không nói cách cộng khi lớp có nhiều hiệu ứng. Đọc "lấy lề lớn nhất" thì `[Blur(σ 10), DropShadow(offset (0, 4), σ 8)]` có lề 30 mọi cạnh thay vì 54/50/54/58 (ví dụ dưới), nên bóng bị cắt, damage thiếu (ADR 0017), target và mục cache sai cỡ.

**Một hàm nội bộ** (`pub(crate)`, không công khai), là nguồn duy nhất của mọi biên liên quan hiệu ứng:

```rust
// Phác thảo nội bộ, đơn vị pixel vật lý; không phải API công khai.
pub(crate) struct Insets { left: u32, top: u32, right: u32, bottom: u32 }
pub(crate) struct EffectBounds {
    paint: PixelBox,                  // vùng mà lớp (hoặc hình có bóng) có thể đổi pixel của cha, trước clip tổ tiên
    insets: Insets,                   // tổng lề của chuỗi, đã cộng dồn
    backdrop_read: Option<PixelBox>,  // vùng thu tầng nền (có Backdrop), trước khi kẹp vào gốc backdrop
}
pub(crate) fn effect_chain_bounds(base: PixelBox, shape: Option<PixelBox>, chain: &[EffectStep], scale: f32) -> EffectBounds;
```

`EffectStep` là một bước đã kẹp tham số: phần tử của `LayerPrimitive::effects` **hoặc** bóng của `RectPrimitive` (bóng của hình gọi cùng hàm với chuỗi một bước).

**Định nghĩa tuần tự.** `R₀ = base`; `Rᵢ = fᵢ(Rᵢ₋₁)`; vùng ra của bước `i` là vùng vào của bước `i + 1`; mỗi bước nở theo lề **riêng của nó trên vùng đã nở**. `R ⊕ e` là nới mỗi cạnh `e`; `R + v` là dịch `v`. `reach(σ)` là tầm ảnh hưởng ở pixel của một bước làm mờ (định nghĩa dưới bảng).

| Bước | `f(R)` | Lề (trái, trên, phải, dưới), pixel |
|---|---|---|
| `Blur` σ | `R ⊕ reach(σ)` | `(r, r, r, r)`, `r = reach(σ)` |
| `DropShadow` offset `(dx, dy)`, σ | `R ∪ ((R + (dx, dy)) ⊕ reach(σ))` | `(⌈r − dx⌉⁺, ⌈r − dy⌉⁺, ⌈r + dx⌉⁺, ⌈r + dy⌉⁺)` |
| Bóng ngoài của `RectPrimitive` offset `(dx, dy)`, σ, spread `s` | `R ∪ ((R + (dx, dy)) ⊕ e)`, `e = s + reach(σ)`; hình bóng rỗng (4.2 trường hợp 2) ⇒ `R` | như dòng trên với `e` thay `r` (`e` âm được khi hình bóng chưa rỗng) |
| Bóng trong của `RectPrimitive` | `R` (chỉ vẽ trong hình) | `(0, 0, 0, 0)` |
| `ColorMatrix`, `Noise` | `R` (pixel alpha 0 giữ trong suốt, QĐ-6) | `(0, 0, 0, 0)` |
| `Backdrop` σ_b | vùng ghi: không nở chuỗi nội dung; `paint` cộng thêm hình (bước cuối, dưới bảng). Vùng **đọc**: `hình ⊕ (reach(σ_b) + Δmax)` | `(0, 0, 0, 0)` cho chuỗi nội dung |
| `Refraction` | vùng ghi trong hình; cộng `Δmax` của QĐ-7 (max theo kênh R/G/B, **đã gồm** `dispersion`, đã kẹp trần) vào vùng **đọc** của `Backdrop`; không có `Refraction` ⇒ `Δmax = 0` | `(0, 0, 0, 0)` |

(`⌈x⌉⁺ = max(0, ⌈x⌉)`; `dx`, `dy` là pixel vật lý, `offset × scale`, không làm tròn trước.)

- **Cộng dồn.** Mỗi `f` có dạng `R ⊕ K` với `K` là một hình hộp chứa gốc toạ độ (hoặc hợp của gốc với một hộp), nên biên của chuỗi bằng `base` nới bằng **tổng** lề từng cạnh: `lề_cạnh = Σᵢ lề_cạnh(fᵢ)`. **Không** lấy max. Hệ quả (tính chất toán, không phải lựa chọn): biên **không** phụ thuộc thứ tự các bộ lọc nội dung (tổng giao hoán), dù **ảnh** phụ thuộc thứ tự (QĐ-3 bước 3). Cài đặt tính tuần tự theo bảng; test so với tổng.
- **`reach(σ)`**: `σ_px` là σ đã kẹp theo dp (QĐ-1) × scale, rồi kẹp `MAX_BLUR_SIGMA_PX`; `σ_px < SIGMA_IDENTITY_PX` ⇒ `reach = 0` (bước làm mờ bị bỏ, QĐ-1; bóng vẫn còn phần dịch). Ngược lại `reach(σ) ≥ ⌈3 σ_px⌉`, và bằng **tầm thật** của cài đặt WP-BLUR (cắt nhân, hạ mẫu, lọc khi phóng lại) **ở bậc thô nhất cho phép** (`d = 8`), hàm nội bộ chốt ở WP-BLUR. Lấy bậc thô nhất để biên, damage và khoá cache **không đổi** khi chất lượng hạ hay thử lại (QĐ-8, ADR 0015 QĐ-15). Bóng giải tích của `RectPrimitive` dùng `⌈3 σ_px⌉` (không hạ mẫu).
- **Vùng vào `base` của lớp:** biên quad thật của nội dung (như ADR 0017 QĐ-8, đi xuyên `Clip`/`Segment` và cắt theo clip **bên trong** nội dung), giao với hình nếu có hình (vì `C = M × nội dung`, QĐ-3 bước 2), đổi sang pixel bằng làm tròn **ra ngoài** (floor trái/trên, ceil phải/dưới). Lớp có hình mà không nội dung: `base` rỗng. Bóng của `RectPrimitive`: `base` là biên pixel của `rect`.
- **Kết quả:**
  - `paint = R_n ∪ (hình nếu lớp có Backdrop)`. Mọi pixel lớp có thể đổi ở cha nằm trong `paint` (trước clip tổ tiên).
  - `backdrop_read = hình ⊕ (reach(σ_b) + ⌈Δmax × scale⌉)` khi có `Backdrop`, sau đó kẹp vào gốc backdrop (QĐ-5). `Δmax` là hợp theo kênh (QĐ-7): mọi điểm lấy mẫu `p + Δ_c(p)` của **cả ba** kênh nằm trong `hình ⊕ ⌈Δmax × scale⌉`, nên vùng thu đủ cho kênh lệch xa nhất. Nếu vết lấy mẫu thật của cài đặt (lọc song tuyến của `N` ở độ phân giải hạ `d`) đọc ra ngoài phần đó, WP-REFRACT cộng phần thiếu **trong hàm này** (một chỗ), không ở nơi gọi; X17 (b) bắt trường hợp đó.
  - **Vùng cần làm nguồn** cho một vùng thấy `V` (dùng cho target khi có clip tổ tiên, QĐ-3): `V` nới bằng `insets` **đối xứng** (trái ↔ phải, trên ↔ dưới), vì nội dung ngoài `V` góp vào `V` qua mờ và bóng. Mọi vùng trung gian `Rᵢ ⊆ R_n` (mỗi `K` chứa gốc), nên target cỡ `R_n ∩ (V ⊕ insets đối xứng)` đủ cho mọi bước.
- **Dùng chung, không chỗ nào tự tính lại:** (1) biên lớp và vùng target (QĐ-3); (2) quad bóng ngoài của `RectPrimitive` (QĐ-2, 4.2); (3) damage của lớp và của hình có bóng: cũ ∪ mới của `paint` (ADR 0017 QĐ-8, M-9); (4) culling: `paint ∩ (clip tổ tiên ∩ đích)` rỗng ⇒ `layers_culled`, bóng không quad; (5) cỡ mục cache lớp (ADR 0015 QĐ-11; khoá đã gồm tham số hiệu ứng và scale nên không cần thêm biên vào khoá); (6) vùng thu của backdrop (QĐ-5).
- **Đơn vị:** tính ở pixel vật lý lúc lập kế hoạch (scale đã biết), tất định trên CPU. Không có bản dp riêng (tránh hai nguồn sự thật).

**Ví dụ số** (`reach = 3σ_px`, scale 1, giá trị chỉ để minh hoạ; số thật theo `reach` của WP-BLUR): `base` `[0, 0, 100, 100]`, chuỗi `[Blur(σ 10), DropShadow(offset (0, 4), σ 8)]`. Bước 1: lề `(30, 30, 30, 30)`, `R₁ = [−30, −30, 130, 130]`. Bước 2: `r = 24`, lề `(24, 20, 24, 28)`, `R₂ = R₁ ∪ ([−30, −26, 130, 134] ⊕ 24) = [−54, −50, 154, 158]`. Tổng lề `(54, 50, 54, 58)`. "Lấy max" cho `(30, 30, 30, 30)` và cắt mất 24–28 px bóng. Đảo thứ tự `[DropShadow, Blur]`: cùng `[−54, −50, 154, 158]` (tính chất cộng dồn ở trên), ảnh khác.

**Kiểm chứng:** X14 (mục 8).

---

## 4. API Rust đề xuất — **ĐỀ XUẤT, CHƯA FREEZE**

Vị trí: `graphics/effect.rs` mới (`pub mod effect;` trong `graphics/mod.rs`, cạnh `gradient`, `path`) cho tham số hiệu ứng và bóng; `display_list.rs` cho `RectPrimitive`, `LayerPrimitive`, `LayerShape`, `CacheHint` (dùng `SegmentKey` có sẵn, Q18). Không kiểu nào chứa hay nhắc kiểu `wgpu`/`winit`. Mọi struct tham số là `Copy` (trừ khi ghi khác), `#[non_exhaustive]`, trường công khai chỉ để đọc; dựng bằng `new`/`css`/`with_*`. Giá trị được kẹp ở hàm dựng **và** lại ở lúc vẽ (vì trường công khai có thể bị gán thẳng), như `effective_*` của `RectPrimitive`.

### 4.1 Hằng

Mọi hằng `MAX_*` dưới đây là **ĐỀ XUẤT**: chốt bằng benchmark ở WP tương ứng (mục 8.1), **không freeze** cùng ADR này (nhận xét P2 của chủ dự án, 2026-12-14). Đổi số trước khi freeze không cần sửa ADR, chỉ cần số đo trong mô tả PR.

```rust
// graphics/effect.rs
pub const MAX_EFFECT_SIGMA_DP: f32 = 64.0;        // đề xuất, Q17
pub const MAX_EFFECTS_PER_LAYER: usize = 4;       // bộ lọc nội dung; đề xuất, Q17
pub const MAX_BACKDROPS: usize = 8;               // mỗi khung, mọi gốc; đề xuất, Q9 (D-9)
pub const MAX_REFRACTION_OFFSET_DP: f32 = 64.0;   // trần |Δ|; đề xuất, Q17
// display_list.rs
pub const MAX_LAYER_DEPTH: usize = 8;             // đề xuất, Q17
```
`SIGMA_IDENTITY_PX`, `MAX_BLUR_SIGMA_PX` (QĐ-1, đề xuất 256 px), `MAX_FRAME_PAINT_STOPS` và `K_DISP` (hệ số tán sắc theo kênh, QĐ-7, chốt ở WP-REFRACT) là hằng **nội bộ** (chốt ở WP-BLUR/WP-GRAD/WP-REFRACT), không công khai. Sửa 12: thêm hằng nội bộ `MAX_BACKDROP_GAIN = 4` (tạm, chốt sau M-V3; 4.4).

### 4.2 `RectPrimitive` (mở rộng; phá `Copy`, Q12)

```rust
#[derive(Debug, Clone, PartialEq)]          // bỏ Copy (QĐ-2 (A))
#[non_exhaustive]
pub struct RectPrimitive {
    pub rect: Rect,
    /// Màu nền khi `paint` là `None`; khi có `paint`, là màu lùi (QĐ-8).
    pub fill: Color,
    pub corner_radius: f32,
    pub border: Option<Border>,
    /// Gradient của nền. `None`: tô `fill`. `with_paint` không bao giờ đặt `Paint::Solid` (chuẩn hoá
    /// vào `fill`); trường công khai vẫn gán thẳng được, nên lúc vẽ `Some(Paint::Solid(c))` được xử lý
    /// như `fill = c` (chuẩn hoá lại, không lỗi).
    pub paint: Option<Arc<Paint>>,              // `Arc`: clone của hình không cấp phát
    pub shadow: Option<Arc<BoxShadow>>,
    pub inner_shadow: Option<Arc<BoxShadow>>,
}
impl RectPrimitive {
    // new, rounded, bordered, effective_* giữ nguyên chữ ký.
    /// Tô nền bằng `paint`. `Paint::Solid(c)` ⇒ `fill = c`, `paint = None`.
    #[must_use] pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
    /// Bóng ngoài (ngữ nghĩa CSS box-shadow, QĐ-2).
    #[must_use] pub fn with_shadow(self, shadow: BoxShadow) -> Self;
    /// Bóng trong (ngữ nghĩa CSS inset, QĐ-2).
    #[must_use] pub fn with_inner_shadow(self, shadow: BoxShadow) -> Self;
}

// graphics/effect.rs
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct BoxShadow {
    // Lúc vẽ, sau khi nhân scale, offset, spread và sigma còn bị kẹp vào ±2^14 px vật lý.
    // (±2^14 px là giới hạn của implementation hiện tại, không phải hợp đồng bền vững của API: có thể đổi mà không đổi API.)
    pub offset: Point,   // vectơ dịch (dx, dy), dp; không hữu hạn ⇒ 0
    pub sigma: f32,      // dp, kẹp [0, MAX_EFFECT_SIGMA_DP]
    pub spread: f32,     // dp, âm được; không hữu hạn ⇒ 0
    pub color: Color,
}
impl BoxShadow {
    pub fn new(offset: Point, sigma: f32, color: Color) -> Self;            // spread 0
    /// Tham số như CSS: `blur` là "blur radius", σ = blur / 2.
    pub fn css(offset_x: f32, offset_y: f32, blur: f32, spread: f32, color: Color) -> Self;
    #[must_use] pub fn with_spread(self, spread: f32) -> Self;
}
```
- Giới hạn: một bóng ngoài, một bóng trong mỗi hình (Q14).
- **Bỏ bóng** (không vẽ, không đếm `shadows`, không đếm `effects_skipped`) khi và chỉ khi vùng bóng nhìn thấy chắc chắn rỗng, xét bằng tham số đã kẹp, tính trên CPU lúc lập kế hoạch (tất định):
  1. alpha của `color` bằng 0; hoặc
  2. bóng ngoài: hình bóng sau `spread` rỗng (rộng hoặc cao `<= 0`); hoặc
  3. `σ_px < SIGMA_IDENTITY_PX` (bóng sắc, QĐ-1) **và** `offset == 0` **và** `spread <= 0`. Bóng ngoài khi đó nằm trọn trong hình nên bị cắt hết (QĐ-2); bóng trong khi đó có lỗ chứa trọn hình nên không còn gì.
  - Ngoài ba trường hợp trên và hai trường hợp ở gạch "Không thuộc quy tắc bỏ" dưới đây, bóng được vẽ và đếm, **kể cả σ = 0**: bóng sắc có `offset` hoặc `spread > 0` lộ ra ngoài hình (bóng ngoài) hoặc trong hình (bóng trong). Quy tắc là bảo thủ: vài cấu hình σ = 0 vẫn bị che hết (vd. bóng ngoài có mỗi thành phần của `offset` nhỏ hơn `-spread` về trị tuyệt đối) nhưng vẫn vẽ và đếm, để điều kiện bỏ đơn giản và test đặt được giá trị chính xác (X11).
  - Với σ > 0, `offset == 0` và `spread == 0` **không** bỏ: phần mờ tràn ra ngoài mép hình vẫn nhìn thấy.
  - **Không thuộc quy tắc bỏ:** (a) hình ngoài miền số (sau khi nhân `scale`: có số không hữu hạn, biên vượt `±2^15` px, hoặc rộng/cao quá `2^15` px; miền ±2^15 px cũng là giới hạn của implementation hiện tại, không phải hợp đồng bền vững của API) ⇒ không vẽ bóng nhưng **có đếm** `effects_skipped`, vì bóng có thể nhìn thấy; (b) quad của bóng nằm ngoài clip ⇒ không vẽ, không đếm (culling, QĐ-12).
- Lỗi: không (kẹp). Gradient sai đã bị chặn ở `LinearGradient::new`/`RadialGradient::new`.

### 4.3 `LayerPrimitive`, `LayerShape`, `CacheHint`

```rust
// display_list.rs
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum LayerShape {
    /// Hình chữ nhật bo góc (dp); bán kính kẹp [0, min(w, h)/2]. Mặt nạ SDF có khử răng cưa.
    /// Biến thể `#[non_exhaustive]`: ngoài crate không dựng bằng literal, phải qua `rounded_rect`
    /// (nơi kiểm lỗi). `#[non_exhaustive]` trên enum không chặn việc dựng biến thể.
    #[non_exhaustive]
    RoundedRect { rect: Rect, radius: f32 },
}
impl LayerShape {
    /// Lỗi `InvalidEffect`: rect không hữu hạn hoặc rộng/cao <= 0.
    pub fn rounded_rect(rect: Rect, radius: f32) -> Result<Self, Error>;
}

// Không có `LayerId`: khoá lớp là `SegmentKey` (ADR 0017 QĐ-7, có trên `main` từ PR #101), Q18.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CacheHint { #[default] None, Retain(SegmentKey) }

/// Nhóm lệnh vẽ thành một ảnh rồi ghép một lần (QĐ-3). Trường riêng tư, đọc bằng getter
/// (bất biến đã kiểm khi dựng, như `ClipGroup`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayerPrimitive { /* content: Arc<DisplayList>, shape: Option<LayerShape>, opacity: f32,
                               effects: SmallVec/Vec<Effect>, cache_hint: CacheHint, depth: usize */ }
impl LayerPrimitive {
    /// Lỗi `InvalidEffect`: độ sâu lồng lớp vượt `MAX_LAYER_DEPTH`.
    pub fn new(content: impl Into<Arc<DisplayList>>) -> Result<Self, Error>;
    #[must_use] pub fn with_shape(self, shape: LayerShape) -> Self;
    /// Kẹp [0, 1]; NaN ⇒ 0.
    #[must_use] pub fn with_opacity(self, opacity: f32) -> Self;
    /// Thay danh sách hiệu ứng. Lỗi `InvalidEffect` theo QĐ-9.
    pub fn with_effects(self, effects: impl IntoIterator<Item = Effect>) -> Result<Self, Error>;
    #[must_use] pub fn with_cache_hint(self, hint: CacheHint) -> Self;
    pub fn content(&self) -> &Arc<DisplayList>;
    pub fn shape(&self) -> Option<&LayerShape>;
    pub fn opacity(&self) -> f32;
    pub fn effects(&self) -> &[Effect];
    pub fn cache_hint(&self) -> CacheHint;
}
// enum Primitive { …, Layer(LayerPrimitive) }
impl DisplayList { pub fn push_layer(&mut self, layer: LayerPrimitive); }
```
- Kiểu phần tử của `effects` bên trong (`Vec` hay `SmallVec`) là chi tiết cài đặt; API chỉ lộ `&[Effect]`. `SmallVec` cần phụ thuộc mới (ADR 0017 Q7 "chưa thêm dependency") nên mặc định là `Vec` hoặc mảng cố định `MAX_EFFECTS_PER_LAYER + 2`.
- Lớp **không** `Copy` (chứa `Arc`), như `ClipGroup`.

### 4.4 `Effect` và tham số

```rust
// graphics/effect.rs
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Effect {
    Blur(Blur),
    DropShadow(DropShadow),
    Backdrop(BackdropFilter),
    ColorMatrix(ColorMatrix),
    Noise(Noise),
    Refraction(Refraction),
}
// From<Blur> for Effect, From<DropShadow> for Effect, … (mỗi kiểu một impl)

#[derive(Debug, Clone, Copy, PartialEq)] #[non_exhaustive]
pub struct Blur { pub sigma: f32 }
impl Blur {
    pub fn new(sigma: f32) -> Self;          // dp
    pub fn css(radius: f32) -> Self;         // filter: blur(r): σ = r
}

#[derive(Debug, Clone, Copy, PartialEq)] #[non_exhaustive]
pub struct DropShadow { pub offset: Point, pub sigma: f32, pub color: Color }
impl DropShadow {
    pub fn new(offset: Point, sigma: f32, color: Color) -> Self;
    pub fn css(offset_x: f32, offset_y: f32, blur: f32, color: Color) -> Self; // σ = blur / 2
}

#[derive(Debug, Clone, Copy, PartialEq)] #[non_exhaustive]
pub struct ColorMatrix { pub m: [f32; 20] }  // 4×5 hàng chính, áp lên RGBA thẳng tuyến tính
impl ColorMatrix {
    pub const IDENTITY: Self;
    pub fn new(m: [f32; 20]) -> Self;        // phần tử không hữu hạn ⇒ IDENTITY
    pub fn saturate(s: f32) -> Self;         // 1 = không đổi, 0 = xám
    pub fn brightness(b: f32) -> Self;       // 1 = không đổi
    pub fn contrast(c: f32) -> Self;         // 1 = không đổi
    pub fn grayscale(g: f32) -> Self;        // [0, 1]
    #[must_use] pub fn then(self, next: Self) -> Self; // áp self rồi next
}

#[derive(Debug, Clone, Copy, PartialEq)] #[non_exhaustive]
pub struct Noise { pub amount: f32, pub seed: u32 }
impl Noise { pub fn new(amount: f32) -> Self; #[must_use] pub fn with_seed(self, seed: u32) -> Self; }

#[derive(Debug, Clone, Copy, PartialEq)] #[non_exhaustive]
pub struct BackdropFilter {
    pub sigma: f32,          // dp
    pub saturation: f32,     // 1 = không đổi
    pub brightness: f32,     // 1 = không đổi
    pub tint: Color,         // phủ lên nền đã mờ (premultiplied over)
    pub(crate) noise: f32,   // biên độ hạt [0, 1]; công khai khi WP-GLASS vẽ được
    pub(crate) highlight: f32, // độ sáng viền trong [0, 1]; 0 = không viền; công khai khi WP-GLASS vẽ được
    pub fallback: Option<Color>, // màu lùi đặc (QĐ-8): None = dẫn xuất từ `tint` (alpha 1); Some = đặt riêng; alpha luôn ép về 1 (QĐ-5)
}
impl BackdropFilter {
    pub fn new(sigma: f32) -> Self;          // saturation 1, brightness 1, tint trong suốt, noise 0, highlight 0
    pub fn css(radius: f32) -> Self;         // backdrop-filter: blur(r): σ = r
    /// Preset kính (FX9 + FX10): blur + bão hoà + tint + hạt + viền sáng. Giá trị mặc định
    /// là ĐỀ XUẤT, chủ dự án chốt ở mốc M-V3.
    pub fn glass(tint: Color) -> Self;
    #[must_use] pub fn with_saturation(self, s: f32) -> Self;
    #[must_use] pub fn with_brightness(self, b: f32) -> Self;
    #[must_use] pub fn with_tint(self, tint: Color) -> Self;        // chỉ đổi `tint`; không chạm `fallback`
    #[must_use] pub fn with_noise(self, amount: f32) -> Self;
    #[must_use] pub fn with_highlight(self, amount: f32) -> Self;
    #[must_use] pub fn with_fallback(self, color: Color) -> Self;   // `fallback = Some(color)`, alpha ép về 1
    pub fn effective_fallback(&self) -> Color;                      // màu lùi bộ vẽ dùng (quy tắc dưới)
}

#[derive(Debug, Clone, Copy, PartialEq)] #[non_exhaustive]
pub struct Refraction {
    pub thickness: f32,      // dp, >= 0; 0 ⇒ không khúc xạ (khớp backdrop trần)
    pub ior: f32,            // chiết suất, kẹp [1, 3]; 1 ⇒ không khúc xạ
    pub bevel: f32,          // dp, độ rộng dải viền cong
    pub dispersion: f32,     // [0, 1]; 0 ⇒ ba kênh cùng Δ; > 0 ⇒ Δ_c = (1 + k_c·dispersion)·Δ₀ (QĐ-7), nới vùng thu
    pub specular: f32,       // [0, 1]
}
impl Refraction {
    pub fn new(thickness: f32, ior: f32, bevel: f32) -> Self;      // dispersion 0, specular 0
    #[must_use] pub fn with_dispersion(self, d: f32) -> Self;
    #[must_use] pub fn with_specular(self, s: f32) -> Self;
    // with_displacement(TextureHandle): HOÃN (QĐ-7, Q23), chờ ADR mở rộng Texture API.
}
```
- **Phần chưa công khai của `BackdropFilter`** (sửa 18): `glass`, `with_noise`, `with_highlight` cũng `pub(crate)` tới khi WP-GLASS vẽ được `noise` và `highlight`. Trước khi `LayerPrimitive` công khai, đường công khai duy nhất là `DisplayList::push_backdrop(BackdropPanel)` (phác thảo chữ ký: `changes/WP-BACKDROP-BASIC.md` 1.1; chưa freeze).
- **Giá trị đề xuất của `glass(tint)`** (chưa xem bằng mắt, chốt ở M-V3): `sigma` 20 dp, `saturation` 1,8, `brightness` 1,0, `noise` 0,03, `highlight` 0,35, `fallback` = `None` (dẫn xuất: `tint` với alpha 1). Bóng ngoài của bảng kính **không** nằm trong preset: dùng `RectPrimitive::with_shadow` (ví dụ 5.3), vì bóng ngoài nằm ngoài hình và không là một phần của tầng nền. Preset (và mọi `BackdropFilter`, có hay không `Refraction`) ghép bằng công thức duy nhất của QĐ-3 bước 4: `tint` phủ lên nền đã mờ **bên trong** `N`, rồi `N` thay nền gốc trong hình; không có đường ghép riêng cho kính.
- **Miền của `saturation`, `brightness`**, sửa 12 (2026-12-22; chủ dự án quyết 2026-12-21, WP-BACKDROP Q-K3): trước đây chỉ ghi "1 = không đổi", không có miền. Nay NaN ⇒ 1; âm ⇒ 0; lớn hơn `MAX_BACKDROP_GAIN` (gồm `+∞`) ⇒ `MAX_BACKDROP_GAIN` = 4, trần **tạm**, chốt sau M-V3. Kẹp, không lỗi (QĐ-9 bảng 1, hàng đầu).
- **Trạng thái màu lùi** (sửa 8, theo review Codex r5: bản trước lưu `fallback: Color` mà vẫn hứa `with_tint` "không đổi `fallback` nếu đã đặt riêng"; `new(σ)` và `new(σ).with_fallback(mặc định)` cho cùng trường nhưng cần hành vi khác, nên hứa đó không cài được). Trường `fallback: Option<Color>` mang hai trạng thái rõ: `None` = **dẫn xuất**, `Some(c)` = **đặt riêng**. Quy tắc:
  - `new`, `css`, `glass` đặt `None`. `with_fallback(c)` đặt `Some(c)` với alpha ép về 1, **kể cả** khi `c` bằng màu dẫn xuất hiện tại (không chuẩn hoá về `None`).
  - `with_tint(t)` chỉ đổi `tint`. Dẫn xuất (`None`) ⇒ màu lùi theo `tint` mới; đặt riêng (`Some`) ⇒ giữ nguyên. Không có bước "dẫn xuất lại": `None` được tính lúc đọc, nên gán thẳng trường `tint` cũng cho cùng kết quả.
  - `effective_fallback()` (bộ vẽ dùng đúng hàm này lúc lập kế hoạch lùi): `None` ⇒ `tint` với alpha 1; `Some(c)` ⇒ `c` với alpha 1 (ép lại lúc vẽ vì trường công khai có thể bị gán thẳng, QĐ-5). Thành phần RGB không hữu hạn: `with_effects` trả `InvalidEffect` (QĐ-9 bảng 1; sửa 12, WP-BACKDROP Q-K2; trước đây "kẹp như mọi `Color` của mục 4").
  - Hệ quả cho `==`: `new(σ)` và `new(σ).with_fallback(new(σ).effective_fallback())` **khác nhau** (`None` ≠ `Some`) dù ảnh lùi lúc đó bằng nhau; đó là chủ ý, vì hai giá trị cư xử khác nhau sau `with_tint`. Test: X1.
- `Refraction` **không** phụ thuộc `TextureHandle` (bản đồ dịch chuyển hoãn, QĐ-7). WP-REFRACT không chờ WP-T1.
- Bất biến số dùng làm test (kế hoạch WP-REFRACT): `thickness = 0` **và** `specular = 0` ⇒ ảnh khớp backdrop trần ≤ 1/255 (với `specular > 0` số hạng Fresnel vẫn cộng sáng, nên không khớp); `specular = 0` ⇒ pixel ở vùng phẳng giữa (`d ≥ bevel` cộng dải khử răng cưa) khớp backdrop trần ≤ 1/255 (vì `Δ = 0` ở đó); `bevel = 0` và `specular = 0` ⇒ cả lớp khớp backdrop trần; hình đối xứng ⇒ trường dịch chuyển đối xứng; `dispersion = 0` ⇒ ba kênh cùng `Δ`; trường `Δ_c` CPU (công thức QĐ-7) có `|Δ_c| ≤ Δmax` ở **mọi kênh** và mọi điểm, và `|Δ_c| ≤ MAX_REFRACTION_OFFSET_DP` (X17). `ior = 1` cho `Δ = 0` theo mô hình nhưng không là bất biến test (Fresnel ở `ior = 1` phụ thuộc cách cài).

### 4.5 Thống kê (cộng thêm, struct đã `#[non_exhaustive]`)

```rust
// resource.rs — như ADR 0015 4.2, cộng bốn bộ đếm của 8.2
// Diagnostics { …, effects_degraded: u64, effects_skipped: u64,
//     effect_budget_lowerings: u64, effect_budget_restores: u64,
//     effect_budget_probe_failures: u64, effect_budget_floor_hits: u64 }
// profile.rs — FrameStats { …(ADR 0015 QĐ-12, QĐ-15)…,
//     effects_degraded: u64, effects_skipped: u64,              // trong lần thử
//     layers: u32, layers_flattened: u32, layers_culled: u32,
//     backdrops: u32, shadows: u32,
//     effect_budget_bytes: Option<u64>, effect_budget_probe: bool }  // 8.2
// error.rs — Error::InvalidEffect(String)
```

---

## 5. Ví dụ dùng (đề xuất; chưa biên dịch)

### 5.1 Thẻ có gradient và bóng

```rust
use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::effect::BoxShadow;
use macon_engine::graphics::gradient::{GradientStop, LinearGradient, Spread};

let card = Rect::new(Point::new(24.0, 24.0), Size::new(300.0, 200.0));
let top = Color::rgb(0.20, 0.40, 0.95);
let bottom = Color::rgb(0.10, 0.20, 0.60);
let gradient = LinearGradient::new(
    Point::new(0.0, 24.0), Point::new(0.0, 224.0),     // dp, cùng hệ toạ độ với `card`
    vec![GradientStop::new(0.0, top), GradientStop::new(1.0, bottom)],
    Spread::Clamp,
)?;
let mut list = DisplayList::new();
list.push_rect(
    RectPrimitive::new(card, top)                       // `top` là màu lùi của gradient
        .rounded(12.0)
        .with_paint(gradient)
        .with_shadow(BoxShadow::css(0.0, 8.0, 24.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.30)))
        .with_inner_shadow(BoxShadow::new(Point::new(0.0, 1.0), 0.5, Color::new(1.0, 1.0, 1.0, 0.25))),
);
```

### 5.2 Nhóm mờ dần và bóng cho icon

```rust
use std::sync::Arc;
use macon_engine::display_list::LayerPrimitive;
use macon_engine::graphics::effect::{DropShadow, Effect};

let icon: Arc<DisplayList> = Arc::new(icon_list);       // dùng lại giữa các khung
let faded = LayerPrimitive::new(Arc::clone(&icon))?
    .with_opacity(0.5)                                  // một lần cho cả nhóm, không cộng dồn ở chỗ chồng
    .with_effects([Effect::from(DropShadow::css(0.0, 2.0, 6.0, Color::new(0.0, 0.0, 0.0, 0.4)))])?;
list.push_layer(faded);
```

### 5.3 Bảng kính (backdrop + glass) và khúc xạ

```rust
use macon_engine::display_list::{LayerPrimitive, LayerShape};
use macon_engine::graphics::effect::{BackdropFilter, Effect, Refraction};

let panel = Rect::new(Point::new(40.0, 40.0), Size::new(320.0, 200.0));
// Bóng ngoài: hình trong suốt chỉ mang bóng (bóng bị cắt trong vùng hình, nên kính không thấy nó).
list.push_rect(
    RectPrimitive::new(panel, Color::new(0.0, 0.0, 0.0, 0.0))
        .rounded(16.0)
        .with_shadow(BoxShadow::css(0.0, 12.0, 32.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.25))),
);
let glass = LayerPrimitive::new(panel_content)?
    .with_shape(LayerShape::rounded_rect(panel, 16.0)?)
    .with_effects([
        Effect::from(BackdropFilter::glass(Color::new(1.0, 1.0, 1.0, 0.12))),
        Effect::from(Refraction::new(12.0, 1.5, 18.0).with_specular(0.3)), // bỏ dòng này: glass thường
    ])?;
list.push_layer(glass);
// Đọc kết quả sau khung: ctx.frame_stats().effects_skipped / .backdrops (QĐ-10).
```

---

## 6. Ngân sách (ĐỀ XUẤT từ `ENGINE-FX-PLAN` mục 4; **chưa đo**)

Thời gian GPU timestamp trên RTX 5060, p95 của 200 khung sau 5 khung khởi động (quy ước kế hoạch 4). Số MiB là số tính, không phải VRAM driver cấp. Thiếu số đo thì WP merge với nhãn "ngân sách chưa nghiệm thu" (kế hoạch mục 6 cổng 4). iGPU: ước đoán, chờ Q8.

| Hiệu ứng | Kịch bản | GPU 1080p / 1440p | Bộ nhớ | WP |
|---|---|---|---|---|
| Gradient | 1 gradient toàn màn hình | ≤ 0,05 / ≤ 0,08 ms | buffer paint ≤ 20 B/stop + 16 B/gradient (1.000 × 8 stop ≈ 0,17 MiB/khung) | WP-GRAD |
| Gradient | 1.000 rect, 8 stop | ≤ 0,25 / ≤ 0,4 ms | như trên | WP-GRAD |
| Bóng | 100 thẻ 300×200 dp, σ = 16 dp | ≤ 0,3 / ≤ 0,5 ms | 0 texture, +1 instance/bóng | WP-SHADOW |
| Bóng | 1 bóng toàn màn hình | ≤ 0,1 / ≤ 0,15 ms | như trên | WP-SHADOW |
| Lớp | 20 lớp 400×300 dp ở 1,5x | ≤ 0,3 ms (1080p) | **V1 (sửa 10, chủ dự án duyệt 2026-12-20):** đỉnh tạm = Σ target lớp sống cùng lúc theo mô hình (`transient_peak_bytes` bằng mô hình CPU của cây target, một pass mỗi lớp). Thay tiêu chí cũ "Σ biên lớp lồng sâu nhất": với 20 lớp anh em 600 × 450 px (không lồng) V1 dùng 20 × 1.080.000 = 21.600.000 B ≈ 20,6 MiB, **gấp 20 lần** 1.080.000 B của tiêu chí cũ (số tính). Chênh lệch được ghi nhận, không coi là đạt tiêu chí cũ; tối ưu tái sử dụng target sau V1: issue #174. **Sửa 13 (2026-12-22; chủ dự án quyết Q-P3 ngày 2026-12-21, PR #195 bình luận `7899091090`):** trước đây chỉ có tiêu chí V1 theo `transient_peak_bytes`; nay tiêu chí **sau #174** là **byte vật lý** (Σ byte danh nghĩa của các ô pool khác nhau mà lần thử dùng) bằng mô hình cấp ô trên kế hoạch SP (tách pass cha 1 mẫu, chỉ khi byte vật lý giảm và đúng thứ tự vẽ). Cảnh trên: 21.600.000 → 1.080.000 B, là số mô hình, chưa phải số đo. Số vật lý (`transient_physical_bytes`) là `pub(crate)`, không thêm API công khai; `transient_peak_bytes` giữ nghĩa đỉnh khoảng sống. V1 của WP-LAYER giữ tiêu chí sửa 10 | WP-LAYER; sau #174: WP-LAYER-POOL |
| Blur | toàn màn hình, σ ≤ 8 px | ≤ 0,6 / ≤ 1,0 ms | `d=1`: 15,82 / 28,13 MiB | WP-BLUR |
| Blur | toàn màn hình, 8 < σ ≤ 64 px | ≤ 0,5 / ≤ 0,9 ms | `d=2`: 3,96 / 7,03; `d=4`: 0,99 / 1,76 MiB | WP-BLUR |
| Blur | toàn màn hình, 64 < σ ≤ 256 px (`d = 8`, nhân rộng, QĐ-8) | chưa đặt (kế hoạch không nêu) | `d=8`: 0,25 / 0,44 MiB (số tính, cùng cách tính hai hàng trên) | WP-BLUR |
| DropShadow | chữ 1 dòng, σ = 4 dp | ≤ 0,1 ms | — | WP-BLUR |
| Backdrop | 4 bảng × 25% màn hình, σ = 24 px, gồm chép `R` | ≤ 1,5 / ≤ 2,5 ms (số kế hoạch, soạn trước sửa 6: chưa gồm pass chép `B̂`; sửa 12: hai số giữ nguyên và nay gồm cả pass chép `B̂`, chỉ nghiệm thu bằng số đo RTX) | **V1 (sửa 12, chủ dự án quyết 2026-12-21, WP-BACKDROP Q-K10):** tổng byte target backdrop cấp trong khung, gồm `B̂`, bằng đúng mô hình P-K (`changes/WP-BACKDROP.md` 3.5); cảnh S-BD4 (bốn ô góc phần tư) 1080p: 11.893.760 B = 11,34 MiB ngoài `R` (số tính; **sửa 17**, target mờ `Rgba16Float`, mục 12; trước đó 10.094.080 B = 9,63 MiB). Không là trần mới cho mọi cảnh; `ResourceBudget` cứng giữ nguyên; giảm `B̂`/tái sử dụng theo khoảng sống là nợ, không nới ngầm. **Trước đây** (nay chỉ là mốc cũ của phần blur): tạm ≤ 2 MiB (1080p, `d = 4`) ngoài `R` (7,91 / 14,06 MiB). **Thêm (sửa 6):** `B̂` của bảng (QĐ-3 bước 4; sửa 12: ở mọi gốc), hộp hình × 4 B ở độ phân giải đầy đủ: 1,98 / 3,52 MiB mỗi bảng 25% màn hình (số tính); `FramePlan` dùng lại giữa các bảng thì đỉnh thêm một bản, không thì tới 4 bản | WP-SCENE, WP-BACKDROP |
| Glass | thêm so với backdrop trần | ≤ 0,1 / ≤ 0,15 ms | — (kế hoạch không nêu; suy ra từ "một pass `Composite`", chưa kiểm) | WP-GLASS |
| Glass | scene "Glass Dashboard" 1440p | ≤ 1,7 ms | — | WP-GLASS (M-V3) |
| Refraction | thêm mỗi phần tử 25% màn hình so với glass (1080p), `dispersion = 0` (một mẫu `N` mỗi pixel) | ≤ 0,3 ms | như backdrop, vùng thu nới thêm `Δmax` (QĐ-12); không texture (bản đồ dịch chuyển hoãn) | WP-REFRACT |
| Refraction | như trên, `dispersion > 0` (ba mẫu `N` mỗi pixel trong hình, QĐ-7: số lần đọc texture của phần khúc xạ **× 3**) | chưa đặt (kế hoạch không nêu; ước lượng thô: phần đọc texture của pass ghép × 3, chưa đo) | vùng thu nới theo `Δmax` **đã gồm** `dispersion` (tới `1 + K_DISP` lần `Δmax` của `dispersion = 0`, dưới trần): byte bản chép/mờ tăng theo `(w + 2Δmax)(h + 2Δmax)` | WP-REFRACT (đo cả `dispersion` 0 và 1) |
| Refraction | 3 điều khiển 1440p | ≤ 2 ms tổng | — | WP-REFRACT (M-V4) |
| Cache | khung trúng cache, 4 bảng | ≤ 0,1 ms. Sửa 7: chỉ đúng cho lớp **không** `Backdrop`. Lớp có `Backdrop` trúng cache chỉ bỏ bước 2–3 (QĐ-4), vẫn tốn bước 1 và 4 như hàng Backdrop | mỗi bảng = biên × 4 B (`C'`) | WP-FXCACHE |

- Dung sai golden (kế hoạch, chờ Q3, Q4): gradient ≤ 3/255; bóng rect sắc ≤ 3/255, rect bo góc ≤ 6/255; blur `d = 1` ≤ 3/255, `d > 1` max ≤ 8/255 và trung bình ≤ 1/255; glass/refraction: golden khoá hồi quy GPU-vs-GPU ≤ 3/255 + bất biến số.
- **Lớp (X5), sửa 10, chủ dự án duyệt 2026-12-20:** oracle là **khoảng độc lập**. Tham chiếu CPU mô hình hoá target lớp sRGB 8 bit theo từng lần ghi: mỗi lần ghi trung gian có tập mã có thể (lệch một mã khi giá trị trước làm tròn nằm trong `ε_q` của điểm hoà), cho khoảng `[lo, hi]` mỗi kênh; GPU phải nằm trong `[lo − 1, hi + 1]` ở mọi pixel có oracle CPU. Golden dùng cảnh có `lo = hi` (và bằng lý tưởng `f64`) ở mọi pixel ngoài dải mặt nạ; ở đó **giữ** `|GPU − ref| ≤ 3/255`. So với lý tưởng `f64` (không lượng tử hoá trung gian, làm tròn một lần ở đầu ra) ngoài golden chỉ là **số đo** (ĐO-L3), không phải cổng: target 8 bit lưu mã đã làm tròn nên lệch là hành vi đúng. Ba phản ví dụ (suy ra từ mô hình bằng số hữu tỉ chính xác, `ε_q = 0,4`, chưa đo GPU): (1) một lá đen alpha `254,91/255`, opacity `1 − 0,035/255`, nền trắng: RGB khoảng `[0, 0]`, lý tưởng 2; (2) 20 lá đen alpha `0,09/255`, opacity 0,99, nền trong suốt: alpha khoảng `[0, 0]`, lý tưởng 2; (3) như (2) với 50 lá: alpha khoảng `[0, 0]`, lý tưởng 4 (> 3). Chi tiết: kế hoạch WP-LAYER (`changes/WP-LAYER.md` 6.1, phụ lục A.10; PR #173).
- Giới hạn của ADR này (`MAX_*`) cũng là **đề xuất chưa đo**, **không freeze** cùng ADR; số chốt bằng benchmark và sau mốc thị giác (Q9, Q17, mục 8.1).
- **Blur (Q4), sửa 11, chủ dự án quyết 2026-12-20** (kế hoạch WP-BLUR Q-B3): hai oracle độc lập; con số của Q4 không đổi. (1) **Oracle CPU lý tưởng:** Q4 (`d = 1` ≤ 3/255; `d > 1` max ≤ 8/255 và trung bình ≤ 1/255) là cổng của **thuật toán** blur tính bằng `f64` trên CPU (cùng chuỗi pass hạ/chập/phóng, không lượng tử trung gian) so với Gaussian lý tưởng `f64`. (2) **Oracle khoảng GPU:** ảnh GPU phải nằm trong khoảng `[lo, hi]` mỗi kênh của mô hình target 8 bit theo từng lần ghi (như oracle khoảng của WP-LAYER, Q-L11). (3) Lệch ảnh GPU so với lý tưởng **chỉ đo** (báo số, không phải cổng). Lý do: với target 8 bit, ảnh GPU hợp lệ có thể rộng tới 22 mã ở rect đen trên nền trắng `d = 1` (mô hình của kế hoạch WP-BLUR, chưa đo GPU), nên "ảnh GPU ≤ 3/255 so lý tưởng" không chứng minh được trước khi đo, test có thể đỏ dù cài đặt đúng. Dòng "Dung sai golden" ở trên, phần blur, đọc theo đoạn này.
- **Bộ nhớ display list khi `RectPrimitive` bỏ `Copy`** (QĐ-2 (A), Q12): chưa có số, nên **không** đặt ngân sách "không tăng quá X" (không có cơ sở). WP-GRAD **báo số** trước và sau: `size_of::<RectPrimitive>()`, `size_of::<Primitive>()`, và RAM của một display list lớn (mục 8.1, ĐO-RAM). Quyết định `Option<Box<Paint>>` (R-2) dựa trên số đó.
- **σ lớn ở `d = 8` với nhân rộng** (hàng "64 < σ ≤ 256 px"): chưa có ngân sách ms. Đo trên RTX 5060 (mục 8.1, ĐO-SIGMA), ưu tiên thấp.

---

## 7. Phá API và di chuyển

**Phá (chỉ nếu Q12 chọn (A)):** `RectPrimitive` mất `Copy`. Thủ tục: G0 (ADR 0013 K12; ADR 0017 mục 5), theo thứ tự WP của kế hoạch (WP-GRAD rồi WP-SHADOW): (1) **trước** WP-GRAD: macon-ui và test của engine bỏ dựa vào `Copy` (các chỗ ở mục 1.4 và chỗ trình biên dịch báo; thêm `.clone()` là đủ), không đổi API engine; (2) WP-GRAD đo và báo số bộ nhớ (ĐO-RAM, mục 8.1) **trước**, rồi thêm trường `paint` **cùng** `with_paint`, bỏ `Copy`, cùng lúc vẽ được gradient (không công khai `with_paint` trước khi vẽ được, mục 9), ghi `docs/RELEASE_NOTES.md`; macon-ui bump `rev`, chạy `engine-compat`; (3) WP-SHADOW thêm `shadow`/`inner_shadow` và `with_shadow`/`with_inner_shadow` (cộng thêm, `BoxShadow` là `Copy`). Cách sắp này là đề xuất; PM lập lịch.

**Cộng thêm:** `Primitive::Layer`, `LayerPrimitive`, `LayerShape`, `CacheHint`, `DisplayList::push_layer`, mô-đun `graphics::effect`, `Error::InvalidEffect`, trường mới của `RectPrimitive`, `Diagnostics`, `FrameStats`.

**Đổi hành vi:**
1. Mã ngoài crate duyệt `DisplayList` (dump golden của macon-ui) gặp `Primitive::Layer` qua nhánh `_` và bỏ qua nội dung, như với `Segment` (ADR 0017 QĐ-7). `iter_flat` của ADR 0017 (Q5: bảo toàn ngữ nghĩa clip) **không thể** trải phẳng một lớp mà giữ được opacity/hiệu ứng; đề xuất: `iter_flat` trả chính `Primitive::Layer` như một nút đục, không đi vào nội dung (mục 11, M-10).
2. Tài liệu mô-đun `display_list.rs:5-11` và `RectPrimitive` (`:36-40`) sửa theo tính năng mới.

---

## 8. Kiểm chứng (tối thiểu cho từng WP; WP thêm theo kế hoạch)

| # | Test | Loại | WP |
|---|---|---|---|
| X1 | Hàm dựng kẹp: σ/opacity/amount/ior NaN, âm, vô cực, quá trần ⇒ giá trị trung tính hoặc trần; `with_paint(Solid)` chuẩn hoá; `BackdropFilter::with_fallback(c)` với alpha 0, 0,3, NaN ⇒ `fallback == Some(c')` với `c'.a == 1` (RGB giữ nguyên). **Trạng thái màu lùi** (sửa 8, 4.4): (i) `new(σ)` ⇒ `fallback == None`; `new(σ).with_tint(t₂).effective_fallback()` = `t₂` alpha 1 (dẫn xuất theo `tint` mới); `glass(t₁).with_tint(t₂)` cũng vậy; (ii) `new(σ).with_fallback(c).with_tint(t₂)` ⇒ `effective_fallback()` = `c` alpha 1 (giữ); (iii) **ca của review**: `f₀ = new(σ).effective_fallback()`; `x = new(σ).with_fallback(f₀)` ⇒ `x.fallback == Some(f₀)`, `x != new(σ)`; `x.with_tint(t₂).effective_fallback() == f₀`, còn `new(σ).with_tint(t₂).effective_fallback()` = `t₂` alpha 1 (`t₂ ≠ f₀`); (iv) gán thẳng `tint` trên giá trị `None` ⇒ `effective_fallback()` theo `tint` mới. **Đột biến** (ghi kết quả trong mô tả PR): `with_tint` ghi đè màu lùi kể cả khi đặt riêng ⇒ (ii), (iii) đỏ; lưu màu dẫn xuất lúc `new` (không theo `tint` mới) ⇒ (i), (iv) đỏ; `with_fallback` chuẩn hoá về `None` khi màu bằng màu dẫn xuất ⇒ (iii) đỏ | CPU | WP-GRAD, WP-SHADOW, WP-LAYER |
| X2 | `with_effects` lỗi đúng: 5 bộ lọc nội dung; 2 `Backdrop`; 2 `Refraction`; `Refraction` không `Backdrop`; `Backdrop` trên lớp không hình; lồng `MAX_LAYER_DEPTH + 1` (xuyên `Clip`); độ sâu clip vượt `MAX_CLIP_DEPTH` xuyên `Layer`. **Lồng gián tiếp qua `Segment`** (QĐ-3, bảng độ sâu): `Layer → Segment → Layer …` đúng `MAX_LAYER_DEPTH` ⇒ `Ok`, thêm một mức ⇒ `InvalidEffect`; `Clip → Layer → Segment → Clip …` vượt `MAX_CLIP_DEPTH` ⇒ `InvalidClip`; segment lồng nhiều tầng giữa hai lớp không tăng độ sâu lớp; **`Layer → Viewport → Layer …` cũng đếm** (viewport không đặt lại độ sâu lớp, Q24), gồm ca gán thẳng `ViewportPrimitive::content` trước `push_viewport`. **Trần lồng chung (E-D1, kẹp lúc dựng):** chuỗi `Segment`/`Layer`/`Clip`/`Viewport` xen kẽ đúng `MAX_SEGMENT_DEPTH` tầng (sửa 6: trên mọi đường **tối đa `MAX_LAYER_DEPTH` lớp** và độ sâu clip tối đa `MAX_CLIP_DEPTH`, để mọi `LayerPrimitive::new`/`ClipGroup::new` trả `Ok`; còn lại là `Segment`/`Viewport`) ⇒ giữ nguyên; thêm một tầng `Segment` **ở ngoài cùng** ⇒ `depth() == MAX_SEGMENT_DEPTH`, **lệnh vừa thêm được giữ**, lệnh ở độ sâu `MAX_SEGMENT_DEPTH + 1` (đầu **trong** của chuỗi cũ) bị bỏ cùng nội dung (lá có chữ ⇒ `has_text() == false`), `too_deep` bằng 1 ở đúng list trực tiếp chứa nó (nội dung của lệnh ở độ sâu `MAX_SEGMENT_DEPTH`) và 0 ở mọi list khác; vẽ thì `nested_too_deep` đúng số mô hình (lớp tính chung như segment, không đặt lại). Sửa 7, theo review Codex r4: bản trước ghi "lệnh ngoài cùng vượt trần bị bỏ", dễ đọc thành lệnh vừa thêm bị bỏ; mã (`DisplayList::push`, `display_list.rs:602-613`) giữ lệnh vừa thêm và chỉ bỏ phần sâu bên trong nó. Chuỗi dựng **có định danh** để phân biệt hai đầu: mỗi `Segment` mang `SegmentKey` bằng độ sâu dự kiến của nó, mỗi `Layer` mang `CacheHint::Retain` với khoá riêng; test duyệt từ ngoài vào và so dãy khoá còn lại với mô hình (khoá của lệnh vừa thêm có, khoá của đầu trong cũ không). Biến thể: lệnh ở độ sâu `MAX_SEGMENT_DEPTH + 1` là `Layer` ⇒ lớp đó bị bỏ, `layer_depth()` tính lại. **Ca stack** (sửa 6, theo review Codex r3: bản trước ghi "10.000 tầng segment xen lớp", không dựng được vì lớp thứ `MAX_LAYER_DEPTH + 1` trên một đường làm `LayerPrimitive::new` trả lỗi): 10.000 tầng lồng, trong đó **đúng `MAX_LAYER_DEPTH` tầng là `Layer`**, đặt trong `MAX_SEGMENT_DEPTH` tầng ngoài cùng (còn lại sau kẹp, nên phép đo stack có lớp trên đường vẽ), **mọi tầng còn lại là `Segment`** ⇒ mọi `LayerPrimitive::new` trả `Ok`, kẹp còn `MAX_SEGMENT_DEPTH`, `layer_depth() == MAX_LAYER_DEPTH`, `Clone`, `Debug`, `==`, huỷ, `has_text`, `iter_flat` và vẽ không tràn stack 1 MiB (cách `offscreen_segment_depth_fits_a_one_mib_stack` của E-D1, `offscreen.rs:1158`). **Ca vượt trần lớp, riêng:** cùng chuỗi nhưng dựng thêm lớp thứ `MAX_LAYER_DEPTH + 1` trên cùng đường (xuyên `Segment`, và một biến thể xuyên `Viewport`) ⇒ `LayerPrimitive::new` trả `Error::InvalidEffect`, không panic, list đã dựng trước đó không đổi (`depth()`, `layer_depth()`, `==` với bản chụp trước lời gọi); mô hình tham chiếu không kẹp của E-D1 (`changes/E-D1.md` mục 4) mở rộng thêm nút lớp. **Đột biến** (hook `DEPTH_MUTATION` của E-D1 thêm biến thể): `Primitive::nesting` không đếm `Layer`; `limit_content` không kẹp nội dung lớp; `layer_depth` bỏ qua `Segment` hoặc đặt lại ở `Viewport`; `max_clip_depth` bỏ qua `Layer`; `push` bỏ chính lệnh vừa thêm thay vì kẹp nội dung của nó (sửa 7) ⇒ ca tương ứng phải đỏ | CPU (+ GPU lavapipe cho ca vẽ) | WP-LAYER |
| X3 | `css` ⇔ `new`: `BoxShadow::css(.., blur, ..)` có σ = blur/2; `Blur::css(r)` có σ = r | CPU | WP-SHADOW, WP-BLUR |
| X4 | Mỗi hàng của bảng QĐ-8: ép **sổ từ chối** / không `R` / vượt `MAX_BACKDROPS` ⇒ ảnh bằng tham chiếu CPU của phương án lùi, khung `Ok` (QĐ-9 bảng 2 (a)), offscreen **không** `Err`, `effects_skipped` đúng giá trị. Hàng `Backdrop`: thêm ca gán thẳng `fallback = Some(c)` với `c` alpha 0,3 (không qua `with_fallback`) ⇒ ảnh bằng ca alpha 1 (`max_channel_diff == Some(0)`), không lộ nội dung phía sau | GPU lavapipe + CPU | mỗi WP |
| X5 | Group opacity: hai hình chồng nhau trong lớp opacity 0,5 khác hẳn opacity từng hình ở điểm chồng; khớp tham chiếu CPU: golden ≤ 3/255 (cảnh có khoảng `lo = hi`), mọi pixel khác GPU ∈ `[lo − 1, hi + 1]` của oracle khoảng; lệch so với lý tưởng `f64` chỉ là số đo (sửa 10, mục 6) | GPU lavapipe | WP-LAYER |
| X6 | Gốc backdrop: bảng kính trong lớp opacity < 1 chỉ thấy nội dung lớp; bảng chồng bảng thấy bảng dưới; khung chỉ có backdrop lồng vẫn đi F (không D); ép thiếu `R` ⇒ backdrop ở gốc lùi, backdrop lồng vẫn chạy; lớp gốc lùi ⇒ backdrop lồng lùi | GPU lavapipe + bộ đếm | WP-BACKDROP |
| X7 | Bộ đếm `FrameStats` của QĐ-10 có giá trị kỳ vọng chính xác cho cảnh mẫu (lớp phẳng hoá, lớp rỗng, 9 backdrop) | GPU lavapipe | WP-LAYER, WP-BACKDROP |
| X8 | Nhiễu tất định: hai lần chạy bằng tuyệt đối; dịch lớp nguyên pixel ⇒ hạt đi theo | GPU lavapipe | WP-GLASS |
| X9 | Bất biến refraction (4.4), gồm vùng phẳng giữa và `bevel = 0` khớp backdrop trần (`Δ = 0`); trường `Δ` tính trên CPU theo công thức QĐ-7 khớp bản shader (đọc ra qua ảnh của nền kẻ ô) trong dung sai của WP-REFRACT; hình đối xứng ⇒ ảnh đối xứng | GPU lavapipe + CPU | WP-REFRACT |
| X10 | Damage: đổi tham số hiệu ứng ⇒ vùng hỏng = `paint` (QĐ-12) cũ ∪ mới; ảnh có `R` (P) bằng vẽ toàn khung (`max_channel_diff == Some(0)`) | GPU lavapipe | WP-LAYER sau E-D3 |
| X11 | Bóng σ = 0 (4.2): bóng ngoài σ = 0 với `offset` (8, 8) dp; bóng ngoài σ = 0 với `offset` 0, `spread` 4 dp; bóng trong σ = 0 với `offset` (4, 0) dp ⇒ bóng sắc nhìn thấy, khớp tham chiếu CPU (bóng rect sắc ≤ 3/255, bo góc ≤ 6/255), `shadows` = 1 mỗi cảnh. Ba trường hợp bỏ (alpha 0; `spread` làm hình bóng rỗng; σ = 0, `offset` 0, `spread` ≤ 0) ⇒ ảnh bằng hình không bóng (`max_channel_diff == Some(0)`), `shadows` = 0, `effects_skipped` = 0. σ > 0, `offset` 0, `spread` 0 ⇒ vẽ, `shadows` = 1 | GPU lavapipe + CPU | WP-SHADOW |
| X12 | Backdrop + bộ lọc nội dung (QĐ-3 bước 1–4): lớp có hình, `Backdrop` σ = 8 dp và `Blur` σ = 4 dp, nội dung là một hình nhỏ giữa lớp; nền phía sau là bàn cờ. (a) Pixel trong hình, cách nội dung hơn `3σ` của `Blur`: bằng ảnh cùng lớp **không** `Blur` (`max_channel_diff == Some(0)`): tầng nền không bị `Blur` làm mờ thêm. (b) Toàn lớp khớp tham chiếu CPU của công thức duy nhất QĐ-3 bước 4 với `C' = blur(M × nội dung)` (sửa 6; bàn cờ đục nên ca này không phân biệt công thức cũ, X19 phân biệt). (c) Thay `Blur` bằng `ColorMatrix::grayscale(1)` (gộp vào pass ghép): nội dung xám, tầng nền giữ màu. (d) Thêm `DropShadow`: bóng nằm trên tầng nền, dưới nội dung. `targets_created` và `effect_passes` có giá trị kỳ vọng chính xác cho từng cảnh | GPU lavapipe + CPU | WP-BACKDROP |
| X13 | σ lớn ở scale > 1 (QĐ-1, QĐ-8): `Blur` và `Backdrop` σ = 64 dp ở scale 2 (128 px) ⇒ chạy ở `d = 8`, khớp tham chiếu CPU Gaussian σ = 128 px trong dung sai `d > 1` (phần `Blur`, sửa 11: theo hai oracle của mục 6 "Blur (Q4)": thuật toán `f64` trong dung sai `d > 1`, ảnh GPU trong khoảng 8 bit), `effects_degraded` = 0, `effects_skipped` = 0, `passes` bằng cảnh σ = 32 dp ở scale 2 (64 px, `d = 8`). Scale 5, σ = 64 dp (320 px, bị kẹp) ⇒ ảnh bằng cảnh σ = 51,2 dp ở scale 5 (256 px) (`max_channel_diff == Some(0)`), bộ đếm bằng nhau. Ép thiếu tài nguyên ở σ = 128 px ⇒ lùi ngay (không bậc hạ), `effects_skipped` đúng giá trị | GPU lavapipe + CPU | WP-BLUR, WP-BACKDROP |
| X14 | Biên cộng dồn (QĐ-12). **(a) Công thức tay:** `base` `[0, 0, 100, 100]`, scale 1, `[Blur(σ 10), DropShadow(offset (0, 4), σ 8)]` ⇒ `insets` = `(r₁₀ + r₈, r₁₀ + r₈ − 4, r₁₀ + r₈, r₁₀ + r₈ + 4)` với `rσ = reach(σ)` (bằng `(54, 50, 54, 58)` khi `reach = 3σ`); thêm ca `offset` âm, `offset` lẻ pixel, scale 1,5 và 2, bóng ngoài `RectPrimitive` có `spread` âm/dương, bóng trong (lề 0), `ColorMatrix`/`Noise` (lề 0), `Backdrop` + `Refraction` (`backdrop_read` = hình ⊕ (`reach(σ_b)` + `⌈Δmax × scale⌉`), `dispersion` 0 và > 0: ca số ở X17). **(b) Ngẫu nhiên** (PRNG tự viết, seed cố định, không thêm dependency): chuỗi 1..`MAX_EFFECTS_PER_LAYER` bộ lọc nội dung với σ, offset, scale và nội dung ngẫu nhiên; mô hình CPU tham chiếu (CPU-REF-BLUR, CPU-REF-SHADOW của kế hoạch: Gaussian `f64`, cắt nhân đúng như cài đặt, không lượng tử) ⇒ mọi pixel có giá trị khác 0 nằm trong `paint`; với GPU lavapipe, mọi pixel đổi so với ảnh không có lớp nằm trong `paint`. **(c) Thứ tự:** đảo thứ tự hai bộ lọc ⇒ `insets` bằng nhau (cộng dồn giao hoán) **và** ảnh khác nhau; tính tuần tự bằng tính tổng. **(d) Đột biến:** thay tổng bằng max, chỉ lấy bước cuối, bỏ phần dịch `offset`, đổi dấu `dx`/`dy`, quên `spread` ⇒ (a) hoặc (b) phải đỏ (ghi kết quả từng đột biến trong mô tả PR). **(e) Dùng chung:** quad bóng của `RectPrimitive`, damage khi đổi tham số (cũ ∪ mới), culling và vùng target đều lấy từ `effect_chain_bounds` (test đặt giá trị cho từng nơi trên cùng cảnh) | CPU + GPU lavapipe | WP-SHADOW (bóng), WP-LAYER, WP-BLUR |
| X15 | Lỗi GPU sau cấp phát (QĐ-9 bảng 2), dùng điểm tiêm lỗi sau cấp phát của ADR 0015 (T-ledger, T-pin): **(b)** đường khung native (không cần cửa sổ: ở mức hàm kết quả khung như test của `gpu/frame.rs`, và runtime headless) tiêm OOM vào scope của khung có lớp `Blur` ⇒ `ResourceExhausted`, `PresentedWithError`, có `PlatformEvent::Frame`; `effects_skipped` của khung đó bằng số lúc lập kế hoạch (0); khung kế (đồng hồ giả, tới `QualityRetry`) vẽ toàn khung, phần tử từng `deficient` được thử lại; không vòng OOM (đếm số khung trong 60 s đồng hồ giả ≤ `N_RETRY_MAX + 1`). **(c)** offscreen (hợp đồng chỉ là bảng 2 (c), không nhắc lại ở đây): tiêm OOM ⇒ `Err(Error::Budget)`, không ảnh. Lỗi tiêm **một lần** rồi hết: lần `render` kế lập kế hoạch lại và `Ok` vì điều kiện tiêm đã hết; X15 không kiểm ngân sách hiệu dụng đã hạ (X18 kiểm, 8.2); test không khẳng định điều gì về tài nguyên thật. Lỗi tiêm **kéo dài** (điều kiện tiêm không phụ thuộc kế hoạch): mỗi lần `render` trả `Err(Error::Budget)`, đúng một lần thử mỗi lệnh gọi (đếm số lần cấp phát/submit), không vòng thử lại trong `render`. **(e)** tiêm validation ⇒ `GpuError`/`Err(Error::Device)`, **không** thử lại theo QĐ-15, `effects_degraded` không tăng. **(d)** web: mô phỏng kết quả scope tới trễ 1 và 2 lượt (bộ giả `FrameCheck` của E-W1b) ⇒ hạ/lùi áp từ khung đầu tiên mã hoá sau khi kết quả tới, không sớm hơn; chạy khi E-W1b có | GPU lavapipe + CPU | WP-LAYER, WP-BLUR; (d) sau E-W1b |
| X16 | `ColorMatrix` (QĐ-6): **(a)** kênh tuyến tính 0,8, alpha 0,5: danh sách `[brightness(2), brightness(0,5)]` ⇒ 0,5; một phần tử `brightness(2).then(brightness(0,5))` ⇒ 0,8 (tham chiếu CPU `f64`, ≤ 1/255 sau lượng tử); **(b)** ma trận có hằng số ở hàng alpha (`m[19] = 1`) trên pixel trong suốt ⇒ vẫn `(0, 0, 0, 0)`, biên lớp không đổi; **(c)** `IDENTITY` trên ảnh premultiplied alpha bất kỳ ⇒ khớp ảnh gốc ≤ 1/255; **(d)** hai `ColorMatrix` cuối danh sách ⇒ `effect_passes` không tăng so với một; **(f)** alpha một phần, có hằng số: pixel premultiplied tuyến tính `(0,2, 0, 0, 0,5)` (đỏ thẳng 0,4, alpha 0,5), ma trận = `IDENTITY` với `m[4] = 0,2` (cộng 0,2 vào kênh đỏ) ⇒ đúng `(0,3, 0, 0, 0,5)` (bỏ nhân alpha ⇒ 0,4; +0,2 ⇒ 0,6; nhân lại ⇒ 0,3), ≤ 1/255; áp thẳng lên premultiplied cho `(0,4, 0, 0, 0,5)`, lệch 0,1; **(e)** đột biến: cài đặt gộp ma trận của danh sách ⇒ (a) đỏ; bỏ kẹp ⇒ (a) đỏ; áp lên premultiplied ⇒ **(f) đỏ** ((c) không bắt được vì `IDENTITY` giữ pixel cả hai cách; ma trận chỉ nhân hay hoán kênh, không hằng số, cũng giao hoán với nhân alpha nên không bắt được) | CPU + GPU lavapipe | WP-GLASS (gộp pass), WP-LAYER |
| X17 | Vùng đọc của `Refraction` khi có `dispersion` (QĐ-7, QĐ-12). **(a) Ca số tính tay** (`Δ₀max = 2 · thickness · (1 − 1/ior)`; số dưới dùng `K_DISP = 0,5` để minh hoạ, test viết kỳ vọng theo hằng thật): (1) `thickness` 12 dp, `ior` 1,5, `bevel` 18 dp (ví dụ 5.3), scale 2, `dispersion` 0 ⇒ `Δ₀max = 24 × (1/3) = 8` dp, `Δmax = 8` dp, lề đọc `⌈8 × 2⌉ = 16` px; (2) như (1), `dispersion` 1 ⇒ `Δmax = 1,5 × 8 = 12` dp, lề 24 px; (3) `dispersion` 0,5 ⇒ `Δmax = 1,25 × 8 = 10` dp, lề 20 px; (4) **trần sau tán sắc**: `thickness` 60 dp, `ior` 2, scale 1, `dispersion` 1 ⇒ `Δ₀max = 60` dp (dưới trần 64), `1,5 × 60 = 90` ⇒ `Δmax = 64` dp, lề 64 px; (5) `thickness` 100 dp, `ior` 3, `dispersion` 0 ⇒ `200 × 2/3 ≈ 133,3` ⇒ `Δmax = 64` dp; (6) **`bevel` 0** (sửa 7): như (2) (`thickness` 12 dp, `ior` 1,5, scale 2, `dispersion` 1) nhưng `bevel` 0 ⇒ `Δmax = 0`, lề 0 px, `backdrop_read = hình ⊕ reach(σ_b)`, bằng `backdrop_read` của cùng lớp không có `Refraction`. Mỗi ca kiểm `backdrop_read = hình ⊕ (reach(σ_b) + lề)` từ `effect_chain_bounds`. **(b) Mô hình CPU tham chiếu lấy mẫu từng kênh** (PRNG tự viết, seed cố định, không thêm dependency): hình bo góc, `thickness`, `ior`, `bevel`, `dispersion`, σ_b và scale (1; 1,5; 2) ngẫu nhiên; với mọi pixel có `M > 0` và **mỗi** kênh R, G, B: tính điểm lấy mẫu `p + Δ_c(p)` theo QĐ-7, vết lọc của `N` ở độ phân giải `d` của cài đặt, và tầm `reach(σ_b)` quanh vết đó ⇒ **mọi pixel nguồn thực sự được đọc của cả ba kênh** nằm trong `backdrop_read` (trước khi kẹp vào gốc); và `|Δ_c| ≤ MAX_REFRACTION_OFFSET_DP` mọi kênh. **(c) GPU lavapipe:** nền phía sau có dải màu đánh dấu nằm ngay trong mép `backdrop_read`; lớp `Backdrop` + `Refraction` với `dispersion` 0 và 1 ⇒ ảnh khớp tham chiếu CPU lấy mẫu từng kênh (không có kẹp cạnh nào xảy ra) trong dung sai của WP-REFRACT; `effect_passes` và `targets_created` bằng nhau giữa `dispersion` 0 và 1 (ba mẫu cùng pass ghép, QĐ-3 bước 4). **(d) Đột biến** (ghi kết quả trong mô tả PR): biên chỉ tính kênh G (`s = 1`, tức công thức cũ) ⇒ (a) ca (2), (3) đỏ **và** (b) đỏ (kênh B đọc ngoài biên); biên lấy kênh R (`1 − K_DISP`) ⇒ (a), (b) đỏ; kẹp `Δ₀` trước rồi nhân `s_c` ⇒ (b) đỏ, kể cả khi chạy mô hình của (b) trên tham số của ca (4) (`|Δ_B|` tới 90 dp > 64); trần áp cho `Δ₀` trong biên (`1,5 × min(64, 60) = 90`) ⇒ (a) ca (4) đỏ; bỏ nhánh `b = 0` (dùng công thức `b > 0` cho mọi `b`) ⇒ (a) ca (6) đỏ | CPU + GPU lavapipe | WP-REFRACT (WP-GLASS nếu `effect_chain_bounds` có trước) |
| X18 | **Hạ ngân sách hiệu dụng sau OOM thật** (8.2). Hạ tầng: điểm tiêm lỗi sau cấp phát của ADR 0015 (T-ledger, T-pin) như X15; đồng hồ giả. Cảnh: hai lớp `Blur`, mỗi lớp ở `Full` cần `F` byte `EffectTransient` (số trong ngoặc: ví dụ `F = 4 MiB`, lớp hạ một bậc tốn `F/4`); khung 0 chỉ có lớp 1, sạch ⇒ `P_sạch = F`; khung 1 thêm lớp 2 (`U_1 = 2F`). **Sửa 13:** các số ví dụ (`U_1 = 2F`, `U_2` = 5 MiB) theo byte ô vật lý (8.2), nên chỉ đúng khi hai lớp không dùng chung ô nào; cảnh test phải bảo đảm điều đó (vd. hai lớp có mô tả target khác nhau nhưng cùng số byte). Nếu dùng chung ô thì `U_1 < 2F` và kỳ vọng ở (1)–(2) không còn áp. Kỳ vọng tính từ `U_k` của bản ghi khung theo mô hình (8), không viết cứng byte. Các khung "do damage" dưới đây được sinh **trước** hạn thử nâng (khung `QualityRetry` đến hạn là khung thử). **(1) Tiêm một lần** vào scope khung 1: khung 1 như X15 (b); sau kết quả: `effect_budget_lowerings = 1`, `B_eff = max(F, ⌊0,75 · 2F⌋)` (6 MiB); khung 2 (damage) có `effect_budget_bytes == Some(B_eff)`, lớp 2 hạ hoặc lùi theo QĐ-8 với `effects_degraded`/`effects_skipped` đúng mô hình, khung `Ok`; khung thử đầu tiên không sớm hơn 0,5 s sau lần hạ, `effect_budget_probe = true`, `effect_budget_bytes == None`, sạch ⇒ `effect_budget_restores = 1`, Bình thường, ảnh bằng tham chiếu `Full`. **(2) Tiêm kéo dài** (mọi khung có `U > 0`): khung 1 ⇒ `B_eff` như (1); khung 2 (damage, `U_2 ≤ B_eff`) OOM ⇒ `B_eff = max(P_sạch, ⌊0,75 · min(B_eff, U_2)⌋)` (`U_2` = 5 MiB ⇒ 4 MiB = sàn); khung 3 (damage) OOM ở sàn ⇒ `B_eff` không đổi, `effect_budget_floor_hits = 1`, `effect_budget_lowerings` không tăng; mỗi khung vẫn `ResourceExhausted`. Thử nâng: lần 1 sau 0,5 s, thất bại ⇒ `B_eff` giữ, `effect_budget_probe_failures = 1`; lần kế sau `T_RETRY(2) = 1 s`, rồi 2 s, 4 s, 8 s, 8 s; sau 6 lần thất bại liên tiếp: 0 khung thử trong 60 s đồng hồ giả; `set_budget` (đổi `budget_generation`) ⇒ thử lại, cách lần trước `≥ 0,5 s`. Không vòng OOM: cửa sổ đứng yên 60 s đồng hồ giả ⇒ số khung `QualityRetry` ≤ `N_RETRY_MAX + 1`, không khung nào ngoài hạn. **(3) Phục hồi từng bậc:** hạ 3 bậc (sàn `P_sạch = 0`: khung 0 không có lớp) rồi thôi tiêm ⇒ đúng 3 khung thử sạch, cách nhau `≥ 0,5 s`, mỗi khung lên đúng một bậc theo `S`, cuối cùng `effect_budget_restores = effect_budget_lowerings = 3`, `effect_budget_bytes == None`. **(4) Không kích hoạt:** từ chối của sổ (bảng 2 (a)), validation (e), mất device (f), OOM tiêm ở khung `U = 0`, `held_over_budget` (`gpu/frame.rs:112`) ⇒ `effect_budget_lowerings` không đổi; validation ở khung thử ⇒ `B_eff`, `n` không đổi; mất device khi đang Hạ ⇒ Bình thường, `P_sạch = 0`. **Kết quả muộn của device cũ** (sửa 8): khung `j` lập trên device cũ (`U_j > 0`), mất device, device mới tạo, rồi kết quả sạch của `j` tới (trước mọi khung sạch của device mới) ⇒ `P_sạch` vẫn 0; sau đó OOM ở khung đầu của device mới ⇒ `B_eff = ⌊α · U⌋` (không sàn từ `U_j`). Cùng ca với kết quả OOM và validation muộn của `j` ⇒ `B_eff`, `S`, `n`, `p` và mọi `effect_budget_*` không đổi; trên web, kết quả muộn của khung mang nhãn lần thử bị huỷ vì mất device không chốt lần thử nào. **Đối chứng cùng device:** khung lập trước một lần hạ (`h_k < h_B`, `e_k = e_D`) có kết quả sạch tới sau lần hạ, lập muộn hơn nguồn `P_sạch` hiện tại ⇒ `P_sạch = U_k` (không bị bỏ). **(5) Không thu hồi:** hạ khi khung trước còn pin target ⇒ không target nào bị thả trước khi khung đó xong (PL1 của T-pin); khung lập sau chỉ cấp tới `B_eff`. **(6) Web** (bộ giả `FrameCheck` của E-W1b): kết quả trễ 1 và 2 lượt ⇒ hạ áp từ khung mã hoá đầu tiên sau khi kết quả tới; OOM của khung k+1 lập trước lần hạ (`h_{k+1} < h_B`) không hạ thêm; `U_k` lấy từ bản ghi khung k, không từ sổ lúc kết quả tới. **Thứ tự tới đảo** (sửa 7): mỗi ca T1–T9 của 8.2 ("Nhãn khung và thứ tự kết quả") là một test, kiểm `B_eff`, `S`, `n`, `h_B`, `effect_budget_lowerings`, `effect_budget_restores`, `effect_budget_probe_failures` đúng cột kết quả. **(7) Offscreen:** `render` tiêm OOM ⇒ `Err(Error::Budget)`; `render` kế có `effect_budget_bytes` theo công thức; `Err(Error::Budget)` vì primitive bị bỏ (`gpu/frame.rs:127`) không hạ. **(8) Mô hình CPU tham chiếu** của máy trạng thái 8.2 (chuỗi ngẫu nhiên OOM/sạch/validation/mất device/`set_budget`/damage/thời gian, PRNG tự viết, seed cố định, không thêm dependency; chế độ web: thứ tự tới của kết quả là một **hoán vị ngẫu nhiên** của kết quả các khung đang bay, sửa 7) ⇒ `B_eff`, `S`, `n`, `P_sạch`, `g_B`, `h_B`, `e_D`, `p` và bộ đếm bằng cài đặt sau mọi sự kiện; sửa 8: chuỗi sinh cả kết quả tới **sau** mất device của khung lập trên device cũ. **(9) Đột biến** (ghi kết quả trong mô tả PR): hạ theo `B_eff` thay `min(B_eff, U_k)`; bỏ sàn `P_sạch`; hạ khi validation; hạ lại vì khung lập trước lần hạ (`h_k < h_B`); phục hồi nhiều bậc một lần; bỏ khoảng 0,5 s; thu hồi ngay lúc hạ; lấy `U` từ sổ lúc kết quả tới ⇒ mỗi đột biến làm ít nhất một ca trên đỏ. Thêm ở sửa 7: xét OOM cũ theo `g_B` (quy tắc trước sửa 7) ⇒ T1, T4, T7 đỏ; kết quả sạch tới sau khi lần thử đã thất bại vẫn nâng ⇒ T2, T3 đỏ; OOM của khung thuộc lần thử đã thất bại tính thất bại lần nữa ⇒ T5 đỏ; không huỷ lần thử khi khung `a` OOM ⇒ T6, T9 đỏ; `P_sạch` theo thứ tự tới thay thứ tự lập kế hoạch ⇒ mô hình (8) đỏ. Thêm ở sửa 8: không lọc kết quả của device cũ ⇒ ca "kết quả muộn của device cũ" của (4) đỏ (`P_sạch = U_j`); lọc theo `h_B` thay `e_D` ⇒ ca đối chứng cùng device của (4) đỏ | CPU (máy trạng thái, mô hình) + GPU lavapipe (tiêm lỗi) | WP-LAYER, WP-BLUR (cổng nghiệm thu, 8.2); WP-BACKDROP, WP-REFRACT thêm ca của mình; (6) sau E-W1b |
| X19 | **Ghép tầng nền thay nền gốc** (QĐ-3 bước 4, sửa 6). **(a) Ca số tính tay** (mô hình CPU tham chiếu `f64` của công thức duy nhất; mọi bộ RGBA tuyến tính premultiplied; số đã kiểm bằng tính tay và một script `f64` lúc soạn sửa 6): (1) ca của review: `B = N = (0, 0, 0, 0,5)`, `M = 1`, `o = 1`, `C' = 0` ⇒ `(0, 0, 0, 0,5)` (công thức cũ: `(0, 0, 0, 0,75)`); (2) **lồng trong target trong suốt**: target của lớp cha khởi đầu `(0, 0, 0, 0)`, đã vẽ một hình đỏ thẳng 0,5, alpha 0,5 ⇒ `B = (0,25, 0, 0, 0,5)`; lớp con có `Backdrop` đồng nhất (`BackdropFilter::new(0)`: σ 0, bão hoà 1, độ sáng 1, `tint` trong suốt, hạt 0, viền sáng 0, nên `N = B`), `M = 1`, `C' = 0` ⇒ `out = B` với `o = 1` và `o = 0,5` (công thức cũ: `(0,375, 0, 0, 0,75)` và `(0,3125, 0, 0, 0,625)`); (3) đủ mọi số hạng: `B = (0,2, 0,2, 0,2, 0,4)`, `N = (0,1, 0,1, 0,1, 0,2)`, `M = 0,5`, `o = 0,5`, `C' = (0,3, 0, 0, 0,5)` ⇒ `(0,2875, 0,1375, 0,1375, 0,525)` (công thức cũ: `(0,3075, 0,1575, 0,1575, 0,565)`); (4) `N` đục: `B = (0,5, 0,5, 0,5, 1)`, `N = (0,2, 0,2, 0,2, 1)`, `M = 1`, `o = 0,5`, `C' = 0` ⇒ `(0,35, 0,35, 0,35, 1)`, **bằng** công thức cũ (rút gọn của QĐ-3 bước 4). **(b) Bất biến** (mô hình CPU, PRNG tự viết, seed cố định, không thêm dependency): `B` ngẫu nhiên (gồm alpha 0; 0,5; 1), `M`, `o` ngẫu nhiên: `N = B`, `C' = 0` ⇒ `out = B`; lớp **không** `Backdrop` (mô hình tự đặt `N := B`, không nhận `N` từ ngoài) và lớp có `N = B`, `C'` bất kỳ ⇒ `out = (o · C') over B`; `N` đục ⇒ `out` bằng rút gọn src-over; dạng `S + (1 − A) · B` bằng dạng nội suy (sai số ≤ 1e-12). **(c) GPU lavapipe, offscreen** (đích có alpha, ADR 0015): nền gốc là hình chữ nhật đen alpha 0,5 trên đích trong suốt; lớp có hình bo góc, `Backdrop` đồng nhất, không nội dung, `o` 1 và 0,5 ⇒ ảnh bằng ảnh cùng cảnh không có lớp (≤ 1/255; ca này đi gốc cấp cao nhất nên có `B̂`); cùng cảnh **lồng** trong một lớp cha có target (lớp cha có hình bo góc chứa trọn cảnh, để cần target theo QĐ-3 mà mặt nạ không cắt gì) ⇒ ảnh bằng ảnh cùng cảnh không có lớp con (≤ 1/255); `targets_created` và `passes` có giá trị kỳ vọng chính xác ở cả hai ca (sửa 12, Q-K7: ca lồng cũng có một pass chép `B̂`, không có bản chép vùng thu; trước đây "ca lồng không có pass chép `B̂` thêm"). **(d) Đột biến** (ghi kết quả trong mô tả PR): pass ghép blend src-over `o · (C' over (M · N))` lên `B` (công thức cũ) ⇒ (a)(1), (a)(2), (a)(3), (b), (c) đỏ; quên phần `(1 − M) · B` của nội suy (`M · N` thay `M · N + (1 − M) · B`) ⇒ (a)(3) đỏ; `opacity` chỉ nhân `C'` (`(o · C') over (M · N + (1 − M) · B)`) ⇒ (a)(3), (a)(4) đỏ; lớp không `Backdrop` đặt `N = 0` thay `N := B` ⇒ (b) đỏ | CPU + GPU lavapipe | WP-BACKDROP (mô hình CPU và (a), (b) ở WP-LAYER nếu có trước), WP-REFRACT thêm ca `N_Δ` |
| X20 | **Cache không giữ kết quả phụ thuộc nền** (QĐ-4, sửa 7). Cảnh: lớp có hình, `Backdrop` σ 8 dp, nội dung là một hình nhỏ, `CacheHint::Retain(k)`. Phía sau lớp là một hình chữ nhật màu đặc **không** thuộc nội dung lớp. **(a)** Khung 0: nền đỏ. Khung 1: chỉ đổi màu nền sang xanh; lớp giữ cùng `Arc` nội dung, cùng tham số, cùng scale, chất lượng `Full`, nên mọi trường của `LayerKey` bằng nhau. Kỳ vọng: ảnh khung 1 bằng ảnh cùng cảnh nền xanh vẽ với `CacheHint::None` trên device mới (`max_channel_diff == Some(0)`); `effects_cached` của khung 1 có giá trị kỳ vọng chính xác (trúng phần `C'`); số pass thu/mờ backdrop của khung 1 bằng khung 0. **(b)** Biến thể của (a): thêm `Refraction`; backdrop lồng trong lớp cha có target, nền đổi bên trong lớp cha; nền là ảnh đổi bằng `update_texture` trên cùng handle. Mỗi biến thể có cùng kỳ vọng như (a). **(c)** Lớp không `Backdrop`, nền đổi ⇒ ảnh bằng vẽ lại từ đầu, vẫn trúng cache. **(d) Đột biến** (ghi kết quả trong mô tả PR): mục cache chứa `out` hoặc `N` (trúng cache thì bỏ bước 1 hoặc 4) ⇒ (a) đỏ; trúng cache thì bỏ bước 1 nhưng vẫn ghép với `B` mới (dùng `N` cũ) ⇒ (a) đỏ | GPU lavapipe + bộ đếm | WP-FXCACHE (WP-BACKDROP thêm ca nếu WP-FXCACHE có trước) |
| X21 | **Mặt nạ và khúc xạ ở dải khử răng cưa** (QĐ-3 "Mặt nạ `M`", QĐ-7, sửa 8). **(a) Mặt nạ, CPU:** hình chữ nhật, scale 1, xét cạnh trái: cạnh ở `x = 10,3` px, tâm pixel `9,5` (`d_px = −0,8`) ⇒ `M = 0`, tâm `10,5` (`d_px = 0,2`) ⇒ `M = 0,7`; cạnh ở `9,8`, tâm `9,5` (`d_px = −0,3`, tâm **ngoài** mép) ⇒ `M = 0,2`; cạnh ở `10,0`, tâm `9,5` (`d_px = −0,5`) ⇒ `M = 0`; cạnh ở `9,0`, tâm `9,5` (`d_px = +0,5`) ⇒ `M = 1`. Ngẫu nhiên (PRNG tự viết, seed cố định): `M = 0` ⇔ `d_px ≤ −0,5`, `M` đơn điệu theo `d_px`. **(b) Trường `Δ`, CPU:** hình bo góc, `thickness` 12 dp, `ior` 1,5, `bevel` 18 dp, scale 1; 1,5; 2: mọi pixel có `−0,5 < d_px < 0` có `M > 0` và `Δ_c` bằng `Δ_c` tại mép (`d⁺ = 0`, `g = 2`) theo cùng `n̂`; `|Δ_c| ≤ Δmax`; điểm lấy mẫu nằm trong `backdrop_read`. **(c) GPU lavapipe:** nền sọc đen/trắng tương phản cao vuông góc với mép, lớp `Backdrop` σ 0 + `Refraction` như (b), hình đặt lệch nửa pixel (cạnh ở `x.3` và `x.7`): pixel trong dải khử răng cưa khớp tham chiếu CPU `M · N_Δ + (1 − M) · B` trong dung sai của WP-REFRACT; không có pixel nào trong dải cho `B` thuần khi `M > 0`. **(d) Đột biến** (ghi kết quả trong mô tả PR): lấy mẫu theo dấu `d` (`d < 0` ⇒ `M = 0`, mép cứng) ⇒ (a) và (c) đỏ; `M` theo dải nhưng `Δ = 0` khi `d < 0` (lấy `N` không lệch ở phần dải ngoài mép) ⇒ (b) và (c) đỏ; `d` thay `d⁺` trong `g` (`g(d) > 2` khi `d < 0`) ⇒ (b) đỏ (`|Δ_c| > Δmax`) | CPU + GPU lavapipe | WP-LAYER ((a)), WP-REFRACT ((b)–(d)) |

Mỗi tệp test GPU mới thêm đúng một dòng `GPU_TESTS`. Test GPU chạy tuần tự.

X15 (khung lỗi, lịch thử lại) không thay X18 (kế hoạch của các khung sau nhỏ đi): WP-LAYER và WP-BLUR cần cả hai (điều kiện nghiệm thu ở 8.2).

### 8.1 Đo và kiểm ngoài CI (theo nhận xét P2 của chủ dự án, 2026-12-14)

Không mục nào dưới đây là cổng CI (K11: CI chỉ dùng bộ đếm tất định). Kết quả ghi vào `docs/research/` và mô tả PR của WP.

| # | Việc | Khi nào | Cách làm | Kết quả phải có | Ưu tiên |
|---|---|---|---|---|---|
| ĐO-RAM | Bộ nhớ khi `RectPrimitive` bỏ `Copy` và mang `paint`, `shadow`, `inner_shadow` | WP-GRAD, **trước** bước phá API (mục 7 bước 2) | Test CPU in `size_of::<RectPrimitive>()`, `size_of::<Primitive>()`, `size_of::<Option<Paint>>()` trước/sau; display list 10.000 và 100.000 hình (một nửa có gradient 8 stop dùng chung `Arc`) đo RAM = `len × size_of::<Primitive>()` + heap của bảng stop (đếm theo `Arc` duy nhất) | Bảng số trước/sau; **chỉ báo số**, không trần (không có cơ sở); đề xuất có/không `Box` cho chủ dự án | Cao (chặn bước phá API) |
| ĐO-WEBGPU | Giới hạn storage buffer cho stop gradient đọc trong fragment | **Trước** WP-GRAD | Native: in `adapter.limits()` và `device.limits()` (trường `max_storage_buffer_binding_size`, `max_storage_buffers_per_shader_stage`) trên lavapipe, WARP, RTX 5060. Lưu ý: engine xin device với `..Default::default()` (`gpu/surface.rs:65-68`, `offscreen.rs:183`, `gpu/context.rs:285`), nên giới hạn **hiệu lực** là `Limits::default()` của wgpu, không phải của adapter. Web: trong devtools của Chrome/Edge/Firefox, `(await navigator.gpu.requestAdapter()).limits.maxStorageBufferBindingSize` và `.maxStorageBuffersPerShaderStage`; kiểm thêm chế độ tương thích (compatibility mode) nếu trình duyệt có, vì chế độ đó có thể không cho storage buffer ở fragment | Bảng giới hạn theo nền tảng; xác nhận buffer paint của một khung (`MAX_FRAME_PAINT_STOPS` × 20 B, QĐ-8) và số binding của pipeline gradient nằm trong `Limits::default()`; nếu không, WP-GRAD đổi thiết kế (uniform/texture stop) **trước** khi viết shader | Cao (chặn WP-GRAD) |
| ĐO-SIGMA | Chi phí nhân Gaussian rộng ở `d = 8` (σ_px 64..256, nhân tới σ 32 px ở độ phân giải hạ, QĐ-8) | Sau WP-BLUR | Chạy trên RTX 5060 qua `gpu-run` (máy của chủ dự án, theo lịch Q7), timestamp GPU p95 200 khung sau 5 khung khởi động, 1080p/1440p, σ_px 64, 128, 192, 256 | Bảng ms; nếu đắt thì hạ `MAX_BLUR_SIGMA_PX` (Q17) | Thấp |
| ĐO-MAX | Chốt các `MAX_*` (4.1) và `MAX_BLUR_SIGMA_PX`, `MAX_FRAME_PAINT_STOPS` | WP tương ứng | Benchmark ở WP (cảnh mục 6) và test biên | Số chốt trong mô tả PR; ADR không freeze số | Trung bình |
| MC-GLASS | Kiểm trực quan preset `glass` trên nền **sáng** và **tối** (light/dark) | M-V3 | Mục mới trong ma trận kiểm tay (`MANUAL-CHECKS.md`, cùng cách ADR 0018 dùng cho IME); ảnh chụp cảnh mẫu trên nền sáng, tối và nền ảnh nhiều chi tiết; **cần người nhìn**, không tự động được | Chủ dự án hoặc người được chỉ định ghi đạt/không đạt và giá trị preset chốt (4.4) | Trung bình |
| ĐO-OOM | Hạ ngân sách hiệu dụng sau OOM **thật** (8.2) trên GPU thật; chốt `α` | WP-LAYER (lần đầu, báo số), WP-BLUR (chốt `α`) | RTX 5060 qua `gpu-run` (lịch Q7); lavapipe/WARP nếu tạo được OOM. Chiếm VRAM bằng `AppTexture` tới sát giới hạn (đo, không đoán), rồi chạy cảnh lớp + `Blur` có nhu cầu `EffectTransient` tăng dần; ghi chuỗi `effect_budget_bytes`, số khung lỗi tới khi ổn định, `effect_budget_floor_hits`, thời gian từ lúc thả phần chiếm tới Bình thường; chạy với `α` = 0,5; 0,75; 0,9 | Bảng số; `α` chốt trong mô tả PR. Không tạo được OOM thật trên máy nào (driver có thể đẩy sang RAM hệ thống) thì ghi rõ và PM quyết; **không** coi là đạt | Cao (điều kiện nghiệm thu WP-LAYER/WP-BLUR, 8.2) |

### 8.2 Hạng mục bắt buộc của WP-LAYER và WP-BLUR: hạ ngân sách hiệu dụng sau OOM thật (M-25)

**Nguồn:** chỉ đạo của chủ dự án (bảng, 2026-12-14): "Hạ ngân sách sau GPU OOM thật: GHI VÀO WP-LAYER/WP-BLUR." Cơ chế dưới đây là **phạm vi** và **điều kiện nghiệm thu** của WP-LAYER và WP-BLUR, không phải đề xuất sửa ADR 0015 (lý do: "Quan hệ với ADR 0015" bên dưới). Mọi số là **đề xuất chưa đo**; WP đo và chốt (ĐO-OOM, 8.1).

**Chủ dự án chấp nhận 2026-12-14** (bảng quyết định, sửa 8): "Chấp nhận cơ chế `B_eff` tại `FramePlan`, không thay đổi trần cứng `ResourceLedger`, không vi phạm pin tài nguyên. Các hệ số hạ ngân sách phải được nghiệm thu thực tế." Hệ quả cho mục này:
- Cơ chế (`B_eff` ở bộ lập kế hoạch khung, bảng trạng thái, sàn, phục hồi) có hiệu lực như viết dưới đây. Trần cứng của `ResourceLedger` (ADR 0015 QĐ-4; `max_gpu_bytes` do ứng dụng đặt) **không** đổi vì `B_eff`, và hạ không thả tài nguyên đang pin (ADR 0015 QĐ-14); các cách cài bị cấm ở "Quan hệ với ADR 0015" (i)–(iii) giữ nguyên.
- **Hệ số hạ** (`α = 0,75` và mọi hệ số hạ khác WP đưa vào) **chỉ có hiệu lực sau khi được nghiệm thu thực tế**: ĐO-OOM (8.1) đo trên GPU thật và số chốt ghi trong mô tả PR. Tới lúc đó, `0,75` chỉ là giá trị để viết test (X18 tính kỳ vọng theo hằng của mã, không viết cứng byte) và để chạy ĐO-OOM; WP-LAYER/WP-BLUR không được nghiệm thu (điều kiện (3) cuối mục). Không tạo được OOM thật trên máy nào thì không coi là đạt, PM quyết (hàng ĐO-OOM).

**Phân công WP:**

| WP | Phạm vi | Điều kiện nghiệm thu |
|---|---|---|
| WP-LAYER | Cài cơ chế (nếu merge trước WP-BLUR); target lớp (`EffectTransient`) đi qua nó | Cơ chế có trong mã; X18 xanh với target lớp; ĐO-OOM có số |
| WP-BLUR | Cài cơ chế nếu chưa có; target ping-pong của `Blur`/`DropShadow` đi qua cùng `B_eff` | X18 thêm ca `Blur`, xanh; ĐO-OOM có số cho blur; `α` chốt |
| WP-BACKDROP, WP-REFRACT (WP-GLASS nếu thêm target) | Không cài lại; target mới (bản chép/mờ backdrop, vùng thu nới) đi qua cùng `B_eff`. Riêng bản cơ bản công khai trước `B_eff`: sau OOM thật ở khung có backdrop chạy, mọi backdrop lùi màu đặc; lần thử `n` cách lần OOM trước `T_RETRY(n) = min(0,5 s × 2^(n−1), 8 s)` theo đồng hồ, ở khung kế tiếp được xin sau hạn (không hẹn đánh thức, khác ADR 0015 QĐ-15); sau `N_RETRY_MAX = 6` lần hỏng liên tiếp chỉ thử khi ngân sách, cỡ cửa sổ hoặc device đổi; `n` về 0 khi backdrop đã chạy thật ít nhất 8 s không OOM, tính từ khung thử sạch đầu tiên (thời gian chờ ở màu lùi không tính). `B_eff` thay luật này trước khi `LayerPrimitive` công khai | X18 thêm ca của hiệu ứng đó, vẫn xanh |
| WP-SCENE, WP-FXCACHE | Ngoài phạm vi: `R` (`SceneTarget`) và cache lớp (`LayerCache`) không phải `EffectTransient` nhóm Khung | X18 vẫn xanh |

**Đại lượng:**
- `B_eff`: ngân sách hiệu dụng cho byte `EffectTransient` **nhóm Khung** (ADR 0015 QĐ-3: target hiệu ứng đang dùng trong khung). Mục rảnh của pool thuộc nhóm Giữ lại, vẫn theo `MemoryLedger` và chính sách mục rảnh (ADR 0015 QĐ-5), không tính vào đây. `B_eff = ∞` ở trạng thái Bình thường.
- `U_k` ("byte đang dùng lúc lỗi"): tổng byte các **ô vật lý khác nhau** của pool mà khung k giữ lúc submit cho target `EffectTransient` nhóm Khung, lấy từ **bản ghi khung k**. Ô được giữ tới cuối khung (pin, ADR 0015 QĐ-14), kể cả khi khoảng sống của target đã hết, nên đây **không** phải `transient_peak_bytes` (đỉnh khoảng sống, ADR 0015 QĐ-12). Ô được dùng lại trong khung chỉ tính một lần. Ô dùng chung giữa target viewport và target hiệu ứng được tính khi có ít nhất một target hiệu ứng của khung dùng nó. Không đọc sổ lúc kết quả tới: trên web lúc đó sổ đã mang khung k+1. **Sửa 13 (2026-12-22):** trước đây `U_k` lấy "cùng nguồn với `transient_peak_bytes`".
- `P_sạch` ("nhu cầu của khung đã trình bày"): `U` (cùng thước đo với `U_k`: mỗi ô vật lý một lần) của khung gần nhất có kết quả GPU sạch (native: error scope sạch; web: `Confirmed`; offscreen: `render` trả `Ok`). "Gần nhất" tính theo **thứ tự lập kế hoạch**, không theo thứ tự kết quả tới (sửa 7: trên web kết quả có thể tới đảo thứ tự; kết quả sạch của một khung lập trước khung đang làm nguồn `P_sạch` không đổi `P_sạch`). Bằng 0 khi chưa có khung sạch nào từ lúc tạo device. Chỉ kết quả của khung lập trên **device hiện hành** (`e_k = e_D`, dưới) được xét (sửa 8).
- `α = 0,75`: hệ số hạ, đề xuất chưa đo, WP đo và chốt (ĐO-OOM); chỉ có hiệu lực sau khi nghiệm thu thực tế (quyết định của chủ dự án 2026-12-14, trên).
- `S`: ngăn xếp giá trị `B_eff` trước mỗi lần hạ (để phục hồi đúng từng bậc). `g_B`: thế hệ của `B_eff`, tăng mỗi lần đổi; mỗi khung ghi `g_B` mà nó được lập kế hoạch với. `n`: số lần thử nâng thất bại liên tiếp (là `n` của lịch ADR 0015 QĐ-15 cho lần thử này).
- `h_B` (sửa 7): **thế hệ hạ**, tăng ở mỗi lần hạ và khi mất device, **không** tăng khi nâng. `p`: số thứ tự lần thử nâng, tăng khi một lần thử bắt đầu. Mỗi khung k ghi **nhãn ngân sách** `(h_k, p_k, B_k)` lúc lập kế hoạch: `h_k` = `h_B` lúc đó; `p_k` = `p` nếu khung được lập khi lần thử `p` chưa chốt (trạng thái Phục hồi), không có nếu không; `B_k` = ngân sách hiệu dụng khung đã dùng (`B_eff`, hoặc `B_eff'` của lần thử). Dùng nhãn này (không dùng `g_B`) để xét OOM "cũ" và chốt lần thử: xem "Nhãn khung và thứ tự kết quả" dưới bảng trạng thái.
- `e_D` (sửa 8, theo review Codex r5): **thế hệ device**, tăng **chỉ** khi mất device (device mới mang thế hệ mới). Mỗi khung k ghi thêm `e_k` = `e_D` lúc lập kế hoạch (cùng nhãn ngân sách). Không dùng `h_B` cho việc này: `h_B` còn tăng ở mỗi lần hạ, nên lọc theo `h_B` sẽ bỏ cả kết quả sạch hợp lệ của khung cùng device lập trước một lần hạ (vd. T6), đổi nghĩa `P_sạch`.

**Áp ở đâu:** ở **bộ lập kế hoạch khung** (`FramePlan`, ADR 0015 QĐ-7), không ở sổ. Bộ lập kế hoạch đã chọn chất lượng theo ngân sách trước khi cấp (ADR 0015 QĐ-10; QĐ-15 "chọn chất lượng theo ngân sách trước"); với yêu cầu `EffectTransient` nhóm Khung, ngân sách đó là `min(headroom của sổ, B_eff − byte EffectTransient nhóm Khung đã cấp cho khung này)`. **Sửa 13:** "đã cấp cho khung này" dùng cùng thước đo với `U_k`: tổng byte các ô vật lý khác nhau đã gán cho target hiệu ứng của khung. Đối với `B_eff`, yêu cầu dùng lại ô đã tính tốn 0; yêu cầu đưa thêm một ô vào tập đó (ô mới, ô rảnh từ khung trước, hoặc ô tới lúc đó chỉ viewport dùng) tốn byte của ô. Vế `headroom của sổ` không đổi. Yêu cầu vượt `B_eff` **không** gửi tới `try_reserve`: bộ lập kế hoạch hạ chất lượng rồi lùi theo QĐ-8, như khi sổ từ chối, tức **bảng 2 trường hợp (a)** (khung `Ok`, `effects_degraded`/`effects_skipped`, phần tử `deficient`). Bước 1–4 của thang từ chối (thả mục rảnh, thu hồi cache lớp, thả `R`, bảo trì) không chạy vì `B_eff`: chúng không nới `B_eff`.

**Sự kiện kích hoạt: chỉ OOM thật sau cấp phát.**
- Native, cửa sổ: OOM trong error scope của khung khi submit (`gpu/scope.rs:22`; `DrawReport::out_of_memory`, `gpu/frame.rs:112`), bảng 2 (b). **Không** phải `held_over_budget`: cùng dòng đó cũng cho `ResourceExhausted` nhưng là vượt ngân sách giữ cố định, không phải OOM.
- Offscreen: OOM của scope trong `render` (`offscreen.rs:317`, `Error::Budget("GPU out of memory: …")`), bảng 2 (c). **Không** phải `Error::Budget` vì primitive bị bỏ do ngân sách (`gpu/frame.rs:127`).
- Web: kết quả scope tới bất đồng bộ theo ADR 0018 QĐ-9 (mục 2, 3, 6): `FrameAttemptOutcome::Failed(OutOfMemory)` của khung k, bảng 2 (d).
- Thêm hai điều kiện: `U_k > 0`; OOM của khung k **không cũ** theo quy tắc nhãn (dưới bảng trạng thái). Sửa 7, theo review Codex r4: bản trước ghi "khung k được lập với `g_B` hiện hành", nên khi khung thử báo sạch trước, lần nâng tăng `g_B` và OOM tới sau của một khung khác dùng **đúng** ngân sách vừa nâng bị bỏ qua. Ý giữ nguyên: OOM của khung lập trước một lần hạ (vd. khung k+1 trên web đã mã hoá trước khi kết quả của k tới) **không** hạ thêm, vì một đợt thiếu bộ nhớ chỉ hạ một bậc.
- **Không** kích hoạt: từ chối của sổ/pool trước cấp phát (bảng 2 (a)); validation (e); mất device (f); OOM của cặp scope theo thao tác texture (ADR 0018 QĐ-9 mục 7, thuộc `AppTexture`); khung có `U_k = 0`.
- Scope của khung không cho biết tài nguyên nào hỏng (bảng 2 (b)), nên khung có `EffectTransient` bị hạ cả khi OOM do loại khác gây ra: bảo thủ, ghi trong rustdoc.

**Bảng trạng thái** (Bình thường → Hạ sau OOM thật → Phục hồi):

| Trạng thái | Sự kiện | Hành động | Sang | Áp từ |
|---|---|---|---|---|
| Bình thường (`B_eff = ∞`, `S` rỗng) | OOM thật ở khung k (đủ điều kiện) | `B' = max(P_sạch, ⌊α · U_k⌋)`; đẩy `∞` vào `S`; `B_eff = B'`; `g_B += 1`; `h_B += 1`; `n = 0`; `effect_budget_lowerings += 1` | Hạ sau OOM thật | lần lập kế hoạch đầu tiên sau khi kết quả của k được biết (native: khung kế; web: khung mã hoá đầu tiên sau khi kết quả tới; offscreen: `render` kế) |
| Hạ sau OOM thật | OOM thật ở khung k (đủ điều kiện, không mang nhãn của lần thử **chưa chốt**) | `B' = min(B_eff, max(P_sạch, ⌊α · min(B_eff, U_k)⌋))`. `B' < B_eff`: đẩy `B_eff` vào `S`, `B_eff = B'`, `g_B += 1`, `h_B += 1`, `n = 0`, `effect_budget_lowerings += 1`. `B' = B_eff` (đã ở sàn): không đổi, `effect_budget_floor_hits += 1` | Hạ sau OOM thật | như trên |
| Hạ sau OOM thật | đến hạn thử nâng (dưới) **và** có phần tử `deficient` | `p += 1`; khung đến hạn được lập với `B_eff' =` đỉnh `S` (không lấy ra), nhãn `p`; `effect_budget_probe = true`. Trên web, mọi khung lập khi lần thử `p` chưa chốt cũng dùng `B_eff'` và mang nhãn `p` (native, offscreen: kết quả biết trước lần lập kế hoạch kế, nên lần thử chỉ có một khung) | Phục hồi (khung thử) | khung thử |
| Phục hồi (khung thử) | kết quả GPU sạch **tới đầu tiên** của một khung nhãn `p` (lần thử chốt thành công) | lấy đỉnh `S` ra làm `B_eff`; `g_B += 1` (`h_B` không đổi); `n = 0`; `effect_budget_restores += 1` | `S` rỗng ⇒ Bình thường; còn ⇒ Hạ sau OOM thật | lần lập kế hoạch kế |
| Phục hồi (khung thử) | OOM thật **tới đầu tiên** của một khung nhãn `p` (khung thử, hoặc trên web khung khác đã lập với `B_eff'` trước khi kết quả tới; lần thử chốt thất bại) | giữ `B_eff` trước khi thử (không hạ thêm vì lần thử); `n += 1`; `effect_budget_probe_failures += 1` | Hạ sau OOM thật | lần lập kế hoạch kế |
| Phục hồi (khung thử) | validation **tới đầu tiên** của một khung nhãn `p` (lần thử chốt, không thành công) | giữ `B_eff`, `n` không đổi (lỗi cài đặt, bảng 2 (e)) | Hạ sau OOM thật | lần lập kế hoạch kế |
| Phục hồi (khung thử) | OOM thật đủ điều kiện ở khung **không** mang nhãn `p` (web: lập trước lần thử với `B_eff`, kết quả tới khi `p` chưa chốt) (sửa 7) | lần thử `p` **huỷ** (coi như đã chốt, không thành công, không tính `effect_budget_probe_failures`); hạ như hàng "Hạ sau OOM thật" ở trên, tính từ `B_eff` (trước khi thử) | Hạ sau OOM thật | lần lập kế hoạch kế |
| mọi trạng thái | mất device (`Dead`, ADR 0015 QĐ-5) | `B_eff = ∞`, `S` rỗng, `n = 0`, `P_sạch = 0`, `h_B += 1`, `e_D += 1` (sửa 8); lần thử đang chờ (nếu có) huỷ | Bình thường | device mới |

**Nhãn khung và thứ tự kết quả** (sửa 7, theo review Codex r4). Trên web, kết quả của các khung đang bay có thể tới theo thứ tự bất kỳ so với thứ tự lập kế hoạch. Quy tắc dưới đây cho cùng một kết quả với mọi thứ tự trên native và offscreen (ở đó mỗi kết quả tới trước lần lập kế hoạch kế), và định nghĩa đủ mọi thứ tự trên web.
- **Chốt lần thử:** lần thử `p` chốt bởi kết quả **tới đầu tiên** (theo thứ tự tới) của một khung mang nhãn `p`: sạch ⇒ thành công; OOM thật ⇒ thất bại; validation ⇒ không thành công. Lần thử cũng chốt (huỷ) khi có lần hạ hoặc mất device trước đó. Kết quả tới sau của khung mang nhãn `p` **không** chốt lại. Lý do: một lần thử cho đúng một kết quả, tất định, không lật qua lại giữa nâng và thất bại.
- **OOM không cũ** (đủ điều kiện hạ) khi và chỉ khi khung k **không** mang nhãn của lần thử chưa chốt **và** cả hai điều sau đúng: (1) `h_k = h_B`: chưa có lần hạ nào (và chưa mất device) kể từ lúc lập khung k; (2) `B_k ≤ B_eff` hiện hành: khung k đã dùng ngân sách không lớn hơn ngân sách hiện hành. Ngoài ra OOM là **cũ**: không hạ, không tính `effect_budget_probe_failures` lần nữa. Lý do: (1) giữ ý "một đợt thiếu bộ nhớ hạ một bậc"; (2) OOM ở ngân sách không lớn hơn ngân sách hiện hành là bằng chứng ngân sách hiện hành vẫn quá cao, kể cả khi `g_B` đã tăng vì một lần nâng. Ngược lại, OOM ở `B_eff'` của một lần thử đã thất bại hay đã huỷ (`B_k > B_eff`) không nói gì thêm về `B_eff`.
- **Kết quả của device cũ** (sửa 8, theo review Codex r5: bản trước đặt `P_sạch = 0` khi mất device nhưng không loại kết quả tới muộn của device cũ). Kết quả (sạch, OOM, validation) của khung có `e_k < e_D` bị **bỏ hoàn toàn**, xét **trước** mọi quy tắc khác: không cập nhật `P_sạch`, không hạ, không chốt lần thử, không đổi `n` hay bộ đếm `effect_budget_*`. Lý do: nhu cầu và lỗi của device cũ không nói gì về bộ nhớ của device mới. Callback của device cũ có thực sự tới sau khi khôi phục hay không **chưa xác minh** (wgpu, trình duyệt); quy tắc làm kết quả đó vô hại trong cả hai trường hợp. OOM của device cũ vốn đã là "cũ" theo `h` (mất device tăng `h_B`); quy tắc `e` cần cho kết quả **sạch**, vốn không xét `h`.
- **Kết quả sạch** (của device hiện hành) chỉ nâng khi nó chốt một lần thử chưa chốt. Mọi kết quả sạch của device hiện hành cập nhật `P_sạch` theo định nghĩa (khung lập muộn nhất).
- **Đủ các trường hợp** (web; `a` là khung lập trước lần thử với `B_eff`; `k` là khung thử và `k+1` là khung lập khi lần thử chưa chốt, cả hai dùng `B_eff'`, nhãn `p`; cột trái là thứ tự tới):

  | # | Thứ tự tới | Kết quả |
  |---|---|---|
  | T1 | `k` sạch, rồi `k+1` OOM | `k` chốt thành công: nâng, `B_eff = B_eff'`. `k+1`: `h` không đổi, `B_{k+1} = B_eff'` = ngân sách hiện hành ⇒ không cũ ⇒ hạ một bậc từ `B_eff` vừa nâng (hàng Bình thường nếu `S` rỗng, hàng Hạ nếu còn). `restores = 1`, `lowerings` +1, `probe_failures` không đổi |
  | T2 | `k+1` OOM, rồi `k` sạch | `k+1` chốt thất bại: giữ `B_eff`, `n += 1`, `probe_failures` +1. `k` sạch: lần thử đã chốt, không nâng; `P_sạch` cập nhật nếu `k` lập muộn hơn nguồn hiện tại |
  | T3 | `k` OOM, rồi `k+1` sạch | như T2 (vai đổi chỗ): thất bại, không nâng |
  | T4 | `k+1` sạch, rồi `k` OOM | như T1: `k+1` chốt thành công, `k` OOM ở ngân sách hiện hành ⇒ hạ một bậc |
  | T5 | `k` OOM, rồi `k+1` OOM | `k` chốt thất bại; `k+1` cũ (`B_{k+1} = B_eff' > B_eff`) ⇒ `n` và `probe_failures` chỉ tăng một lần |
  | T6 | `a` OOM khi `p` chưa chốt, rồi `k`, `k+1` (sạch hay OOM) | `a` không cũ (`h_a = h_B`, `B_a = B_eff`) ⇒ huỷ `p`, hạ từ `B_eff`, `h_B += 1`. `k`, `k+1` tới sau: lần thử đã chốt, `h` cũ ⇒ sạch không nâng, OOM không hạ |
  | T7 | `k` sạch, rồi `a` OOM | `k` chốt thành công (nâng). `a`: `h_a = h_B` (nâng không tăng `h_B`), `B_a ≤ B_eff` ⇒ không cũ ⇒ hạ một bậc từ `B_eff` vừa nâng |
  | T8 | `k` OOM, rồi `a` OOM | `k` chốt thất bại (giữ `B_eff`). `a`: `B_a = B_eff`, `h` không đổi ⇒ không cũ ⇒ hạ một bậc (hàng Hạ) |
  | T9 | `a` OOM, rồi `k` OOM | như T6: một lần hạ; `k` cũ, `probe_failures` không tăng |

  Native và offscreen: kết quả của mỗi khung biết trước lần lập kế hoạch kế, nên lần thử chỉ có một khung, không khung nào khác mang nhãn `p`, không có thứ tự đảo; quy tắc rút về bảng trạng thái.

**Sàn:** `B_eff` không xuống dưới `P_sạch` (chỉ đạo: "không thấp hơn nhu cầu của khung đã trình bày"). Hệ quả, ghi rõ để PM thấy: cơ chế chữa OOM do nhu cầu hiệu ứng **tăng** (khung k cần hơn khung sạch trước: hạ về gần mức đã chạy được); OOM do áp lực từ ngoài với cảnh không đổi (`U_k ≈ P_sạch`) thì `B_eff` dừng ở `P_sạch` và OOM có thể lặp lại ở mỗi khung có damage. Engine không sinh khung nào vì OOM (khung `QualityRetry` theo lịch QĐ-15), nên không có vòng OOM do engine; `effect_budget_floor_hits` đếm số lần chạm sàn. Hạ dưới sàn **ngoài phạm vi**; PM/chủ dự án quyết nếu ĐO-OOM thấy cần. `P_sạch = 0` thì không có sàn: hạ dừng tự nhiên khi `B_eff` nhỏ tới mức khung không cấp `EffectTransient` nào (`U_k = 0` không kích hoạt). `S` dài tối đa bằng số lần hạ, mỗi lần nhân ít nhất `α`, nên `≤ ⌈log_{1/α}(max_gpu_bytes)⌉ + 1` mục.

**Phục hồi** (dùng lịch của ADR 0015 QĐ-15, không thêm lịch):
- Khung thử là khung đến hạn theo QĐ-15 của phần tử `deficient` (khung `RedrawReason::QualityRetry`, hoặc khung có damage khi đã đến hạn); **không** sinh khung riêng. Phần tử bị hạ/lùi vì `B_eff` là `deficient` nên lịch QĐ-15 tự hẹn. Không có phần tử `deficient` thì không thử: ngân sách thấp không làm hỏng gì đang hiện.
- Đến hạn: (a) `budget_generation` đổi vì nguyên nhân **khác** `B_eff` (`set_budget`, thả tài nguyên, `R` về/đi, đổi cỡ; QĐ-15 (a)); hoặc (b) qua `T_RETRY(n + 1) = min(0,5 s × 2^n, 8 s)` từ lần đổi `B_eff` hoặc lần thử thất bại gần nhất. Mọi lần thử cách lần đổi/thử trước `≥ T_RETRY(1) = 0,5 s`, kể cả (a).
- **Một bậc mỗi lần thử thành công**; bậc kế cần một hạn mới (`≥ 0,5 s` sau lần phục hồi trước).
- **Trần:** dừng thử theo hạn sau `N_RETRY_MAX = 6` lần thất bại liên tiếp; sau đó chỉ thử theo (a). Không bao giờ nâng quá giá trị trước lần hạ đầu (đáy `S` là `∞` = Bình thường); `max_gpu_bytes` của ứng dụng vẫn là trần cứng.
- Thời gian lấy từ `Clock` của `runtime::time` (K10); cửa sổ ẩn không thử theo hạn (QĐ-15, ADR 0017 Q8). Offscreen không có hạn đánh thức: thử ở `render` đầu tiên sau khi đến hạn theo `Clock` mà WP truyền vào bộ vẽ offscreen (đồng hồ giả trong test; cách truyền do WP chọn, ghi trong mô tả PR).

**Quan hệ với QĐ-9 bảng 2 (khung hiện tại và trạng thái cho khung sau):** hạ là **trạng thái cho khung sau**. Kết quả của khung k không đổi (`ResourceExhausted`/`PresentedWithError`; offscreen `Err(Error::Budget)`; web `Failed(OutOfMemory)` tới muộn), bộ đếm `effects_*` của khung k vẫn là số lúc lập kế hoạch. Khung lập với `B_eff` mới thuộc trường hợp (a). **Không hứa** khung sau `Ok`: OOM có thể do loại khác, hoặc bộ nhớ vẫn thiếu ở `B_eff` mới (hạ tiếp tới sàn). Việc đánh dấu `deficient` và không vẽ lại ngay của bảng 2 (b) giữ nguyên.

**Quan hệ với ADR 0015: không cần ADR 0015 đổi.**
- Hạ `B_eff` thực chất là **`set_budget` hoãn tự động**, thu hẹp cho riêng `EffectTransient` nhóm Khung: áp ở cùng điểm với `set_budget` hoãn (giữa hai khung, trước lập kế hoạch; ADR 0014 5.3, M-8), ngoài mọi lời gọi của sổ; và như `set_budget` giảm, **không thu hồi**, chỉ giới hạn yêu cầu mới (ADR 0014 9.5). Nâng khi phục hồi cũng vậy. Nó thuộc loại (3) trong ba biến động hợp lệ của L2d (ADR 0015 QĐ-4). Hơn nữa, sổ không đổi trạng thái khi `B_eff` đổi (không đuổi, không thả, `max_gpu_bytes` giữ nguyên), nên L1, L2a–L2e, L3 giữ nguyên.
- Không thu hồi: grant đang mở và tài nguyên pin của khung đã submit (ADR 0015 QĐ-14: khung k, và k+1 trên web) giữ tới khi khung đó xong. Byte `EffectTransient` của khung đang bay có thể lớn hơn `B_eff` mới; chỉ khung lập sau bị giới hạn.
- `budget_generation` (QĐ-15): đổi `B_eff` làm `budget_generation` đổi, như `set_budget`. Khi hạ, phép kiểm "chi phí `Full` vừa `headroom`" của QĐ-15 (a) tính theo `B_eff` mới nên không thử lại ngay; khi phục hồi, phần tử vừa chỗ được thử lại ngay. Đổi do chính `B_eff` không tính là (a) cho lịch thử nâng (không tự kích).
- QĐ-6 (hàng "OOM thật bắt qua error scope"): kết quả khung giữ nguyên; cơ chế chỉ thêm trạng thái cho khung sau.
- **Cách cài sẽ vi phạm chữ ADR 0015 (WP không được làm; nếu thấy cần thì dừng và báo PM/chủ dự án, không tự sửa 0015):** (i) kiểm `B_eff` **bên trong** `try_reserve` như điều kiện mới của tầng 1: QĐ-4 liệt kê đúng ba tầng kiểm, tầng 1 chỉ có `used + bytes ≤ max_gpu_bytes`; (ii) hạ `max_gpu_bytes`: số đó do ứng dụng đặt, L1 chỉ cho trần giảm qua `set_budget` (M-8), và nó chạm cả `AppTexture`; (iii) đuổi/thả ngay lúc hạ: ngoài các biến động của L2d nếu không đi qua thang, và trái pin của QĐ-14. Người viết đối chiếu cách cài ở mục này với chữ của QĐ-3, QĐ-4 (L1–L3), QĐ-6, QĐ-14, QĐ-15 và không thấy chỗ vi phạm. **Chủ dự án chấp nhận 2026-12-14** (đầu mục): cơ chế ở `FramePlan`, không đổi trần cứng `ResourceLedger`, không vi phạm pin tài nguyên.

**Quan hệ với ADR 0018 QĐ-9 mục 6** ("kích hoạt hạ cấp của `MemoryLedger` như đường native"): với target hiệu ứng, việc hạ cấp đó là cơ chế này (`B_eff` ở bộ lập kế hoạch), không phải hạn mức `MemoryLedger`, vì nhóm Khung không vào `MemoryLedger` (ADR 0015 QĐ-4). ADR 0018 không sửa; chỗ lệch chữ ghi ở M-25. (Sau đó ADR 0018 QĐ-9 mục 6 đã được sửa chữ trỏ về mục này, issue #112.)

**Bộ đếm, chẩn đoán** (cộng thêm; struct đã `#[non_exhaustive]`; QĐ-10, 4.5):
- `Diagnostics` (cộng dồn): `effect_budget_lowerings`, `effect_budget_restores`, `effect_budget_probe_failures`, `effect_budget_floor_hits`.
- `FrameStats` (một lần thử): `effect_budget_bytes: Option<u64>` (ngân sách hiệu dụng dùng cho lần thử; `None` = `∞`; khung thử ghi giá trị thử), `effect_budget_probe: bool`.
- Không sự kiện platform mới: khung k báo qua `PlatformEvent::Frame` như bảng 2.
- Tất định: cùng chuỗi kết quả GPU (tiêm) và cùng đồng hồ giả ⇒ cùng chuỗi `B_eff` và cùng bộ đếm (K11).

**Kiểm chứng:** X18 (test tiêm OOM giả, cả hai chế độ tiêm một lần và kéo dài; mục 8), ĐO-OOM (OOM thật, 8.1).

**Điều kiện nghiệm thu** (mỗi WP trong hai WP-LAYER, WP-BLUR): (1) cơ chế có trong mã theo mục này (hoặc đã có từ WP kia, và target của WP đi qua nó); (2) X18 có và xanh, gồm ca cho loại target WP thêm; (3) ĐO-OOM có số, `α` chốt trong mô tả PR (WP-BLUR chốt nếu WP-LAYER chỉ báo số). Thiếu một điều ⇒ không nghiệm thu. X15 không thay X18. Merge mã trước khi nghiệm thu hay không là việc PM lập lịch.

---

## 9. Hệ quả

- **API:** như mục 7. Không kiểu `wgpu`/`winit` nào lộ ra; `check_boundaries` không cần luật mới (kiểu mới ở `graphics/` và `display_list.rs`, dữ liệu thuần).
- **Điều kiện nghiệm thu WP-LAYER, WP-BLUR** (chỉ đạo của chủ dự án, 2026-12-14; M-25): hạ ngân sách hiệu dụng sau OOM thật là hạng mục **bắt buộc** của hai WP này (8.2): có trong mã, X18 xanh, ĐO-OOM có số. Hai WP này tạo target hiệu ứng thật đầu tiên nên là nơi OOM thật bắt đầu có thể xảy ra vì hiệu ứng. WP sau có target hiệu ứng (WP-BACKDROP, WP-REFRACT) không cài lại, chỉ mở rộng X18.
- **Làn mã:** phần API (`display_list.rs`, `graphics/effect.rs`, `error.rs`) chạm cùng tệp với WP-GRAD/WP-SHADOW (làn L-DRAW của kế hoạch). Đề xuất: mỗi WP thêm đúng phần API nó vẽ được (WP-GRAD: `paint`; WP-SHADOW: `BoxShadow`; WP-LAYER: `Layer`, `Blur`/`DropShadow` khai báo nhưng chưa có thì lùi …). **Không** công khai kiểu mà engine chưa vẽ được, trừ khi phương án lùi của nó đã cài và có test (để API không hứa điều chưa làm).
- **Thứ tự trên làn L-DRAW** (Q1; quyết định của chủ dự án 2026-12-14, sửa 8: "KHÔNG chấp nhận làm trễ Beta vì Blur. Ưu tiên MSAA/PATH trước WP-LAYER/WP-BLUR"). Đây là **ưu tiên lập lịch**; PM lập lịch chi tiết.
  - Chuỗi ưu tiên: **WP-ALPHA → WP-GRAD → WP-SHADOW** (gradient và bóng, đã chấp nhận trước, thuộc Beta theo Q2) → **MSAA/PATH** (Beta) → **WP-RT1** → **WP-LAYER** → **WP-BLUR** → **WP-BACKDROP** → các WP sau theo kế hoạch (WP-GLASS, WP-REFRACT, WP-FXCACHE; WP-SCENE theo `R`).
  - **Beta không trễ vì Blur:** Beta gồm gradient, bóng (Q2) và MSAA/PATH; WP-LAYER, WP-BLUR và mọi WP sau chúng thuộc 0.2.x (Q2), không chặn Beta. Hạng mục bắt buộc 8.2 vẫn nằm ở WP-LAYER/WP-BLUR, nên cũng đi sau MSAA/PATH.
  - **Phụ thuộc kỹ thuật không đổi** (quyết định chỉ đổi ưu tiên, không bỏ phụ thuộc nào): (1) WP-ALPHA trước mọi shader mới, gồm gradient và bóng (ADR 0015 QĐ-8, "Thứ tự"); (2) WP-GRAD, WP-SHADOW không dùng target trung gian (bóng giải tích, QĐ-2) nên không chờ WP-RT1; (3) WP-LAYER cần WP-RT1: mọi pass hiệu ứng đi qua `TargetPool` + `FramePlan` (K1, ADR 0015 QĐ-7); (4) WP-BLUR cũng chạy trên target của `FramePlan` (K1) nên cần WP-RT1; WP-LAYER → WP-BLUR là thứ tự kế hoạch, còn 8.2 vẫn cho cơ chế cài ở WP nào merge trước; (5) WP-BACKDROP cần chuỗi mờ (WP-BLUR `bl5`) và `R` cho backdrop ở gốc cấp cao nhất (K6; E-D3/WP-SCENE); bản cơ bản (tấm ở gốc, `BackdropPanel`) được công khai trước phần còn lại của WP-LAYER, WP-BLUR và trước WP-GLASS (chủ dự án, 2026-12-26); (6) WP-REFRACT cần `Backdrop` (QĐ-7).
  - **Vị trí của WP-RT1:** nó có trong chuỗi vì là điểm chặn kỹ thuật của WP-LAYER. ADR 0015 mục 1.6 (bước 6) đề xuất WP-RT1 **trước** E-D3, tức có thể xong trước MSAA/PATH; khi đó chuỗi không chờ thêm. Quyết định Q1 không đẩy lùi WP-RT1. Quan hệ giữa MSAA/PATH và WP-RT1 (attachment MSAA là tài nguyên `MsaaAttachment` của ADR 0015 QĐ-3, số mẫu của target ở QĐ-10) không thuộc ADR này; PM kiểm khi lập lịch.
- **Rủi ro:**
  - R-1 Bỏ `Copy` của `RectPrimitive` làm vỡ mã macon-ui (gồm mã thư viện `widgets/tabs.rs:1130`) và test của engine (mục 1.4), có thể cả chỗ chưa thấy (chưa biên dịch thử).
  - R-2 Kích thước `Primitive` tăng khi `RectPrimitive` mang `Option<Paint>` và hai bóng; list lớn tốn bộ nhớ hơn (chưa đo `size_of`). Giảm: đo và báo số ở WP-GRAD (ĐO-RAM, mục 8.1), trước khi bỏ `Copy`; nếu đáng kể, đổi `paint` (và bóng) sang `Option<Box<..>>` trước khi freeze. "Đáng kể" do chủ dự án quyết trên số đo, ADR không đặt trần trước.
  - R-3 Ngữ nghĩa gốc backdrop (QĐ-5) làm người dùng ngạc nhiên khi bọc kính trong lớp mờ dần. Giảm: rustdoc, ví dụ 5.3, test X6.
  - R-4 Hiệu ứng thẩm mỹ (glass, refraction) cần vài vòng chỉnh; tham số preset đổi sau khi đã công khai. Giảm: preset ghi rõ "giá trị có thể đổi giữa các bản 0.x"; tham số tường minh (`new` + `with_*`) là hợp đồng, preset thì không.
  - R-5 `MAX_*` chọn trước khi có số đo. Giảm: ghi là đề xuất, không freeze cùng ADR (4.1); chốt bằng benchmark (mục 8.1); số trong hằng, có test biên, đổi là cộng thêm/nới (nới trần không phá mã).
  - R-6 Sàn `P_sạch` của 8.2 (theo chỉ đạo) không chữa OOM do áp lực từ ngoài khi cảnh không đổi: OOM có thể lặp ở mỗi khung có damage. Giảm: `effect_budget_floor_hits` và ĐO-OOM cho số; hạ dưới sàn do PM/chủ dự án quyết trên số đo.
  - R-7 (sửa 8) Theo quyết định Q1, WP-LAYER, WP-BLUR và các hiệu ứng dựa trên lớp (backdrop, glass, refraction) bắt đầu sau MSAA/PATH, nên tới muộn hơn khuyến nghị cũ "bắt đầu ngay" (Q2); mốc thị giác M-V3, M-V4 và hạng mục 8.2 (ĐO-OOM) lùi theo. Không có biện pháp giảm: đây là đánh đổi chủ dự án chọn để Beta không trễ; API và phụ thuộc kỹ thuật không đổi.

---

## 10. Câu hỏi cho chủ dự án

D-1..D-11 của `ENGINE-FX-PLAN` mục 8 chuyển thành Q1–Q11 (giữ nội dung, khuyến nghị cập nhật theo ADR này). D-12 (duyệt ADR 0013/0015) đã xong (Chấp nhận 2026-12-14), không lặp lại.

**Nhận xét của chủ dự án 2026-12-14:** chủ dự án đề xuất duyệt Q1 (phần gradient và bóng trước), Q2, Q6, Q10, Q12, Q14, Q15, Q18, Q21, Q22 theo cột khuyến nghị, và khuyến nghị hoãn bản đồ dịch chuyển (Q23). Các dòng đó ghi nhãn "Chủ dự án đề xuất duyệt 2026-12-14"; thân ADR đã sửa cho khớp.

**Chấp nhận 2026-12-14** (nguồn: chủ dự án trả lời trong phiên PM): chủ dự án chấp nhận Q1–Q24 theo cột khuyến nghị. Q1: gradient và bóng trước; phần WP-LAYER → WP-BLUR trước hay sau MSAA/PATH theo khuyến nghị cũ (cột khuyến nghị). **Quyết định Q1, 2026-12-14 (sửa 8):** chủ dự án chốt nhánh còn mở đó: không làm trễ Beta vì Blur, MSAA/PATH đi trước WP-LAYER/WP-BLUR (dòng Q1, mục 9). Cột "Trạng thái" ghi kết quả; nội dung câu hỏi và khuyến nghị giữ nguyên. Các tham số số trong khuyến nghị (`MAX_*`, dung sai, ngân sách) vẫn là đề xuất chưa đo, chốt bằng số đo ở WP tương ứng.

| # | Câu hỏi | Khuyến nghị | Trạng thái |
|---|---|---|---|
| Q1 (D-1) | Thứ tự trên làn L-DRAW: MSAA + Path (Beta) trước chuỗi blur/backdrop, hay chuỗi hiệu ứng trước? | **Chủ dự án đề xuất duyệt 2026-12-14:** Gradient và bóng trước. **Quyết định của chủ dự án 2026-12-14 (sửa 8, chốt nhánh còn mở của khuyến nghị cũ):** "KHÔNG chấp nhận làm trễ Beta vì Blur. Ưu tiên MSAA/PATH trước WP-LAYER/WP-BLUR." Thứ tự ưu tiên và phụ thuộc kỹ thuật ở mục 9 ("Thứ tự trên làn L-DRAW"). Khuyến nghị cũ (giữ để đối chiếu): Gradient + bóng trước (không cần RTT). Sau WP-RT1: WP-LAYER → WP-BLUR trước MSAA/PATH **nếu** chấp nhận Beta trễ tương ứng; ngược lại giữ MSAA/PATH trước. API của ADR này không phụ thuộc thứ tự lập lịch | Chủ dự án chấp nhận 2026-12-14: MSAA/PATH đi trước WP-LAYER/WP-BLUR; Beta không trễ vì Blur |
| Q2 (D-2) | Hiệu ứng thuộc Beta hay 0.2.x? | **Chủ dự án đề xuất duyệt 2026-12-14:** Beta gồm gradient và bóng. Khuyến nghị cũ: Gradient + bóng giải tích vào Beta; lớp/blur/backdrop/glass/refraction 0.2.x nhưng bắt đầu ngay. Công khai kiểu theo nhịp WP (mục 9) | Chủ dự án chấp nhận 2026-12-14. Sửa 8: "bắt đầu ngay" của khuyến nghị cũ nhường cho quyết định Q1: WP-LAYER/WP-BLUR bắt đầu **sau** MSAA/PATH (mục 9) |
| Q3 (D-3) | Dung sai bóng góc bo ≤ 6/255 (xấp xỉ giải tích) thay vì 3/255 | Chấp nhận; tích phân số trong shader đắt hơn khoảng 4–8 lần (ước tính của kế hoạch, chưa đo) | Chủ dự án chấp nhận 2026-12-14 |
| Q4 (D-4) | Dung sai blur hạ độ phân giải: max ≤ 8/255, trung bình ≤ 1/255 | Chấp nhận cho `d > 1`; `d = 1` giữ 3/255 | Chủ dự án chấp nhận 2026-12-14 |
| Q5 (D-5) | ADR API hiệu ứng riêng chặn phần API của WP-GRAD/WP-SHADOW và WP-LAYER trở đi | Duyệt ADR này (số 0019) làm cổng đó | Chủ dự án chấp nhận 2026-12-14 |
| Q6 (D-6) | Tên công khai cho khúc xạ | **Chủ dự án đề xuất duyệt 2026-12-14:** `Refraction` (QĐ-7); không "Liquid Glass" ở API/tài liệu công khai. `LensMaterial` để dành nếu sau này có kiểu vật liệu gộp nhiều hiệu ứng | Chủ dự án chấp nhận 2026-12-14 |
| Q7 (D-7) | Lịch dùng RTX 5060 cho số ms | Gom đo theo đợt sau mỗi mốc M-V*; agent chuẩn bị lệnh, chủ dự án hoặc người được chỉ định chạy | Chủ dự án chấp nhận 2026-12-14 |
| Q8 (D-8) | Ngân sách iGPU "ước đoán ×6" tới khi có máy Intel/AMD | Chấp nhận có ghi rõ; Hardware Acceptance vẫn là điều kiện Beta | Chủ dự án chấp nhận 2026-12-14 |
| Q9 (D-9) | `MAX_BACKDROPS = 8` mỗi khung (mọi gốc), vượt thì màu lùi đặc | Chấp nhận; số chốt sau M-V3 | Chủ dự án chấp nhận 2026-12-14 |
| Q10 (D-10) | `Rgba16Float` cho chuỗi blur | **Chủ dự án đề xuất duyệt 2026-12-14:** chỉ dùng khi thực sự cần; điều kiện cần ở QĐ-8 (bằng chứng dải màu **và** bằng chứng nguyên nhân là 8 bit). Khuyến nghị cũ: Chỉ khi M-V2/M-V3 thấy dải màu (ADR 0015 Q4). Không ảnh hưởng API | Chủ dự án chấp nhận 2026-12-14 |
| Q11 (D-11) | Demo M-V3 dùng bố cục demo glass của macon-studio | Đồng ý; chỉ chép bố cục/tham số, không chép mã | Chủ dự án chấp nhận 2026-12-14 |
| Q12 | `RectPrimitive` bỏ `Copy` để mang `Paint` (QĐ-2 (A), phá API theo G0) hay giữ `Copy` và thêm biến thể `Primitive::Fill` (B)? | **Chủ dự án đề xuất duyệt 2026-12-14:** đồng ý bỏ `Copy` trước Beta, có kiểm tra bộ nhớ (ĐO-RAM, mục 7 bước 2). Khuyến nghị cũ: (A), trước Beta, theo thủ tục mục 7 | Chủ dự án chấp nhận 2026-12-14 |
| Q13 | Thêm `Error::InvalidEffect(String)` | Đồng ý (cộng thêm) | Chủ dự án chấp nhận 2026-12-14 |
| Q14 | Một bóng ngoài + một bóng trong mỗi hình ở bản đầu | **Chủ dự án đề xuất duyệt 2026-12-14:** đúng một bóng ngoài và một bóng trong (QĐ-2); `with_shadows` không thuộc ADR này. Khuyến nghị cũ: Đồng ý; nhiều bóng bằng hình phụ hoặc `with_shadows` cộng thêm khi có nhu cầu | Chủ dự án chấp nhận 2026-12-14 |
| Q15 | Ngữ nghĩa gốc backdrop như CSS (lớp cần target và viewport là gốc; QĐ-5) | **Chủ dự án đề xuất duyệt 2026-12-14:** Đồng ý; phương án "luôn đọc `R` + ghép lớp tổ tiên" tốn hơn và khác trình duyệt | Chủ dự án chấp nhận 2026-12-14 |
| Q16 | Toạ độ hạt nhiễu: tương đối với góc vùng lớp (QĐ-6) hay pixel màn hình (kế hoạch WP-GLASS ghi "toạ độ pixel vật lý")? | Tương đối với góc lớp (hạt không trượt trên bảng khi bảng di chuyển); chốt bằng mắt ở M-V3 | Chủ dự án chấp nhận 2026-12-14 |
| Q17 | Trần: `MAX_EFFECT_SIGMA_DP = 64`, `MAX_EFFECTS_PER_LAYER = 4`, `MAX_LAYER_DEPTH = 8`, `MAX_REFRACTION_OFFSET_DP = 64` | Chấp nhận làm số đầu; chốt bằng số đo ở WP tương ứng. Cùng chốt hằng nội bộ `MAX_BLUR_SIGMA_PX = 256` px (QĐ-1, M-24): hạ trần này nếu nhân rộng ở `d = 8` đo thấy đắt | Chủ dự án chấp nhận 2026-12-14 |
| Q18 | `LayerId` riêng hay dùng `SegmentKey` (ADR 0017 QĐ-7) | **Chủ dự án đề xuất duyệt 2026-12-14:** dùng chung `SegmentKey`, bỏ `LayerId` (QĐ-4, 4.3). Khuyến nghị cũ: Dùng chung một kiểu khi cả hai có trên `main`; nếu WP-LAYER tới trước E-D1 thì `LayerId` tạm, hợp nhất trước Beta (phá nhỏ, G0) | Chủ dự án chấp nhận 2026-12-14 |
| Q19 | Toạ độ gradient tuyệt đối (hệ của list, khớp `sample` và golden CPU) hay tương đối với `rect` | Tuyệt đối; thêm hàm dựng tương đối (`LinearGradient::vertical_in(rect, ..)`) là cộng thêm | Chủ dự án chấp nhận 2026-12-14 |
| Q20 | Danh sách bộ đếm `FrameStats` của QĐ-10 (gồm đếm paint gradient lùi vào `effects_skipped`) | Đồng ý | Chủ dự án chấp nhận 2026-12-14 |
| Q21 | ADR 0013 4.3 ghi `render_to_texture` "chốt khi có ADR hiệu ứng công khai". ADR này **không** chốt nó | **Chủ dự án đề xuất duyệt 2026-12-14:** ADR riêng sau Beta. Để ADR riêng khi có người dùng render texture (sau Beta); ADR này chỉ xác nhận nó sẽ đi qua `FramePlan` như mọi target | Chủ dự án chấp nhận 2026-12-14 |
| Q22 | `ColorMatrix` áp lên RGBA thẳng tuyến tính (như `feColorMatrix` với `linearRGB`) | **Chủ dự án đề xuất duyệt 2026-12-14:** Linear RGBA (QĐ-6, không nhân alpha, kẹp, nhân alpha lại). Đồng ý; áp lên premultiplied cho kết quả khác ở alpha < 1 | Chủ dự án chấp nhận 2026-12-14 |
| Q23 | Bản đồ dịch chuyển bằng texture cho `Refraction` (`with_displacement`, FX12) | **Hoãn** khỏi ADR này (QĐ-7): texture của ADR 0013 là màu sRGB premultiplied, không phải dữ liệu tuyến tính. Chờ ADR mở rộng Texture API (định dạng dữ liệu tuyến tính, vd. `Rgba8Unorm` không sRGB; giữa thang là dịch chuyển 0). Khuyến nghị này là của chủ dự án trong nhận xét P1-4 (2026-12-14); chấp nhận 2026-12-14 | Chủ dự án chấp nhận 2026-12-14 |
| Q24 | Độ sâu lớp khi đi qua viewport (QĐ-3): nhận xét P1-2 ghi "bộ đếm chung đi xuyên Viewport" | **Đổi ở sửa 5:** đếm **xuyên** viewport (không đặt lại), đúng chữ nhận xét, cùng cách E-D1 đã merge đếm độ sâu lồng chung xuyên viewport: độ sâu lưu trong `DisplayList` và đọc lúc `push`, nên `content` công khai không làm sai số, không cần phá API viewport (QĐ-3). Khuyến nghị cũ (sửa 3: tính lại từ 0 ở viewport) dựa trên mã PR #101 trước khi kẹp lúc dựng, nay bỏ. Trần clip vẫn đặt lại ở viewport như `main` | Chủ dự án chấp nhận 2026-12-14 |

---

## 11. Tự rà soát: mâu thuẫn và chỗ lệch với ADR 0013, 0015, 0017, 0018 (và kế hoạch)

Mỗi mục: chỗ, nội dung lệch, cách ADR này xử lý. Chỗ cần sửa ADR đã chấp nhận ghi thành đề xuất để chủ dự án quyết (hình thức như ADR 0015 Q13). Chỉ M-9 sửa văn bản ADR khác: chủ dự án chấp nhận 2026-12-14, đã ghi vào ADR 0017 QĐ-8 (sửa 8). M-5, M-7 được chấp nhận như cách đọc, không sửa ADR 0015.

| # | ADR | Chỗ | Lệch | Xử lý |
|---|---|---|---|---|
| M-1 | 0015, 0013 | 0015 phạm vi ("kế hoạch PM gọi là ADR 0018"); 0013 mục 4.3 ("ENGINE-FX-PLAN của PM gọi là ADR 0018") | Số ADR hiệu ứng nay là 0019; 0018 là Web platform. Thêm: dòng "Quy ước số hiệu" mà PR #100 đưa vào `docs/adr/README.md` (nay trên `main`) ghi "ADR 0013 và 0015 nhắc 'ADR hiệu ứng' không kèm số", **sai** với hai chỗ trích ở cột trước | Ghi ở phần đầu ADR này. Không sửa 0013/0015 (đã chấp nhận); chủ dự án có thể cho thêm dòng trỏ. Dòng README đã sửa trong PR này (nói rõ hai chỗ nhắc số cũ 0018). Xung đột chỉ mục giữa dòng 0018 và 0019 đã giải ở lần merge `main` vào nhánh này (`45d1afe`): bảng có 0018 rồi 0019 |
| M-2 | 0013 | 4.3 "chốt khi có ADR hiệu ứng công khai" cho cơ chế `render_to_texture` ở cửa sổ | ADR này không chốt `render_to_texture` | Q21; ghi rõ ngoài phạm vi |
| M-3 | 0015 | QĐ-7 `LayerDesc { bounds, clip: ClipShape, opacity, effects: SmallVec<[Effect; 2]>, cache: Option<LayerKey> }` | (a) ADR này dùng `LayerShape` (mặt nạ SDF) chứ không `ClipShape` (scissor); (b) `Effect` công khai có 6 biến thể, có `Noise`; (c) `SmallVec` cần phụ thuộc mới (ADR 0017 Q7); (d) `cache: Option<LayerKey>` là khoá nội bộ, `CacheHint::Retain(SegmentKey)` là gợi ý công khai | `LayerDesc` là dạng nội bộ dựng từ `LayerPrimitive`; WP-LAYER cập nhật chữ ký nội bộ (QĐ-7 của 0015 là `pub(crate)`, chưa freeze). Không mâu thuẫn hợp đồng |
| M-4 | 0015 | QĐ-6 danh sách phương án lùi (shadow, blur lớp, backdrop/glass, refraction) | ADR này thêm phương án lùi cho `DropShadow`, `ColorMatrix`, `Noise`, lớp không hiệu ứng, và paint gradient; đếm paint lùi vào `effects_skipped` mở rộng nghĩa "hiệu ứng bị bỏ" của QĐ-6 | Cộng thêm, cùng nguyên tắc; nghĩa mở rộng nêu ở Q20 |
| M-5 | 0015 | QĐ-10 "độ phân giải xử lý blur `1 → 1/2 → 1/4 → 1/8`" là bậc hạ; QĐ-15 `Reduced(bậc)` so với `Full` | Kế hoạch WP-BLUR chọn `d` theo σ ngay ở chất lượng đầy đủ, nên `Full` của σ lớn đã là `1/4` hay `1/8`; đọc QĐ-10 theo chữ thì đó đã là "hạ" | QĐ-8: `Full` = `d_σ`; `Reduced(k)` = `d_σ × 2^k`, trần `1/8`. **Chủ dự án chấp nhận 2026-12-14:** "`Full` = `d_σ`, chất lượng giảm tính từ mức `Full`, không vượt bậc `1/8`." Không sửa văn bản ADR 0015 (đây là cách đọc QĐ-10/QĐ-15 cho blur, nay có hiệu lực) |
| M-6 | 0015 | QĐ-9: `R` muốn có khi "khung có pass đọc cảnh"; "khung có backdrop không đi đường D … trường hợp duy nhất là phương án lùi khi không có `R`" | ADR này: backdrop lồng trong lớp/viewport đọc target của gốc, không đọc `R`. Nếu coi backdrop lồng không phải "pass đọc cảnh" thì khung chỉ có backdrop lồng sẽ đi D, trái câu trích | QĐ-5 giữ nguyên 0015: **mọi** backdrop là "pass đọc cảnh" cho tồn tại `R` và chọn đường (F/C, không D trừ khi thiếu `R`). Khác biệt duy nhất: khi đi D vì thiếu `R`, backdrop lồng vẫn chạy (không cần `R`), chỉ backdrop ở gốc lùi. Đây là chi tiết thêm vào QĐ-9, không đổi quy tắc chọn đường |
| M-7 | 0015 | QĐ-6 bảng lỗi ("Hiệu ứng bị bỏ … khung `Ok`") **và** QĐ-4 bước 6 ("tài nguyên nhóm Khung ⇒ bỏ phần đó, đếm `Diagnostics` (cửa sổ) hoặc `Error::Budget` (offscreen, như nay)"); target lớp là `EffectTransient`, nhóm Khung (QĐ-3). Hôm nay primitive bị bỏ vì ngân sách làm offscreen trả lỗi (`offscreen.rs:417-419`) | Hai câu của 0015 cho hai kết quả khác nhau ở offscreen khi target hiệu ứng bị từ chối. ADR này chọn: hiệu ứng lùi **không** làm offscreen trả `Err` | Theo QĐ-6 (cụ thể hơn cho hiệu ứng) và nguyên tắc 4 của 0015; QĐ-4 bước 6 hiểu là áp cho tài nguyên nhóm Khung **không có** phương án lùi (đọc về, MSAA đã hạ hết). Hiệu ứng lùi **không** cộng `Diagnostics::over_budget`; sửa tài liệu `over_budget` (`resource.rs:111`) như QĐ-9. **Chủ dự án chấp nhận 2026-12-14:** "Thiếu ngân sách có fallback hợp lệ thì offscreen trả `Ok`; GPU OOM thật vẫn trả lỗi." (QĐ-9 bảng 1 và bảng 2 (a), (c)). Không sửa văn bản ADR 0015 |
| M-8 | 0013 | QĐ-5/QĐ-6: texture `Failed` hay handle chết ⇒ **bỏ primitive**, đếm `images_skipped` (H4) | Texture dịch chuyển chết: ADR này **không** bỏ lớp, chỉ lùi refraction, đếm `effects_skipped` (không `images_skipped`, vì không có primitive ảnh bị bỏ) | **Hoãn** cùng `with_displacement` (QĐ-7, Q23): ADR này hiện không đọc texture nên không có ca handle chết. Giữ dòng để ADR mở rộng xử lý: cùng tinh thần H4 (không lỗi khung), lùi refraction, đếm `effects_skipped` thay `images_skipped` |
| M-9 | 0017 | QĐ-8 "biên là biên của quad thật"; danh sách "vẽ toàn khung khi" | 0017 không biết `Primitive::Layer`: lớp cần biên mở rộng theo lề hiệu ứng và là khối nguyên (QĐ-3 ở trên) | Bổ sung QĐ-8 của 0017 (như ADR 0015 mục 9.2) **đã được chủ dự án chấp nhận 2026-12-14 và ghi vào ADR 0017 QĐ-8** (mục "Lớp và hiệu ứng", dòng trỏ "sửa bởi ADR 0019, M-9"; "Sửa đổi" và "Lịch sử sửa" của 0017). Quyết định: "Chấp nhận bổ sung ADR 0017 QĐ-8. Damage bounds phải bao gồm toàn bộ vùng ảnh hưởng của chuỗi hiệu ứng." |
| M-10 | 0017 | Q5 (9.1): `iter_flat` phải bảo toàn ngữ nghĩa clip | Lớp không trải phẳng được mà giữ opacity/hiệu ứng | Đề xuất `iter_flat` trả `Primitive::Layer` như nút đục (mục 7). Khớp `iter_flat` của E-D1 trên `main` (`display_list.rs:763`): nó đã trả nhóm clip và viewport nguyên khối, chỉ trải segment; lớp theo cùng quy tắc với clip/viewport |
| M-11 | 0017 | QĐ-7: nội dung segment `Arc<DisplayList>`; QĐ-11 của 0015: `LayerKey` dùng "SegmentKey hoặc id lớp do UI cấp" | Bản trước thêm `LayerId` riêng | Q18: dùng chung `SegmentKey`, bỏ `LayerId` (khớp "SegmentKey" của 0015 QĐ-11) |
| M-12 | 0017 | QĐ-14: `FrameStats` là `Copy`, bộ đếm tất định | Thêm 7 trường `u32`/`u64`, vẫn `Copy` | Không mâu thuẫn |
| M-13 | 0018 | QĐ-13: mọi API mới xếp nhóm; kết quả GPU có hình dạng bất đồng bộ | Không API nào của ADR này trả kết quả GPU; nhóm Đồng bộ (QĐ-11) | Không mâu thuẫn |
| M-14 | 0018 | Mục 3 quy tắc 1, QĐ-2 (`Instant` từ `runtime::time`) | ADR 0015 QĐ-15 ghi `T_RETRY` "theo đồng hồ thật" mà không nói nguồn; ADR 0018 tới sau | ADR này buộc lấy từ `Clock` của `runtime::time` (QĐ-8, QĐ-11). Không sửa 0015 |
| M-15 | 0018 | QĐ-7 chỉ WebGPU; shader dùng chung | Gradient dùng storage buffer trong fragment; giới hạn WebGPU so với `Limits::default()` chưa kiểm | Ghi "chưa kiểm" (QĐ-11); WP-GRAD kiểm khi E-W1 có |
| M-16 | 0018 | QĐ-9 mục 7: mỗi thao tác tài nguyên có cặp scope riêng, trần `MAX_OP_SCOPES_PER_FRAME = 64` | Hiệu ứng không tạo tài nguyên của ứng dụng; target hiệu ứng là bộ nhớ khung, lỗi của chúng là lỗi khung | Không mâu thuẫn; không dùng scope theo thao tác cho target hiệu ứng |
| M-17 | Mã | `display_list.rs:38-40` hứa thêm `Paint` không phá mã người dùng | Sai nếu `Paint` vào `RectPrimitive` (mất `Copy`) | Q12; sửa tài liệu cùng PR phá |
| M-18 | Kế hoạch | 4.5 `Effect::Backdrop{σ, tint, saturation}`; 4.6 "nhiễu" là phần của glass; 4.0 liệt kê `Effect::Noise` riêng | ADR này: `BackdropFilter` struct (có `brightness`, `noise`, `highlight`, `fallback`) + `Effect::Noise` là bộ lọc nội dung | Chữ ký ở ADR này thay chữ ký phác của kế hoạch |
| M-19 | Kế hoạch | 4.6 "hạt cố định theo toạ độ pixel vật lý" | ADR này: tương đối với góc lớp | Q16 |
| M-20 | Kế hoạch | 4.1 WP-GRAD "tính vào ngân sách instance", không nêu phương án lùi | ADR này: lùi về `fill`, đếm `effects_skipped` | Q20 |
| M-21 | 0015, 0013 | 0015 QĐ-13: damage do tài nguyên chỉ ghi "mỗi quad ảnh đã phát"; 0013 QĐ-6 và bảng 4.1: nội dung mới hiện ở khung kế trên mọi đường, `Failed` yêu cầu một khung | Bản đồ dịch chuyển (`Refraction::with_displacement`) không phải quad ảnh: chỉ theo QĐ-13 thì `update_texture` trên bản đồ với `Arc<DisplayList>` không đổi cho `a = 0`, đường C, khúc xạ cũ | **Hoãn** cùng `with_displacement` (QĐ-7, Q23). ADR này không còn đề xuất bổ sung ADR 0015 QĐ-13; ADR mở rộng Texture API phải xử lý damage theo revision của bản đồ (bản ghi khung lưu `(handle, revision, biên lớp)`, chỉ mục ngược, `Failed`/huỷ yêu cầu một khung) và đưa `(handle, revision)` vào phụ thuộc cache |
| M-22 | Kế hoạch | 4.6 WP-GLASS: "glass" gồm cả bóng ngoài (WP-SHADOW) | ADR này: `BackdropFilter::glass` **không** gồm bóng ngoài; bóng ngoài là `RectPrimitive::with_shadow` | Lý do ở 4.4 (bóng nằm ngoài hình, không thuộc tầng nền); ví dụ 5.3 |
| M-23 | Kế hoạch | 4.5 `MAX_BACKDROPS` "vượt ⇒ phương án lùi (tint đặc)" | ADR này đếm mọi backdrop (gốc và lồng) vào trần | Q9 |
| M-24 | Kế hoạch, 0015 | WP-BLUR: `d ∈ {1,2,4,8}` với `σ/d ≤ 8 px`; ADR 0015 QĐ-10: trần `1/8` | σ tối đa 64 dp × scale vượt 64 px khi scale > 1: không `d` nào thoả `σ/d ≤ 8 px` | QĐ-8: `d_σ = 8`, nhân ở độ phân giải hạ được vượt 8 px (tới 32 px); QĐ-1: kẹp `σ_px` ở `MAX_BLUR_SIGMA_PX`. Nới điều kiện `σ/d ≤ 8 px` của kế hoạch chỉ ở `d = 8`; không đổi trần `1/8` của 0015. Chi phí nhân rộng chưa đo (mục 6) |
| M-25 | 0018, 0015 | 0018 QĐ-9 mục 6: OOM "kích hoạt hạ cấp của `MemoryLedger` như đường native"; 0015 QĐ-4/QĐ-6 chỉ nói OOM thật ⇒ `ResourceExhausted`/`Error::Budget` và hoàn trả grant (0015 dòng "Bị thả mà chưa `commit`"), **không** định nghĩa sổ hạ trần sau OOM thật | Không ADR nào nói sổ hạ bao nhiêu, phục hồi khi nào sau OOM thật. Thiếu điều đó, khung sau có thể lập lại đúng kế hoạch vừa OOM | **Ghi vào WP-LAYER/WP-BLUR theo chủ dự án 2026-12-14** (chỉ đạo: "Hạ ngân sách sau GPU OOM thật: GHI VÀO WP-LAYER/WP-BLUR"). Cơ chế (ngân sách hiệu dụng `B_eff` của `EffectTransient` nhóm Khung, đặt ở bộ lập kế hoạch, hạ sau OOM thật, phục hồi theo lịch QĐ-15 của 0015) là phạm vi và điều kiện nghiệm thu của hai WP đó (8.2, X18, ĐO-OOM); QĐ-9 bảng 2 (b)–(d) trỏ tới nó. **Không** sửa ADR 0015: hạ là `set_budget` hoãn tự động, loại (3) của L2d, sổ không đổi trạng thái (8.2). Không thêm câu hỏi cho chủ dự án. **ADR 0018 không sửa;** ghi chú: chữ "hạ cấp của `MemoryLedger`" ở QĐ-9 mục 6 không khớp từng chữ với target hiệu ứng (nhóm Khung không vào `MemoryLedger`, ADR 0015 QĐ-4); với hiệu ứng, ADR này đọc câu đó là cơ chế 8.2. Bản trước của dòng này ("chưa có cơ chế", "cần chủ dự án/PM giao") không còn đúng |
| M-26 | 0015 | QĐ-11: "Cache kết quả backdrop chỉ hợp lệ khi vùng thu không bị damage (QĐ-9)" | ADR này **không** cache kết quả phụ thuộc nền (`N`, `N_Δ`, `B̂`, `out`), kể cả khi vùng thu không bị damage; mục cache chỉ chứa `C'` (QĐ-4) | Không mâu thuẫn: câu của 0015 là điều kiện cần, ADR này chặt hơn. Lý do ở QĐ-4; test X20. Không sửa 0015 |

Không thấy mâu thuẫn nào khác khi đối chiếu các QĐ của ADR 0013 (QĐ-1..QĐ-12), ADR 0015 (QĐ-1..QĐ-15), ADR 0017 (QĐ-7..QĐ-12, QĐ-14..QĐ-16) và ADR 0018 (QĐ-2, QĐ-3, QĐ-7, QĐ-9, QĐ-13, mục 3) mà ADR này chạm tới. Các QĐ còn lại của bốn ADR đó (UI retained, clipboard, IME, vòng đời web, kế toán chữ) không giao với API hiệu ứng.

---

## 12. Sửa đổi 2026-12-25 — target mờ của `Backdrop` dùng `Rgba16Float` [Chấp nhận 2026-12-25: chủ dự án giao Opus soát, chấp nhận]

**Tóm tắt**

1. Nền kính mờ có thể lệch màu nhẹ: 5 trên 255 mức ở một cảnh thử, mức cho phép là 3 ở cảnh đó.
2. Nguyên nhân là ảnh mờ trung gian được lưu quá thô. Lưu chính xác hơn thì cảnh đó còn lệch 2 mức, và không cảnh thử nào lệch quá 3 mức.
3. Đổi lại, hiệu ứng tốn thêm bộ nhớ: khoảng 18 % ở cảnh mẫu Full HD, khoảng 70 % khi độ mờ nhỏ, tới khoảng 93 % với tấm kính rất nhỏ.
4. Tốc độ phần làm mờ, đo trên một card đồ họa thật, gần như không đổi: từ nhanh hơn khoảng 9 % tới chậm hơn khoảng 4 %.
5. Độ lệch màu mới đo bằng phần mềm giả lập card đồ họa, với tấm kính hiện ở mức 75 %; chưa đo với tấm kính hiện 100 %, chưa đo trên card thật và chưa ai xem bằng mắt. Tốc độ của cả hiệu ứng cũng chưa đo.

**Quyết định:** lưu ảnh mờ của kính ở độ chính xác cao hơn và nhận phần bộ nhớ tăng thêm. Cách dùng thư viện không đổi. Phần mã đưa vào bộ vẽ làm sau bản Beta, và chỉ được nhận khi đo đạt trên card thật (12.6); không đạt thì xem lại quyết định này.

### 12.1 Nội dung

- Target của ba pass mờ `Down`, `H`, `V` thuộc `Backdrop` là `Rgba16Float`, ở mọi σ và mọi bậc.
- Giữ sRGB 8 bit của đích: bản chép nền `B̂`, target của `Cap` (khúc xạ ở σ 0), target gốc và target nội dung. `Cap` chỉ chép; đọc rồi ghi lại 8 bit không đổi mã nào (đo trên llvmpipe, WP-BACKDROP 11.3).
- `Blur` và `DropShadow` của nội dung giữ 8 bit cho tới khi có bằng chứng riêng.
- **Không đổi** trần khoảng 24 mã (G-K2) và trần Q4 (3 mã khi `d = 1`). Không thêm pass, không đổi shader, không đổi API.
- ADR 0015 QĐ-10 sửa theo (sửa 21).

### 12.2 Vì sao: hai điều kiện của Q10

- **(1) Lệch quá mốc bằng chứng của Q10.** Mốc lấy theo con số của Q4 (3 mã khi `d = 1`, 8 mã khi `d > 1`), đo ở ảnh cuối trên GPU so với lý tưởng `f64` — khác với cổng Q4 của thuật toán `f64` trên CPU (sửa 11, `0019:693`): lệch ảnh GPU so với lý tưởng vẫn chỉ đo, không phải cổng tự động. Cảnh (e) của WP-BACKDROP 6.1 (gốc lớp có nội dung lệch), `d = 1`, lọc "không đổi": target 8 bit lệch lý tưởng `f64` 5 mã trên cả llvmpipe và WARP, vượt mốc 3 mã. Q10 nêu ví dụ gradient tối, nhưng cảnh đó (b) chỉ lệch 2 mã; quyết định này nhận cảnh (e) làm bằng chứng.
- **(2) Nguyên nhân là lượng tử 8 bit.** Cùng cảnh, chỉ đổi định dạng target mờ: còn 2 mã trên llvmpipe, 1 mã trên WARP. WARP giải mã sRGB gần đúng tuyệt đối (`δ` 0,001 mã) mà vẫn lệch 5 mã ở 8 bit, nên lỗi không do giải mã.
- **Cảnh (c) chỉ là số phụ.** Ở cảnh (c) (bảng sát mép đích), target 8 bit lệch lý tưởng tới 10 mã trên llvmpipe, phần lớn do bộ vẽ này giải mã sRGB lệch (không đại diện cho GPU khác), và 6 mã trên WARP. Với `Rgba16Float` còn 3 mã trên llvmpipe (lớn nhất trong sáu cảnh), 1 mã trên WARP.
- **Cổng khoảng.** Ở cảnh (c) (bảng sát mép đích), bề rộng khoảng của mô hình trên llvmpipe từ 53 mã về đúng trần 24 ở opacity 0,75; ở opacity 1 là 28 (llvmpipe) và 29 (WARP, giả định ghi ±1 ulp lúc quyết định; 17 với trần theo số đo, 12.4), vượt trần. Năm cảnh còn lại rộng nhất 6 mã (opacity 1: 15). Đây là bề rộng khoảng kiểm cộng dồn qua mọi pass, không phải độ lệch ảnh; vì vậy cổng ở opacity 1 kiểm từng pass (12.6).

### 12.3 Giá phải trả

**Bộ nhớ** (số tính, byte target của `Backdrop` trong khung):

| Cảnh | 8 bit (B) | `Rgba16Float` (B) | Tăng |
|---|---|---|---|
| Bốn bảng 1080p, σ 24 px | 10.094.080 | 11.893.760 | 17,8 % |
| Bốn bảng 1080p, σ 4 px (`d = 1`) | 27.955.200 | 47.616.000 | 70,3 % |
| Một bảng 64 × 64 px, σ 8 px | 221.184 | 425.984 | 92,6 % |

Tỉ lệ luôn dưới 100 % vì `B̂` không đổi. Dưới cùng ngân sách, thang hạ bậc sẽ hạ sớm hơn.

**Thời gian GPU** của riêng chuỗi `Down`/`H`/`V`, bốn bảng, mỗi ô là trung vị [khoảng tin cậy 95 %]:

| Khung | σ px | Pass | 8 bit (ms) | `Rgba16Float` (ms) | Tỉ số f16 / 8 bit |
|---|---|---|---|---|---|
| 1920 × 1080 | 4 | 8 | 0,495 [0,490; 0,495] | 0,458 [0,455; 0,458] | 0,927 [0,926; 0,927] |
| 1920 × 1080 | 24 | 12 | 0,197 [0,197; 0,198] | 0,198 [0,197; 0,198] | 1,000 [0,998; 1,002] |
| 2560 × 1440 | 4 | 8 | 0,830 [0,830; 0,830] | 0,757 [0,756; 0,757] | 0,912 [0,911; 0,912] |
| 2560 × 1440 | 24 | 12 | 0,292 [0,292; 0,293] | 0,304 [0,304; 0,305] | 1,042 [1,040; 1,043] |

- Điều kiện: NVIDIA GeForce RTX 5060, Vulkan, driver 621.47, Windows, bản release, 2026-12-25; mã đo ở nhánh `measure/backdrop-half-float-time`, `66ee1f85`. Một lần chạy; mỗi hàng 48 vòng ABBA/BAAB sau 4 vòng bỏ, tức 96 mẫu mỗi định dạng. Đối chứng A/A đều bao 1.
- Tỉ số là trung vị của tỉ số từng vòng, nên có thể lệch nhẹ so với chia hai trung vị. Chưa tìm nguyên nhân f16 nhanh hơn ở σ 4.

### 12.4 Chưa chứng minh

- **Thời gian cả hiệu ứng.** Phép đo chưa gồm chép nền `B̂`, đoạn cắt pass và pass ghép. Nó không thay N-K1 (≤ 1,5 ms ở 1080p, ≤ 2,5 ms ở 1440p).
- **Card và backend khác.** Thời gian mới có một card và Vulkan; chưa có DX12, Metal, GPU tích hợp hay di động. Băng thông target mờ gấp đôi nên máy yếu băng thông có thể chậm hơn.
- **Opacity 1.** Mọi độ lệch ảnh ở 12.2 đo ở opacity 0,75. Đo thêm 2026-12-26, llvmpipe, opacity 1, `Rgba16Float`: lệch thuật toán `f64` nhiều nhất 3 mã (cảnh (e), `d = 1`), lệch lý tưởng nhiều nhất 4 mã (cảnh (c), `d > 1`; 3 mã khi `d = 1`), trong Q4. Kiểm từng pass (12.6) đã chạy trên llvmpipe với texture dựng sẵn: khoảng rộng nhất 2 mã, không pixel nào ngoài. WARP và GPU thật: chưa có số.
- **Không dư ở cảnh (c):** khoảng cộng dồn là 24 trên trần 24 ở opacity 0,75, vượt trần ở opacity 1 (12.2). Các số còn lại của gạch này và gạch WARP dưới đây tính ở opacity 0,75. Adapter vừa giải mã sRGB lệch như llvmpipe vừa ghi f16 lệch ±1 ulp hai phía sẽ ra 27, vượt trần.
- **WARP.** Mô hình của WARP giả định sai số ghi f16 ±1 ulp và cũng ra đúng 24; ±1,03 ulp đã ra 25. CI Windows ở `53c3fd77` đo được cắt về 0 (−0,997 tới −0,001 ulp), nằm trong giả định; với cắt về 0 mô hình ra 14. Đó là một bản WARP. Từ 2026-12-26 trần trong mã theo số đo (−1,02/+0,02 ulp); bản WARP ghi khác thì phép đo sai số ghi đỏ.
- **Mắt người.** Độ lệch là số đo trên adapter phần mềm; chưa có kiểm tay (MC-GLASS).

### 12.5 Phương án đã bỏ

| Phương án | Vì sao bỏ |
|---|---|
| Giữ 8 bit như nay | Cảnh (e) lệch 5 mã, cảnh (c) rộng 53 mã |
| `Rgba16Float` chỉ một hoặc hai pass | Cảnh (c) vẫn rộng 35–48 mã trên llvmpipe, 27–35 trên WARP |
| 8 bit, thêm nhiễu trước lượng tử | Cảnh (c) rộng 49 mã; mô phỏng lệch cảnh (e) tăng lên 7,7 mã |
| 8 bit, chỉ đọc nền chính xác | Cảnh (c) rộng 44 mã |
| 8 bit, shader tự giải mã và mã hoá | Khoảng chỉ rộng 7 mã nhưng ảnh vẫn lệch 4–5 mã: sửa cổng, không sửa ảnh. Là phương án dự phòng nếu 12.6 không đạt |
| Nới trần 24 hoặc Q4 | Che lỗi có thật |

Bảng đủ và cách khảo sát: `changes/ADR-BACKDROP-HALF-FLOAT.md`.

### 12.6 Điều kiện trước khi merge mã (`bk6` của WP-BACKDROP)

- **Thời điểm:** mã nối vào bộ vẽ chỉ merge sau tag Beta.
- **Độ lệch trên card thật:** đo cả hai định dạng target mờ (8 bit và `Rgba16Float`) trên RTX 5060. `Rgba16Float` phải nằm trong Q4 (3 mã khi `d = 1`, 8 mã khi `d > 1`) ở opacity 0,75 và 1.
- **Cổng khoảng, trần 24 mã:** ở opacity 1, kiểm khoảng của từng pass (`Down`, `H`, `V`, ghép) cho cả sáu cảnh, mỗi khoảng tính từ đầu vào đọc lại từ GPU. Khoảng cộng dồn cả chuỗi chỉ là cổng ở opacity 0,75. Khoảng cần cặp sai số đọc và ghi của chính card đó, nên phải đo cặp này trước.
- **Thời gian cả hiệu ứng:** đo N-K1 trên RTX 5060, gồm chép nền, đoạn cắt pass và pass ghép: ≤ 1,5 ms ở 1080p, ≤ 2,5 ms ở 1440p.
- **Không đạt một trong các điều kiện đo trên:** không merge, mở lại ADR này. Không nới trần, không nới ngân sách.

---

## Chưa kiểm

- Mọi số ms/MiB ở mục 6 và mọi `MAX_*`, `SIGMA_IDENTITY_PX`, `MAX_FRAME_PAINT_STOPS`, giá trị preset `glass`: đề xuất, chưa đo, chưa xem bằng mắt.
- Chi phí và chất lượng của nhân Gaussian rộng (σ tới 32 px) ở `d = 8` cho σ > 64 px (QĐ-8, M-24): chưa đo, chưa so golden (ĐO-SIGMA).
- `size_of::<Primitive>()` và RAM display list trước và sau khi `RectPrimitive` mang `Option<Paint>` và hai `Option<BoxShadow>`: chưa đo (ĐO-RAM).
- macon-ui ngoài `tests/engine_contract.rs:177-185` có dựa vào `RectPrimitive: Copy` hay không: chưa biên dịch thử.
- Bán kính bóng khi `spread ≠ 0` khác công thức CSS ở `r < |spread|`: chưa so với trình duyệt.
- Lớp vẽ thẳng (QĐ-3) cho ảnh bằng lớp qua target trong dung sai 8 bit: suy từ đại số blend premultiplied, chưa chạy.
- Ngữ nghĩa gốc backdrop của CSS Filter Effects 2 được mô tả theo hiểu biết của người viết, chưa đối chiếu từng chữ với đặc tả.
- Giới hạn storage buffer trong fragment trên WebGPU so với `Limits::default()` của wgpu 31: chưa kiểm (ĐO-WEBGPU, trước WP-GRAD).
- Preset `glass` trên nền sáng và tối: chưa xem bằng mắt (MC-GLASS).
- `reach(σ)` thật của cài đặt WP-BLUR (cắt nhân, hạ mẫu, lọc khi phóng lại) ở `d = 8` (QĐ-12): chưa có cài đặt; X14 (b) kiểm.
- Đường nối của trường `Δ` trên phân giác góc bo khi `bevel` lớn hơn bán kính góc (QĐ-7): chưa xem.
- Dạng dải khử răng cưa tham chiếu `M = clamp(d_px + 0,5, 0, 1)` (QĐ-3, sửa 8) có khớp golden và cảm nhận thị giác của mép hiện có (`RectPrimitive` bo góc) hay không: chưa so; WP-LAYER chốt (X21).
- Mô hình tán sắc tuyến tính `Δ_c = (1 + k_c · dispersion) · Δ₀` và `K_DISP` (QĐ-7): chưa xem bằng mắt (M-V4), chưa so với mô hình ba `ior`; vết lọc song tuyến của `N` có nằm trong `⌈Δmax × scale⌉ + reach(σ_b)` hay không: chưa có cài đặt, X17 (b) kiểm. Chi phí ba lần lấy mẫu khi `dispersion > 0`: chưa đo (mục 6).
- Hành vi thật của các đường lỗi GPU ở QĐ-9 bảng 2 (vị trí `present` so với xét lỗi, kết quả khung): đọc mã `main`, chưa chạy; phần web dựa trên ADR 0018 QĐ-9, chưa có mã.
- Quy tắc độ sâu của QĐ-3 đọc từ mã E-D1 trên `main` `4254b50` (không chạy). Việc `Layer` gia nhập `Primitive::nesting`, `limit_content` và `layer_depth` lưu trong `DisplayList` là thiết kế, chưa có mã; stack của một tầng vẽ lớp chưa đo (WP-LAYER đo lại).
- Mọi ví dụ ở mục 5 chưa biên dịch (chữ ký là đề xuất).
- Thứ tự trên làn L-DRAW theo quyết định Q1 (mục 9, sửa 8): phụ thuộc kỹ thuật kê ở đó đọc từ ADR 0015 và ADR này; phụ thuộc của MSAA/PATH với WP-RT1, và WP-RT1 thực tế xong trước hay sau MSAA/PATH, chưa kiểm (không thuộc ADR này; PM lập lịch). Lịch cụ thể và mức lùi của M-V3, M-V4 chưa có.
- Công thức ghép QĐ-3 bước 4 (sửa 6): ca số X19 (a) kiểm bằng tính tay và script `f64` lúc soạn, chưa có mã. Chưa đối chiếu từng chữ với cách CSS Filter Effects 2 ghép backdrop có `opacity` (ADR này tự định nghĩa, không dựa vào đặc tả). Ghi lại `B` qua `B̂` (đọc rồi ghi cùng định dạng sRGB 8 bit) có khớp tuyệt đối hay chỉ ≤ 1/255: chưa chạy, X19 (c) đặt dung sai 1/255. Chi phí pass chép và bộ nhớ `B̂` ở gốc `R`: số tính ở mục 6, chưa đo; ngân sách backdrop của kế hoạch chưa gồm phần này.
- Cơ chế hạ ngân sách sau OOM thật (8.2): `α = 0,75` và tác dụng của sàn `P_sạch` chưa đo; OOM thật có tạo được trên máy thử hay không (driver có thể đẩy sang RAM hệ thống) chưa kiểm (ĐO-OOM). Kết luận "không vi phạm chữ ADR 0015" là đọc văn bản QĐ-3, QĐ-4, QĐ-6, QĐ-14, QĐ-15 và ADR 0014 5.3, 9.5, chưa có mã; chủ dự án chấp nhận cơ chế 2026-12-14 (8.2), còn việc mã thật đúng như vậy thì WP-LAYER/WP-BLUR kiểm. Hệ số hạ chỉ có hiệu lực sau nghiệm thu thực tế (ĐO-OOM). Nguồn `Clock` của offscreen chưa có trong mã (WP chọn).

## Lịch sử

- 2026-12-14: Đề xuất. Soạn trên `main` `2e8abfa` sau khi ADR 0013 và ADR 0015 được chấp nhận (PR #92); ADR 0018 đọc ở `9c2e8f5`; macon-ui đọc ở `275cdd8`.
- 2026-12-14 (sửa 1): theo review độc lập (opus-review, chỉ đọc). Sửa: damage cho bản đồ dịch chuyển (QĐ-7, M-21); backdrop lồng vẫn theo quy tắc chọn đường của ADR 0015 QĐ-9 (QĐ-5, M-6); M-7 thêm ADR 0015 QĐ-4 bước 6 và tài liệu `over_budget`; thứ tự bộ lọc khi `ColorMatrix`/`Noise` không ở cuối (QĐ-6); `Backdrop`/`Refraction` bắt buộc có hình, định nghĩa lớp rỗng (QĐ-3, QĐ-9); gốc neo của nhiễu; quy tắc đếm `effects_skipped`; bất biến refraction cần `specular = 0`; quy tắc σ đồng nhất chỉ cho bước làm mờ; thứ tự di chuyển G0; độ sâu lớp/clip; điều kiện tất định của bộ đếm; `#[non_exhaustive]` trên biến thể `LayerShape`; chuẩn hoá `Paint::Solid` lúc vẽ; mở rộng danh sách chỗ dựa vào `Copy`; M-22, M-23. Bác một điểm: `resource.rs:84` đúng là dòng "Cộng dồn từ khi tạo" (review cho là `:85`).
- 2026-12-14 (sửa 2): theo review Codex r1. Điều kiện bỏ `BoxShadow` thống nhất giữa QĐ-1 và 4.2 (bóng σ = 0 có `offset`/`spread` vẫn vẽ; test X11); tầng nền và nội dung lớp giữ riêng tới pass ghép, bộ lọc nội dung chỉ áp lên nội dung (QĐ-3; test X12); σ vượt khả năng của `d ∈ {1,2,4,8}` ở scale > 1 chạy ở `d = 8` với nhân rộng, trần `MAX_BLUR_SIGMA_PX` (QĐ-1, QĐ-8, QĐ-9, M-24; test X13); ADR 0018 đã trên `main` (phần đầu, M-1, "Chưa kiểm"), sửa dòng số hiệu trong `docs/adr/README.md`.
- 2026-12-14 (sửa 3): theo nhận xét của chủ dự án (dán 2026-12-14), đã đối chiếu từng điểm với văn bản và mã. P1-1: thêm QĐ-12, biên cộng dồn tuần tự qua một hàm `effect_chain_bounds` dùng chung cho biên lớp, bóng, damage, culling, cache và vùng thu (test X14); `ColorMatrix` giữ pixel trong suốt. P1-2: bảng độ sâu chung xuyên `Layer`/`Clip`/`Segment`/`Viewport` theo PR #101, phụ thuộc #101 (X2 mở rộng); viewport đặt lại độ sâu lớp (Q24). P1-3: QĐ-9 tách từ chối của sổ (khung `Ok`) khỏi lỗi GPU sau cấp phát (bảng 2, X15, M-25); sửa K3 và các câu "khung `Ok`". P1-4: hoãn `with_displacement` (Q23); công thức `Δ` theo hình lớp, các trường hợp `Δ = 0`. P2: định nghĩa `ColorMatrix` và không gộp (X16); mục 8.1 (đo bộ nhớ khi bỏ `Copy`, giới hạn WebGPU trước WP-GRAD, σ lớn trên RTX 5060, chốt `MAX_*`, kiểm tay glass sáng/tối); `MAX_*` không freeze. Ghi nhãn các Q chủ dự án đề xuất duyệt và sửa thân ADR cho khớp (Q14 đúng một bóng mỗi loại, Q18 bỏ `LayerId`, Q10 điều kiện `Rgba16Float`, Q12 đo bộ nhớ trước khi phá). Bác một phần: "đảo thứ tự cho biên khác" sai về toán (biên cộng dồn giao hoán), X14 (c) kiểm biên bằng nhau và ảnh khác.
- 2026-12-14 (sửa 4): theo review Codex r2. X15 (c) bỏ lời hứa `Ok` sau OOM offscreen: bảng lỗi QĐ-9 (c) là nguồn duy nhất (lập kế hoạch lại, không hứa `Ok`, M-25), X15 thêm ca lỗi tiêm một lần và kéo dài. X16 thêm ca (f) (pixel premultiplied `(0,2, 0, 0, 0,5)`, `m[4] = 0,2` ⇒ `(0,3, 0, 0, 0,5)` đúng, `(0,4, 0, 0, 0,5)` nếu áp lên premultiplied) làm đột biến "áp lên premultiplied" đỏ. Bác một phần: gợi ý ma trận nhân kênh đỏ 0,5 hoặc đổi kênh không phân biệt được (ma trận tuyến tính không hằng số giao hoán với nhân alpha), nên dùng hằng số. `BackdropFilter::fallback`: alpha ép về 1 lúc dựng và lúc vẽ (QĐ-5), không dùng `InvalidEffect`; test X1, X4.
- 2026-12-14 (sửa 5): theo nhận xét P2 và chỉ đạo cuối của chủ dự án (2026-12-14), đã đối chiếu với mã `main` `4254b50`. (1) QĐ-3, QĐ-9 bảng 1, X2 và các chỗ nhắc E-D1 viết lại theo E-D1 đã merge: độ sâu lồng chung **kẹp lúc dựng** trong `DisplayList::push` (`MAX_SEGMENT_DEPTH`, segment/clip/viewport/lớp tính chung), bộ vẽ không kiểm độ sâu; viewport không đặt lại độ sâu lớp (Q24). (2) QĐ-7, QĐ-12, mục 6, X17: tán sắc theo kênh `Δ_c = s_c · Δ₀`; `Δmax` là max theo ba kênh R/G/B; vùng đọc dùng `Δmax`; trần `MAX_REFRACTION_OFFSET_DP` áp cho `Δmax` đã gồm tán sắc; X17 có ca số, mô hình lấy mẫu từng kênh và đột biến "chỉ kênh G". (3) Hạ ngân sách hiệu dụng sau OOM thật thành hạng mục bắt buộc (phạm vi và điều kiện nghiệm thu) của WP-LAYER/WP-BLUR: thêm 8.2 (bảng trạng thái, kích hoạt, hạ, sàn, phục hồi, quan hệ với QĐ-9 và ADR 0015 L2d, bộ đếm), X18, ĐO-OOM; sửa QĐ-9 bảng 2 (b)–(d), QĐ-10, 4.5, X15, mục 9, R-6, M-25. Không đề xuất sửa ADR 0015, không thêm câu hỏi; ADR 0018 không sửa (ghi chú ở M-25).
- 2026-12-14 (sửa 6): theo review Codex r3. (1) Chặn: công thức ghép cũ (`L = C' over (M × N)` rồi blend src-over lên cha) chồng nền hai lần vì `N` lấy từ chính nền `B` (ca của review: `B = N = (0, 0, 0, 0,5)`, `C' = 0`, `M = 1`, `opacity` 1 ⇒ alpha 0,75 thay vì 0,5; kiểm tay đúng). Thay bằng **công thức duy nhất** `out = (1 − o) · B + o · (C' + (1 − a_C') · (M · N + (1 − M) · B))`: tầng nền thay nền gốc theo `M`, ghi thay vào cha; pass ghép của backdrop chạy thật đọc `B` từ bản chụp `B̂` (pass chép thêm khi gốc là `R`), tắt blend trong hộp hình; không `Backdrop` thì `N := B`, `Backdrop` lùi thì `N := F`, hai trường hợp này rút về src-over thường (QĐ-3 bước 1, 4; QĐ-5; QĐ-7 ghép `N_Δ` của `Refraction`; QĐ-8 hàng `Backdrop`; 4.4; mục 6 hàng Backdrop; X12 (b); X19 mới với ca số, bất biến `N = B ⇒ out = B` cả khi `B` có alpha 0,5 và khi lồng trong target trong suốt, và đột biến "blend over lên nền"; "Chưa kiểm"). (2) X2: ca stack dựng 10.000 tầng với đúng `MAX_LAYER_DEPTH` lớp, còn lại segment; ca vượt trần lớp trả `Error::InvalidEffect` tách riêng; chuỗi `MAX_SEGMENT_DEPTH` xen kẽ giữ trong trần lớp và trần clip; câu đo stack ở QĐ-3 sửa cùng ý.
- 2026-12-14 (sửa 7): theo review Codex r4 (không chặn; ba điểm nên sửa, một điểm nhỏ), đã kiểm từng điểm với văn bản và mã. (1) QĐ-4: cache lớp **không** giữ kết quả phụ thuộc nền (`N`, `N_Δ`, `B̂`, `out`), chỉ giữ `C'`; lớp có `Backdrop` trúng cache vẫn chạy bước 1 và 4 mỗi khung. Đã cân nhắc và không chọn phương án khoá theo damage của ADR 0017 QĐ-8 (lý do ở QĐ-4). Thêm X20, M-26, ghi chú ở hàng Cache của mục 6. (2) 8.2: nhãn ngân sách `(h_k, p_k, B_k)` của mỗi khung với thế hệ hạ `h_B` riêng ngoài `g_B`; lần thử chốt bởi kết quả tới đầu tiên; OOM cũ khi có lần hạ sau lúc lập khung hoặc khung dùng ngân sách lớn hơn ngân sách hiện hành. OOM của khung dùng ngân sách thử đã được xác nhận sạch nay hạ một bậc, không bị bỏ qua. Thêm hàng huỷ lần thử, bảng T1–T9 cho mọi thứ tự tới, `P_sạch` theo thứ tự lập kế hoạch; X18 (6), (8), (9) thêm ca và đột biến. (3) QĐ-3 và X2 mô tả đúng `DisplayList::push` (`display_list.rs:602-613`): lệnh vừa thêm được giữ, lệnh ở độ sâu `MAX_SEGMENT_DEPTH + 1` bên trong nó bị bỏ; X2 dựng chuỗi có định danh, thêm đột biến. (4) QĐ-7: `Δmax = 0` khi `bevel` đã kẹp bằng 0; X17 (a) thêm ca (6) và đột biến.
- 2026-12-14: **Chấp nhận.** Chủ dự án chấp nhận Q1–Q24 theo cột khuyến nghị (gồm các câu đã đề xuất duyệt trước đó: Q1, Q2, Q6, Q10, Q12, Q14, Q15, Q18, Q21, Q22; Q1: gradient và bóng trước, phần WP-LAYER → WP-BLUR trước hay sau MSAA/PATH theo khuyến nghị cũ). Nguồn: chủ dự án trả lời trong phiên PM. M-25: ghi vào WP-LAYER/WP-BLUR theo chủ dự án. Mục 10 thêm cột "Trạng thái". Chữ ký Rust vẫn là đề xuất cho tới khi từng WP freeze; tham số số (ms, MiB, `MAX_*`, preset `glass`, `α`) vẫn là đề xuất chưa đo. `docs/adr/README.md` cập nhật trạng thái.
- 2026-12-14 (sửa 8): (A) theo review Codex r5 (không chặn; hai điểm nên sửa, một điểm nhỏ), đã kiểm từng điểm với văn bản ADR. (1) 4.4: `BackdropFilter::fallback` thành `Option<Color>` (`None` = dẫn xuất từ `tint`, `Some` = đặt riêng), thêm `effective_fallback()`; `with_tint` chỉ đổi `tint`; `with_fallback` với màu bằng màu dẫn xuất vẫn là đặt riêng; QĐ-5, QĐ-8, X1 (ca của review và đột biến), X4 sửa theo. (2) QĐ-3: định nghĩa một mặt nạ `M = clamp(d_px + 0,5, 0, 1)` (dải `[−0,5 px, +0,5 px]`, `M = 0` chỉ khi độ phủ 0); QĐ-7: lấy mẫu và khúc xạ theo `M` chứ không theo dấu `d`, `Δ₀` dùng `d⁺ = max(d, 0)` nên dải ngoài mép có độ lệch của mép, `Δmax` không đổi; thêm X21 và mục "Chưa kiểm". (3) 8.2: thế hệ device `e_D` riêng (không dùng `h_B`, vì `h_B` tăng cả khi hạ); kết quả của khung lập trên device cũ bị bỏ hoàn toàn (không cập nhật `P_sạch`, không hạ, không chốt lần thử); X18 (4), (8), (9) thêm ca, ca đối chứng cùng device và đột biến. (B) Ghi quyết định của chủ dự án 2026-12-14 (bảng): M-5 và M-7 chấp nhận (QĐ-8, QĐ-9, mục 11); M-9 chấp nhận và ghi vào ADR 0017 QĐ-8 (mục "Lớp và hiệu ứng", "Sửa đổi", "Lịch sử sửa" của 0017; QĐ-3 và mục 11 của ADR này); 8.2 chấp nhận cơ chế `B_eff` tại `FramePlan`, không đổi trần cứng `ResourceLedger`, không vi phạm pin, hệ số hạ (`α`) chỉ có hiệu lực sau nghiệm thu thực tế (ĐO-OOM); Q1: MSAA/PATH đi trước WP-LAYER/WP-BLUR, Beta không trễ vì Blur, chuỗi ưu tiên và phụ thuộc kỹ thuật (không đổi) ở mục 9, sửa dòng Q1, Q2, đoạn "Chấp nhận" của mục 10, R-7, "Chưa kiểm". Trạng thái giữ **Chấp nhận**.
- 2026-12-14 (issue #112, chỉ thêm dòng trỏ, không đổi quyết định): 8.2, đoạn "Quan hệ với ADR 0018 QĐ-9 mục 6" ghi ADR 0018 QĐ-9 mục 6 nay đã sửa chữ trỏ về 8.2. Dòng M-25 ở mục 11 giữ nguyên vì là bản tự rà soát tại thời điểm viết.
- 2026-12-18 (sửa 9): **đồng bộ chữ với API đã có** (chủ dự án duyệt chủ trương 2026-12-17: gom vào một PR tài liệu riêng, không mở rộng phạm vi; từng chỗ chờ chủ dự án xem trong PR đó). Không thêm quyết định. 4.2 theo mã đã merge: `paint`, `shadow`, `inner_shadow` nằm sau `Arc` (`changes/WP-GRAD.md` G-1, `changes/WP-SHADOW.md` S-1); `with_shadow`/`with_inner_shadow` không `const` (P-2); kẹp `offset`/`spread`/σ và hình ngoài miền số có đếm `effects_skipped` (P-9, 10.11, 10.12). QĐ-2: bóng trong cắt theo vùng trong viền thay cho "dưới viền" (P-4 (a), 10.4). Phạm vi: ghi `Primitive::Path` nằm ngoài ADR này và trỏ tới kế hoạch WP-PATH (C-P3).
- 2026-12-20 (sửa 10): ghi hai quyết định của chủ dự án (2026-12-20) cho WP-LAYER (`changes/WP-LAYER.md` Q-L1, Q-L11; PR #173). (1) Mục 6 hàng Lớp: tiêu chí bộ nhớ V1 là đỉnh Σ target sống cùng lúc theo mô hình, thay "Σ biên lớp lồng sâu nhất"; chênh 20 lần ở cảnh 20 lớp anh em (21.600.000 B so 1.080.000 B) ghi nhận; tối ưu tái sử dụng target sau V1 theo dõi ở #174. (2) Mục 6 và X5: oracle khoảng độc lập `[lo, hi]`, GPU ∈ `[lo − 1, hi + 1]`; golden (`lo = hi`) giữ ≤ 3/255; lệch so với lý tưởng `f64` chỉ là số đo (ĐO-L3), kèm ba phản ví dụ. Không đổi quyết định khác, không đổi API. Trạng thái giữ **Chấp nhận**.
- 2026-12-20 (sửa 11): ghi hai quyết định của chủ dự án (2026-12-20) cho WP-BLUR (`changes/WP-BLUR.md` Q-B15, Q-B3; PR #184). Sửa kế tiếp sau sửa 10 (PR #182, chưa merge lúc viết; nhánh này dựa trên `main` `887d975`, merge sau #182). (1) QĐ-9 bảng 1: thêm hàng màu `DropShadow` có kênh NaN hoặc `±∞` ⇒ `Error::InvalidEffect` từ `with_effects`, **không kẹp**; trước đây hàng đầu ("kẹp, không lỗi") không nêu màu. Lý do: màu không có giá trị trung tính; chặn ở cửa vào giữ `==` của lớp ổn định nên damage không tính lại mỗi khung. Màu `tint`/`fallback` của `BackdropFilter` (4.4) không đổi. (2) Mục 6 (đoạn "Blur (Q4)") và X13: Q4 là cổng của thuật toán `f64` trên CPU so lý tưởng; cổng GPU là oracle khoảng 8 bit; lệch GPU so lý tưởng chỉ đo; con số Q4 không đổi. Không đổi quyết định khác, không đổi API.
- 2026-12-22 (sửa 12): ghi bảy quyết định cho WP-BACKDROP (`changes/WP-BACKDROP.md` 8.2; PR #194, bình luận `7899091975` ngày 2026-12-21). Q-K2, Q-K3, Q-K4, Q-K5, Q-K10, Q-K15 do chủ dự án quyết; Q-K7 do PM quyết 2026-12-20, chủ dự án giữ và yêu cầu ghi ADR. (1) Q-K2: màu `tint`/RGB `fallback` không hữu hạn ⇒ `InvalidEffect`, alpha `fallback` luôn 1 (QĐ-5, QĐ-9 bảng 1, 4.4). (2) Q-K3: miền `saturation`/`brightness`, trần tạm 4 (4.1, 4.4). (3) Q-K4: biên đọc của gốc (QĐ-5, QĐ-7). (4) Q-K5: cách xếp hạng `MAX_BACKDROPS` (QĐ-5). (5) Q-K7: bỏ chép vùng thu, `B̂` cỡ hộp hình ở mọi gốc (QĐ-3, QĐ-5, X19 (c)). (6) Q-K10: tiêu chí bộ nhớ hàng Backdrop (mục 6). (7) Q-K15: hợp đồng MSAA của pass ghép (QĐ-3 bước 4). Q-K14 ghi ở ADR 0015 QĐ-4 (sửa 16). Bảng truy vết: `changes/ADR-QK-backdrop-contract.md`. Trạng thái giữ **Chấp nhận**.
- 2026-12-22 (sửa 13): ghi quyết định Q-P3 của chủ dự án (2026-12-21, PR #195 bình luận `7899091090`; `changes/WP-LAYER-POOL.md` 8.2). Mục 6 hàng Lớp: thêm tiêu chí bộ nhớ sau #174 là byte vật lý bằng mô hình cấp ô trên kế hoạch SP; trước đây chỉ có tiêu chí V1 (sửa 10), nay V1 vẫn áp cho WP-LAYER. Số vật lý là `pub(crate)`; `transient_peak_bytes` không đổi nghĩa (ADR 0015 QĐ-12, sửa 17). **Thêm so với Q-P3** (quyết định không nói tới 8.2; theo QC chéo ADR và phán quyết review độc lập 2026-12-22; duyệt theo ủy quyền của chủ dự án cho Opus, 2026-12-22): 8.2 định nghĩa `U_k` là tổng byte các ô vật lý khác nhau mà khung giữ lúc submit, thay cho "cùng nguồn với `transient_peak_bytes`"; `P_sạch` và "đã cấp cho khung này" dùng cùng thước đo; X18 ghi điều kiện của số ví dụ. Không đổi quyết định khác, không đổi API. Truy vết: `changes/ADR-QP3-physical-bytes.md`.
- 2026-12-22 (sửa 14): QĐ-9 bảng 2 (f) "Mất device", offscreen báo `Error::DeviceLost` thay `Error::Device`; theo ADR 0013 QĐ-9 (sửa 4) và ADR 0014 4.3 (PR #225). Quyết theo ủy quyền của chủ dự án cho Opus, 2026-12-22. Hàng (e) validation giữ `Error::Device`. Không đổi quyết định khác. Truy vết: `changes/ADR-DEVICE-LOST-FOLLOWUP.md`.
- 2026-12-23 (sửa 15, **chấp nhận**, chưa có mã): QĐ-9 bảng 2 hàng (f) bỏ `PlatformEvent::GpuLost`, dùng tên sự kiện chung với native (ADR 0014 9.13, ADR 0018 QĐ-9 mục 5). Không đổi quyết định nào về hiệu ứng.
- 2026-12-24 (sửa 16, chưa có mã `ColorMatrix`): ghi quyết định Q-G12 của chủ dự án (2026-12-21, bình luận trên PR #194; `changes/WP-GLASS.md` A.3.4, C.7) vào QĐ-6: hệ số hữu hạn kẹp `[−2^64, 2^64]`, phần tử trong miền giữ nguyên bit; một hàm chuẩn hoá dùng chung cho hàm dựng và `with_effects`; `then` chuẩn hoá hai đầu vào và tính trung gian bằng `f64` (theo yêu cầu kiểm của chủ dự án khi duyệt). `−0 => +0`: thêm so với Q-G12, Opus duyệt theo ủy quyền 2026-12-24, để `then` với `IDENTITY` giữ bit. Quy tắc phần tử không hữu hạn ⇒ ma trận đồng nhất không đổi. Không đổi quyết định khác, không đổi API.
- 2026-12-25 (sửa 17, **Chấp nhận 2026-12-25: chủ dự án giao Opus soát, chấp nhận**; chưa có mã nối vào bộ vẽ): QĐ-8, dòng "Định dạng trung gian (Q10)", bật `Rgba16Float` cho target `Down`, `H`, `V` của `Backdrop` (#384); thêm mục 12, gồm điều kiện trước khi merge mã (12.6; cổng khoảng kiểm từng pass ở opacity 1, cộng dồn ở opacity 0,75); mục 6 hàng Backdrop ghi số byte mới. Trần 24 mã, Q4 và API không đổi. ADR 0015 QĐ-10 sửa theo (sửa 21). Truy vết: `changes/ADR-BACKDROP-HALF-FLOAT.md`.
- 2026-12-25 (**đề nghị, chưa quyết**, không mang số sửa): thêm vào QĐ-1 câu chữ đề nghị về `m'` cho `DropShadow` có `0 < σ_px < 0,25` px và offset lẻ pixel; quyết cùng `bl6`. Không đổi quyết định nào. Truy vết: `changes/WP-BLUR.md` 11.8, C-B16.
- 2026-12-26 (chỉ cập nhật số đo, không đổi quyết định, không mang số sửa): 12.2, 12.4 thêm số đo opacity 1 và kiểm từng pass trên llvmpipe, trần ghi `Rgba16Float` của WARP theo số đo (#384).
- 2026-12-26 (sửa 18, **Chấp nhận 2026-12-26: chủ dự án giao Opus soát, chấp nhận**, PR #497; chưa có mã): **mở mờ nền cơ bản trước** (chủ dự án 2026-12-26: "đồng ý, mở mờ nền cơ bản trước"). (1) Mục 9: bản cơ bản công khai trước phần còn lại của WP-LAYER, WP-BLUR và trước WP-GLASS. (2) 4.4: `noise`, `highlight`, `glass`, `with_noise`, `with_highlight` là `pub(crate)` tới khi vẽ được; đường công khai là `DisplayList::push_backdrop(BackdropPanel)`. (3) 8.2: luật chờ thử lại sau OOM thật, dùng tạm tới khi có `B_eff`; QĐ-9 bảng 2 (b) trỏ tới luật đó. (4) QĐ-5, QĐ-8: backdrop trong viewport luôn lùi tới `bk8`. (5) QĐ-9 bảng 1: lỗi của `BackdropPanel::new`. (6) QĐ-3 bước 4: ghép dưới clip tổ tiên bo góc; ảnh gốc 4 mẫu của bản cơ bản được xem ở `bb7`. Hạn `T_SCENE` của `R`: ADR 0015 sửa 22, ADR 0017 QĐ-9.1. Truy vết: `changes/WP-BACKDROP-BASIC.md` mục 4.
