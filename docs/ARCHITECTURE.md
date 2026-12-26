# Kiến trúc macon-engine

Tài liệu viết tay, không tự sinh. Nó cho cái nhìn tổng quan: các tầng, đường đi của MỘT khung từ ứng dụng tới GPU,
vòng đời tài nguyên, ranh giới giữa các module và trạng thái tính năng. Chi tiết từng module (tệp, mục `pub`, phương
thức, số test, shader) ở [`CODEMAP.md`](CODEMAP.md) (sinh từ mã). Cách dùng engine ở [`SDK.md`](SDK.md).

Mọi tên tệp và hàm dưới đây đã đối chiếu với mã khi viết. Đường dẫn tương đối `crates/macon-engine/src/`. Mã đổi mà tài
liệu này chưa đổi thì mã đúng: sửa tài liệu theo mã.

## 1. Các tầng

| Tầng | Module | Vai trò |
|------|--------|---------|
| Ứng dụng | (ngoài crate; `macon-ui` hoặc ứng dụng) | Cài trait `App` (`runtime/event.rs`), nhận `PlatformEvent`, ra lệnh qua `Context` |
| Runtime | `runtime/`, `time` | Vòng lặp thuần, không biết cửa sổ hay GPU: `Context` (`runtime/context.rs`) chỉ ghi lệnh, `LoopState`/`settle` (`runtime/loop_state.rs`), hẹn giờ và `Proxy` (`runtime/scheduler.rs`), đồng hồ (`time.rs`: `Clock`, `SystemClock`, `ManualClock`) |
| Nền tảng | `platform/`, `headless` | Cửa sổ winit và vòng lặp sự kiện (`platform/mod.rs`: `run`, `Runner`), clipboard hệ điều hành. `headless` chạy cùng `App`/`Context` không cửa sổ và dựng ảnh qua `offscreen` |
| Mô tả cảnh | `display_list`, `geometry`, `graphics`, `text`, `text_index` | Dữ liệu thuần theo dp: `DisplayList` và `Primitive` (hình, chữ, path, ảnh, viewport, clip, segment, ô 3D), logic CPU của từng tính năng (`graphics/`: gradient, path, bóng, ảnh, MSAA, texture), dàn chữ cosmic-text (`text/`) |
| Vẽ | `gpu/` (nội bộ), `offscreen`, `damage` | Bộ vẽ wgpu: dựng instance, kế hoạch khung `FramePlan`, pipeline và shader, pool target, render target bền vững `R`; `offscreen` vẽ ra ảnh RGBA; `damage` tính vùng hỏng phía CPU |
| Tài nguyên và chẩn đoán | `resource`, `memory`, `profile`, `error` | Ngân sách cứng và số liệu (`resource/`: `ResourceBudget`, `ResourceStats`, `Diagnostics`, `ResourceLedger`), sổ cái bộ nhớ cache (`memory/`: `MemoryLedger`, `MemoryPressure`), profiler khung (`profile.rs`: `FrameStats`, `ProfileLevel`), lỗi (`error.rs`) |

`gpu` là module riêng tư: bên ngoài crate chỉ thấy `OffscreenRenderer` (offscreen), `platform::run` và `headless`.
Kiểu `wgpu`/`winit` không lộ ở API công khai (mục 5).

## 2. Luồng một khung (sơ đồ)

Sơ đồ dưới đây chỉ là LUỒNG CHỨC NĂNG của một khung (ai gọi ai, dữ liệu gì đi qua). Nó KHÔNG phải đồ thị phụ thuộc
giữa các module; đồ thị phụ thuộc thật (cạnh `crate::x`) ở mục "Phụ thuộc" của từng module trong `CODEMAP.md`.

```mermaid
flowchart TD
    App["App::event (ứng dụng)"] -->|"ctx.draw(DisplayList)"| Ctx["runtime: Context ghi lệnh; settle()"]
    Ctx --> Win["platform: Runner::dispatch_event"]
    Ctx --> Hl["headless: Driver::draw_frame"]
    Win --> Rend["gpu/surface.rs: Renderer::render (error scope)"]
    Hl --> Off["offscreen.rs: OffscreenRenderer::render_attempt (error scope)"]
    Rend -->|"draw_to_surface: đường D, hoặc qua R khi có tấm nền"| DF["gpu/draw.rs: Gpu::draw_frame"]
    Off -->|"output = R nếu bật hoặc có tấm nền"| DF
    DF --> Build["build_layer / add_list: instance, BatchPlan, damage"]
    Build --> Plan["gpu/plan.rs: FramePlan dựng, validate (K1-K14)"]
    Plan --> Enc["encode_plan / encode_pass: pipeline + shader WGSL"]
    Enc --> Sub["gpu/context.rs: Gpu::submit_frame (một submit)"]
    Sub --> Pres["surface: queue.present"]
    Sub --> Read["offscreen: read_back -> Image RGBA alpha thẳng"]
    Pres --> Res["gpu/frame.rs: kết quả khung -> FrameOutcome"]
    Read --> Res
```

## 3. Hành trình một khung

### 3.1 Đường cửa sổ

