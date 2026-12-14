# E-D3: render target bền vững `R` (kế hoạch)

ADR 0017 QĐ-9, QĐ-9.1, QĐ-9.2, QĐ-10, QĐ-11, QĐ-12.3, mục 7.5 hàng E-D3; ADR 0015 QĐ-3, QĐ-4, QĐ-7, QĐ-9.
Sau E-D1 (bản ghi damage), E-D2 (gộp vùng), WP-T1 (sổ tài nguyên), WP-T2 (kho texture), WP-ALPHA
(premultiplied). Tài liệu này là BƯỚC 1 của SDD: kế hoạch, chưa có mã. Mục 9 ghi kết quả khi làm xong.

## 0. Quyết định đã có, không đổi trong WP này

- E-D2 dùng `<=` và `damage_px_merged`; K = 8, ngưỡng gộp 25 %, trần 32 vùng là giá trị TẠM tới E-D4
  (chủ dự án, 2026-12-14, issue #111). Không đổi.
- `a` của QĐ-9 = `damage_px_merged / (rộng × cao vật lý)`; mọi kích hoạt toàn khung của QĐ-8 cho `a = 1`.
- QĐ-11 / Q2 (a): damage rỗng VẪN present (đường C chép `R`), không bỏ present.
- Cờ damage rendering MẶC ĐỊNH TẮT. Cờ tắt ⇒ đường D, hành vi và ảnh y hệt hôm nay; golden không đổi.
- Cửa sổ chưa có cờ (`WindowConfig::with_damage_rendering` thuộc E-D4, QĐ-11). E-D3 chỉ mở `R` qua
  `OffscreenConfig::with_retained_target` (QĐ-9.2 cuối, QĐ-11). Đường cửa sổ luôn đi D như hôm nay.
- Không làm: backdrop/blur/glass (WP-SCENE/WP-BACKDROP), E-D4 (ngưỡng đo), E-D5 (khôi phục surface).

## 1. Chia WP: E-D3a rồi E-D3b

Kế hoạch đầy đủ quá lớn cho một PR, vì hai lý do đo được trong mã:

1. Damage hôm nay được tính TRONG lúc dựng instance (`gpu/draw.rs`, `DamageTracker` nhận biên quad khi
   `add_list` dựng). Muốn đường P đạt ngân sách (b) (CPU phát lệnh của P ≤ 50 % của F khi `a ≤ 5 %`) thì P
   không được dựng instance của nhánh không đổi nằm ngoài vùng hỏng (ADR QĐ-9 "chỉ primitive cắt vùng hỏng
   mới phải dựng instance"). Việc đó đòi tách lượt dựng thành "lượt damage" (bỏ qua nhánh dùng lại) và
   "lượt dựng theo vùng" (dựng nhánh hoãn khi biên cũ của nó cắt vùng hỏng), giữ đúng thứ tự vẽ. Đây là
   thay đổi lớn ở `gpu/draw.rs` (làn L-DRAW), tách riêng thì review được.
2. Máy trạng thái `R`, sổ cái, trần cứng, F/D, chép và oracle F == D đã đủ một PR (ADR ước lượng E-D3 là
   3 ngày-agent), và là nền P/C dùng lại nguyên.

| WP | Nội dung | Khi xong |
|---|---|---|
| **E-D3a** (WP này) | Texture `R`; máy trạng thái Vắng/Cũ/Hợp lệ với MỌI sự kiện QĐ-9.1; bộ chọn đường QĐ-9.2 ĐẦY ĐỦ (thuần, có cả nhánh P/C và backdrop `b` để chừa cho WP-SCENE) nhưng bộ thực thi chỉ có D và F; chép `R` → đích bằng `copy_texture_to_texture`; trần cứng rồi sổ cái; thả `R` trước khi bỏ primitive; ledger `GpuLayer`; chẩn đoán; mô hình tham chiếu ngẫu nhiên + đột biến; oracle ảnh F == D trên lavapipe; số đo (a), (c), (d), (e) | DỪNG để PM duyệt |
| **E-D3b** | P (vùng lên `R`, `LoadOp::Load`, quad màu xoá không trộn, scissor = vùng ∩ clip) và C (chỉ chép); lượt dựng hoãn nhánh không đổi; pass blit 1:1 khi đích không có `COPY_DST`/khác định dạng; `present_with_damage` (chỉ khi có cửa sổ, E-D4); oracle P/C == D; bench (b) | sau khi PM duyệt E-D3a |

Bộ chọn có tham số năng lực `PathCaps { partial, copy_only }` của bộ thực thi (cùng kiểu với cổng MSAA
của QĐ-10: không có năng lực thì `a > 0` vẽ toàn khung). E-D3a đặt cả hai `false` nên mọi khung mà QĐ-9.2
cho P hay C đi F (đúng ảnh, `R` Hợp lệ); E-D3b bật lên. Mô hình tham chiếu chạy cả hai giá trị.

## 2. Mâu thuẫn và chỗ ADR không nói (nêu, không chặn)

| # | Chỗ | Cách xử lý ở E-D3a | Ai quyết |
|---|---|---|---|
| A1 | ADR 0017 7.5 và ADR 0015 QĐ-7, 1.6 bước 6: `R` phải là `SceneTarget` của `TargetPool` (WP-RT1). WP-RT1 chưa có trong mã (`resource/mod.rs:7-9`). "Xếp E-D3 trước WP-RT1 thì phải quay lại ADR 0015 trước khi mở PR." | `R` nằm riêng ở `gpu/retained.rs` (đúng brief "module riêng trong gpu/"), một chủ, mô tả bằng đúng các trường `TargetDesc` của QĐ-7 (cỡ, định dạng đích, 1 mẫu, usage `RENDER_ATTACHMENT | TEXTURE_BINDING | COPY_SRC`), sổ cái cache riêng `macon.scene_target` (QĐ-4 gạch "`R` có cache riêng"). WP-RT1 chuyển nó thành `TargetOwner::Scene` mà không đổi máy trạng thái. Không có PR nào được mở (không push). | PM/chủ dự án: quay lại ADR 0015 trước PR |
| A2 | ADR 7.5 (1) đòi "một dòng `GPU_TESTS`"; brief cấm đổi `.github`. | Test GPU đặt trong test đơn vị của crate (`src/offscreen/retained_tests.rs`, khoá GPU như các test offscreen khác); CI chạy chúng ở bước `cargo test -p macon-engine --lib`. Không thêm tệp `tests/`. | PM |
| A3 | `N` (chuỗi damage lớn) chưa có số; brief chỉ cho `T_partial = 25 %` tạm. | `N_LARGE_STREAK = 4` tạm (giữa lưới {1, 2, 4, 8} của QĐ-9.2), hằng nội bộ có comment "tạm tới E-D4", chỉ có hiệu lực khi cờ bật. | PM xác nhận |
| A4 | Lỗi scope OOM trong khung ghi `R` ⇒ `R` Cũ (QĐ-9.1). Nếu chính texture `R` không cấp được thì khung F kế lại lỗi. | Làm đúng ADR (Cũ). Ghi rủi ro ở mục 9; đề xuất cho E-D5: OOM ⇒ Vắng. | Chủ dự án (sửa ADR nếu muốn) |
| A5 | Mức đo `Off` không tính damage (E-D1). | `a` không biết ⇒ coi `a = 1` (toàn khung). Cờ bật ở `Off` vẫn đúng ảnh, chỉ không có lợi ích. | — |
| A6 | Offscreen vẽ lại một lần khi atlas đầy giữa khung. | Mỗi lần vẽ là một "khung" của máy trạng thái: lần đầu có bỏ glyph ⇒ `R` Cũ, lần vẽ lại đi F. | — |
| A7 | `direct_no_budget_frames`: ADR đặt ở `MemoryStats`; sổ của `OffscreenRenderer` độc lập không đọc được từ ngoài. | Đếm ở `MemoryStats` (đúng ADR) VÀ ở `ResourceStats` (đọc được từ offscreen). | — |

## 3. Thiết kế

### 3.1 Module (mã mới ở module riêng, va chạm ít với L-DRAW)

| Tệp | Nội dung |
|---|---|
| `gpu/retained/policy.rs` (mới, thuần, không `wgpu`) | `SceneState`, `SceneEvent`, `FrameInput`, `PathCaps`, `Decision`, trait `SceneBudget` (trần cứng, sổ cái, đuổi, trả), `SceneMachine` (trạng thái, cỡ/định dạng, chuỗi damage lớn, lịch sử pass đọc cảnh `K_SCENE`, bộ đếm), hằng tạm `T_PARTIAL_PCT = 25`, `N_LARGE_STREAK = 4`, `K_SCENE = 60`; hook đột biến `cfg(test)` |
| `gpu/retained.rs` (mới) | `Retained`: `SceneMachine` + texture `R` (`SceneTexture`: texture, view, cỡ, byte) + `CacheLink` `macon.scene_target`; tạo/thả texture theo `Decision`; chép `R` → đích; cài `SceneBudget` trên `Gpu` |
| `gpu/retained/tests.rs` (mới) | Bảng QĐ-9.1/9.2, mô hình tham chiếu ngẫu nhiên, đột biến (CPU, không GPU) |
| `offscreen/retained_tests.rs` (mới) | Test GPU: oracle ảnh, sự kiện thật, sổ cái, thứ tự trần cứng/sổ, bench `#[ignore]` |
| `gpu/draw.rs` (sửa vừa) | Tách `draw_layer` thành `build_layer` + `encode_layer(target, load)`; `Gpu::draw_frame` (dựng → damage → chọn đường → encode lên đích hoặc `R` + chép). `Gpu::draw` giữ chữ ký, là đường D (cửa sổ, `PostMultiplied`) |
| `gpu/context.rs`, `offscreen.rs`, `profile.rs`, `resource/mod.rs`, `memory/mod.rs` (sửa nhỏ) | Nối `Retained` vào `Gpu`; cờ offscreen; chẩn đoán; `CacheLink::{set_min_bytes, note_direct_no_budget}` |

`check_boundaries`: không module mới ngoài `gpu`/`offscreen`; `policy.rs` không dùng `wgpu`.

### 3.2 API công khai (cộng thêm; mọi struct/enum đã hoặc mới `#[non_exhaustive]`)

```rust
// offscreen
pub struct OffscreenConfig { .., pub retained_target: bool }   // mặc định false
impl OffscreenConfig { pub const fn with_retained_target(self, yes: bool) -> Self; }
// profile (ADR 0017 mục 4; SceneTargetState thêm cho "trạng thái R" của brief)
#[non_exhaustive] pub enum RenderPath { #[default] Direct, RetainedFull, RetainedPartial, RetainedCopyOnly }
#[non_exhaustive] pub enum DirectReason { Disabled, NoBudget, LargeDamageStreak, Resizing }
#[non_exhaustive] pub enum SceneTargetState { #[default] Absent, Stale, Valid }
pub struct FrameStats { ..,
    pub render_path: Option<RenderPath>,        // None: lần thử không vẽ hoặc mức Off
    pub direct_reason: Option<DirectReason>,    // Some chỉ khi render_path == Some(Direct)
    pub damage_fraction: f32,                   // a (chẩn đoán; bộ chọn so số nguyên chính xác)
    pub scene_target: SceneTargetState,         // trạng thái R SAU lần thử
    pub scene_target_bytes: u64,                // byte R đang giữ sau lần thử
}
// resource::ResourceStats (cộng dồn từ khi tạo bộ vẽ, trừ byte)
pub scene_target_bytes: u64, pub scene_targets_created: u64,
pub scene_seeds: u64,               // số khung F (gieo lại R)
pub scene_copies: u64,              // số lần chép R → đích
pub direct_no_budget_frames: u64,
// memory::MemoryStats (ADR 0017 mục 4)
pub direct_no_budget_frames: u64,
```

### 3.3 Một khung có cờ bật (offscreen `render`)

1. **Sự kiện trước khung** (đưa vào máy, theo thứ tự): mất device (`GpuHealth`) ⇒ Vắng; cờ tắt ∧ không pass
   đọc cảnh trong `K_SCENE` khung ⇒ Vắng; hạn mức `macon.scene_target` < `bytes(R)` ⇒ Vắng. Cỡ khung khác cỡ
   khung trước ⇒ "khung đổi cỡ": `R` (nếu có) Vắng và khung này không cấp `R`.
2. **Trần cứng của đích + buffer đọc về** (`render_locked`): `gpu_bytes_held` gồm byte `R`. Thiếu thì
   thang QĐ-4: thả mục rảnh pool viewport → thả `R` (sự kiện "trần cứng") → trả byte texture đã huỷ → còn
   thiếu thì `Error::Budget` như nay.
3. **Dựng instance** (`build_layer`, damage ghi như E-D1). Phép kiểm chỗ trong lúc dựng (`headroom`,
   `viewport_fits`, `color_atlas_fits`) KHÔNG tính byte `R`: `R` coi như thả được. Trước khi cấp texture GPU
   trong lúc dựng (texture viewport; atlas màu chưa có) mà chỉ vừa khi không có `R` ⇒ thả `R` trước
   (QĐ-9.1 "thả `R` trước khi bỏ bất kỳ primitive nào"). Sau khi dựng, nếu byte giữ + instance + `R` vượt
   trần ⇒ thả `R`. Vì vậy primitive chỉ bị bỏ khi không vừa cả khi không có `R`.
4. **Damage** (`DamageTracker::finish`) ⇒ `a`, cờ "khung có bỏ primitive/atlas".
5. **Chọn đường** (`SceneMachine::select`, QĐ-9.2 nguyên văn; mục 4.2). `R` Vắng mà cần: (1) trần cứng
   `held + instance + bytes(R) ≤ max_gpu_bytes`; chỉ khi qua mới (2) `try_reserve(macon.scene_target,
   bytes(R))` với `min_bytes = bytes(R)` (QĐ-12.2); bị từ chối ở (1) hoặc (2) ⇒ đuổi mục rảnh pool viewport
   rồi hỏi lại (1)(2) một lần; vẫn từ chối ⇒ D `NoBudget`, `R` Vắng, `min_bytes` về 0, `held` không đổi,
   đếm `direct_no_budget_frames`.
6. **Encode**: D ⇒ pass lên đích `LoadOp::Clear` (đúng mã hôm nay). F ⇒ pass lên `R` `LoadOp::Clear`, rồi
   `copy_texture_to_texture(R → đích)` trong cùng encoder, một submit. Đích offscreen thêm usage
   `COPY_DST` CHỈ khi cờ bật (cờ tắt: descriptor y hệt).
7. **Kết thúc**: lỗi scope (validation/OOM) trong khung ghi `R` ⇒ Cũ; khung có bỏ primitive/atlas ⇒ Cũ;
   không thì F ⇒ Hợp lệ. Pool viewport `end_frame` sau submit như nay.

Cờ tắt: bước 1 thả `R` nếu có (không bao giờ có), bước 5 trả D `Disabled` ngay, bước 6 y hệt hôm nay.
Không texture, không đăng ký thêm byte, không đổi descriptor đích. Thứ tự thay đổi duy nhất so với hôm nay:
`damage.finish` chạy trước submit (không đổi kết quả nào; số đo (a) kiểm chi phí).

### 3.4 Sổ cái và trần cứng

- Cache `macon.scene_target` (`GpuLayer`, weight 1) đăng ký cùng `macon.viewport_pool` trong
  `Gpu::attach_memory`. `min_bytes` = `bytes(R)` khi giữ `R`, 0 khi Vắng (API nội bộ `set_min_bytes`).
- `bytes(R) = w × h × 4` (định dạng 4 B/px; offscreen `Rgba8UnormSrgb`). Cộng vào `gpu_bytes_held`.
- Thả `R` ở mọi đường (sự kiện, đổi sổ, drop bộ vẽ): thả texture rồi `release(bytes(R))`, `min_bytes = 0`.
- Ép thứ tự "đặt trước sổ cái rồi mới kiểm trần" (móc test, ADR 7.5 (5)): trần từ chối ⇒ `release` ngay
  trong cùng lần xử lý; kết quả phải giống thứ tự chuẩn.

## 4. Máy trạng thái

### 4.1 Bảng trạng thái × sự kiện → trạng thái (QĐ-9.1)

"—": không thể xảy ra ở trạng thái đó (khung không ghi `R`). Mọi chuyển về Vắng thả texture và `release`.

| Sự kiện | Vắng | Cũ | Hợp lệ |
|---|---|---|---|
| Đổi cỡ vật lý (khung có đổi cỡ) | Vắng, khung D `Resizing` | Vắng, D `Resizing` | Vắng, D `Resizing` |
| Đổi định dạng đích | Vắng | Vắng | Vắng |
| Mất device | Vắng | Vắng | Vắng |
| Hạn mức `GpuLayer` của `R` < `bytes(R)` | Vắng | Vắng | Vắng |
| Trần cứng thiếu chỗ (thang, trước khi bỏ primitive) | Vắng | Vắng | Vắng |
| Tắt cờ ∧ không pass đọc cảnh trong `K_SCENE` khung | Vắng | Vắng | Vắng |
| Tắt cờ ∧ còn pass đọc cảnh (chỉ WP-SCENE) | Vắng | Cũ | Hợp lệ (giữ) |
| Khung đi D (cờ bật: chuỗi lớn; hoặc cờ tắt khi `R` còn giữ vì `K_SCENE`) | Vắng | Cũ | Cũ |
| Cấp `R` bị từ chối (trần cứng hoặc sổ, sau đuổi + hỏi lại) | Vắng, D `NoBudget`, đếm | — | — |
| Khung đi F, không lỗi, không bỏ | Hợp lệ (vừa cấp) | Hợp lệ | Hợp lệ |
| Khung đi P hoặc C, không lỗi, không bỏ (E-D3b) | — | — | Hợp lệ |
| Lỗi scope (validation, OOM) trong khung ghi `R` | — | Cũ | Cũ |
| Khung ghi `R` có primitive bị bỏ hoặc `NeedsRetry(AtlasReset)` | — | Cũ | Cũ |
| Bề mặt mất/lỗi thời (không đổi cỡ/định dạng; E-D5) | Vắng | Cũ | Hợp lệ |
| Đổi theme, màu xoá, scale, thế hệ chữ | không đổi; `a = 1` ⇒ F (hoặc D khi chuỗi tới `N`) | | |

Bất biến (kiểm sau MỌI sự kiện): `state ≠ Vắng ⇔ có texture ⇔ held(macon.scene_target) = bytes(R)`;
Vắng ⇒ `held = 0`, `min_bytes = 0`; P/C chỉ khi `R` Hợp lệ TRƯỚC khung; chép chỉ khi `R` Hợp lệ lúc chép
(F: sau pass ghi trong cùng encoder).

### 4.2 Bộ chọn (QĐ-9.2, nguyên văn; `caps` của mục 1)

```
b ← khung có pass đọc cảnh (E-D3: luôn false; giữ để WP-SCENE dùng)
nếu cờ tắt và không b                → D Disabled
a ← kích hoạt toàn khung hoặc mức Off ⇒ 1; b ∧ a > 0 ⇒ 1
chuỗi_lớn ← a ≥ T_partial ? chuỗi_lớn + 1 : 0          (T_partial = 25 % tạm; so số nguyên: px·100 ≥ 25·w·h)
nếu chuỗi_lớn ≥ N và không b          → D LargeDamageStreak
nếu R Vắng:
    khung đổi cỡ                       → D Resizing
    (1) trần cứng, (2) sổ; từ chối ⇒ đuổi + hỏi lại một lần; vẫn từ chối → D NoBudget
    cấp                                → F
nếu R Cũ                              → F
nếu cờ tắt (khi đó b)                 → F
nếu a ≥ T_partial                     → F
nếu a = 0                             → C nếu caps.copy_only, ngược lại F
nếu MSAA bật hoặc không caps.partial  → F
                                      → P
```

## 5. Kiểm chứng (E-D3a)

### 5.1 CPU (không GPU), `gpu/retained/tests.rs`

- **Bảng**: mỗi ô của bảng 4.1 và mỗi nhánh của 4.2 có một ca viết tay (kỳ vọng tính tay).
- **Mô hình tham chiếu ngẫu nhiên**: oracle ĐỘC LẬP viết thẳng từ bảng ADR (match `(trạng thái, sự kiện)`,
  không dùng chung mã với `SceneMachine` ngoài kiểu đầu vào), ngân sách giả có kịch bản (trần cứng
  đúng/sai, sổ cấp/từ chối, cấp sau đuổi) và sổ giả đếm `held`, ghi THỨ TỰ lời gọi. ≥ 3.000 chuỗi seed cố
  định (xorshift), mỗi chuỗi 40–120 sự kiện: khung (cờ, cỡ, `a` gồm 0 / dưới / đúng / trên `T_partial` / 1,
  `b`, MSAA, bỏ primitive, lỗi scope, caps), mất device, đổi định dạng, hạn mức tụt, trần cứng, tắt/bật cờ,
  bề mặt mất. Sau MỖI sự kiện so: trạng thái, đường, lý do D, `held`, `min_bytes`, bộ đếm, chuỗi lớn, có
  chép không; và bất biến 4.1 (P/C chỉ khi Hợp lệ trước khung; chép chỉ khi Hợp lệ; trần cứng gọi trước
  sổ; trần từ chối thì sổ không giữ thêm byte nào). Độ phủ nhánh in ra và đòi > 0 cho mọi đường/lý do.
- **Đột biến** (hook `cfg(test)` theo luồng, mỗi cái phải làm mô hình đỏ; ≥ 8):
  `NoStaleOnDirect` (bỏ vô hiệu khi đi D), `PartialWhenStale` (đi P/C khi `R` Cũ), `NoReleaseOnDrop`
  (không trả sổ khi bỏ `R`), `CopyBeforeValid` (chép khi `R` chưa hợp lệ: khung D vẫn chép), 
  `NoStaleOnScopeError`, `NoStaleOnDropped`, `AllocateOnResize`, `LedgerBeforeHardNoRelease`,
  `NoRetryAfterEvict`, `StreakNeverResets`, `KeepOnDeviceLost`, `KeepOnQuotaDrop`, `KeepOnDisable`,
  `BackdropTakesDirect`.

### 5.2 GPU (lavapipe), `offscreen/retained_tests.rs`

- **Oracle ảnh**: chuỗi khung ngẫu nhiên của `damage::model::Scene` (đổi nội dung, di chuyển, clip, trong
  suốt, chồng lấn, đổi thứ tự, segment), nhiều seed, scale 1 / 1,25 / 2, nền đục và trong suốt; mỗi khung vẽ
  bằng bộ vẽ cờ bật và bộ vẽ cờ tắt: `max_channel_diff == Some(0)`. Xen khung đổi cỡ, đổi màu xoá, khung ép
  D (móc test), khung ngân sách hẹp. Đếm và đòi đủ chuyển D→F, F→F, F→D, D→F.
- **Cờ tắt**: `render_path = Some(Direct)`, `direct_reason = Some(Disabled)`, không `R`, `scene_*` = 0,
  `gpu_bytes_held` và ảnh bằng bộ vẽ không đụng cờ.
- **Sự kiện thật**: đổi cỡ ⇒ D `Resizing` rồi F; mất device (móc test ghi `GpuHealth`) ⇒ Vắng, sổ trả byte;
  hạn mức tụt (áp lực/hồ sơ trên sổ gắn vào) ⇒ Vắng; trần cứng hẹp ⇒ `R` bị thả, primitive KHÔNG bị bỏ khi
  vừa không có `R`; lỗi scope (móc test) ⇒ Cũ, khung kế F; primitive bị bỏ (ngân sách) ⇒ Cũ, khung kế F.
- **Sổ cái**: `held(macon.scene_target) = w × h × 4 = scene_target_bytes`; `gpu_bytes_held` tăng đúng
  `bytes(R)`; `GpuLayer < bytes(R)` ⇒ mọi khung D `NoBudget`, `direct_no_budget_frames` +1 mỗi khung, ảnh
  bằng oracle; nâng hồ sơ ⇒ khung kế F.
- **Thứ tự trần cứng/sổ** (ADR 7.5 (5)): `GpuLayer` đủ, `ResourceBudget` thiếu `bytes(R)` ⇒ D, Vắng, đếm,
  `held`, `H_GpuLayer`, `gpu_bytes_held` không tăng; ép thứ tự sổ trước ⇒ cùng kết quả (đã `release`).
- **Ổn định** (e): ở trạng thái ổn định `scene_targets_created` không tăng, `buffers_created` mỗi khung
  bằng đường D cùng list. (Không đếm được cấp phát heap vì `forbid(unsafe)` cấm allocator đếm; phần máy
  trạng thái chỉ dùng kiểu `Copy`, không `Vec`.)

### 5.3 Số đo (home1, lavapipe; RTX là nợ #116)

| Mục | Cách đo |
|---|---|
| (a) cờ tắt so với `main` | `frame_report overhead --software` (bench khung có sẵn, lưới 12.000 ô), bản `main` (`git archive` của `56c25a6`) và nhánh, ABBA, so p50 từng mức; ngân sách ≤ +2 % p50; ghi số thật kể cả nhiễu |
| (c) chi phí chép | bench `#[ignore]` (release): cùng khung đi D và đi F ở 1920×1080 và 800×600, thời gian `render` p50/p95/p99, `encode_ns`, GPU (timestamp nếu có); F − D ≈ pass lên `R` + chép |
| (d) byte `R` | test (5.2 Sổ cái), chính xác |
| (e) không cấp phát mỗi khung | bộ đếm (5.2 Ổn định) |
| (b) P ≤ 50 % F | E-D3b |

## 6. Cổng (home1, qua `remote-check.sh`, tên lượt duy nhất)

`cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings &&
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test
--workspace --locked && python3 tools/check_boundaries.py && python3 -m unittest discover -s tools -p
"test_*.py" && python3 tools/generate_codemap.py --check && python3 tools/check_user_docs.py`

## 7. Commit dự kiến (nhỏ, mỗi commit một ý)

1. Plan the persistent render target (E-D3)
2. Add the pure scene target state machine
3. Add the scene target reference model and mutants
4. Split layer drawing into build and encode
5. Add the scene target cache to the memory ledger
6. Render offscreen frames through the scene target
7. Report render path and scene target stats
8. Add GPU oracle tests for the scene target
9. Document the scene target; regenerate the code map
10. Record E-D3a results

## 8. E-D3b (phác, sau khi PM duyệt)

- `build_layer` hai lượt: lượt damage bỏ qua nhánh dùng lại (ghi chỗ hoãn: con trỏ, clip, biên cũ, vị trí
  trong thứ tự lượt vẽ); lượt dựng theo vùng chỉ dựng chỗ hoãn có biên cũ cắt vùng hỏng; F/D dựng mọi chỗ
  hoãn theo đúng thứ tự (ảnh F == D giữ nguyên).
- P: pass `LoadOp::Load` trên `R`; mỗi vùng: scissor = vùng, quad màu xoá bằng pipeline không trộn
  (`gpu/pipeline.rs`), rồi các lượt vẽ cắt vùng với scissor = vùng ∩ clip. C: chỉ chép.
- Blit 1:1 (`blit.wgsl` của viewport) khi đích không có `COPY_DST` hoặc khác định dạng; test bằng móc ép.
- Oracle P/C == D; bench (b) p50/p95/p99 CPU phát lệnh P vs F, `a ≤ 5 %`, 1920×1080 và 800×600.

## 9. Kết quả

(Điền khi làm xong E-D3a.)
