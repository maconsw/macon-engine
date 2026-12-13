# ADR 0015 — Hợp đồng tài nguyên GPU (G3) và hạ tầng đích vẽ dùng chung

- **Trạng thái:** Đề xuất (2026-12-13), chờ chủ dự án duyệt.
- **Ngày:** 2026-12-13
- **Phạm vi:**
  - **G3 — Resource Registry Contract** mà ADR 0014 mục 5 mới duyệt nguyên tắc ("chưa freeze"): sở hữu, handle có thế hệ, phân loại tài nguyên, **một** sổ ngân sách, vòng đời và giải phóng chờ, lỗi. ADR này đề nghị **freeze** phần nguyên tắc đó.
  - **Một hạ tầng render-to-texture dùng chung** cho mọi thứ cần vẽ vào texture rồi đọc lại trên GPU: viewport (đã có), render target bền vững `R` (ADR 0017 QĐ-9, E-D3), cache lớp của bộ ghép lớp (ADR 0017 E-C1..E-C6), FX1 Render to Texture, FX2 Layer Compositing, FX3 Group Opacity và các pass hiệu ứng (shadow, blur, backdrop, glass, refraction) của MASTER_PLAN Phase 2. **Không** có hệ thứ hai.
  - Hợp đồng màu và alpha bên trong engine (premultiplied tuyến tính).
  - Chữ ký trong ADR này phần lớn là **nội bộ** (`pub(crate)`). Phần công khai chỉ gồm trường mới của `ResourceStats`/`Diagnostics` và một biến thể `CacheKind` đề nghị thêm vào ADR 0017. API hiệu ứng công khai là ADR sau (kế hoạch PM gọi là ADR 0018).
  - **Không** có chữ ký nào được freeze.