1. **Khởi động.** `platform::run` (`platform/mod.rs`) tạo `EventLoop`, `TextSystem` và `MemoryLedger`, rồi chạy
   `Runner`. Ở `resumed`, `Runner::create` gọi `Renderer::new` (`gpu/surface.rs`), dựng `Gpu` (`gpu/context.rs`) và
   gắn sổ cái bộ nhớ (`Renderer::attach_memory` → `Gpu::attach_memory`). Cửa sổ được tạo ẩn; `dispatch_start` phát
   `Resized` rồi khung đầu ngay trong `resumed` (Windows không gửi `WM_PAINT` cho cửa sổ ẩn), và `reveal_after` hiện
   cửa sổ sau lần thử khung đầu, dù khung đó có present được hay không. Web: `platform::run_on_canvas`
   (`platform/web.rs`) chạy cùng `Runner`; `resumed` chỉ bắt đầu `Renderer::open` (bất đồng bộ), `poll_opening` hỏi lại
   nó ở `user_event` và phát chuỗi đầu tiên khi GPU sẵn sàng.
2. **Sự kiện tới ứng dụng.** `Runner::dispatch_event` (`platform/mod.rs`) mở lần thử khung khi là `RedrawRequested`
   (`Renderer::begin_attempt` → `Gpu::begin_attempt`), dựng `Context` và gọi `App::event` qua `deliver_to_app`.
   Ứng dụng dựng `DisplayList` (`display_list.rs`) và gọi `Context::draw` (`runtime/context.rs`), hàm này chỉ ghi
   lệnh.
3. **Quyết định vẽ.** `settle` (`runtime/loop_state.rs`) gom lệnh: `draw` ngoài `RedrawRequested` thành yêu cầu vẽ
   lại. Sau đó `platform` áp ngân sách, con trỏ, tiêu đề, IME, rồi gọi `Renderer::render` với `DisplayList` (tham
   chiếu), `TextSystem`, hệ số scale và kích thước pixel vật lý.
4. **Bề mặt.** `Renderer::render` (`gpu/surface.rs`) trả sớm nếu kích thước bằng 0 (`is_drawable`, `gpu/target.rs`)
   hoặc device đã mất. `Renderer::resize` cấu hình lại bề mặt nếu cần; chưa cấu hình được thì khung trả lỗi đó và không
   lấy texture (`unready_outcome`). Phần còn lại chạy trong `with_frame_scopes` (`gpu/scope.rs`: error scope validation
   và hết bộ nhớ quanh MỘT khung): `prepare_and_draw` giữ chỗ cho đích trung gian (bề mặt `PostMultiplied`) rồi mới lấy texture
   (`acquire_within_budget`: khung không vừa ngân sách thì không lấy ảnh nào của swapchain; `get_current_texture`; lỗi thì `recovery_after`, `gpu/recovery.rs`; `Lost` thì `recover_surface` tạo lại bề mặt), vẽ bằng `Gpu::draw` (hoặc
   `PostMultipliedOutput::draw`, `gpu/unpremultiply.rs`, với bề mặt `PostMultiplied`) rồi `Gpu::submit_frame`.
   Scope báo lỗi thì `settle_frame` bỏ mọi tài nguyên sống qua khung có thể đã hỏng (texture viewport, attachment,
   đích trung gian, atlas màu, vị trí glyph, vòng timer); khung sau tạo lại.
   `queue.present` có scope riêng (`present_checked`); lỗi của nó tính vào khung. Kết quả quy về `FrameOutcome` bằng `frame_after_draw` (`gpu/frame.rs`).
5. **Vẽ.** `Gpu::draw_to_surface` (`gpu/scene_output.rs`) chọn: khung không có tấm nền đọc cảnh đi `Gpu::draw`
   (`gpu/draw.rs`), tức `Gpu::draw_frame` với `output = None`, đường D (vẽ thẳng), không có `R`. Khung có tấm nền đọc cảnh
   (đếm trước bằng `gpu/scene_reads.rs`), hoặc khung sau nó khi `R` còn giữ, đi `Gpu::draw_with_scene` (mục 4). `draw_frame` lần lượt:
   - `begin_plan` (pha `Building`), `targets.begin_frame`, `text.reset_if_overflowed`;
   - damage: `DamageTracker::begin` (`damage.rs`), hoặc `forget` khi profiler tắt;
   - dựng instance: `build_layer` → `add_list` duyệt `Primitive`: hình và bóng, chữ (`TextRenderer::queue_text`,
     `gpu/text_render.rs`), viewport (`TargetPool::acquire` rồi dựng đệ quy một lớp con), clip, segment
     (`DamageTracker::enter`/`leave`), path (`add_path`, cache lưới ở `gpu/path.rs`), ảnh (`gpu/image.rs`). `Primitive::Layer` đi qua `add_layer`
     (`gpu/draw/layer.rs`): làm phẳng vào cha hoặc dựng vào target riêng rồi ghép (mục 6). Primitive vẽ được (hình, bóng, chữ, viewport, path, ảnh) thêm instance vào
     `BatchPlan` (`gpu/batch.rs`; `BatchPlan::push` gộp vào lượt trước nếu cùng loại, cùng scissor và cùng tập clip bo góc, bỏ qua khi
     số instance bằng 0) và ghi một lá damage. Clip và segment không tự vẽ: chúng duyệt đệ quy nội dung (`add_list`)
     với clip giao hoặc cùng clip. Bị bỏ qua chỉ ghi lá damage rỗng: viewport hay lớp lồng trong một lớp, viewport không đặt được hoặc
     vượt ngân sách; viewport lồng trong viewport chỉ được đếm (`viewports_skipped`);
   - `DamageTracker::finish` cho `FrameDamage`; chỉ khi có `R`: `choose_path` (`admit`, `Retained::select`);
   - kế hoạch khung: `sealed_plan` → `frame_plan` dựng `FramePlan` (`gpu/plan.rs`: `new`, `tree`, `declare`,
     `root`), `check_plan` gọi `FramePlan::validate` (luật K1–K11, K13–K16); lỗi thì dựng lại một lần (`Rejected` →
     `Revalidate`);
   - encode: `encode_plan` mở encoder (`Gpu::open_frame`), mỗi pass vẽ qua `encode_pass` (tạo buffer instance, đặt
     pipeline, vẽ từng lượt), pass chép `R` qua `TargetPool::copy_scene_to`. Mọi pass vào MỘT encoder. Kế hoạch cũng tả được
     lớp chính bị cắt thành nhiều đoạn, có pass chép hộp của `R` xen giữa (`PassWork::Segment`, `FramePlan::root_cut`); chưa khung
     nào dùng ngoài test.
