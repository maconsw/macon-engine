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
| A1 | ADR 0017 7.5 và ADR 0015 QĐ-7, 1.6 bước 6: `R` phải là `SceneTarget` của `TargetPool` (WP-RT1). WP-RT1 chưa có trong mã (`resource/mod.rs:7-9`). "Xếp E-D3 trước WP-RT1 thì phải quay lại ADR 0015 trước khi mở PR." | `R` nằm riêng ở `gpu/retained.rs` (đúng brief "module riêng trong gpu/"), một chủ, mô tả bằng đúng các trường `TargetDesc` của QĐ-7 (cỡ, định dạng đích, 1 mẫu, usage `RENDER_ATTACHMENT | TEXTURE_BINDING | COPY_SRC`), sổ cái cache riêng `macon.scene_target` (QĐ-4 gạch "`R` có cache riêng"). WP-RT1 chuyển nó thành `TargetOwner::Scene` mà không đổi máy trạng thái. Không có PR nào được mở (không push). | Chủ dự án: chờ duyệt ngoại lệ (`R` riêng, di trú sang `TargetOwner::Scene` khi có WP-RT1) |
| A2 | ADR 7.5 (1) đòi "một dòng `GPU_TESTS`"; brief cấm đổi `.github`. | Test GPU đặt trong test đơn vị của crate (`src/offscreen/retained_tests.rs`, khoá GPU như các test offscreen khác); CI chạy chúng ở bước `cargo test -p macon-engine --lib`. Không thêm tệp `tests/`. | PM |
| A3 | `N` (chuỗi damage lớn) chưa có số; brief chỉ cho `T_partial = 25 %` tạm. | `N_LARGE_STREAK = 4` tạm (giữa lưới {1, 2, 4, 8} của QĐ-9.2), hằng nội bộ có comment "tạm tới E-D4", chỉ có hiệu lực khi cờ bật. | PM xác nhận |
| A4 | Lỗi scope OOM trong khung ghi `R` ⇒ `R` Cũ (QĐ-9.1). Nếu chính texture `R` không cấp được thì khung F kế lại lỗi. | Lỗi ghi vào `R` ĐÃ CÓ: đúng ADR (Cũ). Lỗi ở khung VỪA cấp `R` (lỗi cấp `R`, PM theo Codex ed3a-r1 #3): Vắng, chờ `RETRY_AFTER_FRAMES` khung (mục 4.1, 9.7). Đề xuất cho E-D5 (mọi OOM ⇒ Vắng) GIỮ là đề xuất. | Chủ dự án (sửa ADR nếu muốn) |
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
3. **Dựng instance** (`build_layer`, damage ghi như E-D1). Mọi phép kiểm chỗ đi qua MỘT hàm
   (`gpu/admit.rs`, `Accounting::admission`; sửa Codex ed3a-r1 #1, #2, mục 9.7): mỗi hình, mỗi glyph, atlas
   màu, texture viewport (và đích ở bước 2, texture của ứng dụng) xin chỗ với nhu cầu (byte GPU cố định,
   byte instance); kết quả {vừa, vừa sau khi thả `R`, không vừa}. Vừa sau khi thả ⇒ thả `R` TRƯỚC rồi
   tạo/giữ; không vừa ⇒ bỏ, và nếu `R` góp vào phần thiếu GPU thì thả `R` TRƯỚC khi bỏ (QĐ-9.1 "thả `R`
   trước khi bỏ bất kỳ primitive nào"); chỉ thiếu CPU thì giữ `R`. Vì vậy tổng không vượt trần lúc nào khi
   `R` còn, và primitive chỉ bị bỏ khi không vừa cả khi không có `R`. Sau khi dựng còn một kiểm cuối
   (lưới an toàn) qua cùng hàm.
4. **Damage** (`DamageTracker::finish`) ⇒ `a`, cờ "khung có bỏ primitive/atlas".
5. **Chọn đường** (`SceneMachine::select`, QĐ-9.2 nguyên văn; mục 4.2). `R` Vắng mà cần: (1) trần cứng
   `held + instance + bytes(R) ≤ max_gpu_bytes`; chỉ khi qua mới (2) `try_reserve(macon.scene_target,
   bytes(R))` với `min_bytes = bytes(R)` (QĐ-12.2); bị từ chối ở (1) hoặc (2) ⇒ đuổi mục rảnh pool viewport
   rồi hỏi lại (1)(2) một lần; vẫn từ chối ⇒ D `NoBudget`, `R` Vắng, `min_bytes` về 0, `held` không đổi,
   đếm `direct_no_budget_frames`.
6. **Encode**: D ⇒ pass lên đích `LoadOp::Clear` (đúng mã hôm nay). F ⇒ pass lên `R` `LoadOp::Clear`, rồi
   `copy_texture_to_texture(R → đích)` trong cùng encoder, một submit. Đích offscreen thêm usage
   `COPY_DST` CHỈ khi cờ bật (cờ tắt: descriptor y hệt).
7. **Kết thúc**: lỗi scope (validation/OOM) trong khung ghi `R` ĐÃ CÓ ⇒ Cũ; lỗi scope ở lần thử VỪA cấp
   `R` ⇒ lỗi cấp `R`: Vắng (thả texture, trả sổ), `RETRY_AFTER_FRAMES` khung muốn cấp `R` đi D `NoBudget`
   (hết chờ sớm khi `ResourceBudget` đổi); khung có bỏ primitive/atlas ⇒ Cũ; không thì F ⇒ Hợp lệ. Pool
   viewport `end_frame` sau submit như nay.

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
| Khung muốn cấp `R` trong thời gian chờ sau lỗi cấp `R` (`RETRY_AFTER_FRAMES` = 8, tạm tới E-D4) | Vắng, D `NoBudget`, đếm, không hỏi ngân sách | — | — |
| `ResourceBudget` đổi (trước khung) | Vắng, hết chờ (khung này được cấp) | không đổi | không đổi |
| Khung đi F, không lỗi, không bỏ | Hợp lệ (vừa cấp) | Hợp lệ | Hợp lệ |
| Khung đi P hoặc C, không lỗi, không bỏ (E-D3b) | — | — | Hợp lệ |
| Lỗi scope (validation, OOM) ở lần thử VỪA cấp `R` (lỗi cấp `R`; Vắng trước khung) | Vắng (thả texture, trả sổ), bắt đầu chờ | — | — |
| Lỗi scope (validation, OOM) trong khung ghi `R` đã có | — | Cũ | Cũ |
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
  `BackdropTakesDirect`; r2 (Codex ed3a-r1 #3): `KeepFailedAllocation` (lỗi cấp `R` vẫn giữ `R` Cũ),
  `RetryAllocationAtOnce` (không chờ sau lỗi cấp `R`).
- **Phép nhận chỗ** (r2, `gpu/admit/tests.rs`): ca tay; mô hình ngẫu nhiên 3.000 seed × 10 khung × 12 bước
  (ngân sách, phần giữ, `R`, instance ngẫu nhiên; bước hình/glyph/atlas/viewport/đích/kiểm cuối) với
  oracle viết thẳng từ bất biến, kiểm sau MỖI bước: nhận ⇔ vừa khi không có `R`; `R` bị thả ⇔ `R` góp vào
  phần thiếu GPU; nhật ký `Shed` đứng trước `Grant`/`Deny` của bước; tổng sau bước nhận không vượt trần
  khi `R` còn. Đột biến: `AdmitAfterCreate` (kiểm sau thay vì trước), `AdmitCountsScene` (bỏ
  `held_without_scene`), `ShedAfterDeny` (thả `R` sau khi bỏ).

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
- **Phép nhận chỗ** (r2, nhật ký `cfg(test)` `gpu::admit_log`: `Shed`, `Grant(item)`, `Deny(item)` theo thứ
  tự, kèm tổng GPU sau bước và đỉnh khi `R` còn): atlas màu chỉ vừa khi không có `R` ⇒ `Shed` trước
  `Grant(ColorAtlas)`, không glyph nào bị bỏ; hình bị bỏ ⇒ `Shed` trước `Deny(Rect)` đầu tiên; chữ dài bị cắt
  trước khi dàn ⇒ `Shed` trước `Deny(Glyph)` (ký tự bị cắt cũng xin chỗ); viewport không
  vừa kể cả khi thả ⇒ `Shed` trước `Deny(Viewport)`; texture viewport / texture của ứng dụng chỉ vừa khi
  không có `R` ⇒ `Shed` trước `Grant`; mọi ca: không bước nào được nhận mà tổng vượt trần. Mô hình GPU: 24
  hạt × 6 khung ngân sách ngẫu nhiên, bộ vẽ có `R` bỏ ĐÚNG những gì bộ vẽ cờ tắt bỏ (chẩn đoán, kết quả, ảnh
  bằng nhau). Ba đột biến nhận chỗ chạy lại các kịch bản GPU, mỗi cái làm ít nhất một kịch bản đỏ.
- **Lỗi cấp `R`** (r2): móc giả lỗi scope ở lần thử vừa cấp `R` ⇒ Vắng, sổ `held = min = 0`, 8 khung D
  `NoBudget` không cấp lại, khung thứ 9 F; đổi `ResourceBudget` khi đang chờ ⇒ cấp lại ngay.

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

## 9. Kết quả (E-D3a, 2026-12-15)

E-D3a xong; DỪNG chờ PM duyệt trước E-D3b. Không push, không PR.

### 9.1 Commit

| Commit | Nội dung |
|---|---|
| `a373272` Plan the persistent render target (E-D3) | Kế hoạch này |
| `fdb37a0` Add the pure scene target state machine | `gpu/retained/policy.rs`, `gpu/retained/tests.rs`, enum công khai + trường `FrameStats` |
| `bf6f470` Render offscreen frames through the scene target | `gpu/retained.rs`, tách `draw_layer` (dựng/encode/submit), nối vào `Gpu`/offscreen, sổ cái, test GPU |
| `55dac46` Document the scene target; regenerate the code map | `docs/SDK.md`, `docs/RELEASE_NOTES.md`, `CODEMAP` |
| (commit này) Record E-D3a results | Mục 9 |

Gộp so với mục 7 (10 commit dự kiến thành 5, kể cả kế hoạch và commit này): tách mã đi kèm test thành nhiều commit biên dịch được thì
phải dựng tay bản trung gian của nhiều tệp; giữ hai bước mã (máy thuần, rồi nối vào bộ vẽ). Bản trung gian
`fdb37a0` đã kiểm riêng trên home1 (mục 9.3). `CODEMAP` chỉ khớp ở `55dac46` trở đi.

### 9.2 Khác kế hoạch (đã kiểm bằng mã, có test)

1. **Cache `macon.scene_target` chỉ đăng ký khi cờ bật** (kế hoạch 3.4: đăng ký trong `attach_memory`).
   Rà diff thấy: đăng ký một cache `GpuLayer` trọng số 1 chia đôi hạn mức của `macon.viewport_pool`, kể cả
   ở bộ vẽ cửa sổ và offscreen cờ tắt, trái "cờ tắt y như trước". Nay: đăng ký khi bật; tắt cờ thì khung kế
   bỏ `R`, trả byte rồi hủy đăng ký. Test `retained_flag_off_changes_nothing` kiểm cache vắng mặt và hạn mức
   pool bằng cả hạn mức loại, trước và sau một lần bật/tắt.
2. **Mất device là sự kiện sườn lên**: phát `DeviceLost` một lần khi `GpuHealth` chuyển sang mất; khung đó
   cấp lại `R` (trên device đã mất, như mọi tài nguyên khác; bộ vẽ mới tạo lại tất cả). Phát mỗi khung thì
   `R` bị cấp/bỏ mỗi khung vô ích.
3. **Atlas đã xoá ở ĐẦU lần vẽ lại không làm `R` Cũ**: chỉ atlas đầy GIỮA khung (glyph thiếu) hoặc
   primitive bị bỏ làm `R` Cũ. Lần chạy đầu `ed3a-r1` đỏ đúng chỗ này (`retained_atlas_retry_reseeds`:
   lần vẽ lại đủ nội dung nhưng bị coi là Cũ); sửa trong `draw_frame`.
4. **Thang QĐ-4 trong `render_locked`**: pool rảnh → `R` → lấy lại byte texture đã huỷ. Cờ tắt thì thứ tự
   và số lần gọi y như trước (lấy lại texture vẫn chạy mỗi khi lúc đầu thiếu chỗ).
5. **Tạo/cập nhật texture của ứng dụng** thiếu ngân sách mà đang giữ `R` ⇒ bỏ `R` rồi thử lại một lần
   (`Gpu::with_texture_budget`; QĐ-4 "đuổi `R` trước khi từ chối"). r2: thay bằng xin chỗ qua phép nhận chỗ
   TRƯỚC khi gọi kho texture (mục 9.7); có test GPU cho `create_texture`.
6. Cửa sổ: `FrameStats::render_path = Some(Direct)`, `direct_reason = Some(Disabled)` mọi khung.

### 9.3 Lệnh thật và kết quả (home1, llvmpipe; mọi lượt `touch` worktree trước)

| Lượt | Lệnh | Kết quả |
|---|---|---|
| `ed3a-r1` | `cargo clippy --workspace --all-targets --locked -- -D warnings && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked retained -- --nocapture` | clippy sạch; 31 qua, 1 đỏ (`retained_atlas_retry_reseeds`, mục 9.2 (3)), 1 bỏ qua (bench) |
| `ed3a-perf1` | `frame_report overhead --software` ABBA (A = nhánh, B = `git archive 56c25a6`), rồi `cargo test --release ... retained_copy_cost -- --ignored --nocapture` | mục 9.5 |
| `ed3a-perf2` | như trên, BAAB, `--rounds 12` | nhiễu quá lớn, không dùng (mục 9.5) |
| `ed3a-perf3` | 12 cặp A/B xen kẽ (đảo thứ tự mỗi cặp), `--rounds 2` | mục 9.5 |
| `ed3a-gate1` | cổng mục 6 nguyên văn (fmt, clippy, doc, `MACON_REQUIRE_GPU=1 cargo test --workspace`, boundaries, unittest tools, codemap, user docs) | `REMOTE_EXIT=0`; lib 745 qua, 0 đỏ, 12 bỏ qua; mọi bộ test khác qua |
| `ed3a-c1check` | worktree tạm tại `fdb37a0`: `cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test -p macon-engine --lib --locked gpu::retained` | `REMOTE_EXIT=0`; clippy sạch; 17 qua, 0 đỏ |

Cục bộ (được phép): `cargo fmt --all`, `python tools/generate_codemap.py` rồi `--check`,
`python tools/check_boundaries.py`, `python tools/check_user_docs.py`: đều OK.

### 9.4 Kiểm chứng

- **Bảng 4.1** đúng như viết ở mục 4.1 (không đổi ô nào); mỗi ô có ca tay trong `gpu/retained/tests.rs`
  (`table_*`, `selector_branches`, `reserve_first_hook_matches_standard_order`).
- **Mô hình tham chiếu**: 3.000 chuỗi seed cố định (một phần tư chạy thứ tự "sổ trước"), 40–120 bước, so sau
  MỖI bước trạng thái, quyết định, byte `R`, `held`/`min_bytes` của sổ giả, bộ đếm, chuỗi lớn và THỨ TỰ lời
  gọi ngân sách. Độ phủ (`ed3a-r1`): F 119.248, P 5.502, C 5.331, D `Disabled` 49.512, D `NoBudget` 11.007,
  D `LargeDamageStreak` 5.977, D `Resizing` 7.902, cấp sau khi đuổi 6.375, sự kiện 36.189.
- **Đột biến** (14/14 bị bắt; chỗ bắt đầu tiên, `ed3a-r1`): `NoStaleOnDirect` (seed 0 bước 28, trạng thái),
  `PartialWhenStale` (seed 1 bước 54, quyết định P ≠ F), `NoReleaseOnDrop` (seed 0 bước 12, thiếu
  `Release`), `CopyBeforeValid` (seed 0 bước 28, khung D có chép), `NoStaleOnScopeError` (seed 0 bước 15),
  `NoStaleOnDropped` (seed 1 bước 6), `AllocateOnResize` (seed 0 bước 14), `LedgerBeforeHardNoRelease`
  (seed 3 bước 0, sổ giữ 128 byte khi Vắng), `NoRetryAfterEvict` (seed 0 bước 33), `StreakNeverResets`
  (seed 0 bước 13), `KeepOnDeviceLost` (seed 2 bước 2), `KeepOnQuotaDrop` (seed 0 bước 51), `KeepOnDisable`
  (seed 0 bước 12), `BackdropTakesDirect` (seed 0 bước 27).
- **Oracle ảnh F == D** (`retained_frames_equal_direct_frames`): 9 hạt × 18 khung của `damage::model::Scene`
  (đổi nội dung, di chuyển chữ, clip, màu trong suốt, chồng lấn, đổi thứ tự, segment, viewport, chữ), scale
  1 / 1,25 / 2, nền đục và trong suốt, xen đổi cỡ, 4 lần đổi màu xoá liên tiếp, tắt rồi bật cờ, một hạt ở
  mức `Off`: `max_channel_diff == Some(0)` mọi khung. Chuyển đường (`ed3a-r1`): F→F 85, D→F 28, F→D 21,
  D→D 2; lý do D gặp: `Resizing`, `LargeDamageStreak`, `Disabled`.
- **Sự kiện thật** (test GPU, đều qua ở `ed3a-gate1`): đổi cỡ ⇒ D `Resizing` rồi F; mất device ⇒ bỏ và trả
  sổ; hạn mức tụt (áp lực `Hidden`) qua `fit_memory` và ở đầu khung; trần cứng hẹp khi đang giữ `R` ⇒ bỏ
  `R` trong thang của `render`, không primitive nào bị bỏ; instance chỉ vừa khi không có `R` ⇒ bỏ `R` sau
  khi dựng; texture viewport chỉ vừa khi không có `R` ⇒ bỏ `R` trước khi tạo, viewport không bị bỏ; lỗi
  scope (móc test) ⇒ Cũ rồi F; atlas đầy ⇒ hai khung F trong một `render`, Hợp lệ; primitive bị bỏ vì
  ngân sách ⇒ `R` đã bị bỏ trước; tắt cờ ⇒ D `Disabled`, sổ nhận lại byte.
- **Thứ tự trần cứng/sổ** (ADR 7.5 (5)): `GpuLayer` đủ, `ResourceBudget` thiếu `bytes(R)` ⇒ D `NoBudget`,
  Vắng, `direct_no_budget_frames = 1`, `held = min_bytes = 0`, `H_GpuLayer = 0`, `gpu_bytes_held` bằng bộ
  vẽ cờ tắt, chẩn đoán bằng nhau; ép "sổ trước" cho cùng kết quả.

### 9.5 Số đo (home1, llvmpipe LLVM 15.0.7, 256 bit; máy dùng chung, nhiễu lớn)

**(a) Cờ tắt so với `main`** (`frame_report overhead --software`, lưới 60×200 = 12.000 ô; ms p50 của
`render`, bản release):

| Lượt | Thứ tự | Off A/B | Counters A/B | Timings A/B | GpuTimings A/B |
|---|---|---|---|---|---|
| `perf1` (8 vòng × 60 khung) | ABBA | 20,856 / 20,637 (+1,1 %) | 22,000 / 21,263 (+3,5 %) | 21,542 / 21,459 (+0,4 %) | 24,758 / 24,343 (+1,7 %) |
| `perf2` (12 vòng) | BAAB | 23,214 / 20,704 (+12,1 %) | 23,761 / 21,114 (+12,5 %) | 23,877 / 21,720 (+9,9 %) | 25,424 / 22,566 (+12,7 %) |
| `perf3` (12 cặp × 2 vòng) | xen kẽ | trung vị cặp −1,00 % | +1,44 % | −2,51 % | −0,78 % |

`perf2`: Off của CÙNG một bản dao động 19,7–23,7 ms giữa các lượt; hai lượt giữa (A3, A4) chậm cả bốn mức,
tức tải ngoài của home1, không phải mã (mức Off không chạm `R`). Kết luận dựa trên `perf3` (12 cặp, mỗi cặp
liền nhau, đảo thứ tự): trung vị chênh lệch p50 theo cặp ≤ +1,44 % ở mọi mức, trong ngân sách ≤ +2 %; dải
từng cặp −7,0 %..+8,6 %, nên độ phân giải của phép đo này cỡ ±2 %. Ảnh cờ tắt: golden không đổi, cổng qua.

**(c) Chi phí chép `R` → đích** (`retained_copy_cost`, release, 40 vòng ABBA, 6.000 hình, `Timings`):

| Cỡ | F (vẽ lên `R` + chép) p50 / p95 / p99 ms | D p50 / p95 / p99 ms | F − D p50 | `encode` p50 F / D |
|---|---|---|---|---|
| 1920×1080 | 19,210 / 19,575 / 19,652 | 16,683 / 16,919 / 17,070 | +2,53 ms (+15 %) | 2,585 / 2,572 ms |
| 800×600 | 15,443 / 15,526 / 15,528 | 14,098 / 14,180 / 14,310 | +1,35 ms (+9,5 %) | 2,554 / 2,561 ms |

Thời gian CPU phát lệnh (`encode`) như nhau; phần chênh là việc GPU (llvmpipe rasterize trên CPU): một lần
chép 8,3 MB / 1,9 MB. Đây là giá của F; chỉ P/C (E-D3b) mới bù lại. Chưa đo trên GPU thật (nợ #116).

**(d) Byte `R`**: `held(macon.scene_target) = min_bytes = scene_target_bytes = w × h × 4` (37×23: 3.404
byte) và `gpu_bytes_held` hơn bộ vẽ cờ tắt đúng chừng đó, mỗi khung trong 6 khung
(`retained_target_bytes_are_exact_in_the_ledger`).

**(e) Không cấp phát mỗi khung**: ở trạng thái ổn định `scene_targets_created` giữ 1 qua 6 khung; số buffer
instance mỗi khung của F bằng của D cùng list. Máy trạng thái chỉ dùng kiểu `Copy`; view của `R` lấy bằng
`clone` (tăng đếm tham chiếu, không cấp phát). KHÔNG đếm được cấp phát heap (allocator đếm cần `unsafe`,
bị cấm) và cấp phát bên trong wgpu khi encode lệnh chép: chưa kiểm.

**(b)** thuộc E-D3b.

### 9.6 Rủi ro, điều chưa kiểm, việc cho PM

- **A1**: chờ chủ dự án duyệt ngoại lệ (`R` riêng, di trú sang `TargetOwner::Scene` khi có WP-RT1). PM đã
  chuyển CHẶN 3 của Codex ed3a-r1 cho chủ dự án; WP này không sửa ADR.
- **A4**: lỗi ghi vào `R` đã có ⇒ Cũ (đúng ADR); lỗi ở lần thử vừa cấp `R` ⇒ Vắng + chờ (r2, mục 9.7).
  Đề xuất E-D5 (mọi OOM ⇒ Vắng) giữ là đề xuất. Chưa có test với OOM thật (móc test chỉ giả lỗi scope).
- ~~Atlas màu cùng tồn tại với `R` vượt trần~~: đã sửa ở r2 (mục 9.7, phép nhận chỗ duy nhất).
- **A5**: mức `Off` ⇒ `a = 1` mọi khung ⇒ sau 4 khung luôn D `LargeDamageStreak` (đã ghi trong `docs/SDK.md`).
- Nhánh texture của ứng dụng (9.2 (5)): r2 có test GPU cho `create_texture`; `update_texture` (không cấp GPU
  mới) chưa có test riêng.
- `N_LARGE_STREAK = 4`, `T_PARTIAL_PCT = 25`, `K_SCENE = 60`, `RETRY_AFTER_FRAMES = 8` vẫn tạm (A3), chờ E-D4.
- Không đo trên GPU thật; số (a) có độ phân giải cỡ ±2 % trên home1.

### 9.7 Vòng r2 (Codex ed3a-r1, 2026-12-15)

**Kiểm từng phát hiện bằng mã trước khi sửa**

| # | Phát hiện | Kiểm (mã r1) | Xử lý |
|---|---|---|---|
| CHẶN 1 | Atlas màu tạo khi `R` còn giữ | Đúng: `color_atlas_fits` không tính `R`, `R` chỉ bị thả ở kiểm sau khi dựng ⇒ atlas 4 MiB và `R` cùng tồn tại, tổng có thể vượt trần (r1 đã ghi ở 9.6) | Sửa: phép nhận chỗ duy nhất |
| CHẶN 2 | Bỏ hình trước khi xét thả `R` | Đúng về THỨ TỰ: `headroom` không tính `R` nên hình chỉ bị bỏ khi không vừa cả khi không có `R` (không có ca "bỏ trong khi thả `R` là đủ"), nhưng `R` bị thả SAU khi bỏ (ở kiểm sau khi dựng), trái QĐ-9.1 | Sửa: như trên |
| CHẶN 3 | `R` không là `SceneTarget` của `TargetPool` (A1) | Đúng; PM đã chuyển chủ dự án | Không sửa mã, không sửa ADR; A1 ghi "chờ duyệt ngoại lệ" |
| NÊN SỬA | Lỗi cấp `R` | Đúng: lỗi scope ở lần thử vừa cấp `R` ⇒ Cũ ⇒ khung kế lại F ghi vào chính `R` đó | Sửa: Vắng + chờ `RETRY_AFTER_FRAMES` |
| NHỎ | Khoảng trắng cuối dòng (dòng 194) | Đúng | Sửa ở `2456dd5` |

Tự rà thêm khi làm r2: chữ dài bị cắt TRƯỚC khi dàn (theo chỗ còn lại khi không có `R`) cũng là bỏ glyph, mà
r2 bản đầu vẫn cắt ngoài phép nhận chỗ (`R` không được thả trước). Sửa ở `eab8edc`; đối chứng: cây bỏ đúng sửa
này làm test mới đỏ (`ed3a-r2-final2`, "thiếu bước trong nhật ký [(Shed, …), (Grant(Frame), …)]": `R` chỉ bị
thả SAU khi đã cắt, ở một glyph chỉ vừa khi không có `R`).

**Commit** (trên `6669fe5`): `2456dd5` (khoảng trắng), `5433c60` Route every budget check through one admission,
`bb61bb9` Drop the scene target when its allocation fails, `41ecfd3` Document admission order; regenerate the
code map, `103b878` Read the scene target size once per admission (đường nóng của chữ), `eab8edc` Admit cut text
through the single admission, và commit ghi mục này.

**Thiết kế.** Một hàm thuần `Accounting::admission(held, scene, used_here, Demand { gpu, instance })` trả
{`Fits`, `FitsAfterShed`, `NoFit { scene_short }`}; `gpu/admit.rs` (`Admit`) là phần hành động duy nhất: vừa
sau khi thả ⇒ thả `R` rồi nhận; không vừa ⇒ thả `R` nếu `R` góp vào phần thiếu GPU, rồi bỏ. Mọi nơi đi qua
nó: hình, glyph (kể cả ký tự bị cắt), atlas màu, texture viewport, đích offscreen + buffer đọc về
(`render_locked`), texture của ứng dụng (`with_texture_budget`), kiểm cuối sau khi dựng (`choose_path`). Phép
kiểm trần của bộ chọn khi cấp `R` (`SceneRoom::hard_fits`) gọi cùng hàm với `scene = 0`. Đã xoá `headroom`,
`viewport_fits`, `scene_fits`, `color_atlas_fits`, `Gpu::shed_scene`, `Room`; còn `headroom_split` chỉ để tính số
ký tự tối đa trước khi dàn (ký tự vượt số đó vẫn xin chỗ qua `Admit` trước khi bị cắt).

Lỗi cấp `R`: cờ `fresh` (lần thử này vừa cấp `R`); `end_attempt(scope_error)` cuối mỗi lần thử: lỗi khi
`fresh` ⇒ thả texture, trả sổ, Vắng, `retry_in = RETRY_AFTER_FRAMES` (8, tạm tới E-D4); khung muốn cấp `R`
trong thời gian chờ ⇒ D `NoBudget`, đếm, không hỏi ngân sách; `ResourceBudget` đổi ⇒ hết chờ. Lỗi ghi vào `R`
đã có vẫn Cũ (ADR). Đề xuất A4 (mọi OOM ⇒ Vắng) giữ là đề xuất.

**Lệnh thật** (home1 qua `remote-check.sh`, `touch` trước mỗi lượt; cục bộ chỉ `cargo fmt --all`,
`generate_codemap.py` + `--check`, `check_boundaries.py`, `check_user_docs.py`, `git diff --check`: đều OK)

| Lượt | Cây | Lệnh | Kết quả |
|---|---|---|---|
| `ed3a-r2-c1` | cây làm việc (chưa commit) | `cargo clippy … -D warnings && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --nocapture` | clippy sạch; 760 qua, 1 đỏ: test viewport khẳng định sai "`R` phải bị thả" (bộ chọn cấp lại `R` hợp lệ sau khi viewport bị bỏ) ⇒ sửa test thành "`R` không Hợp lệ" |
| `ed3a-r2-gate1` | như trên | cổng mục 6 nguyên văn | đỏ ở ngưỡng độ phủ của mô hình GPU (chỉ 2 lần thả `R`: list đổi mỗi khung ⇒ D `LargeDamageStreak`); sửa mô hình (mỗi hạt một list cố định) |
| `ed3a-r2-gate2` | như trên | cổng nguyên văn | `REMOTE_EXIT=0`; lib 761 qua, 0 đỏ, 12 bỏ qua |
| `ed3a-r2-perf1` | như trên vs `git archive origin/main` | 12 cặp xen kẽ `frame_report overhead --software --rounds 2` | Off +4,38 % (mục dưới) |
| `ed3a-r2-perf2` | thêm `#[inline]`; A/HEAD r1/`main` | 12 vòng xoay 6 hoán vị | bị dừng sau 10 vòng đủ (giới hạn thời gian của lệnh nền); dùng 10 vòng |
| `ed3a-r2-perf3` | như trên vs `main` | 20 cặp ABBA | Off +3,00 % |
| `ed3a-r2-final1` | `103b878` | — | tôi dừng giữa chừng khi tìm ra lỗi cắt chữ; không dùng |
| `ed3a-r2-final2` | `5433c60`; `eab8edc`; `eab8edc` bỏ sửa cắt chữ; `main` | (1) `5433c60`: `cargo clippy --workspace --all-targets --locked -- -D warnings && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked`; (2) `eab8edc`: cổng nguyên văn; (3) `cargo test --lib -- --nocapture`; (4) đối chứng `retained_cut_text`; (5) 20 cặp ABBA | `REMOTE_EXIT=0`. (1) clippy sạch, 758 qua, 0 đỏ. (2) fmt, clippy, doc sạch; lib 762 qua, 0 đỏ, 12 bỏ qua, mọi bộ test khác qua; boundaries OK; unittest tools 282 OK; codemap khớp; user docs OK. (4) đỏ như mong đợi. (5) mục dưới |

**Kiểm chứng** (`ed3a-r2-final2`, `eab8edc`)

- Mô hình máy trạng thái (3.000 chuỗi, cập nhật thêm lỗi cấp `R`, chờ, đổi ngân sách): full 109.054, partial
  5.105, copy_only 4.898, disabled 49.377, no_budget 22.276, streak 5.924, resizing 7.835, retry_granted 6.006,
  events 36.199, lỗi cấp `R` 1.992, khung chờ 11.303, hết chờ do đổi ngân sách 731.
- Đột biến máy trạng thái: 16/16 bị bắt (14 cũ + `KeepFailedAllocation` seed 0 bước 27, `RetryAllocationAtOnce`
  seed 0 bước 28).
- Mô hình nhận chỗ (3.000 seed × 10 khung × 12 bước, oracle độc lập): vừa 191.866, vừa sau khi thả 15.775,
  thả rồi bỏ 6.458, bỏ mà giữ `R` (chỉ thiếu CPU hoặc `R` không góp) 145.901. Đột biến 3/3 bị bắt:
  `AdmitAfterCreate` (seed 0 khung 3 bước 1), `AdmitCountsScene` và `ShedAfterDeny` (seed 0 khung 0 bước 6).
- GPU: ba đột biến nhận chỗ chạy lại 4 kịch bản (atlas màu, hình bị bỏ, viewport bị bỏ, chữ bị cắt), mỗi đột
  biến làm ít nhất một kịch bản đỏ (`ShedAfterDeny` đỏ cả ở viewport lẫn chữ bị cắt). Mô hình GPU ngân sách
  ngẫu nhiên: khung hẹp bắt đầu với `R` 71, khung có bước bị bỏ 19, lần thả `R` 45; bộ vẽ có `R` bỏ đúng như
  bộ vẽ cờ tắt (chẩn đoán, kết quả, ảnh bằng nhau), không bước nào vượt trần.
- F == D từng byte (`retained_frames_equal_direct_frames`): chuyển đường F→F 85, D→F 28, F→D 21, D→D 2.
- Lỗi cấp `R` (móc `cfg(test)`): GPU `retained_allocation_failure_drops_and_waits` (8 khung D `NoBudget` rồi F;
  đổi ngân sách hết chờ); CPU `table_allocation_failure_drops_and_waits`, `table_budget_change_ends_the_wait`.

**Số đo cờ tắt** (`frame_report overhead --software --rounds 2`, lưới 12.000 ô, llvmpipe; chênh p50 `render`
theo cặp A/`main` liền nhau, thứ tự đảo mỗi cặp; ngân sách ≤ +2 %, KHÔNG nới)

| Lượt | Cặp | Off | Counters | Timings | GpuTimings |
|---|---|---|---|---|---|
| `perf1` (r2 trước `#[inline]`) | 12 | **+4,38 %** (dải −8,3..+11,5) | +5,20 % | +5,84 % | +3,27 % |
| `perf2` (thêm `#[inline]`) | 10 | +1,34 % (−13,8..+8,2) | +7,17 % | +0,87 % | +1,09 % |
| `perf3` (như trên) | 20 | **+3,00 %** (IQR −0,6..+7,3; dải −11,3..+14,8) | +0,61 % | +2,58 % | +0,17 % |
| `final2` (`eab8edc`, đọc byte `R` một lần mỗi phiên) | 20 | **+0,28 %** (IQR −2,4..+5,7; dải −12,0..+15,5) | +2,61 % (IQR −1,4..+5,7) | +2,15 % (IQR −0,0..+4,8) | +0,84 % (IQR −0,1..+5,6) |

Pha `encode` (CPU, từ `FrameReport` các mức `Timings`/`GpuTimings`) ở `final2`: +5,27 % / +1,69 % theo cặp,
A chậm hơn ở 20/20 và 19/20 cặp (trung vị 3,601 / 3,465 ms ở `Timings`, tức khoảng +0,14 ms mỗi khung). Ở
`perf2` (10 vòng), bản r1 (`2456dd5`) so với `main` cũng +4,59 % ở pha này, nên phần lớn có vẻ đã có từ r1
(tách dựng/encode); chưa tách được phần của r2.

Kết luận trung thực: mức Off ở lượt cuối (+0,28 %) nằm trong ngân sách, nhưng bốn lượt cho +4,38 / +1,34 /
+3,00 / +0,28 % với dải từng cặp ±12–15 %; Counters và Timings ở lượt cuối hơi vượt (+2,61 %, +2,15 %).
Phép đo trên home1 (máy dùng chung) không phân giải được ±2 %; KHÔNG khẳng định đạt ngân sách ở mọi mức.
Riêng pha `encode` cho thấy một chi phí CPU thật, nhỏ (~0,1 ms mỗi khung 12.000 ô) nhưng ổn định. Việc cho
PM: chấp nhận hay yêu cầu đo trên máy riêng/RTX (#116), hoặc tối ưu thêm đường glyph.

**Bác bỏ / ghi chú**

- CHẶN 2: chưa từng có ca "bỏ primitive trong khi thả `R` là đủ" ở r1 (mọi phép kiểm khi dựng đã bỏ qua
  `R`); lỗi thật là THỨ TỰ (thả sau khi bỏ) và tổng vượt trần trong lúc dựng, đã sửa.
- Bộ chọn có thể cấp lại `R` ngay sau khi một viewport bị bỏ trong cùng khung (byte đã trả đủ chỗ cho `R` ở
  kiểm của bộ chọn); đúng QĐ-9.2, không coi là lỗi (lần `gate1` test khẳng định sai, đã sửa test).

**Chưa kiểm**

- OOM thật (móc test chỉ giả lỗi scope); `update_texture` không có test riêng (không cấp GPU mới).
- Không đo trên GPU thật (#116); chưa tách chi phí `encode` của r1 và r2.
- Lượt `perf2` và `final1` bị dừng ở phía máy này; không kiểm được tiến trình trên home1 có dừng theo hay
  không (lệnh `ssh` trực tiếp bị từ chối), nên `perf3` có thể đã chạy chung vài phút với phần còn lại của
  `perf2`, và `final2` với phần còn lại của `final1`.