- **Hấp thụ:** bản nháp G6a ngoài repo của PM (`ADR-G6a-render-target-pass-DRAFT.md`, 2026-12-12, chưa có số, chưa duyệt): TargetDesc, kế hoạch pass có phụ thuộc, pool texture, hợp đồng alpha, luồng backdrop. Bản nháp đó không vào repo; nội dung được đối chiếu lại với mã ở `5aa0779` và đưa vào QĐ-7..QĐ-10.
- **Liên quan:** ADR 0013 (Texture API công khai, cùng gói duyệt), ADR 0014 (mục 4.4 định danh, 4.6 ngân sách, 5 G3, 9.4 giải phóng, 9.5 sổ device, 9.7 capabilities), ADR 0017 (đề xuất ở PR nháp #90; QĐ-8 damage, QĐ-9 `R`, QĐ-12 `MemoryLedger`, mục 7.6 E-C*).
- **Mốc mã đã đọc:** `main` tại `5aa0779`. ADR 0017 đọc ở `origin/docs/adr-0017-retained-rendering` (`26cac15`). Đường dẫn không ghi gốc nằm trong `crates/macon-engine/src/`. Hành vi wgpu đọc từ `wgpu-types-31.0.1` trong registry cục bộ, chưa chạy.
- Người viết không chạy cargo, GPU hay test nào để soạn ADR. Mọi khẳng định hành vi là đọc mã. Điều chưa kiểm chứng ghi ở mục "Chưa kiểm chứng".

---

## 1. Bối cảnh — hiện trạng (đã đọc mã)

### 1.1 Lịch pass

- Mỗi lớp: một encoder, **một** render pass, **một** submit (`gpu/draw.rs:99-158`). Pass luôn `LoadOp::Clear` (`gpu/draw.rs:111`), không có `resolve_target` (`:108`).
- Lượt vẽ: lệnh liên tiếp cùng loại và cùng scissor gộp thành một lượt (`gpu/batch.rs:54-66`). Đổi clip chặt lượt. Clip chỉ là scissor chữ nhật (`gpu/draw.rs:121-122`, `gpu/clip.rs:34-45`).
- Viewport được vẽ **đệ quy trong lúc dựng** lớp cha, vào texture riêng, và **submit trước** lớp cha (`gpu/draw.rs:58-60`, `:240-253`). Đúng cho viewport độc lập. **Sai** cho mọi hiệu ứng cần nội dung đã vẽ phía sau (backdrop): lúc vẽ viewport, nền của lớp cha chưa có.
- Viewport lồng bị bỏ: lớp con dựng với `allow_viewports = false` và nhánh chỉ `continue` (`gpu/draw.rs:209-211`, `:252`), **không** tăng `viewports_skipped`.
- MSAA: không có. Mọi texture `sample_count: 1` (`gpu/viewport.rs:67`, `offscreen.rs:299`), mọi pipeline `MultisampleState::default()` (`gpu/pipeline.rs:48`, `:127`).
- Đo GPU: một query set 2 timestamp; mỗi lớp ghi đầu/cuối pass rồi chờ GPU đồng bộ (`gpu/timer.rs:51-57`, `:68-94`, dòng `:78`). Chỉ offscreen có timer (ADR 0017 1.3).

### 1.2 Ba cơ chế đích/tài nguyên đang có hoặc đang được đề xuất riêng rẽ

| Cơ chế | Trạng thái | Khoá/định danh | Kế toán | Nguồn |
|---|---|---|---|---|
| `ViewportPool` | Có | Theo **kích thước** (`gpu/viewport.rs:49-57`), không theo danh tính | 4 B/px cố định (`:119-125`); kiểm trước khi tạo (`gpu/draw.rs:220-239`); thả cuối khung (`:154-161`) và khi thiếu chỗ (`:145-151`) | mã |
| `ImageTable<T>` | Có, `dead_code` | Generational `(context, index, generation)` | `max_bytes` riêng, bộ đếm thứ hai (`graphics/image.rs:346-389`) | mã |
| Render target `R` | Đề xuất | Một texture cỡ cửa sổ | Cộng vào `gpu_bytes_held` | ADR 0017 QĐ-9 |
| Pool lớp gắn danh tính, cây lớp | Đề xuất, sau Beta | Theo danh tính lớp | `MemoryLedger` loại `GpuLayer` | ADR 0017 7.6 E-C1..E-C6 |
| `MemoryLedger` | Đề xuất | Đăng ký theo tên cache | Hạn mức mềm theo profile | ADR 0017 QĐ-12 |
| `DeviceLedger::try_reserve` | Đề xuất, chờ M-4 | Theo `RendererId` | Trần device, chỗ tạm RAII | ADR 0014 9.5 |
| `TargetDesc`, `FramePlan`, pool theo mô tả | Bản nháp PM (G6a) | `(DeviceId, size, format, samples, usages)` | Tổng vật lý đang giữ | ngoài repo |

Nếu mỗi dòng được cài riêng, engine sẽ có ít nhất ba pool texture (viewport, lớp, hiệu ứng), hai bảng handle và bốn bộ đếm byte có thể đếm trùng hoặc bỏ sót. ADR này hợp nhất chúng.

### 1.3 Màu và alpha

- CPU đổi sRGB → tuyến tính (`gpu/instance.rs:8-20`); giá trị xoá giữ RGB không nhân alpha (`gpu/instance.rs:64-71`).
- Shader hình và chữ trả alpha thẳng (`gpu/rect.wgsl:55`, `gpu/text.wgsl:39`); glyph màu bỏ nhân rồi trả alpha thẳng (`gpu/text_color.wgsl:1`, `:38-48`). Mọi pipeline dùng `ALPHA_BLENDING` (`gpu/pipeline.rs:42`, `:121`).
- `ALPHA_BLENDING`: RGB = `Cs·As + Cd·(1−As)`, A = `As + Ad·(1−As)`. `PREMULTIPLIED_ALPHA_BLENDING`: cả hai `Cs + Cd·(1−As)` ([wgpu-types 31.0.1] `src/render.rs:195-208`).
- Blit viewport trả `textureSample(..) * tint` (`gpu/blit.wgsl:37-38`) qua `ALPHA_BLENDING`. Texture viewport nền trong suốt chứa `(C·a, a)` sau khi vẽ một hình alpha `a`; blit cho đóng góp `C·a·a`. **Nhân alpha hai lần** với nội dung bán trong suốt trên nền viewport trong suốt. Suy từ mã, chưa có test pixel.
- Đầu ra offscreen công khai hứa "8 bit sRGB, alpha thẳng" (`offscreen.rs:98`).
- Gradient tham chiếu CPU và golden CPU dùng Linear RGB premultiplied (`graphics/gradient.rs:3-6`, `graphics/golden_cpu.rs:12-15`).

### 1.4 Ngân sách

- `Accounting` một bộ vẽ: `budget`, `reserved_gpu/cpu` (đích offscreen), `pending_instance`, `surface_bytes`, `diagnostics` (`resource.rs:199-212`). `headroom`, `viewport_fits`, `gpu_over_budget` là phép tính thuần (`resource.rs:218-256`).
- `gpu_bytes_held` = atlas + atlas màu + viewport + ước tính surface (`gpu/context.rs:57-64`).
- `ResourceStats` và `Diagnostics` đã `#[non_exhaustive]` (`resource.rs:96`, `:126`).

### 1.5 Định dạng được bảo đảm

- `Rgba8UnormSrgb`: attachment, lấy mẫu, chép, MSAA 4x + resolve; **không** storage ([wgpu-types 31.0.1] `src/texture/format.rs:930-941`, `:989`).
- `Rgba16Float`: như trên **và** storage ([wgpu-types 31.0.1] `src/texture/format.rs:1004`).
- `Limits::default()`: cạnh texture 8192, 16 texture lấy mẫu mỗi stage, 32 byte attachment mỗi mẫu ([wgpu-types 31.0.1] `src/limits.rs:456`, `:464`, `:486`). Engine tạo device với giới hạn mặc định (ADR 0013 1.1).

---

## 2. Nguyên tắc

1. **Một kho** tài nguyên GPU mỗi bộ vẽ, **một sổ** byte, **một bộ lập kế hoạch pass**, **một hợp đồng alpha**.
2. Mọi thứ vẽ vào texture (viewport, `R`, lớp cache, hiệu ứng, render texture của ứng dụng) là **target** của cùng pool, khác nhau ở **vòng đời** và **chủ sở hữu**, không khác ở đường vẽ.
3. Tài nguyên **bắt buộc** (texture ứng dụng, target của khung đang vẽ) chịu trần cứng `ResourceBudget`. Tài nguyên **tuỳ chọn** (cache lớp, cache hiệu ứng, mục rảnh của pool) chịu thêm hạn mức mềm của `MemoryLedger` và bị thu hồi trước.
4. Không có hiệu ứng nào làm khung lỗi. Thiếu tài nguyên thì hạ chất lượng, rồi bỏ hiệu ứng có phương án lùi, và đếm.
5. Thứ có thể kiểm bằng CPU (kế hoạch pass, khoảng sống, sổ, bảng handle) phải test được không cần GPU.

---

## 3. Quyết định

### QĐ-1 — Sở hữu

- Mọi tài nguyên GPU thuộc **một bộ vẽ** (G3-1). Thả bộ vẽ = huỷ mọi tài nguyên của nó (G3-2).
- Kho nội bộ `GpuResources` nằm trong `Gpu` (`gpu/context.rs:20-27`), cạnh `TextRenderer`, và **thay** `ViewportPool`:
  - `textures: ResourceTable<AppTexture>` — tài nguyên có handle công khai (ADR 0013);
  - `targets: TargetPool` — mọi target nội bộ (QĐ-7);
  - `ledger: ResourceLedger` — sổ duy nhất (QĐ-4).
- Khi G2 tách `SharedGpu` (ADR 0014 4.1), `GpuResources` là phần **riêng của bộ vẽ**; mục lưu `DeviceId` (ADR 0014 4.4) để không cản chia sẻ cấp device về sau. Chia sẻ đó vẫn có thể phá API (ADR 0014 5.2) và cần ADR riêng.
- Không `Drop` tự huỷ trên handle công khai. Target nội bộ do engine tự quản.

### QĐ-2 — Handle có thế hệ: `ResourceTable<T>`

- Tổng quát hoá `ImageTable<T>` (`graphics/image.rs:346-461`) thành `ResourceTable<T>` trong module dữ liệu thuần (đề xuất `resource/table.rs` hoặc giữ trong `resource.rs`; `runtime` và `gpu` cùng import được).
- Giữ nguyên các quy tắc đã có test: handle `(context, index, generation)`; `context` = `RendererId` (G3-1); ô có generation chạm `u32::MAX` bị loại, không quay vòng (`:453-456`); index giả, handle bộ vẽ khác, handle đã huỷ ⇒ `InvalidHandle`, không panic.
- **Bỏ** `max_bytes` khỏi bảng. Bảng chỉ cấp/tra/thu hồi ô; byte đi qua sổ (QĐ-4). Hết bộ đếm thứ hai (ADR 0014 4.6).
- Mục lưu thêm `DeviceId` và **trạng thái vòng đời** (QĐ-5).
- Handle công khai chỉ cho tài nguyên của ứng dụng: `TextureHandle` (ADR 0013), về sau `BufferHandle` (G5). Câu "`TextureHandle`, `ImageHandle` dùng chung bảng" của ADR 0014 5.2 sửa thành: `ImageHandle` giữ chữ ký, không được API mới dùng (ADR 0013 QĐ-1).
- Target nội bộ **không** có handle công khai: target tạm định danh bằng `TargetId` (chỉ số trong khung), target bền bằng `TargetOwner` (QĐ-7).

### QĐ-3 — Phân loại tài nguyên

| Loại | Ví dụ | Vòng đời | Lớp ngân sách | Thiếu chỗ thì |
|---|---|---|---|---|
| `AppTexture` | Ảnh ứng dụng tải lên; về sau render texture | Tường minh (`destroy_*`) | Bắt buộc | `Error::Budget` lúc tạo |
| `SceneTarget` | `R` (ADR 0017 QĐ-9); texture cảnh cho backdrop (QĐ-9) | Bền, một mỗi bộ vẽ cửa sổ | Bắt buộc khi đang dùng; thả được khi áp lực | Không tạo được: vẽ thẳng lên surface, tắt backdrop (phương án lùi), đếm |
| `LayerCache` | Lớp giữ lại của E-C1; kết quả hiệu ứng cache (FX15) | Bền, theo `LayerKey`, LRU | Tuỳ chọn | Không cache: vẽ lại mỗi khung |
| `ViewportTarget` | Nội dung viewport | Tạm trong khung (như nay); bền theo danh tính ở E-C2 | Bắt buộc trong khung | Bỏ viewport, đếm `viewports_skipped` (như nay) |
| `EffectTransient` | Ping-pong blur, bản chép backdrop, lớp nhóm opacity | Tạm trong khung | Bắt buộc trong khung, **hạ được** | Hạ độ phân giải, rồi bỏ hiệu ứng có phương án lùi, đếm |
| `MsaaAttachment` | Attachment nhiều mẫu khi bật MSAA | Tạm trong khung, mỗi target vẽ hình | Bắt buộc khi MSAA bật | Khung đó vẽ 1 mẫu (không khử răng cưa bằng MSAA) và đếm `effects_degraded`; khung không bị bỏ |
| `Readback` | Buffer đọc về offscreen | Tạm trong `render` | Bắt buộc | `Error::Budget` (như nay, `offscreen.rs:272-285`) |
| `Atlas` | Atlas glyph R8, atlas màu | Cố định | Bắt buộc | Như nay |

- Lớp "Bắt buộc" và "Tuỳ chọn" là thuộc tính của loại, cố định trong mã, không do người gọi chọn.

### QĐ-4 — Một sổ: `ResourceLedger`

**Vấn đề:** ba ý tưởng ngân sách đang sống song song: trần cứng mỗi bộ vẽ (`ResourceBudget`, có trong mã), trần device (ADR 0014 9.5, chờ M-4), hạn mức mềm theo loại cache (ADR 0017 QĐ-12).

| | **(A) Một sổ, ba tầng kiểm, một đường cấp** | (B) Ba sổ độc lập, mỗi chủ tự kiểm | (C) Chỉ `ResourceBudget`, bỏ hạn mức mềm |
|---|---|---|---|
| Đếm trùng/sót | Không: mỗi byte vào sổ đúng một lần | Có nguy cơ (texture `R` vừa ở `gpu_bytes_held` vừa ở `MemoryLedger`) | Không |
| Giảm khi ẩn cửa sổ | Có | Có | Không |
| Thứ tự lỗi rõ | Có | Không | Có |

**Khuyến nghị (A).**
- `ResourceLedger` (dữ liệu thuần, test được không cần GPU) giữ byte theo **loại** (QĐ-3) và theo **trạng thái** (`held`, `pending_release`).
- Một đường cấp duy nhất:
  ```
  try_reserve(kind, bytes) -> Result<Reservation, Refusal>
  ```
  thứ tự kiểm:
  1. **Trần cứng bộ vẽ:** `held + pending_release + bytes ≤ ResourceBudget.max_gpu_bytes` (đã gồm atlas, ước tính surface, phần giữ ngoài như hiện nay). Bộ đệm CPU tạm (vd. nhân alpha của ADR 0013 QĐ-3) kiểm `max_cpu_bytes` cùng chỗ.
  2. **Trần device** (chỉ khi M-4 được duyệt): `DeviceLedger::try_reserve` của ADR 0014 9.5. Bác M-4 thì bỏ tầng này.
  3. **Hạn mức mềm** (chỉ loại Tuỳ chọn): byte loại `LayerCache` ≤ hạn mức `GpuLayer` hiện hành của `MemoryLedger` (ADR 0017 QĐ-12). Vượt ⇒ thu hồi LRU **cùng loại** trước, rồi mới từ chối.
- `Reservation` là RAII: `commit()` sau khi tạo tài nguyên thành công (error scope sạch) chuyển byte sang `held`; bị thả mà chưa `commit` thì tự hoàn trả (mẫu ADR 0014 9.5 "xác nhận hoặc hoàn trả").
- **Thang từ chối** khi tầng 1 hoặc 2 thiếu chỗ (mỗi bước rồi thử lại một lần):
  1. thả mục rảnh của pool (như `release_idle` hiện nay, `gpu/viewport.rs:145-151`);
  2. thu hồi `LayerCache` theo LRU;
  3. chạy một lần bảo trì giải phóng chờ (QĐ-5);
  4. với `EffectTransient`/`MsaaAttachment`: hạ chất lượng (QĐ-10);
  5. từ chối: loại Bắt buộc của khung ⇒ bỏ phần đó, đếm `Diagnostics` (cửa sổ) hoặc `Error::Budget` (offscreen, như nay); `AppTexture` ⇒ `Error::Budget`.
- **Byte** của một target = `w × h × bytes_per_pixel × sample_count`. Target MSAA và target resolve tính riêng. Kế toán dùng **tổng vật lý đang giữ** (mục rảnh trong pool, mục khác khoá không dùng chéo được, mục chờ trả đều tính), không dùng đỉnh lý thuyết (bản nháp G6a 3.3).
- **Quan hệ với `MemoryLedger` (ADR 0017):** engine **tự báo** byte của các loại nó sở hữu vào `MemoryLedger`, không bắt chủ cache tự báo: `SceneTarget` + `LayerCache` + `ViewportTarget` + `EffectTransient` ⇒ `CacheKind::GpuLayer`; atlas ⇒ `CacheKind::Atlas`; `AppTexture` ⇒ loại mới `CacheKind::AppTexture`, **chỉ báo, không hạn mức** (đề nghị sửa ADR 0017 mục 4, xem mục 9). Hạn mức mềm chỉ áp lên `LayerCache`; các loại kia báo để `MemoryStats` đúng.
- `ResourceBudget` vẫn là **trần cứng** (ADR 0017 QĐ-12 giữ nguyên). Sổ này là cách cài trần đó cho mọi loại, thay cho các phép cộng rời trong `gpu_bytes_held` (`gpu/context.rs:57-64`). `Accounting::headroom`/`viewport_fits` (`resource.rs:218-250`) chuyển thành phép kiểm trên sổ, cùng công thức.

### QĐ-5 — Vòng đời và giải phóng chờ

Trạng thái của một mục:

```
Live ──destroy / thả target / thu hồi──▶ Invalidated ──(ngay)──▶ PendingRelease ──GPU xong + engine thả mọi tham chiếu──▶ Released
  └──────────────────── mất device ─────────────────────────────▶ Dead (xoá sổ ở lần bảo trì kế tiếp)
```

- **H1–H5 của ADR 0014 9.4 áp nguyên.** Lookup chết ngay; công việc đã encode/submit tiếp tục; bộ nhớ trả theo vòng đời riêng; vẽ handle chết ⇒ bỏ + đếm; không gọi `Texture::destroy()` khi còn encoder chưa submit.
- **`PendingRelease` tính vào trần cứng** tới khi trả. Đây là thay đổi hành vi đã nêu ở ADR 0014 6.3 (ii): ngay cả pool viewport hiện nay (thả ngay cuối khung, `gpu/viewport.rs:154-161`) sẽ giữ byte lâu hơn.
- **Đánh dấu hoàn tất:** mỗi submit mang một chỉ số tăng dần. Mục chuyển sang `PendingRelease` ghi chỉ số submit cuối có thể tham chiếu nó. Cửa sổ: `Queue::on_submitted_work_done` ghi atomic "đã xong tới k"; offscreen: lần chờ cuối `render` (ADR 0014 9.5).
- **Bảo trì:** theo ADR 0014 9.5 (a)–(e) nếu M-3 và M-9 được duyệt (hạn bảo trì tự hẹn lại khi cửa sổ đứng yên, không sinh khung). **Nếu chủ dự án bác M-3:** phương án lùi là trả byte ngay khi thả đối tượng wgpu (như nay), ghi rõ trong tài liệu `ResourceBudget` là **không có cận** về thời điểm VRAM thật được trả (ADR 0014 9.4 cuối).
- **Chính sách mục rảnh của pool:** giữ mục rảnh tối đa `N_IDLE = 2` khung (đề xuất, chưa đo) rồi thả; thả ngay khi thang từ chối cần. Mã hiện nay thả mọi mục không dùng ở cuối **mỗi** khung (`gpu/viewport.rs:154-161`), nên viewport đổi cỡ liên tục tạo texture mỗi khung; `N_IDLE` giảm việc đó. Con số chốt bằng bộ đếm `targets_created` trong WP.
- **Mất device:** mọi handle và target của device đó chết. Thao tác ⇒ `Error::Device`, `destroy_*` ⇒ `Ok` (K7 của ADR 0013). Mục chờ trả bị xoá sổ ở lần bảo trì kế tiếp, không chờ callback (ADR 0014 9.5 (e)). Cache lớp mất toàn bộ; khung sau vẽ toàn khung (ADR 0017 QĐ-8 "phục hồi device").

### QĐ-6 — Lỗi và chẩn đoán

| Tình huống | Đường cửa sổ | Đường headless/offscreen |
|---|---|---|
| Tạo `AppTexture` vượt trần | `Error::Budget` từ lời gọi | như cửa sổ |
| Handle chết/giả/khác bộ vẽ trong thao tác | `Error::InvalidHandle` | như cửa sổ |
| Vẽ primitive tham chiếu handle chết | Bỏ, `Diagnostics::images_skipped` | như cửa sổ, khung `Ok` (ADR 0014 H4) |
| `EffectTransient` bị hạ chất lượng | `Diagnostics::effects_degraded` | như cửa sổ |
| Hiệu ứng bị bỏ (dùng phương án lùi) | `Diagnostics::effects_skipped` | như cửa sổ, khung `Ok` |
| `LayerCache` bị từ chối hoặc thu hồi | Không lỗi; `MemoryStats` đếm thu hồi (ADR 0017) | như cửa sổ |
| Kế hoạch pass sai (lỗi cài đặt: đọc trước khi ghi, đọc-ghi cùng target) | `debug_assert`; bản phát hành bỏ nhóm, `effects_skipped`; **không panic** | như cửa sổ |
| OOM thật bắt qua error scope | `FrameOutcome::ResourceExhausted` (như nay) | `Error::Budget` (như nay) |
| Mất device | Như nay (`runtime/frame.rs`) | `Error::Device` |

- Phương án lùi bắt buộc cho mỗi hiệu ứng (định nghĩa ở ADR hiệu ứng công khai): shadow ⇒ không bóng; blur lớp ⇒ nội dung không mờ; backdrop/glass ⇒ nền tint đặc cùng hình; refraction ⇒ glass không khúc xạ.
- `Diagnostics` thêm `effects_degraded`, `effects_skipped` (cộng thêm; struct `#[non_exhaustive]`).

### QĐ-7 — Hạ tầng đích vẽ dùng chung

**Mô tả target** (nội bộ):

```rust
pub(crate) struct TargetDesc {
    pub size: (u32, u32),          // pixel vật lý
    pub format: TargetFormat,      // định dạng đích của bộ vẽ (Beta), Rgba16Float (tuỳ chọn, QĐ-10)
    pub samples: u32,              // 1 hoặc 4; > 1 chỉ là attachment, luôn có resolve
    pub usage: TargetUsage,        // Attachment | Sampled | CopySrc | CopyDst (bitset)
}
pub(crate) enum TargetLifetime { Transient, Persistent(TargetOwner) }
pub(crate) enum TargetOwner {
    Scene,                         // R / texture cảnh (QĐ-9)
    Layer(LayerKey),               // cache lớp E-C1, cache hiệu ứng FX15
    Viewport(ViewportKey),         // E-C2: viewport gắn danh tính
    App(TextureHandle),            // render texture của ứng dụng (ADR 0013 4.3)
}
```

**Pool** (`TargetPool`, thay `ViewportPool`):
- Khoá tái dùng: `(size, format, samples, usage)`. Không chỉ kích thước như `gpu/viewport.rs:49-57`. Mục tạm cùng khoá được tái dùng trong khung và giữa các khung (`N_IDLE`); mục bền không bao giờ được lấy làm mục tạm.
- Mỗi mục giữ texture, view và bind group "lấy mẫu" dựng sẵn (như `Entry` của `gpu/viewport.rs:5-12`).
- Byte theo định dạng và số mẫu (QĐ-4), không 4 B/px cố định.

**Kế hoạch pass** (`FramePlan`, nội bộ, dựng trên CPU rồi mới encode):

```rust
pub(crate) struct PassDesc {
    pub target: TargetRef,              // Surface | Transient(TargetId) | Persistent(TargetOwner)
    pub load: Load,                     // Clear(Color premultiplied) | Load
    pub store: Store,                   // Store | Discard
    pub resolve_to: Option<TargetRef>,  // chỉ khi target nhiều mẫu
    pub region: PixelRect,              // viewport + scissor của pass
    pub reads: SmallVec<[TargetRef; 2]>,
    pub work: PassWork,
}
pub(crate) enum PassWork {
    Draw(DrawRange),                    // một đoạn instance/batch đã dựng như hôm nay
    Copy { src: TargetRef, rect: PixelRect },
    Downsample { src: TargetRef },      // giảm một nửa, lọc 4 mẫu song tuyến
    Blur { src: TargetRef, axis: Axis, sigma_px: f32 },
    Composite(CompositeDesc),           // src, mặt nạ SDF hình, tint, opacity, ma trận màu, nhiễu, khúc xạ
}
```

- **Kiểm trước khi encode** (thuần CPU, test được): mọi target được đọc đã được ghi bởi pass trước trong cùng khung (hoặc là target bền có nội dung hợp lệ); không pass nào vừa đọc vừa ghi cùng target; `Load` chỉ sau `Store`; resolve khớp định dạng, kích thước, số mẫu; pipeline khớp attachment (định dạng, số mẫu); khoảng sống `[dùng đầu, dùng cuối]` của mỗi target tạm (dùng = đọc, ghi, resolve) để tái dùng và tính đỉnh.
- **Encode:** một encoder cho cả kế hoạch, **một submit** theo thứ tự kế hoạch. Thay "submit viewport trước lớp cha". Timestamp ghi theo nhóm pass (ADR 0017 QĐ-15 mở rộng cho `1 + M` pass).
- **Viewport** trở thành trường hợp riêng: `Draw` vào target `ViewportTarget` rồi `Composite` vào lớp cha. Viewport lồng: giữ hành vi bỏ qua; ADR 0017 QĐ-10 đề xuất đếm vào `viewports_skipped` (đổi hành vi nhỏ, theo ADR 0017).
- **Khung không có hiệu ứng, không bật damage rendering:** kế hoạch có đúng một pass `Draw` lên `Surface`, tương đương mã hôm nay. Không tạo texture cảnh (QĐ-9).
- **Lớp** (nội bộ, nguồn của FX2/FX3 và E-C1):
  ```rust
  pub(crate) struct LayerDesc {
      pub bounds: PixelRect,     // sau transform, trong đích, đã mở rộng theo hiệu ứng
      pub clip: ClipShape,
      pub opacity: f32,
      pub effects: SmallVec<[Effect; 2]>, // Blur, DropShadow, Backdrop, ColorMatrix, Refraction…
      pub cache: Option<LayerKey>,        // có ⇒ thử dùng LayerCache
  }
  ```
  Bộ dựng kế hoạch biến mỗi lớp thành chuỗi pass: vẽ nội dung vào target tạm (hoặc lấy từ cache), áp hiệu ứng, `Composite` vào cha với opacity **một lần** sau khi ghép xong nhóm.
- **Ràng buộc với các WP:** cache lớp của ADR 0017 (E-C1..E-C6), `R` (E-D3), FX1, FX2, FX3 và mọi pass hiệu ứng **phải** dùng `TargetPool` + `FramePlan`. WP nào cần đường vẽ riêng phải quay lại ADR này trước khi mở PR.

**Phương án loại:**
- *Giữ mô hình đệ quy, thêm hiệu ứng từng cái:* backdrop không làm đúng được (1.1); trái nguyên tắc "hệ pass dùng chung" của MASTER_PLAN Phase 2.
- *Render graph công khai:* freeze API quá sớm; chưa có nhu cầu 3D hay custom effect thật. Cần ADR riêng về sau.

### QĐ-8 — Hợp đồng màu và alpha: premultiplied tuyến tính bên trong

- **Bên trong engine:** mọi texture trung gian, mọi đầu ra shader, mọi blend state đều **màu tuyến tính, alpha premultiplied**, blend `PREMULTIPLIED_ALPHA_BLENDING`. Mã hoá sRGB do phần cứng làm khi ghi định dạng `*Srgb` (áp lên RGB đã nhân).
  - Hình: `vec4(color.rgb · a, a)` với `a = color.a · coverage`.
  - Glyph mặt nạ: `vec4(C · cov · opacity, cov · opacity)`.
  - Glyph màu: atlas premultiplied **trong sRGB mã hoá**: bỏ nhân (`rgb / a`) → giải mã sRGB → nhân alpha tuyến tính (sửa so với gợi ý cũ "bỏ bước bỏ nhân", bản nháp G6a 3.4).
  - Giá trị xoá: RGB nhân alpha.
  - Blit/composite: lấy mẫu texture premultiplied, nhân **cả RGBA** với opacity, blend premultiplied. Hết nhân hai lần (1.3).
  - Ảnh ứng dụng: lưu premultiplied (ADR 0013 QĐ-3).
- **Tại biên:**
  - Offscreen/headless: `Image` công khai giữ hứa alpha thẳng (`offscreen.rs:98`). Đọc về rồi đổi trên CPU: giải mã sRGB → chia alpha → mã hoá sRGB; `α = 0` ⇒ RGB = 0. Không đổi API.
  - Surface: theo alpha mode đã chọn (`gpu/surface.rs:73-77`). `Opaque`: alpha bỏ. `PreMultiplied`: đúng sẵn. `PostMultiplied`: cần pass đổi trước present. `Auto`/`Inherit`: ghi rõ hành vi chọn. Chưa kiểm trên nền tảng nào.
- **Thứ tự:** T-α (mục 7) chứng minh lỗi `a²` bằng pixel **trước**; WP-ALPHA áp hợp đồng **trước** mọi shader mới (gradient, shadow, ảnh) để chúng chỉ viết một lần.
- **Golden:** với nền đục, `Cs·a + Cd(1−a)` của hai cách là một phép tính nên golden hiện có phải giữ nguyên trong dung sai 3/255 (`docs/research/offscreen-golden.md`). Golden viewport bán trong suốt **đổi có chủ đích**. Mọi golden đổi phải xem lại từng ảnh và ghi lý do.

### QĐ-9 — Texture cảnh `S` chính là `R` của ADR 0017

- Backdrop (FX8) cần đọc "mọi thứ đã vẽ phía sau" trên GPU. Surface chỉ `RENDER_ATTACHMENT` (`gpu/surface.rs:67`) nên không đọc được. Cần một texture cảnh cỡ cửa sổ, `Attachment | Sampled | CopySrc`.
- ADR 0017 QĐ-9 đã đề xuất đúng texture đó (`R`, cùng định dạng surface, chép đủ khung sang swapchain mỗi present) cho damage rendering.
- **Quyết định: một target `SceneTarget` duy nhất** phục vụ cả hai. Quy tắc tồn tại:
  ```
  R tồn tại  ⇔  damage_rendering bật  ∨  khung này (hoặc một trong K_SCENE khung gần nhất) có pass đọc cảnh
  ```
  với `K_SCENE = 60` khung (đề xuất, chưa đo) để không tạo/thả `R` liên tục khi một bảng kính hiện/ẩn.
- Khung có `R`: vẽ lên `R` (`Clear` hoặc vẽ một phần theo ADR 0017), backdrop đọc `R`, cuối khung chép `R` sang swapchain (chép nếu capabilities có `COPY_DST` và cùng định dạng, ngược lại blit; ADR 0017 QĐ-9).
- **Damage và backdrop:** một vùng hỏng `D` cắt vùng thu (capture region, bounds mở rộng theo bán kính blur) của một phần tử backdrop ⇒ cả bounds của phần tử đó vào damage. Lặp tới điểm bất động, tối đa số phần tử backdrop của khung; vượt ⇒ vẽ toàn khung. Bổ sung vào bảng "vẽ toàn khung khi" của ADR 0017 QĐ-8.
- Byte `R`: 1920×1080 → 7,91 MiB; 2560×1440 → 14,06 MiB; 3840×2160 → 31,64 MiB (số tính, định dạng 4 B/px). Loại `SceneTarget`, báo `GpuLayer`.
- Áp lực (cửa sổ ẩn, ADR 0017 Q8): `R` thả được; khung sau vẽ toàn bộ, backdrop dùng lại khi `R` tạo lại.

### QĐ-10 — Định dạng trung gian và hạ chất lượng

- **Beta:** mọi target trung gian dùng **định dạng đích của bộ vẽ** (sRGB 8 bit; cửa sổ có thể là `Bgra8UnormSrgb`). Pipeline đã được tạo theo định dạng đích (`gpu/context.rs:30-50`), nên không nhân đôi pipeline.
- **`Rgba16Float`** chỉ cho chuỗi blur/backdrop, **chỉ khi** golden hoặc người xem thấy dải màu ở 8 bit (Q4). Khi đó pipeline blur/composite có thêm biến thể theo định dạng. Byte gấp đôi.
- **Không dùng compute shader** cho hiệu ứng ở giai đoạn này: định dạng sRGB 8 bit không có storage (1.5), và đường fragment chạy được trên mọi backend mà engine nhắm.
- **Bậc hạ chất lượng** cho `EffectTransient` (thang từ chối bước 4): độ phân giải xử lý blur `1 → 1/2 → 1/4 → 1/8` mỗi cạnh; sau bậc cuối mà vẫn thiếu ⇒ bỏ hiệu ứng, dùng phương án lùi (QĐ-6). Mỗi bậc hạ đếm `effects_degraded` một lần mỗi khung.
- **MSAA:** `samples` của target vẽ hình theo cấu hình MSAA của bộ vẽ (WP-MSAA quyết mặc định). Target của pass toàn màn hình (blur, composite) luôn 1 mẫu. Attachment nhiều mẫu dùng usage `TRANSIENT_ATTACHMENT` khi device cho phép ([wgpu-types 31.0.1] `src/texture/format.rs:940-941`); vẫn tính byte đầy đủ vì không biết driver có cấp bộ nhớ thật hay không.

### QĐ-11 — Khoá cache lớp

- `LayerKey = hash(SegmentKey hoặc id lớp do UI cấp, dấu vân tay nội dung, transform đã lượng tử hoá, clip, tham số hiệu ứng, scale, định dạng/số mẫu đích, DeviceId, thế hệ device)`.
- Dấu vân tay nội dung dùng `Arc::ptr_eq` của `SegmentPrimitive` trước, `PartialEq` sau (ADR 0017 QĐ-7). Không băm toàn bộ display list mỗi khung.
- Cache kết quả backdrop chỉ hợp lệ khi vùng thu không bị damage (QĐ-9).
- Mất device hoặc đổi device ⇒ mọi mục mất hiệu lực.
- Beta chỉ chốt các trường. Cài đặt là WP-FXCACHE (= E-C1/E-C6 của ADR 0017, cùng một WP).

### QĐ-12 — Đo

- `FrameStats` của ADR 0017 QĐ-14 thêm (đề xuất): `passes`, `targets_created`, `transient_peak_bytes`, `effect_passes`, `effects_cached`. Bộ đếm tất định, dùng làm cổng CI.
- Thời gian GPU theo nhóm pass (vẽ cảnh, blur, composite) trong vòng query không chặn của ADR 0017 QĐ-15. Thời gian chỉ đo trên máy dev; CI không cổng theo thời gian (ADR 0017 QĐ-16).

---

## 4. API Rust đề xuất — **ĐỀ XUẤT, CHƯA FREEZE**

### 4.1 Nội bộ (`pub(crate)`)

```rust
// resource/table.rs (hoặc resource.rs) — dữ liệu thuần
pub(crate) struct ResourceTable<T> { /* như ImageTable, không max_bytes */ }
impl<T> ResourceTable<T> {
    pub(crate) fn new(context: RendererId) -> Self;
    pub(crate) fn insert(&mut self, value: T) -> Result<RawHandle, Error>;   // Budget nếu hết index
    pub(crate) fn get(&self, handle: RawHandle) -> Result<&T, Error>;         // InvalidHandle
    pub(crate) fn get_mut(&mut self, handle: RawHandle) -> Result<&mut T, Error>;
    pub(crate) fn remove(&mut self, handle: RawHandle) -> Result<T, Error>;   // InvalidHandle lần hai
}

// resource/ledger.rs — dữ liệu thuần
pub(crate) enum ResourceKind { AppTexture, SceneTarget, LayerCache, ViewportTarget,
                               EffectTransient, MsaaAttachment, Readback, Atlas }
pub(crate) struct ResourceLedger { /* held/pending theo kind, budget, soft quota GpuLayer */ }
impl ResourceLedger {
    pub(crate) fn try_reserve(&mut self, kind: ResourceKind, gpu: u64, cpu_scratch: u64)
        -> Result<Reservation, Refusal>;
    pub(crate) fn begin_release(&mut self, kind: ResourceKind, bytes: u64, last_submit: u64);
    pub(crate) fn complete_up_to(&mut self, submit: u64);       // bảo trì
    pub(crate) fn wipe_device_lost(&mut self);
    pub(crate) fn set_soft_quota(&mut self, gpu_layer: u64);    // từ MemoryLedger
    pub(crate) fn held(&self, kind: ResourceKind) -> u64;
    pub(crate) fn pending_release(&self) -> u64;
}
#[must_use] pub(crate) struct Reservation { /* thả mà chưa commit ⇒ hoàn trả */ }
pub(crate) enum Refusal { RendererBudget, DeviceBudget, SoftQuota }

// gpu/targets.rs — thay gpu/viewport.rs
pub(crate) struct TargetPool { /* mục theo (size, format, samples, usage) + mục bền theo owner */ }
// gpu/plan.rs — FramePlan, PassDesc, kiểm thuần CPU (QĐ-7)
```

### 4.2 Công khai (cộng thêm)

```rust
// resource.rs — struct đã #[non_exhaustive]
// ResourceStats { …,
//     textures: u64, texture_bytes: u64,          // ADR 0013 QĐ-11
//     pending_release_bytes: u64,                 // QĐ-5
//     gpu_layer_bytes: u64,                       // SceneTarget + LayerCache + ViewportTarget + EffectTransient
//     transient_peak_bytes: u64 }                 // đỉnh tạm của khung gần nhất
// Diagnostics { …, images_skipped: u64, effects_degraded: u64, effects_skipped: u64 }

// Đề nghị sửa ADR 0017 mục 4 (memory.rs): CacheKind { …, AppTexture }  — chỉ báo, không hạn mức
```

- `viewport_textures` và `viewport_textures_created` của `ResourceStats` (`resource.rs:130-133`) giữ nguyên nghĩa (đếm target loại `ViewportTarget`).

---

## 5. Phá API và di chuyển

**Không phá:** mọi thay đổi công khai là trường mới của struct `#[non_exhaustive]`.

**Đổi hành vi** (ghi `docs/RELEASE_NOTES.md`, thủ tục như ADR 0017 mục 5):
1. **Pixel viewport bán trong suốt** đổi (sửa lỗi `a²`, QĐ-8), sau khi T-α xác nhận.
2. **Byte chờ trả** tính vào ngân sách lâu hơn (QĐ-5; ADR 0014 6.3 (ii)) nếu M-3 được duyệt.
3. **Một submit mỗi khung** thay vì một submit mỗi lớp. Không đổi pixel; có thể đổi thời điểm và độ trễ (đo).
4. **Mục rảnh của pool sống tới `N_IDLE` khung** thay vì thả cuối khung: `ResourceStats::gpu_bytes_held` có thể cao hơn trong khung ngay sau khi viewport biến mất.

---

## 6. Bộ nhớ và hiệu năng

### 6.1 Bộ nhớ (số tính, 4 B/px trừ khi ghi khác; không phải số VRAM driver cấp)

| Target | 1920×1080 | 2560×1440 |
|---|---|---|
| `R` / texture cảnh | 7,91 MiB | 14,06 MiB |
| Attachment MSAA 4x cỡ cửa sổ | 31,64 MiB | 56,25 MiB |
| Cặp ping-pong blur toàn màn hình, độ phân giải đầy đủ | 15,82 MiB | 28,13 MiB |
| Cặp ping-pong blur toàn màn hình, 1/2 mỗi cạnh | 3,96 MiB | 7,03 MiB |
| Cặp ping-pong blur toàn màn hình, 1/4 mỗi cạnh | 0,99 MiB | 1,76 MiB |
| Như trên với `Rgba16Float` | gấp đôi | gấp đôi |

- Ví dụ "bảng kính" ở 1440p, profile `Balanced` (hạn mức `GpuLayer` 64 MiB, ADR 0017 QĐ-12): `R` 14,06 + tạm blur 1/4 ≤ 2 MiB + cache 4 bảng 600×400 dp ở 1,5x (mỗi bảng 900×600×4 = 2,06 MiB) = khoảng 24 MiB. Vừa hạn mức. MSAA 4x cỡ cửa sổ (56,25 MiB) **không** vừa nếu tính vào `GpuLayer`; vì vậy `MsaaAttachment` là loại Bắt buộc, chỉ chịu trần cứng, không chịu hạn mức mềm (QĐ-3).

### 6.2 Hiệu năng — mục tiêu đo được (chưa đo)

| Chỉ số | Mục tiêu | Ghi chú |
|---|---|---|
| Dựng `FramePlan` cho khung 1.000 primitive không hiệu ứng | ≤ 0,05 ms CPU p95 | máy dev; bộ đếm `passes = 1` (tất định) |
| Khung không hiệu ứng sau WP-RT1 so với trước | p95 không xấu hơn 5% (ngưỡng nhiễu đề xuất của ADR 0017 mục 6) | máy dev, có giám sát |
| Số submit mỗi khung có `M` viewport | 1 (trước: `1 + M`) | tất định |
| Pool viewport đổi cỡ mỗi khung trong 60 khung | `targets_created` ≤ số kích thước khác nhau (tất định) | CPU/lavapipe |

Ngân sách ms của từng hiệu ứng (blur, backdrop, glass, refraction) nằm trong kế hoạch của PM (ENGINE-FX-PLAN), vì chúng là mục tiêu của từng WP, không phải của hạ tầng.

---

## 7. Kiểm chứng

| # | Test | Loại |
|---|---|---|
| T-α | Offscreen, nền cha đục: (1) viewport nền trong suốt chứa hình `α = 0,5` (xác nhận `a²` hiện tại); (2) nền viewport `α = 0,5`; (3) glyph mặt nạ và glyph màu trong viewport và vẽ trực tiếp; (4) tint alpha của blit < 1; (5) `α = 0` ⇒ RGB = 0; (6) `Image` đọc về là alpha thẳng đúng `offscreen.rs:98`. So giá trị tính theo công thức; ngưỡng từ phân tích lượng tử hoá từng ca. Chạy **trước** khi sửa | GPU lavapipe |
| T-plan | Dựng kế hoạch từ display list mẫu: phát hiện đọc trước ghi, đọc-ghi cùng target, `Load` sau `Discard`, resolve sai, pipeline không khớp attachment; khoảng sống và đỉnh tạm đúng; khung không hiệu ứng cho đúng một pass lên `Surface` | CPU |
| T-ledger | Ba tầng kiểm đúng thứ tự; `Reservation` thả không commit ⇒ hoàn trả; thang từ chối theo đúng bước; B-1 của ADR 0014 9.5 (nếu M-4); hạn mức mềm chỉ áp `LayerCache`; xoá sổ khi mất device | CPU |
| T-table | Chuyển toàn bộ test bảng của `graphics/image.rs:549-650` sang `ResourceTable` | CPU |
| T-pool | Tái dùng theo khoá đầy đủ; mục bền không bị lấy làm mục tạm; `N_IDLE`; byte theo định dạng và số mẫu; không đếm trùng | CPU + GPU lavapipe |
| T-viewport | Golden viewport hiện có giữ nguyên sau khi chuyển viewport sang `FramePlan` (trừ ca bán trong suốt, đổi có chủ đích sau WP-ALPHA) | GPU lavapipe |
| T-oracle | Mỗi hiệu ứng có ảnh tham chiếu CPU và dung sai riêng (kế hoạch PM) | CPU + GPU lavapipe |
| T-lifecycle | 1.000 vòng tạo/thả target và texture: sổ về 0 sau bảo trì; mất device giữa chừng không panic | GPU lavapipe |

Mỗi tệp test GPU mới thêm đúng một dòng `GPU_TESTS`. Test GPU chạy tuần tự.

---

## 8. Rủi ro

- **R-1** Một submit mỗi khung đổi thời điểm GPU bắt đầu làm việc; độ trễ trình bày có thể tăng ở cảnh nhiều viewport. Giảm: đo trước/sau ở WP-RT1; cho phép chia nhóm submit nếu số đo đòi.
- **R-2** `PendingRelease` làm ngân sách "đầy" lâu hơn, ứng dụng đặt trần sát bị từ chối sớm hơn. Giảm: bảo trì có tiến độ (ADR 0014 9.5); `pending_release_bytes` công khai.
- **R-3** Hợp đồng alpha đổi mọi shader một lần; sai một shader làm lệch màu khó thấy. Giảm: T-α trước, oracle công thức, golden xem từng ảnh.
- **R-4** `R` + chép mỗi present tốn băng thông, nhất là 4K trên iGPU (ADR 0017 R-3). Giảm: `R` chỉ tồn tại theo quy tắc QĐ-9; đo.
- **R-5** Lặp damage–backdrop tới điểm bất động có thể lan ra toàn khung với nhiều bảng kính chồng nhau. Giảm: trần số lần lặp; vẽ toàn khung khi vượt; bộ đếm `full_redraws`.
- **R-6** Hạn mức mềm và trần cứng tương tác khó đoán khi cửa sổ ẩn (cache bị thu hồi, khung sau đắt). Giảm: `MemoryStats` đếm thu hồi; số đo khung đầu sau khi hiện lại.
- **R-7** Viết lại `ViewportPool` thành `TargetPool` chạm `gpu/draw.rs` cùng lúc với các WP của ADR 0017 (R0-PROFILE, E-D1, E-D3). Giảm: một làn mã tuần tự cho `gpu/draw.rs` (kế hoạch PM).

---

## 9. Đối chiếu và sửa đổi đề nghị cho ADR khác

**ADR 0014 (đề nghị freeze phần G3, mục 5):**
- 5.1 G3-1..G3-6 giữ nguyên; G3-6 được trả lời bằng danh sách trường ở 4.2 và ADR 0013 QĐ-11.
- 5.2 "`TextureHandle`, `ImageHandle` dùng chung bảng" sửa thành QĐ-2 (ImageHandle giữ chữ ký, không dùng trong API mới).
- 4.6 "Không có bộ đếm thứ hai": cài bằng QĐ-4 (bỏ `ImageTable.max_bytes`).
- 9.4 H1–H5 và 9.5 (nếu M-3, M-4, M-9 duyệt) là cơ chế của QĐ-5 và tầng 2 của QĐ-4. ADR này không đổi các điểm chờ xác nhận đó.

**ADR 0017 (đề nghị sửa trên PR #90 trước khi duyệt):**
1. QĐ-9: `R` là target `SceneTarget` của `TargetPool` (QĐ-7, QĐ-9 ở đây), dùng chung cho backdrop; thêm quy tắc tồn tại `R` khi có pass đọc cảnh.
2. QĐ-8: thêm dòng "vùng hỏng cắt vùng thu của phần tử backdrop ⇒ cả phần tử vào damage, lặp có trần" vào bảng vẽ toàn khung/mở rộng damage.
3. QĐ-12: engine tự báo byte `GpuLayer`/`Atlas`/`AppTexture` vào `MemoryLedger`; hạn mức mềm chỉ áp `LayerCache`; thêm `CacheKind::AppTexture`.
4. 7.6 E-C1..E-C6: dùng `TargetPool`, `FramePlan`, `LayerKey` của ADR này; E-C2 "pool texture gắn danh tính" là `TargetOwner::Viewport/Layer`, không phải pool mới; FX15 (Effect Caching của MASTER_PLAN) và E-C1/E-C6 là **cùng** WP.
5. QĐ-10 "Không dùng MSAA" cho lập luận pixel trùng khít: thêm điều kiện "khi MSAA bật, vẽ lại vùng vẫn trùng khít vì resolve là trung bình theo pixel; chưa kiểm".

**Bản nháp G6a của PM:** được hấp thụ; không đưa vào repo. Khác biệt: kế hoạch pass bắt đầu ở WP-RT1 **sau** khi ADR này duyệt, không phải "lát cắt trước freeze G3" (G3 freeze chính bằng ADR này).

---

## 10. Quyết định cần chủ dự án

| # | Câu hỏi | Khuyến nghị |
|---|---|---|
| Q1 | Freeze nguyên tắc G3 (ADR 0014 mục 5) theo QĐ-1..QĐ-6 | Đồng ý |
| Q2 | Một hạ tầng đích vẽ dùng chung cho viewport, `R`, cache lớp E-C, FX1–FX15 (QĐ-7); cấm đường vẽ riêng cho từng hiệu ứng | Đồng ý |
| Q3 | Hợp đồng alpha premultiplied tuyến tính bên trong, đổi ở biên (QĐ-8); áp sau T-α, trước shader mới | Đồng ý |
| Q4 | Định dạng trung gian: định dạng đích 8 bit ở Beta; `Rgba16Float` cho chuỗi blur chỉ khi thấy dải màu | Đồng ý |
| Q5 | `R` của ADR 0017 là texture cảnh của backdrop; quy tắc tồn tại với `K_SCENE = 60` (QĐ-9) | Đồng ý; số 60 chốt bằng đo |
| Q6 | Một sổ ba tầng (QĐ-4); `MsaaAttachment` không chịu hạn mức mềm | Đồng ý |
| Q7 | Không hiệu ứng nào làm khung lỗi; thang hạ chất lượng rồi phương án lùi, đếm `effects_degraded`/`effects_skipped` (QĐ-6, QĐ-10) | Đồng ý |
| Q8 | `N_IDLE = 2` khung cho mục rảnh của pool (đổi hành vi nhỏ) | Đồng ý; chốt bằng bộ đếm |
| Q9 | Phương án lùi nếu bác M-3 (trả ngay khi thả, ghi "không có cận") | Chỉ dùng nếu M-3 bị bác |
| Q10 | Sửa ADR 0017 theo năm điểm ở mục 9 trước khi duyệt 0017 | Đồng ý; PM sửa trên PR #90 |
| Q11 | Không compute shader cho hiệu ứng ở giai đoạn này (QĐ-10) | Đồng ý |
| Q12 | Duyệt 0013 và 0015 cùng một gói | Đồng ý |

---

## Chưa kiểm chứng

- Lỗi `a²` ở blit viewport: suy từ mã (`gpu/blit.wgsl:37-38`, `gpu/pipeline.rs:121`), chưa có pixel.
- Golden hiện có giữ nguyên sau khi chuyển sang premultiplied: suy từ đại số blend trên nền đục; chưa chạy.
- Một submit mỗi khung không làm tăng độ trễ trình bày: chưa đo.
- `TRANSIENT_ATTACHMENT` có giảm bộ nhớ thật trên GPU desktop hay không: không biết; sổ vẫn tính đủ.
- `on_submitted_work_done` chạy khi cửa sổ đứng yên: theo tài liệu wgpu thì chỉ chạy khi có `submit`/`poll` sau đó (ADR 0014 9.5); bảo trì xử lý, chưa chạy.
- Alpha mode surface thật trên Windows/RTX 5060 và lavapipe: chưa kiểm.
- Mọi số MiB ở 6.1 là số tính theo kích thước và định dạng, không phải VRAM driver cấp.
- Các số `N_IDLE = 2`, `K_SCENE = 60` là đề xuất, chưa đo.

## Lịch sử

- 2026-12-13: Đề xuất. Soạn trên `main` `5aa0779` và ADR 0017 ở `26cac15`; hấp thụ bản nháp G6a của PM; cùng gói với ADR 0013.