6. **Submit.** `Gpu::submit_frame` (`gpu/context.rs`) là lần `queue.submit` duy nhất của khung (khung bị từ chối trước đó vì đích
   trung gian `PostMultiplied` không vừa ngân sách thì `TextureStore::submit_release` gửi một submit rỗng khi còn byte chờ trả, đọc
   tiến độ rồi kiểm ngân sách lần cuối: byte vừa về đủ chỗ thì vẫn vẽ; chỉ còn thiếu byte đang chờ GPU thì lần từ chối
   không tính vào giới hạn lỗi liên tiếp của `Continuous`, và vòng lặp tự hẹn khung sau, kể cả ở `OnDemand`,
   giãn nhịp từ 8 tới 128 ms và chỉ báo ứng dụng lần đầu: `LoopState::frame_refused`; khung bị từ chối hẳn cũng giãn nhịp
   như vậy nhưng lần nào cũng báo, và về 8 ms khi app huỷ texture, đổi ngân sách hoặc đổi cỡ cửa sổ; bề mặt `Lost`/`Outdated` hay khung `Failed` liên tiếp thì từ lần hỏng thứ hai
   dùng cùng nhịp đó: `LoopState::note_surface`), rồi
   `TextureStore::note_submit` (cấp mốc submit; còn byte texture chờ thì đăng ký callback ghi mốc khi GPU xong),
   `TargetPool::end_frame` (nhả pin). Đường cửa sổ không huỷ khung khi atlas glyph đầy: khung vẫn được submit
   (`gpu/surface.rs`, `prepare_and_draw`) và present (`queue.present`), rồi `should_retry` (`gpu/recovery.rs`) cho
   `NeedsRetry(AtlasReset)` một lần để `platform` xin thêm một khung; lần đầy thứ hai liên tiếp cho
   `ResourceExhausted`. Huỷ encoder trước submit bằng `Gpu::discard_frame` rồi vẽ lại ngay chỉ có ở đường offscreen
   (mục 3.2).
7. **Sau khung.** `platform` đọc `FrameOutcome`, kết thúc lần thử (`end_attempt`, profiler) và phát
   `PlatformEvent::Frame` cho ứng dụng.

Máy trạng thái của một lần thử (`PlanPhase::step`, `gpu/plan.rs`):
`Building → Sealed | Rejected → Sealed → Encoded → Submitted | Discarded → Retired`.

### 3.2 Đường offscreen và headless

- `OffscreenRenderer::new` (`offscreen.rs`) dựng `Gpu::new`, gắn sổ cái bộ nhớ riêng và bật `R` nếu
  `OffscreenConfig::with_retained_target`.
- `OffscreenRenderer::render` gọi `render_attempt`: khoá GPU (`lock_gpu`, `gpu/lock.rs`), `Gpu::open_texture_attempt`
  (rút tiến độ GPU không chờ, phân giải thao tác texture rồi lấy damage của chúng; `Renderer::render` của cửa sổ gọi cùng hàm), mở error
  scope ngay trong hàm (không qua `with_frame_scopes`), rồi `render_locked`: kiểm ngân sách và thang giải phóng
  (`release_idle_viewports`, `admit`, `reclaim_textures`), tạo texture đích, gọi `Gpu::draw_frame` (với
  `output = Some(..)` khi khung đi qua `R`), rồi `read_back`: chép texture sang buffer, `submit_frame`, chờ map và đổi
  premultiplied sang alpha thẳng, trả `Image`. Atlas glyph đầy trong `render_locked`: `Gpu::discard_frame` huỷ
  encoder trước submit rồi `draw_frame` vẽ lại ngay một lần. Cuối lần thử: `end_attempt`, `finish_scene` (khi khung
  qua `R`), và `TextureStore::gpu_idle` CHỈ khi lần thử thành công (`result.is_ok()`, sau khi `read_back` đã chờ GPU).
- `headless` (`headless.rs`): `run` → `drive_with_clipboard` → `Driver::run` lặp sự kiện với thời gian thật hoặc ảo
  (`Pacer`). `Driver::deliver` làm như `dispatch_event` (gọi `App::event`, `settle`), `Driver::draw_frame` gọi
  `render_attempt`. `OffscreenRenderer` tạo lười trong `HeadlessResources` (`headless/resources.rs`): ở khung đầu, hoặc ở lời
  gọi tạo texture đầu tiên của `Context` (seam `ResourceService` ở `runtime/resources.rs`, nội bộ crate; bên cửa sổ
  do `gpu/service.rs` cài). `headless` không gọi `gpu` trực tiếp (mục 5).

### 3.3 Pipeline và shader

| Lượt vẽ | Shader (`gpu/`) | Nơi tạo pipeline |
|---------|-----------------|------------------|
| Hình chữ nhật màu đặc | `rect.wgsl` | `create_rect_pipeline` (`gpu/pipeline.rs`); lượt có hình cạnh dưới 1 px dùng biến thể `thin_rects`, tạo lười trong `encode_pass` |
| Hình gradient | `rect.wgsl` + `paint_rect.wgsl` | `PAINT_RECT_WGSL` (`gpu/pipeline.rs`), tạo lười trong `encode_pass` |
| Path | `rect.wgsl` + `paint_rect.wgsl` + `path.wgsl` | `PATH_WGSL` (`gpu/pipeline.rs`), tạo lười |
| Bóng | `rect.wgsl` + `shadow.wgsl` | `SHADOW_WGSL` (`gpu/pipeline.rs`), tạo lười |
| Ảnh | `image.wgsl` | `ImageState::ensure_pipeline` (`gpu/image.rs`), tạo lười |
| Nhóm tứ giác | `quads.wgsl`; thêm `quads_edges.wgsl` khi nhóm chọn cạnh có viền | `create_quad_group_pipeline` (`gpu/quads.rs`), tạo lười |
| Glyph, glyph màu | `text.wgsl`, `text_color.wgsl` | `TextRenderer::ensure_pipelines` (`gpu/text_render.rs`) |
| Biến thể có clip bo góc của mọi hàng ở trên và của ghép viewport | shader gốc + `clip.wgsl` | `ClipPipelines::ensure` (`gpu/clip/pipelines.rs`), tạo lười ở lượt đầu có clip |
| Ghép viewport | `blit.wgsl` | `TargetPool::ensure_pipeline` (`gpu/targets.rs`) |
| Pass cuối bề mặt `PostMultiplied` | `unpremultiply.wgsl` | `PostMultipliedOutput::new` (`gpu/unpremultiply.rs`) |

Pipeline có biến thể theo số mẫu (1 hoặc 4) trong bảng `PerSamples` (`gpu/pipeline.rs`). Khung gặp lỗi GPU bỏ mọi
pipeline tạo lười và mọi biến thể 4 mẫu (`Gpu::distrust_frame_resources`), khung sau tạo lại; biến thể 1 mẫu tạo cùng bộ
vẽ (hình, chữ, chữ màu, ghép viewport) được giữ. Danh sách đầy đủ điểm vào
`vs_`/`fs_` và mọi chỗ `include_str!` ở mục "Shader (WGSL)" của `CODEMAP.md`.

## 4. Vòng đời tài nguyên

| Tài nguyên | Chủ sở hữu | Cấp | Giải phóng | Sổ |
|------------|------------|-----|------------|----|
| Target tạm (viewport, attachment nhiều mẫu) | `TargetPool` (`gpu/targets.rs`), sổ thuần CPU `PoolBook` (`gpu/targets/book.rs`) | `acquire`: dùng lại ô rảnh cùng mô tả hoặc tạo mới, ghim cho khung | `end_frame` nhả pin; ô rảnh quá hạn hoặc thừa bị thả (`release_idle`, `fit_to_quota`) | cache `macon.viewport_pool` trong `MemoryLedger`, do `ResourceLedger` riêng của pool đặt trước (`gpu/targets/shadow.rs`); sổ đó còn giữ byte của ô đã thả tới khi GPU xong submit cuối, chưa tính vào ngân sách |
| Render target bền vững `R` | `Retained` (`gpu/retained.rs`) với máy trạng thái `SceneMachine` (`gpu/retained/policy.rs`); texture là một ô bền của pool | `ensure_persistent`/`TargetPool::ensure_scene` khi chọn đường qua `R` | thả trước mọi tài nguyên khác khi thiếu chỗ (`Admit::admit`, `gpu/admit.rs`), `drop_persistent` | cache `macon.scene_target` |
| Texture của ứng dụng | `TextureStore` (`gpu/textures.rs`) trên kho thuần CPU `Textures` (`graphics/texture.rs`) | `create`, `update` (trạng thái `Pending` → `Ready` hoặc `Failed`) | `destroy`, `reclaim`; byte chỉ trả khi GPU xong submit đầu tiên sau lần huỷ **và** kho xử lý tiến độ đó: `drain_progress` (chỉ đọc ô tiến độ, đầu mỗi lần thử vẽ và ở lượt phát), `poll_progress` (thêm một `poll` không chờ, khi `create` hay `update` thiếu chỗ) hoặc `gpu_idle` (sau khi đã chờ GPU) | `ResourceLedger` riêng của kho (`resource/ledger.rs`) |
| Lưới 3D của ứng dụng (Experimental) | `MeshStore` (`gpu/meshes.rs`) | `create_mesh` | `destroy_mesh`; byte trả khi GPU xong submit đầu tiên sau lần huỷ. Thiếu chỗ thì kho lưới, kho texture và kho nhóm tứ giác đòi lại byte đang chờ của nhau (`gpu/reclaim.rs`). Mất device: mọi tay cầm cũ chết, ứng dụng tạo lại ở `GpuRestored` | byte cố định của bộ vẽ (`Gpu::fixed_bytes`), tính vào `ResourceBudget` |
| Lưới path | `PathCache` trong `PathState` (`gpu/path.rs`) | tessellate khi gặp path mới, ghim tập đang dùng của khung | `end_frame`; `set_pressure`: `Low` bỏ mục không dùng, `Hidden` xoá hết | cache `macon.path_mesh` |
| Nhóm tứ giác (ADR 0023) | `QuadState` (`gpu/quads.rs`) | `create_quads`; `update_quads`, `set_quad_colors`, `set_quad_edges` ghi đúng đoạn đổi | `destroy_quads`; byte chỉ trả khi GPU xong việc đã gửi | `ResourceLedger` của kho, cộng vào `fixed_bytes` |
| Atlas glyph | `TextRenderer` (`gpu/text_render.rs`) | atlas R8 lúc tạo bộ vẽ; atlas RGBA8 cho glyph màu tạo lười | đầy thì đặt lại ở đầu khung sau và vẽ lại khung (`reset_if_overflowed`); glyph lớn hơn cả atlas không tính là đầy (`glyphs_unsupported`); sau khung lỗi GPU thì thả atlas màu và quên vị trí mọi glyph (`distrust`), khung sau nạp lại | byte cố định của bộ vẽ (`Gpu::fixed_bytes`, `gpu/context.rs`), tính vào `ResourceBudget` |
| Ảnh glyph COLR v1 | `GlyphImages` trong `TextRenderer` (`gpu/glyph_images.rs`), CPU, trần 16 MiB | chỉ khi atlas glyph đầy | cuối khung đầu tiên mà atlas chứa đủ; áp lực `Low` bỏ ảnh không dùng, `Hidden` xoá hết | cache `macon.glyph_image` |
| Bố cục chữ | cache của `TextSystem` (`text/cache.rs`) | khi dàn chữ (đặt trước byte trong sổ) | đuổi LRU khi sổ từ chối | cache `macon.text_layout` (loại `TextLayout`) |

- `ResourceBudget` (`resource/`) là ngân sách của một bộ vẽ cho tài nguyên engine tự quản lý (ước tính, không phải
  giới hạn RAM/VRAM của máy): vượt thì `OffscreenRenderer::render` trả `Error::Budget`, còn đường cửa sổ bỏ phần vượt
  và đếm trong `Diagnostics`. Tổng byte GPU đang giữ: `Gpu::gpu_bytes_held` (`gpu/context.rs`). `MemoryLedger`
  (`memory/`) là sổ cái HỢP TÁC: cache đăng ký, xin byte trước khi cấp, nhận hạn mức theo `MemoryProfile` và
  `MemoryPressure`.
- Áp lực bộ nhớ: cửa sổ ẩn liên tục `HIDDEN_LONG` (30 s, `runtime/loop_state.rs`) thì `MemoryPressure::Hidden`, hạn
  mức lớp GPU về 0. Headless chỉ có áp lực khi kịch bản tiêm vào (`InputScript`).
- Vùng an toàn (di động, Experimental): `platform/safe_area.rs` đổi vùng nội dung hệ thống báo thành lề dp. `Runner` đọc lại
  trước mỗi `Resized` và ở `about_to_wait`, phát `SafeAreaChanged` khi giá trị khác lần báo trước; `Context` giữ bản chụp.
- Tuỳ chọn cửa sổ (Experimental): `WindowConfig::check` chặn giá trị xấu trước khi tạo vòng lặp, `platform/window_options.rs` đổi
  `WindowConfig` thành thuộc tính của winit. Theme hệ thống: `platform/theme.rs`, đọc ở `Runner::start` rồi theo sự kiện của winit.
- Kéo thả tệp (Experimental): `platform/file_drop.rs` gom các sự kiện từng tệp của winit; `Runner` phát danh sách trước sự kiện kế tiếp của
  cửa sổ hoặc ở `about_to_wait`.
- Cửa sổ ẩn (thu nhỏ, bị che): `LoopState::admit_redraw` giữ mọi lời xin khung (app, bộ vẽ, hẹn giờ, `Proxy`) thành một, trả lại
  khi cửa sổ hiện ra. Lời xin đã giao cho winit mà chưa lần thử khung nào phục vụ (`LoopState::frame_attempted`) cũng được giữ khi
  cửa sổ ẩn.
- Hẹn giờ khi Windows chạy vòng lặp riêng (giữ thanh tiêu đề, kéo mép): `platform/alarm.rs` đánh thức vòng lặp từ một luồng, vì
  winit không phát `new_events` lúc đó; `Runner::user_event` xử lý hẹn đến hạn.
- Mất device: đường cửa sổ trả lỗi GPU ở khung đó (`Renderer::render`); chưa khung nào báo thì callback đánh
  thức vòng lặp (`GpuHealth::on_lost` → `Proxy`) và `Runner::drain_proxy` phát đúng một `Frame`; `TextureStore` báo mất cho sổ một
  lần và chuyển texture chờ sang lỗi `DeviceLost`; `R` nhận `SceneEvent::DeviceLost` và dừng hẳn.
- Hẹn bảo trì ở cửa sổ (`platform/maintenance.rs`): tới hạn thả `R` của tấm nền đã đóng, hoặc còn byte target đã thả chờ GPU thì vòng lặp thức tối đa một lần mỗi 500 ms để
  hỏi GPU (không chờ) và trả byte; ứng dụng không nhận sự kiện nào, không khung nào được xin. Web dùng callback GPU xong thay hẹn.
- Tự phục hồi ở cửa sổ: `serve_gpu` (`platform/gpu_slot.rs`), gọi ở `about_to_wait`, `user_event` và `suspend::resume`, phát nốt `TextureStatus`,
  thả cả `Renderer`, rồi tạo `Renderer` mới từ cùng cửa sổ. Lịch thử và giới hạn: `GpuRecovery` (`runtime/gpu_recovery.rs`). Bộ vẽ
  mới chỉ nhận ngân sách và bộ đếm cộng dồn (`Handover`); lúc chưa có nó, `LostGpu` trả lời các lời gọi texture. Bề mặt không
  cứu được (`rebuild_reason`, `restore_surface`, `gpu/surface.rs`) đi cùng đường. Ứng dụng bị treo (di động) thì lịch thử dừng tới
  lúc chạy lại (`platform/suspend.rs`: thứ tự các bước lúc treo và chạy lại). Tạo bộ vẽ (native), và thả bộ vẽ đã mất
  GPU, giữ khoá GPU; bộ vẽ cũ được thả ở luồng riêng (`platform/release.rs`; Vulkan, D3D12 trên desktop) sau khi
  hỏi driver có hạn (`gpu/release.rs`), `GpuSlot::finish_release` hỏi kết quả và thôi hẳn nếu thả hỏng hay quá hạn. Web không được chặn luồng: `GpuHost::create` trả `Pending` trong lúc GPU
  được xin (`Runner::poll_renderer`), lần thử đó được hỏi lại khi `Waker` đánh thức vòng lặp. Trình duyệt không trả lời trong `ANSWER_LIMIT` (30 s,
  `platform/opening.rs`; không tính thời gian trang bị treo) thì lần đó hỏng với `Error::Device`.
- Tự phục hồi ở headless: `Driver::serve_gpu` (`headless.rs`), gọi ở đầu mỗi bước, cùng thứ tự và cùng `GpuRecovery`;
  `HeadlessResources` (`headless/resources.rs`) thả, tạo lại `OffscreenRenderer` và trả lời các lời gọi texture lúc chưa có nó. Thôi
  thử, hoặc hết `duration` lúc còn chờ, thì lần chạy kết thúc bằng lỗi. Giả lập: `InputScript::with_gpu_loss` → `Driver::lose_gpu`.
- Lỗi texture giả lập ở headless: `InputScript::with_texture_failure` → `HeadlessResources::failures` → `TextureStore::outcome`. Hàng
  đợi chỉ nằm trong kho texture lúc gọi tạo hay cập nhật; lỗi thật được xét trước.
- Sự kiện texture (`PlatformEvent::TextureStatus`): một **lượt phát** phân giải mọi thao tác chờ rồi phát các báo cáo có lúc nó bắt đầu
  (`TextureTurns`, `runtime/resources.rs`). Cửa sổ mở lượt ở `about_to_wait` (`texture_turn`); headless phát mỗi báo cáo ở một bước
  của `Driver::step`. Báo cáo sinh trong lúc phát để lượt sau. Đầu khung và lượt phát không gọi `Device::poll`.
- Damage (`damage.rs`, `DamageTracker` do `Gpu` giữ) báo qua `FrameStats`. Không có `R` (mặc định, cả cửa sổ lẫn offscreen) thì chỉ
  báo: mọi khung vẽ toàn bộ. Khi `R` bật, `FrameDamage` là đầu vào của `choose_path`, và đường P (`gpu/partial.rs`) chỉ vẽ lại
  các vùng hỏng đã gộp.
- `R` của tấm nền (cờ tắt, cửa sổ và offscreen): khung có tấm đọc cảnh cấp `R` TRƯỚC khi dựng (`Retained::ensure_for_scene_reads`),
  luôn vẽ đủ, và không phép nhận chỗ nào thả `R` giữa khung. Một bước chỉ vừa khi thả `R` thì `Gpu::draw_with_scene` bỏ lần
  dựng đó và dựng lại một lần không có `R`; lần thử cấp sau chờ 0,5 s tới 8 s, trừ khi ngân sách hay cỡ khung đổi. Đóng tấm thì khung kế vẽ thẳng ngay; `R` bị
  thả sau 60 khung hoặc 1 giây (`policy::K_SCENE`, `policy::T_SCENE`): cửa sổ đứng yên thức một lần để thả, không vẽ. Bề mặt không
  được cấu hình lại vì tấm: `R` lên nó bằng blit. Tấm nền chưa có API công khai và chưa mờ: hôm nay nó vẽ nền đặc màu lùi.

## 5. Ranh giới

Các luật dưới đây là những gì `CLAUDE.md` (mục 3) nêu và `tools/check_boundaries.py` kiểm (job `boundaries` của CI):

- Engine không phụ thuộc crate Macon nào: `macon-ui` phụ thuộc engine, không ngược lại.
- API riêng của hệ điều hành (kể cả raw window handle, phần mở rộng theo nền tảng của winit) chỉ nằm trong module
  `platform`.
- Kiểu `wgpu`/`winit` không lộ ở chữ ký `pub` của API công khai.
- `runtime/` không import `platform`, `headless`, `gpu` hay `offscreen`, và không dùng `winit`/`wgpu`.
- `headless` được dùng `offscreen` (ngoại lệ có chủ đích, để dựng ảnh) nhưng không import trực tiếp `platform` hay
  `gpu`, và không dùng `winit`/`wgpu`.
- Không có vòng phụ thuộc giữa các module cấp cao.
- `std::time::Instant` chỉ nêu trong `src/time.rs` (seam thời gian, ADR 0018 QĐ-2); mã khác (trừ test) dùng
  `crate::time::Instant`.

Ngoài cổng tự động, `CLAUDE.md` còn quy ước: `unsafe_code = "forbid"`; mã mới sẵn sàng cho web (không thêm
`Instant::now`, `std::thread`, `std::fs`... ngoài module nền tảng và seam; điểm vào chặn luồng trả lỗi trên `wasm32`
bằng `cfg!`); các enum và struct cấu hình công khai là `#[non_exhaustive]`.

## 6. Trạng thái tính năng

Trạng thái lấy từ mã và hồ sơ `changes/` (dòng "Trạng thái" ở đầu hồ sơ có thể chưa cập nhật; mục lịch sử cuối hồ sơ và lịch sử
merge mới là nguồn đúng). Test tích hợp ở `crates/macon-engine/tests/`, test đơn vị ở `src/`.

| Tính năng | Trạng thái | Ghi chú | Chứng minh |
|-----------|------------|---------|------------|
| Hình chữ nhật (màu đặc, bo góc, viền) | Hoạt động | `RectPrimitive::rounded`, `bordered` | `tests/offscreen.rs`, `tests/alpha_pixels.rs`; SDK mục 4 |
| Gradient tuyến tính, xuyên tâm | Hoạt động | Cho hình chữ nhật và path; chữ và viền chưa | `tests/offscreen/paint.rs`, `src/offscreen/paint_tests.rs`; SDK "Gradient"; `changes/WP-GRAD.md` |
| Bóng ngoài, bóng trong | Hoạt động | Chỉ hình chữ nhật, giải tích trong shader | `src/offscreen/shadow_tests.rs`, `src/gpu/shadow/tests.rs`; SDK "Bóng"; `changes/WP-SHADOW.md` |
| Path (tô, nét) | Hoạt động | `PathPrimitive::fill`/`stroke`, `push_path`; tessellate trên CPU, vẽ bằng `path.wgsl` | `tests/offscreen/path_random.rs`, `src/offscreen/path_tests.rs`; SDK "Path"; `changes/WP-PATH.md` |
| Ảnh (`Primitive::Image`, WP-IMG) | Một phần | Vùng nguồn, `Linear`/`Nearest`, opacity; damage theo texture; cửa sổ, headless và offscreen; đường cửa sổ chưa kiểm tay | `tests/image.rs` (golden 1x đến 2x); ví dụ `image_window`; SDK mục 4; `changes/WP-IMG.md` |
| Chữ | Hoạt động, một phần cho emoji | Glyph màu CBDT, sbix, COLR v0 và v1; SVG không vẽ (đếm `glyphs_unsupported`), glyph có thành phần hay chương trình con CFF lồng nhau quá giới hạn cũng vậy (`text/nesting.rs`). Canh lề `TextAlign` (Experimental): cosmic-text canh từng dòng; không có `max_width` thì `align_box_width` (`text/shaping.rs`) dàn lại theo dòng dài nhất của cả đoạn. Hướng đoạn chỉ tự dò | `tests/text_layout.rs`, `tests/text_align.rs`, `tests/text_color.rs`; SDK mục 6 |
| Clip | Một phần | `ClipShape::Rect` (scissor) và `RoundedRect` (scissor + mặt nạ trong shader); theo path chưa | `tests/clip.rs`, `src/offscreen/clip_tests.rs`; SDK mục 4; `changes/WP-CLIP.md` |
| Viewport | Hoạt động | Viewport lồng bị bỏ và được đếm | `tests/viewport_text.rs`, `src/offscreen/scene_pool_tests.rs`; SDK mục 4 |
| Segment và damage (E-D1, E-D2) | Hoạt động | Damage báo qua `FrameStats`; chỉ offscreen bật `R` dùng nó để vẽ một phần, nơi khác vẫn vẽ toàn bộ | `src/damage/tests.rs`, `src/gpu/damage_tests.rs`; SDK "Profiler khung"; `changes/E-D1.md`, `changes/E-D2.md` |
| Render target bền vững `R` (E-D3) | Một phần | API chỉ cho offscreen, tắt mặc định; đủ bốn đường: vẽ thẳng, vẽ đủ, vẽ một phần (`gpu/partial.rs`), chỉ chép; vẫn dựng instance cả list; cửa sổ có đường này sau cờ nội bộ, tắt mặc định, chưa có API (`gpu/scene_output.rs`); khung có tấm nền dùng `R` dù cờ tắt | `src/offscreen/partial_tests.rs`, `src/gpu/window_scene_tests.rs`, `src/offscreen/retained_tests.rs`, `tests/offscreen/rt1_ab.rs`; SDK "Render target bền vững (offscreen)"; `changes/E-D3.md` |
| MSAA | Hoạt động | `Msaa::Off`, `X4`, `Auto` cho offscreen, headless, cửa sổ | `tests/offscreen/msaa.rs`, `src/offscreen/msaa_tests.rs`, `src/gpu/window_msaa_tests.rs`; SDK "MSAA (offscreen, headless và cửa sổ)"; `changes/WP-MSAA.md` |
| Lớp (WP-LAYER) | Chưa công khai | b1 (oracle CPU), b2 (mô hình dữ liệu `Primitive::Layer`, `#[doc(hidden)]`), b3 (cây target của kế hoạch, lượt biên, bảng D-L) và b4 (vẽ lớp một tầng với opacity, `gpu/draw/layer.rs`). Ô 3D và nhóm tứ giác trong lớp được vẽ; lớp và viewport lồng trong lớp bị bỏ và được đếm; ngoài crate không dựng được lớp | `src/display_list/layer_tests.rs`, `src/gpu/layer_plan_tests.rs`, `src/gpu/layer_decide/tests.rs`, `src/graphics/layer_ref.rs`; `changes/WP-LAYER.md` mục 10 |
| Blur, Effect API (WP-BLUR) | Chưa có | Có tham chiếu CPU (chỉ test), danh sách hiệu ứng `pub(crate)`, kế hoạch pass và phần encode pass hiệu ứng. Chưa khung thật nào lập các pass đó (lớp vẽ được từ b4 nhưng chưa nối hiệu ứng), API `Effect` chưa công khai | `src/graphics/blur_ref.rs`, `src/gpu/effect_plan.rs`, `src/gpu/effect_passes.rs`, `src/gpu/effect_draw.rs`; `changes/WP-BLUR.md`; SDK mục 4 (danh sách chưa hỗ trợ) |
| Texture của ứng dụng (ADR 0013) | Một phần | Tạo, cập nhật (thường và blocking), huỷ, đọc thông tin và trạng thái, `flush_resources` trên `OffscreenRenderer`; cùng các lời gọi đó trên `Context` (cửa sổ, headless), trừ `flush_resources`, kèm sự kiện `TextureStatus`; vẽ bằng `Primitive::Image`; cửa sổ thật chưa kiểm | `src/offscreen/texture_tests.rs`, `src/offscreen/texture_status_tests.rs`, `src/gpu/service_tests.rs`, `src/headless/resource_tests.rs`, `tests/texture_context.rs`, `tests/image.rs`; SDK mục 5, hai phần "Texture của ứng dụng"; `changes/WP-T1.md`, `changes/WP-T2.md`, `changes/WP-T3.md`, `changes/WP-IMG.md` |
| Nhóm tứ giác, camera 2D (ADR 0023) | Experimental | `graphics::quads`, `Primitive::Quads`; vẽ instanced từ buffer giữ trên GPU (`gpu/quads.rs`, `gpu/draw/quads.rs`). Đã đo trên một máy (RTX 5060, desktop và Edge) | `src/offscreen/quad_tests.rs`; ví dụ `map_quads`, `quad_bench`; SDK "Nhóm tứ giác và camera 2D"; `changes/ENG-MAP.md` |
| Cảnh 3D (ADR 0020) | Experimental | `Primitive::Scene3d`, `create_mesh`/`destroy_mesh`/`mesh_status`; kiểu công khai ở `graphics/scene3d.rs`. Kho lưới (`gpu/meshes.rs`), pass 3D có depth (`gpu/scene3d.rs`), nối vào khung ở `gpu/draw/scene3d.rs`. Khớp bộ vẽ chuẩn ở CPU (`graphics/scene3d_ref.rs`, chỉ test) trên lavapipe; GPU thật mới đo thời gian (RTX 5060), web mới biên dịch. Engine không đọc tệp mô hình: bộ đọc `.glb` ở ví dụ `model_viewer` | `tests/scene3d_api.rs`, `tests/image.rs` (golden), `tests/model_viewer.rs`, `src/graphics/scene3d/tests.rs`, `src/graphics/scene3d_ref/tests.rs`, `src/gpu/meshes/tests.rs`, `src/gpu/scene3d/tests.rs`, `src/offscreen/scene3d_tests.rs` |
| Offscreen và đọc ảnh | Hoạt động | `OffscreenRenderer::render` trả `Image` alpha thẳng | `tests/offscreen.rs`, `tests/lifecycle.rs`, `src/offscreen/submit_tests.rs`; SDK mục 5 |
| Headless | Hoạt động | `headless::run`, `HeadlessRunner`, `InputScript`, thời gian thật hoặc ảo | `tests/headless.rs`, `tests/headless_script.rs`; SDK mục 5 |
| Profiler khung, thời gian GPU | Hoạt động | `FrameStats`, `ProfileLevel::GpuTimings`, `FrameReport`; profiler cửa sổ mới kiểm tay | `tests/headless.rs`, `src/offscreen/stats_tests.rs`; SDK "Profiler khung", "Cần kiểm tay" |
| Ngân sách tài nguyên, áp lực bộ nhớ | Hoạt động | Trần cứng `ResourceBudget`; `MemoryLedger` hợp tác | `tests/budget.rs`, `tests/resource_snapshot.rs`, `src/memory/tests.rs`; SDK mục 7, 7.1 |
| Clipboard | Hoạt động (native) | Chỉ văn bản UTF-8; `wasm32` không có clipboard hệ thống | `tests/headless_clipboard.rs`; SDK "Clipboard" |
| Bề mặt `PostMultiplied` | Một phần | Pass cuối `unpremultiply.wgsl`; mới kiểm trên texture đại diện, chưa xem trên cửa sổ thật | `src/gpu/window_msaa_tests.rs`, test trong `src/gpu/unpremultiply.rs`; `changes/WP-ALPHA.md` |
| Web (`wasm32`, E-W0, WP-WEB) | Experimental, mới thử trên Windows: khởi tạo và cảnh đầu trong Chrome, bản đồ và gỡ trong Edge | `platform::run_on_canvas` (WebGPU trên canvas), `platform::stop_on_canvas` (gỡ, mới thử trong Edge chạy ẩn); CI chỉ `cargo check`; `platform::run`, `OffscreenRenderer::new`, headless thời gian thật trả lỗi trên `wasm32` | job `wasm` của CI; SDK mục 9; ví dụ `web_canvas`, `web_map`; `changes/E-W0.md`, `changes/WP-WEB.md` |

## 7. Giữ tài liệu đúng

- `CODEMAP.md` và `CODEMAP.json` sinh bằng `python tools/generate_codemap.py`, kiểm bằng `--check`; không sửa tay. Thêm
  tệp dưới `src/gpu/` thì xếp nó vào bảng `FILE_GROUPS` của bộ sinh, nếu không bộ sinh dừng. Thêm module cấp cao thì
  thêm vào `MODULE_GROUPS` (test của bộ sinh đỏ nếu thiếu).
- Tài liệu này viết tay: đổi luồng khung, chủ sở hữu tài nguyên, ranh giới hay trạng thái tính năng thì sửa mục tương
  ứng trong cùng PR.
