# E-D3: render target bền vững `R` (kế hoạch)

ADR 0017 QĐ-9, QĐ-9.1, QĐ-9.2, QĐ-10, QĐ-11, QĐ-12.3, mục 7.5 hàng E-D3; ADR 0015 QĐ-3, QĐ-4, QĐ-7, QĐ-9.
Sau E-D1 (bản ghi damage), E-D2 (gộp vùng), WP-T1 (sổ tài nguyên), WP-T2 (kho texture), WP-ALPHA
(premultiplied). Tài liệu này là BƯỚC 1 của SDD: kế hoạch, chưa có mã. Mục 9 ghi kết quả khi làm xong.

## 0. Quyết định đã có, không đổi trong WP này

- E-D2 dùng `<=` và `damage_px_merged`; K = 8, ngưỡng gộp 25 %, trần 32 vùng (chủ dự án,
  2026-12-14, issue #111, khi đó cả ba là giá trị TẠM tới E-D4). Không đổi trong WP này. Cập nhật 2026-12-20:
  K = 8 và trần 32 vùng đã chốt (ADR 0017 QĐ-8); chỉ ngưỡng gộp 25 % còn tạm.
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
| A1 | ADR 0017 7.5 và ADR 0015 QĐ-7, 1.6 bước 6: `R` phải là `SceneTarget` của `TargetPool` (WP-RT1). WP-RT1 chưa có trong mã (`resource/mod.rs:7-9`). "Xếp E-D3 trước WP-RT1 thì phải quay lại ADR 0015 trước khi mở PR." | `R` nằm riêng ở `gpu/retained.rs` (đúng brief "module riêng trong gpu/"), một chủ, mô tả bằng đúng các trường `TargetDesc` của QĐ-7 (cỡ, định dạng đích, 1 mẫu, usage `RENDER_ATTACHMENT | TEXTURE_BINDING | COPY_SRC`), sổ cái cache riêng `macon.scene_target` (QĐ-4 gạch "`R` có cache riêng"). WP-RT1 chuyển nó thành `TargetOwner::Scene` mà không đổi máy trạng thái. Không có PR nào được mở (không push). | Chủ dự án: **ĐÃ duyệt có điều kiện** 2026-12-15. Ngoại lệ ghi ở ADR 0015 QĐ-7 ("Ngoại lệ tạm thời E-D3a"): BẮT BUỘC chuyển `R` thành `TargetOwner::Scene` của `TargetPool` + `FramePlan` trong WP-RT1; cấm duy trì hai hệ thống quản lý render target; đóng khi WP-RT1 merge |
| A2 | ADR 7.5 (1) đòi "một dòng `GPU_TESTS`"; brief cấm đổi `.github`. | Test GPU đặt trong test đơn vị của crate (`src/offscreen/retained_tests.rs`, khoá GPU như các test offscreen khác); CI chạy chúng ở bước `cargo test -p macon-engine --lib`. Không thêm tệp `tests/`. | PM |
| A3 | `N` (chuỗi damage lớn) chưa có số; brief chỉ cho `T_partial = 25 %` tạm. | `N_LARGE_STREAK = 4` tạm (giữa lưới {1, 2, 4, 8} của QĐ-9.2), hằng nội bộ có comment "tạm tới E-D4", chỉ có hiệu lực khi cờ bật. | Chủ dự án 2026-12-15: ngưỡng tạm 25 % và 4 khung dùng cho offscreen, giữ là tham số nội bộ (không phải API cấu hình ổn định); E-D4 chốt trước khi mở damage rendering cho cửa sổ |
| A4 | Lỗi scope OOM trong khung ghi `R` ⇒ `R` Cũ (QĐ-9.1). Nếu chính texture `R` không cấp được thì khung F kế lại lỗi. | Lỗi ghi vào `R` ĐÃ CÓ: đúng ADR (Cũ). Lỗi ở khung VỪA cấp `R` (lỗi cấp `R`, PM theo Codex ed3a-r1 #3): Vắng, chờ `RETRY_AFTER_FRAMES` khung (mục 4.1, 9.7). Đề xuất cho E-D5 (mọi OOM ⇒ Vắng) GIỮ là đề xuất. | Chủ dự án (sửa ADR nếu muốn) |
| A5 | Mức đo `Off` không tính damage (E-D1). | `a` không biết ⇒ coi `a = 1` (toàn khung). Cờ bật ở `Off` vẫn đúng ảnh, chỉ không có lợi ích. | — |
| A6 | Offscreen vẽ lại một lần khi atlas đầy giữa khung. | Mỗi lần vẽ là một "khung" của máy trạng thái: lần đầu có bỏ glyph ⇒ `R` Cũ, lần vẽ lại đi F. | — |
| A7 | `direct_no_budget_frames`: ADR đặt ở `MemoryStats`; sổ của `OffscreenRenderer` độc lập không đọc được từ ngoài. | Đếm ở `MemoryStats` (đúng ADR) VÀ ở `ResourceStats` (đọc được từ offscreen). | — |

## 3. Thiết kế

### 3.1 Module (mã mới ở module riêng, va chạm ít với L-DRAW)

| Tệp | Nội dung |
|---|---|
| `gpu/retained/policy.rs` (mới, thuần, không `wgpu`) | `SceneState`, `SceneEvent`, `FrameInput`, `PathCaps`, `Decision`, trait `SceneBudget` (trần cứng, sổ cái, đuổi, trả, thả texture), `SceneMachine` (trạng thái, cỡ/định dạng, chuỗi damage lớn, lịch sử pass đọc cảnh `K_SCENE`, bộ đếm), hằng tạm `T_PARTIAL_PCT = 25`, `N_LARGE_STREAK = 4`, `K_SCENE = 60`; hook đột biến `cfg(test)` |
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
  Từ r3 (Codex ed3a-r2) thứ tự này nằm ở MỘT hàm, `SceneMachine::drop_scene`: `SceneBudget::drop_texture`
  (bộ thực thi thả đối tượng texture) RỒI `SceneBudget::release`; mọi đường về Vắng gọi hàm đó. Drop bộ
  vẽ: trường `texture` của `Retained` khai báo trước `memory` nên được thả trước khi liên kết sổ hủy đăng ký.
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
nếu device đã mất (chốt, r4)          → D Disabled   (không chuỗi, không cấp R; mục 9.11)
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
  `RetryAllocationAtOnce` (không chờ sau lỗi cấp `R`); r3 (Codex ed3a-r2): `ReleaseBeforeFree` (trả byte
  rồi mới thả texture). Từ r3 ngân sách giả mô phỏng cả texture `R` và kiểm "sổ ≥ byte texture còn sống"
  sau MỖI lời gọi.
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
- **Thứ tự thả** (r3, nhật ký `cfg(test)` `gpu::scene_drop_log`): đổi cỡ, tắt cờ, hạn mức tụt, trần cứng,
  lỗi cấp `R`, đổi sổ, mất device: mỗi đường đúng một cặp [thả texture, trả byte]; sổ ≥ texture sống ở mỗi
  lần trả. Đột biến `ReleaseBeforeFree` chạy lại kịch bản và phải đỏ.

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
2. **Mất device là sự kiện sườn lên**: phát `DeviceLost` một lần khi `GpuHealth` chuyển sang mất. ~~Khung đó
   cấp lại `R` (trên device đã mất).~~ Bị Codex ed3a-r4 bác (trái bảng 4.1: Vắng được GIỮ sau sự kiện); từ r4
   máy chốt "device mất": `R` không được muốn, khung đó và mọi khung sau đi D `Disabled`, không cấp lại `R`
   (mục 9.11).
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

- **A1**: **ĐÃ duyệt có điều kiện** (chủ dự án, 2026-12-15). `R` được nằm ở module riêng TẠM THỜI; ngoại lệ
  ghi ở ADR 0015 QĐ-7 ("Ngoại lệ tạm thời E-D3a", trước khi mở PR). BẮT BUỘC chuyển `R` thành
  `TargetOwner::Scene` của `TargetPool` + `FramePlan` trong WP-RT1; không duy trì hai hệ thống quản lý render
  target; ngoại lệ đóng khi WP-RT1 merge. (Lịch sử: CHẶN 3 của Codex ed3a-r1 và CHẶN A1 của ed3a-r2 đã được PM
  chuyển cho chủ dự án; r1–r3 không sửa ADR.)
- **A4**: lỗi ghi vào `R` đã có ⇒ Cũ (đúng ADR); lỗi ở lần thử vừa cấp `R` ⇒ Vắng + chờ (r2, mục 9.7).
  Đề xuất E-D5 (mọi OOM ⇒ Vắng) giữ là đề xuất. Chưa có test với OOM thật (móc test chỉ giả lỗi scope).
- ~~Atlas màu cùng tồn tại với `R` vượt trần~~: đã sửa ở r2 (mục 9.7, phép nhận chỗ duy nhất).
- **A5**: mức `Off` ⇒ `a = 1` mọi khung ⇒ sau 4 khung luôn D `LargeDamageStreak` (đã ghi trong `docs/SDK.md`).
- Nhánh texture của ứng dụng (9.2 (5)): r2 có test GPU cho `create_texture`; `update_texture` (không cấp GPU
  mới) chưa có test riêng.
- `N_LARGE_STREAK = 4`, `T_PARTIAL_PCT = 25`, `K_SCENE = 60`, `RETRY_AFTER_FRAMES = 8` vẫn tạm (A3), chờ E-D4.
- **Quyết định của chủ dự án 2026-12-15** (trả lời Codex ed3a-r3, "nên sửa" 2; ghi ở ADR 0017 QĐ-9.2 và mục
  7.5 hàng E-D3/E-D4 dạng ghi chú): (i) E-D3a chỉ D và F; P và C thuộc E-D3b (bộ chọn gọi với
  `PathCaps::default()`, nên khung mà quy tắc cho P/C đi F). (ii) Ngưỡng tạm 25 % và 4 khung dùng cho offscreen
  khi bật cờ, nhưng giữ là THAM SỐ NỘI BỘ, không cam kết thành API cấu hình ổn định: cả bốn hằng trên là
  `pub(crate)` trong module riêng `gpu` (không đổi), không có trường/phương thức công khai nào đặt chúng;
  rustdoc `with_retained_target`, `DirectReason::LargeDamageStreak` và `docs/SDK.md` ghi rõ là nội bộ, tạm.
  (iii) E-D4 phải benchmark và chốt ngưỡng chính thức TRƯỚC khi mở API damage rendering cho cửa sổ. Cờ
  `with_retained_target` giữ nguyên, mặc định TẮT.
- `docs/SDK.md` mục 7.1 (Codex ed3a-r3, "nên sửa" 1): cache `macon.scene_target` chỉ đăng ký khi bật cờ
  (`RetainedTarget::link`); bộ vẽ cửa sổ và headless không bật cờ nên sổ của chúng không có cache này.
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

### 9.8 Vòng fix2: chi phí khi cờ tắt (2026-12-15)

Vấn đề (mục 9.7): ngân sách (a) "cờ tắt ≤ +2 % p50 so với `main`, ảnh y hệt" chưa chứng minh; pha `encode`
chậm hơn ổn định (+5,27 %, 20/20 cặp ở `final2`). Ngân sách không nới; chi phí phải về ~0 bằng thiết kế.

**Lệnh thêm vào đường cờ tắt** (đọc diff `origin/main...797a8d3` trên `gpu/draw.rs`, `gpu/context.rs`,
`gpu/text_render.rs`, `gpu/admit.rs`, `offscreen.rs`, `profile.rs`; bench `overhead` = 60 primitive chữ,
~9.855 glyph mỗi khung). Không có khoá hay cấp phát heap mới ở cả hai bản.

| Chỗ | Trước (`797a8d3`) | Sau (`dd7473f`) | `main` |
|---|---|---|---|
| Mỗi glyph | `Admit::admit` ⇒ `Accounting::admission` (6 phép cộng bão hoà, 3 phép so, `match`), `match` ra (nhận, thả), `if` thả, cộng phần giữ | `room.is_some_and(cần ≤ chỗ GPU && cần ≤ chỗ CPU)` | `cần > room.instances()` |
| Mỗi primitive chữ | `held_without_scene`, `Admit::new` (đọc `R`), `headroom_split` | `held_without_scene`, `Admit::absent` (không đọc `R`), `fits` + `headroom_split` một lần | `headroom_split` + `color_atlas_fits` (`viewport_fits`) |
| Mỗi hình | `held_without_scene`, `Admit::new` (đọc `R`), `admission` | `headroom(held_without_scene, đã dựng) ≥ 64` | `headroom(gpu_bytes_held, đã dựng) < 64` (cùng phép) |
| Mỗi viewport | đọc `R`, `admission`, (trả pool), `Admit::new` + `admission` | `fits`, (trả pool), `fits` | `viewport_fits` ×2 (cùng phép) |
| Chữ bị cắt (hiếm) | một lần `admit` | một phép so (nhánh vắng) | — |
| Mỗi khung (`render`) | `enabled()`, đọc `R` (chọn `output`), `finish_scene` (chốt, `end_attempt`, `state`, `bytes`) | `enabled()`, đọc `R` MỘT lần (quyết `through_scene`), bỏ `finish_scene` | — |
| Mỗi khung (`draw_frame`) | O(1): `events` luôn tính, `FrameDamage`, `Decision::direct`, ghi 3 trường `FrameWork` (một phép chia `f32`), `writes_scene`, `copy` | như trước, không đọc `R` | — |
| `stats()` (3 lần mỗi khung, như `main`) | mỗi lần thêm 2 lần `Retained::bytes()` + chép `counters` | như trước (báo cáo + phép kiểm đích, O(1), không đếm) | — |

**Thiết kế** (`dd7473f` Skip the full admission while the scene target is absent). `R` chỉ được cấp ở bộ chọn,
SAU khi dựng; nên `R` vắng lúc bắt đầu khung là vắng suốt lúc dựng. `draw_frame` đọc `R` một lần
(`LayerBuild::scene_live`; không có `output` thì không đọc). Khi `false`: hình dùng `Accounting::headroom` (phép
của `main`), viewport dùng `Accounting::fits` (= `viewport_fits` của `main`; cùng hàm tính tổng `totals` với
`admission`), chữ mở phiên `Admit::absent`: chỗ `(gpu, cpu)` tính một lần lúc mở phiên (`None` khi phần đã có đã
vượt trần, để nhu cầu 0 cũng bị từ chối như `admission`), mỗi glyph so với chỗ đó; nhận thứ cấp GPU (atlas
màu) thì tính lại chỗ. Phiên có `R` mà `R` bị thả giữa chừng cũng chuyển sang nhánh này. `render` quyết
`through_scene = enabled || R còn` MỘT lần trước thang đuổi của đích; `false` ⇒ không `output`, không
`finish_scene`. Hệ quả phụ: trước đây cờ vừa tắt mà thang đuổi đích thả `R` thì `output = None`, khung không qua
`begin_frame` nên cache `macon.scene_target` không được hủy đăng ký; nay khung đó vẫn qua máy trạng thái
(chưa có test riêng cho ca này).

**Bằng chứng không phụ thuộc nhiễu** (bộ đếm `cfg(test)` `gpu::admit::probe`: lần đọc `R` để quyết định qua
`admit::scene_bytes`, lần gọi `Accounting::admission`)

- CPU thuần (`gpu/admit/tests.rs`): phiên `R` vắng 12.000 glyph + 1 atlas màu: nhận 12.001/12.001, 0 lần đọc
  `R`, 0 lần `admission`; mở bằng `Admit::new` khi `R` vắng: 1 lần đọc, 0 lần `admission`; `Admit` không có drop
  glue (`needs_drop` = `false`: không sở hữu heap). Đối chứng `R` giữ: 100 glyph ⇒ 1 lần đọc, 100 lần `admission`.
- Tương đương: nhánh vắng = oracle viết thẳng = `admission(held, 0, ..) == Fits` = `fits` ở 3.000 seed × 12
  bước (ngân sách nhỏ, `1 << 40`, `u64::MAX`; vượt trần; nhu cầu 0): 28.670 bước vừa, 7.330 bước bỏ. Mô hình
  nhận chỗ thêm phiên dài (một phiên cả khung, thả `R` giữa chừng): độ phủ fits 191.866, sau khi thả 15.775, thả
  rồi bỏ 6.458, bỏ giữ `R` 145.901, bước nhánh vắng 280.227.
- GPU (`offscreen/retained_tests.rs`, llvmpipe): bộ vẽ cờ tắt, list 400 hình + 20 hàng chữ (1.600 ký tự) +
  viewport có chữ, mức `Off`, `Counters`, và ngân sách hẹp (có bước bị bỏ), 3 khung mỗi ca: mỗi `render` ≤ 1 lần
  đọc `R`, 0 lần `admission`; hơn 1.000 instance mỗi khung; `scene_targets_created = 0`, không cache `R`. Đối
  chứng `R` Hợp lệ: mỗi khung đọc `R` và hơn 1.000 lần `admission`.
- Đột biến bộ đếm (mới, đều bị bắt): `AbsentUsesAdmission` (phiên vắng gọi `admission` mỗi glyph): CPU 12.001
  lần, GPU 1.608 lần trong khung đầu; `AdmitEachPrimitive` (bỏ cờ đầu khung, mở phiên đầy đủ cho mỗi hình và
  primitive chữ, tức gọi phép nhận chỗ trong vòng lặp hình): 425 lần đọc `R` trong khung đầu.
- Hành vi cờ bật giữ nguyên: F == D từng byte, mô hình máy trạng thái 3.000 seed, 16/16 đột biến máy trạng
  thái, 3/3 đột biến nhận chỗ (CPU: `AdmitAfterCreate` seed 0 khung 3 bước 1, `AdmitCountsScene` và
  `ShedAfterDeny` seed 0 khung 0 bước 6) và đột biến nhận chỗ trên GPU: cùng các test như r2, đều qua.

**Lệnh thật** (home1 qua `remote-check.sh`, `touch` worktree trước mỗi lượt; cục bộ chỉ `cargo fmt --all`,
`generate_codemap.py` + `--check`, `check_boundaries.py`, `check_user_docs.py`: đều OK)

| Lượt | Cây | Lệnh | Kết quả |
|---|---|---|---|
| `ed3a-fix2-c1` | cây làm việc (= `dd7473f`) | `cargo clippy --workspace --all-targets --locked -- -D warnings && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked && ... -- --nocapture absent_ flag_off_ admission_model every_admission held_scene_target` | `REMOTE_EXIT=0`; clippy sạch; lib 768 qua, 0 đỏ, 12 bỏ qua; 11 test chọn qua |
| `ed3a-fix2-gate1` | `dd7473f` | cổng mục 6 nguyên văn | `REMOTE_EXIT=0`; fmt, clippy, doc sạch; lib 768 qua, 0 đỏ, 12 bỏ qua; mọi bộ test khác qua; boundaries OK; unittest tools 282 OK; codemap khớp; user docs OK |
| `ed3a-fix2-perf1` | A `dd7473f`, B `main` `9625017`, C `797a8d3` | `.bench/run.sh` (= `changes/E-D3a-fix2-perf/bench.sh`): 24 vòng × 3 bản, xoay 6 hoán vị, `taskset -c 24-27`, `LP_NUM_THREADS=4`, `frame_report overhead --software --rounds 2` | bảng dưới |
| `ed3a-fix2-perf2` | như trên, chạy sau `perf1` | như trên | bảng dưới |

**Số đo** (trung vị chênh p50 theo vòng so với `main`; số từng vòng: `changes/E-D3a-fix2-perf.md`)

| Số đo | A/B `perf1` | A/B `perf2` | A/B gộp 48 | C/B `perf1` | C/B `perf2` | C/B gộp 48 |
|---|---|---|---|---|---|---|
| `render` Off | +0,13 % (12/24) | +0,33 % (13/24) | +0,32 % (25/48) | +0,09 % | +0,73 % | +0,38 % |
| `render` Counters | −0,37 % (10/24) | −1,85 % (6/24) | | −1,49 % | −0,95 % | |
| `render` Timings | −1,11 % (9/24) | −0,88 % (9/24) | | −1,41 % | −0,01 % | |
| `render` GpuTimings | +0,58 % (14/24) | −1,03 % (10/24) | | +0,34 % | +1,90 % | |
| `encode` Timings | −2,21 % (7/24) | +0,54 % (13/24) | −0,45 % (20/48) | +1,35 % (13/24) | +2,01 % (17/24) | +1,72 % (30/48) |
| `encode` GpuTimings | +0,27 % (13/24) | +1,84 % (16/24) | +1,57 % (29/48) | +2,87 % (17/24) | +5,26 % (19/24) | +3,60 % (36/48) |

(ngoặc: số vòng bản đó chậm hơn `main`.) Dải từng vòng của `encode`: −19..+20 % (A/B), −33..+24 % (C/B).

**Kết luận trung thực**

- `render` cờ tắt so với `main`: mọi mức ở cả hai lượt có trung vị ≤ +0,58 % (Off +0,13 / +0,33 %), trong ngân
  sách ≤ +2 %. Ảnh cờ tắt: golden và oracle F == D không đổi, cổng qua.
- Pha `encode`: tiêu chí |chênh| < 1 % ở cả hai lượt KHÔNG đạt ở từng ô: `perf1` Timings −2,21 % (A nhanh
  hơn), `perf2` GpuTimings +1,84 % (16/24). Dải từng vòng ±10–20 % nên home1 (máy dùng chung) không phân giải
  được 1 %. Dấu hiệu "chậm hơn ổn định" của r2 không còn với A: A chậm hơn ở 7/24, 13/24, 13/24, 16/24 vòng
  (gộp 20/48 và 29/48), trong khi C (HEAD cũ) đo cùng lượt vẫn chậm hơn ở 17/24, 19/24 vòng GpuTimings (gộp
  36/48, +3,60 %). Bằng chứng chính là bộ đếm tất định ở trên: đường cờ tắt không còn phép nhận chỗ hay đọc `R`
  nào mỗi hình/glyph/lớp, và mỗi bước so như `main`.

**Quyết định của PM 2026-12-15** (Codex ed3a-r2, NÊN SỬA về tiêu chí `encode`; chỉ ghi văn bản, không đổi mã)

- Tiêu chí con "pha `encode` |chênh| < 1 %" do brief của PM đặt ra, KHÔNG phải ngân sách của chủ dự án.
- Ngân sách chính (a) "p50 `render` cờ tắt ≤ +2 % so với `main`" ĐẠT: trung vị ≤ +0,58 % ở mọi mức, cả hai
  lượt (`perf1`, `perf2`; bảng trên).
- Bằng chứng thay thế cho `encode`: bộ đếm tất định ở trên (phiên chữ khi `R` vắng: 0 lần đọc `R`, 0 lần
  `admission`; mỗi `render` cờ tắt trên GPU: ≤ 1 lần đọc `R` ở đầu lần thử, 0 lần `admission`) cùng hai đột
  biến bị bắt (`AbsentUsesAdmission`, `AdmitEachPrimitive`).
- NỢ: đo lại `encode` trên máy ổn định hoặc RTX theo #116. Tiêu chí con giữ nguyên làm mục tiêu của lần đo
  lại đó (không bỏ).

**Bác bỏ** (kèm bằng chứng)

- "Đọc kích thước `R` mỗi lần" là nguồn chi phí: không phải. Từ `103b878` (r2) `R` chỉ đọc một lần mỗi primitive
  chữ (60 lần mỗi khung). Chi phí là phép `admission` đầy đủ cho MỖI glyph (đột biến `AbsentUsesAdmission`
  tái tạo đúng đường đó: 12.001 lần cho 12.000 glyph).
- "Kiểm bộ nhớ thêm / cấp phát thêm / khoá": diff không có khoá hay cấp phát heap mới trên đường cờ tắt
  (`BuiltLayer` chỉ chuyển các `Vec` sẵn có; `Admit` không có drop glue; không cấp `R`, không đăng ký cache).
- Giả thuyết ở 9.7 "phần lớn đã có từ r1 (tách dựng/encode)": không còn được dữ liệu ủng hộ. Ở r1 đường glyph
  vẫn là của `main`; sau khi bỏ phép nhận chỗ mỗi glyph, A (vẫn giữ tách dựng/encode) không còn chậm hơn ổn
  định. Không tách riêng được phần còn lại (nếu có) dưới độ phân giải của home1.

**Chưa kiểm**

- Không đo trên GPU thật hay máy riêng (#116); 1 % không phân giải được trên home1.
- Không đếm được cấp phát heap thật (allocator đếm cần `unsafe`, bị cấm); chỉ có `needs_drop` và đọc mã.
- Ca "cờ vừa tắt + thang đuổi đích thả `R`" (hủy đăng ký cache) chưa có test riêng.
- Bộ đếm không gồm các lần `Retained::bytes()` trong `stats()`/`gpu_bytes_held()` (báo cáo và phép kiểm đích, 3
  lần `stats()` mỗi khung như `main`, O(1)).

### 9.9 Vòng r3 (Codex ed3a-r2, 2026-12-15)

**Kiểm từng phát hiện bằng mã trước khi sửa**

| # | Phát hiện | Kiểm (mã `3e4ca99`) | Xử lý |
|---|---|---|---|
| CHẶN A1 | `R` không là `SceneTarget` của `TargetPool` | Đúng (như CHẶN 3 của r1); PM đã chuyển chủ dự án | Không sửa mã, không sửa ADR; A1 (mục 2, 9.6) giữ "chờ chủ dự án duyệt ngoại lệ" |
| CHẶN thứ tự thả | `drop_scene` trả byte trong `machine.event(...)`, texture thả sau | Đúng: `SceneMachine::drop_scene` gọi `budget.release(bytes)` (qua `LedgerOnly` ⇒ `CacheLink::release`) bên trong `event`/`begin_frame`/`end_attempt`; `Retained` chỉ gọi `drop_texture_if_absent()` sau khi các hàm đó trả về. Cả ba hàm (`event` ⇐ mất device, hạn mức tụt, trần cứng, đổi sổ; `begin_frame` ⇐ tắt cờ, đổi cỡ; `end_attempt` ⇐ lỗi cấp `R`) đều theo thứ tự đó | Sửa (dưới) |
| NÊN SỬA | Tiêu chí `encode` < 1 % không đạt từng ô | Đúng (mục 9.8 đã ghi) | Chỉ văn bản: "Quyết định của PM 2026-12-15" ở mục 9.8 |

**Thiết kế** (`3e0e4b6` Free the scene texture before releasing its bytes). Thứ tự nằm ở MỘT hàm:
`SceneMachine::drop_scene` gọi `SceneBudget::drop_texture()` (mới) RỒI `SceneBudget::release(bytes)`; mọi đường về
Vắng gọi hàm đó (sự kiện, đổi cỡ, tắt cờ, lỗi cấp `R`). Ở `Retained`, `LedgerOnly` mượn thêm `&mut
Option<SceneTexture>` nên `drop_texture` thả chính đối tượng texture (gọi `lock::before_destroy` ở test như trước)
trước khi sổ được trả. Đã xoá `drop_texture_if_absent`; `sync_texture` chỉ còn tạo texture, kèm `debug_assert`
"Vắng ⇒ không texture". `release` ngoài `drop_scene` chỉ còn hoàn lần đặt trước bị trần cứng từ chối (móc
`RESERVE_FIRST`), lúc chưa có texture. Drop bộ vẽ: trường `texture` của `Retained` khai báo trước `memory`.

**Kiểm chứng** (`ed3a-r3-gate1`, cây = `3e0e4b6`)

- CPU: ngân sách giả mô phỏng texture `R` (tạo sau `select` như `sync_texture`, thả ở `drop_texture`) và kiểm
  "sổ giữ ≥ byte texture còn sống" sau MỖI lời gọi ngân sách và cuối mỗi bước, cùng "Vắng ⇒ không texture".
  Oracle ghi `[Free, Release(b)]` cho mỗi lần thả. Mô hình 3.000 chuỗi: qua; độ phủ như r2 (full 109.054, …,
  hết chờ 731) cộng thả texture 26.357 lần, 240.668 bước đã kiểm bất biến sổ ≥ texture. Ca tay mới
  `table_every_drop_frees_the_texture_before_release`: 8 đường (5 sự kiện, đổi cỡ, tắt cờ, lỗi cấp `R`) mỗi
  đường đúng `[Free, Release(128)]`.
- Đột biến máy trạng thái 17/17 bị bắt (16 cũ + `ReleaseBeforeFree`: seed 0 bước 11, `FormatChanged`: lời gọi
  `[Release(128), Free]` ≠ `[Free, Release(128)]`).
- GPU (`retained_every_drop_frees_the_texture_before_release`, nhật ký `cfg(test)` `gpu::scene_drop_log`): đổi cỡ,
  tắt cờ, hạn mức tụt (`fit_memory`), trần cứng, lỗi cấp `R`, đổi sổ, mất device trên bộ vẽ thật: mỗi đường
  đúng `[Free(b), Release { b, held, live: 0 }]`, sổ ≥ texture sống ở mỗi lần trả. Đột biến trên GPU
  (`drop_order_mutation_is_caught_on_the_gpu`): đỏ ở bước đầu, "đổi cỡ: sổ giữ 0 < texture sống 262144:
  [Release { bytes: 262144, held: Some(0), live: 262144 }, Free(262144)]".
- Giữ nguyên: F == D từng byte, 3/3 đột biến nhận chỗ (CPU và GPU), 2 đột biến bộ đếm fix2, bộ đếm cờ tắt: các
  test đó đều qua trong cổng.

**Lệnh thật** (home1 qua `remote-check.sh`, `touch` worktree trước; cục bộ chỉ `cargo fmt --all`,
`generate_codemap.py` + `--check`, `check_boundaries.py`: đều OK)

| Lượt | Cây | Lệnh | Kết quả |
|---|---|---|---|
| `ed3a-r3-gate1` | cây làm việc (= `3e0e4b6`) | cổng mục 6 nguyên văn, rồi `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --nocapture reference_model every_mutation table_every_drop drop_order every_drop` | `REMOTE_EXIT=0`; fmt, clippy, doc sạch; lib 771 qua, 0 đỏ, 12 bỏ qua; mọi bộ test khác qua; boundaries OK; unittest tools 282 OK; codemap khớp; user docs OK; lượt chọn 13 qua |

**Chưa kiểm**

- Ở CPU, `ReleaseBeforeFree` bị bắt đầu tiên bởi so thứ tự lời gọi; bất biến "sổ ≥ texture sống" riêng nó bắt
  được đột biến ở GPU (thông điệp trên) nhưng chưa chạy riêng trên mô hình CPU.
- Nhật ký GPU ghi `held` của cache `macon.scene_target`, không phải byte mà driver thật giải phóng (wgpu có thể
  giữ bộ nhớ tới khi GPU xong việc); "thả" ở đây là huỷ đối tượng `wgpu::Texture` phía CPU.
- Hậu quả cạnh tranh lúc chạy của thứ tự cũ: không dựng được ca thật (một luồng, khoảng hở nằm giữa hai lời gọi
  liền nhau); sửa vì kế hoạch và bất biến, không vì một lỗi quan sát được.

### 9.10 Quyết định của chủ dự án (2026-12-15) và đóng E-D3a

Quyết định (tóm tắt): (1) `R` được nằm ở module riêng TẠM THỜI, ngoại lệ phải ghi vào ADR 0015 QĐ-7 trước khi
mở PR; (2) BẮT BUỘC chuyển `R` sang `TargetPool` + `FramePlan` trong WP-RT1, không duy trì hai hệ thống quản lý
render target; (3) E-D3a chỉ D và F, P và C thuộc E-D3b; (4) ngưỡng tạm 25 % và 4 khung dùng cho offscreen nhưng
là tham số nội bộ, không phải API cấu hình ổn định; (5) E-D4 benchmark và chốt ngưỡng chính thức trước khi mở
API damage rendering cho cửa sổ.

**Việc đã làm**

- `599ded0`: merge `origin/main` (`99b8d12`) (CODEMAP xung đột: sinh lại bằng `generate_codemap.py`, `--check` khớp).
- `33a8a34` ADR 0015: QĐ-7 thêm "Ngoại lệ tạm thời E-D3a" (phạm vi, bắt buộc, cấm, điều kiện đóng = WP-RT1
  merge); dòng "Cập nhật 2026-12-15" ở đầu, dòng trỏ ở 1.6 bước 6, Lịch sử "sửa 13".
- `fc54da8` ADR 0017: ghi chú ở QĐ-9.2 (sau gạch "Cho tới khi E-D4 merge"), mục 7.5 hàng E-D3 và E-D4, "Lịch sử
  sửa". Không đổi quyết định đã duyệt.
- `ab47d3d` Mã: KHÔNG đổi visibility. Kiểm: `T_PARTIAL_PCT`, `N_LARGE_STREAK`, `K_SCENE`, `RETRY_AFTER_FRAMES` đã
  `pub(crate)` trong `gpu/retained/policy.rs`, và `gpu` là module riêng (`lib.rs`: `mod gpu;`); API công khai mới
  (`OffscreenConfig::{retained_target, with_retained_target}`, `RenderPath`, `DirectReason`, `SceneTargetState`,
  các trường `FrameStats`/`ResourceStats`/`MemoryStats`) không có trường hay phương thức nào đặt ngưỡng. Repo
  không có quy ước "Experimental"/`#[doc(hidden)]` nào để theo, nên chỉ thêm câu rustdoc ở `with_retained_target`
  và `DirectReason::LargeDamageStreak` ("tham số nội bộ tạm, không cấu hình được, không thuộc API ổn định") và
  ghi quyết định ở `//!` của `policy.rs`. Cờ giữ nguyên, mặc định TẮT. Không đổi hành vi.
- `84cc0cc` `docs/SDK.md` (gạch "Ngưỡng TẠM"), `docs/RELEASE_NOTES.md` (một mệnh đề), mục 2 (A1, A3) và 9.6 ở
  tài liệu này.

**Lệnh thật** (home1 qua `remote-check.sh`, `touch` worktree trước; cục bộ chỉ `cargo fmt --all`,
`generate_codemap.py` + `--check`, `check_boundaries.py`, `check_user_docs.py`: đều OK)

| Lượt | Cây | Lệnh | Kết quả |
|---|---|---|---|
| `ed3a-owner-gate1` | `84cc0cc` | `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked && python3 tools/check_boundaries.py && python3 -m unittest discover -s tools -p test_*.py && python3 tools/generate_codemap.py --check && python3 tools/check_user_docs.py` | `REMOTE_EXIT=0`; fmt, clippy, doc sạch; lib 772 qua, 0 đỏ, 12 bỏ qua; mọi bộ test khác (tích hợp, doctest) qua, 0 đỏ; boundaries OK; unittest tools 282 OK; codemap khớp; user docs OK |

**Chưa kiểm**

- Không chạy lại số đo (mục 9.5, 9.8): lượt này chỉ đổi tài liệu và rustdoc.
- Ngoại lệ ở ADR 0015 là chữ theo quyết định của chủ dự án; chủ dự án chưa đọc lại văn bản đã ghi.

### 9.11 Vòng r5 (Codex ed3a-r4, 2026-12-15)

**Kiểm từng phát hiện bằng mã trước khi sửa** (mã `0344854`)

| # | Phát hiện | Kiểm | Xử lý |
|---|---|---|---|
| NÊN 1 | Mất device: thả `R` rồi cùng khung cấp lại | Đúng: `Retained::begin_frame` phát `DeviceLost` (thả `R`) rồi `SceneMachine::select` thấy Vắng và gọi `allocate`; test GPU cũ đòi `scene_targets_created == 2`; mục 9.2 (2) ghi đó là chủ ý, trái bảng 4.1 | Sửa: máy chốt "device mất" |
| NÊN 2 | Sự kiện đầu khung chỉ ở `draw_frame` | Đúng: `render_locked` có 6 đường trả sớm trước `draw_frame` (thiếu `TextSystem`, kích thước sai, buffer đọc về vượt giới hạn, tràn số byte, `reclaim_textures()?`, thiếu ngân sách), không đường nào xử lý mất device/hạn mức tụt | Sửa bằng cấu trúc |
| NHỎ 3 | `damage_fraction` "1 khi vẽ toàn khung" | Đúng: `draw_frame` gán `damage_fraction` từ `FrameDamage` (kích hoạt toàn khung hoặc `px_merged`), độc lập với đường; khung không đổi đi F với 0. Thêm: SDK còn ghi "1 ở mức `Off`" nhưng `FrameStats` công bố 0 ở `Off` (`profile.rs`, `counted`) | Sửa tài liệu |
| NHỎ 4 | "Bỏ `R` trước khi tạo tài nguyên hay bỏ bất kỳ primitive" | Đúng: `admit_with_scene` giữ `R` khi `Fits`, và khi `NoFit` mà `R` không góp vào phần thiếu GPU (chỉ thiếu CPU) | Sửa tài liệu |

**Thiết kế**

- Mất device (lần 5 của lỗi "sự kiện đầu khung/thả `R`"): `SceneMachine` có trường chốt `device_lost`, đặt ở
  `event(DeviceLost)` (cùng lúc thả `R`). Từ đó `wanted()` sai và `select` trả D `Disabled` trước mọi nhánh
  (không chuỗi, không `allocate`, không hỏi ngân sách) ở khung đó và mọi khung sau: device của bộ vẽ không hợp
  lệ lại (bộ vẽ không tạo lại device; tạo bộ vẽ mới). Lý do `Disabled` vì ADR 0017 cố định
  `DirectReason { Disabled, NoBudget, LargeDamageStreak, Resizing }` (không thêm biến thể); rustdoc
  `DirectReason::Disabled` nêu thêm "device đã mất". `Retained::lost_seen` bỏ, dùng chốt của máy. Cache
  `macon.scene_target` giữ đăng ký với 0 byte.
- Sự kiện đầu lần thử: một hàm, `Gpu::scene_events` → `Retained::frame_events` (chốt lần vẽ chờ, khoá ngân sách,
  mất device, hạn mức tụt, cờ tắt qua `SceneMachine::drop_if_unwanted`, hủy đăng ký cache khi cờ tắt và Vắng).
  Gọi ở `OffscreenRenderer::render_attempt` NGAY sau khi quyết `through_scene` và TRƯỚC `render_locked`, nên mọi
  đường trả sớm của `render_locked` đều chạy sau nó; headless đi qua `render_attempt` nên cũng được. `draw_frame`
  gọi lại ở đầu mỗi lần vẽ có `R` (lần vẽ lại sau atlas đầy; sự kiện xảy ra giữa chừng), rồi
  `Retained::begin_frame(size)` chỉ còn cờ + đổi cỡ (cần cỡ khung). Cờ tắt và `R` vắng: không gọi (bộ đếm cờ tắt
  giữ nguyên). Đường cửa sổ không có `R`. Các điểm vào khác chạm `R` đã xử lý tại chỗ: `attach_memory`
  (`LedgerChanged`), `fit_memory` (hạn mức), texture của ứng dụng (phép nhận chỗ).
- Hành vi offscreen khi device mất THẬT (đọc mã + test): `render` không kiểm mất device (RELEASE_NOTES E4.4); lần
  trả sớm trả lỗi như cũ; lần vẽ hợp lệ trên device đã `destroy()` PANIC trong wgpu
  (`util/device.rs:72`, `create_buffer_init` của buffer instance ở `encode_layer`, SAU bộ chọn). Có sẵn từ
  trước, cả khi cờ tắt; không sửa ở vòng này (ngoài phạm vi; ghi ở "Chưa kiểm").

**Kiểm chứng**

- CPU (`gpu/retained/tests.rs`): ca tay `table_device_lost_never_reallocates` (mỗi trạng thái → `DeviceLost` → 4
  khung cờ bật, ngân sách cấp hết, có đổi cỡ: D `Disabled`, không lời gọi ngân sách, Vắng, sổ 0, `created` đứng
  yên; phát lại sự kiện không đổi gì) và `table_attempt_events_drop_only_unwanted`. Mô hình 3.000 chuỗi: oracle có
  chốt `lost`; `DeviceLost` rải bằng luồng ngẫu nhiên riêng (khoảng 30 % chuỗi, ở bước bất kỳ, phát lại 5 %),
  bước "lần thử trả sớm" (chỉ sự kiện đầu lần thử + cuối lần thử); bất biến độc lập oracle sau MỖI bước: đã mất
  device ⇒ Vắng, 0 byte, sổ 0, texture 0, `created` bằng lúc mất. Độ phủ: F 86.657, P 4.118, C 3.910, D
  `Disabled` 70.972, `NoBudget` 17.962, `LargeDamageStreak` 4.447, `Resizing` 6.143, mất device 2.733, khung sau
  mất device 30.460, lần thử trả sớm 10.302, thả texture 21.698, 240.668 bước kiểm sổ ≥ texture.
- Đột biến máy trạng thái 18/18 bị bắt (17 cũ + `ReallocateAfterDeviceLost`: seed 4 bước 48, "Decision
  RetainedFull ≠ Direct Disabled"). Vị trí bắt của đột biến cũ đổi vì chuỗi ngẫu nhiên đổi (bỏ `DeviceLost`
  khỏi bảng sự kiện thường).
- GPU (`offscreen/retained_tests.rs`): `retained_device_lost_drops_the_target` (móc `GpuHealth`): 3 khung sau
  mất device đều D `Disabled`, Vắng, 0 byte, sổ 0, `scene_targets_created` không tăng, ảnh == bộ vẽ cờ tắt.
  `retained_destroyed_device_never_reallocates` (device hỏng THẬT bằng `device.destroy()`): lần thử kích thước 0
  thả `R`; lần vẽ hợp lệ (panic wgpu bắt bằng `catch_unwind`) không cấp lại `R`.
  `retained_early_return_handles_frame_events`: hạn mức tụt + thiếu `TextSystem`, hạn mức tụt + kích thước 0,
  mất device + thiếu ngân sách CPU (nhánh không qua thang đuổi): mỗi lần đúng một [thả texture, trả byte], Vắng,
  sổ 0; sau đó khung hợp lệ D `Disabled`, ảnh == D. Đột biến trên GPU 4/4 bị bắt
  (`device_lost_and_early_return_mutations_are_caught_on_the_gpu`): `ReallocateAfterDeviceLost` ở cả ba kịch bản
  ("(RetainedFull, None, Valid, 2048)", "created 2 (trước 1)", "(RetainedFull, None, Valid, 262144)"),
  `NoEventsBeforeEarlyReturn` ("hạn mức tụt + thiếu TextSystem: phải đúng một lần [thả texture, trả byte]: []").
- Giữ nguyên (đều qua trong cổng): F == D từng byte, 3/3 đột biến nhận chỗ, đột biến thứ tự thả trên GPU, bộ đếm
  cờ tắt (0 admission, ≤ 1 lần đọc `R`), thứ tự thả texture rồi trả byte.

**Lệnh thật** (home1 qua `remote-check.sh`, `touch` worktree trước mỗi lượt; cục bộ chỉ `cargo fmt --all`,
`generate_codemap.py` + `--check`, `check_boundaries.py`, `check_user_docs.py`: đều OK)

| Lượt | Cây | Lệnh | Kết quả |
|---|---|---|---|
| `ed3a-r4-gate1` | cây làm việc (bản đầu) | cổng đầy đủ (dưới) | `REMOTE_EXIT=101`: clippy `type_complexity` ở test mới; sửa bằng alias `Scenario` |
| `ed3a-r4-gate2` | như trên + alias | như trên | `REMOTE_EXIT=101`: lib 776 qua, 1 đỏ: `retained_destroyed_device_never_reallocates` panic trong wgpu khi `render` hợp lệ sau `destroy()`; đổi test (trả sớm trước, vẽ hợp lệ trong `catch_unwind`) |
| `ed3a-r4-gate3` | `bf07158` (mọi tệp y hệt cây của lượt trừ `changes/E-D3.md`) | `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked && python3 tools/check_boundaries.py && python3 -m unittest discover -s tools -p test_*.py && python3 tools/generate_codemap.py --check && python3 tools/check_user_docs.py && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --nocapture reference_model every_mutation table_device table_attempt device_lost destroyed_device early_return every_drop` | `REMOTE_EXIT=0`; fmt, clippy, doc sạch; lib 777 qua, 0 đỏ, 12 bỏ qua; mọi bộ test khác qua; boundaries OK; unittest tools 282 OK; codemap khớp; user docs OK; lượt chọn 22 qua |
| `ed3a-r4-c1` | `d500ef9` | `cargo fmt --check && cargo clippy ... -D warnings && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked && ... -- --nocapture reference_model every_mutation device_lost` | `REMOTE_EXIT=0`; fmt, clippy sạch; lib 774 qua, 0 đỏ, 12 bỏ qua; lượt chọn 16 qua (`ReallocateAfterDeviceLost` bắt ở seed 4 bước 49 trên cây này) |

**Chưa kiểm**

- `render` hợp lệ trên device đã huỷ thật vẫn PANIC trong wgpu (có sẵn, cả cờ tắt): offscreen chưa trả
  `Error::Device` cho `render` khi mất device (E4.4). Đề xuất WP riêng: kiểm `GpuHealth` ở đầu `render_attempt`
  (cùng chỗ `scene_events`) và trả `Error::Device`; không làm ở đây vì đổi hành vi công khai của cờ tắt.
- Hạn mức tụt trên device thật đã mất, và mất device giữa hai lần vẽ của cùng lần thử (atlas đầy): chỉ đọc mã
  (`draw_frame` gọi lại `scene_events`), không có test riêng.
- Đường cửa sổ (E-D4/E-D5) chưa có `R`; khi có, cần gọi `Gpu::scene_events` trước các đường trả sớm của khung
  cửa sổ.

### 9.12 Vòng r6 (Codex ed3a-r5, 2026-12-15)

**Kiểm từng phát hiện bằng mã trước khi sửa** (mã `0c0828b`)

| # | Phát hiện | Kiểm | Xử lý |
|---|---|---|---|
| NÊN 1 | `retained_destroyed_device_never_reallocates` nhận mọi kết cục của lần vẽ hợp lệ | Đúng: `catch_unwind` rồi chỉ `eprintln!`; `R` đã kiểm Vắng sau lần trả sớm, nên panic hay lỗi TRƯỚC bộ chọn cũng xanh | Sửa test, thêm nhật ký bộ chọn và đột biến |
| NHỎ 2 | Báo cáo hiệu năng fix2 dẫn script ngoài repo | Đúng: `changes/E-D3a-fix2-perf.md` dẫn `pm/tmp/...` | Lưu script vào repo |

**Thiết kế**

- Nhật ký `cfg(test)` `gpu::scene_select_log` (cùng kiểu `scene_drop_log`): mỗi lần `Retained::select` ghi
  quyết định (đường, lý do, chép) và trạng thái `R` ngay sau đó (trạng thái, có texture). Ghi trước khi encode,
  nên còn lại khi lần vẽ panic về sau.
- Kịch bản device huỷ thật nhận ĐÚNG MỘT kết cục cho lần vẽ hợp lệ: nhật ký bộ chọn đúng một lần, D `Disabled`,
  Vắng, không texture; RỒI panic có thông điệp chứa đầu chuỗi `expect` của wgpu 31 (`create_buffer_init`, issue
  #128). Panic khác ⇒ đỏ; không panic (`Ok` hay `Err`) ⇒ đỏ (hành vi đã khác #128, cập nhật test). Sau panic:
  `scene_targets_created` không tăng, 0 byte, sổ 0, không texture.
- Đột biến mới `PanicBeforeSelect`: khi device đã mất, `Gpu::choose_path` panic TRƯỚC bộ chọn với CÙNG thông điệp
  wgpu, nên chỉ nhật ký bộ chọn bắt được. Ca đột biến trên GPU nay kiểm cả chuỗi lỗi ("bộ chọn") cho hai ca device
  huỷ thật, để lỗi bị bắt đúng chỗ.
- Script đo fix2: `changes/E-D3a-fix2-perf/bench.sh` (đầu tệp ghi cách dựng `.bench/` bằng `git archive` và cách
  chạy), `changes/E-D3a-fix2-perf/parse.py` (y bản đã dùng, chỉ đổi dòng "Dùng"). Không chạy trong test hay CI.

**Kiểm chứng** (lượt `ed3a-r5-gate1`, `--nocapture` hai test)

- Không đột biến: wgpu panic ở `util/device.rs:72` "Failed to get mapped range for buffer created with
  mapped_at_creation: MapRangeError(... Buffer with 'rect instances' label is invalid)"; test qua.
- `ReallocateAfterDeviceLost` (device huỷ thật): "bộ chọn ...: [Entry { path: RetainedFull, reason: None, copy:
  true, state: Stale, texture: true }]". `PanicBeforeSelect`: panic giả ở `gpu/draw.rs`, rồi "bộ chọn ...: []".
  Hai ca cũ vẫn bị bắt như r5. Đột biến GPU 5/5.

**Lệnh thật** (home1 qua `remote-check.sh`, `touch` worktree trước lượt; cục bộ chỉ `cargo fmt --all`,
`generate_codemap.py` + `--check`)

| Lượt | Cây | Lệnh | Kết quả |
|---|---|---|---|
| `ed3a-r5-gate1` | cây làm việc (mã và script như commit; chưa có mục 9.12 này) | `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked && python3 tools/check_boundaries.py && python3 -m unittest discover -s tools -p "test_*.py" && python3 tools/generate_codemap.py --check && python3 tools/check_user_docs.py && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --nocapture --exact offscreen::retained_tests::retained_destroyed_device_never_reallocates offscreen::retained_tests::device_lost_and_early_return_mutations_are_caught_on_the_gpu` | `REMOTE_EXIT=0`; fmt, clippy, doc sạch; lib 777 qua, 0 đỏ, 12 bỏ qua; mọi bộ test khác qua; boundaries OK; unittest tools 282 OK; codemap khớp; user docs OK; 2 test chọn qua |

**Chưa kiểm**

- Test chỉ kiểm thông điệp panic, không kiểm vị trí: panic cùng thông điệp từ một `create_buffer_init` khác SAU
  bộ chọn cũng được nhận. Thông điệp lấy từ wgpu 31.0.1 (ghim ở `Cargo.lock`); nâng wgpu phải kiểm lại.
- Kết cục trên WARP/DX12 (job `check (windows-latest)`, không đặt `MACON_REQUIRE_GPU`) chỉ suy từ mã (panic nằm
  ở `wgpu` chung, không theo backend); chưa thấy log Windows của lần chạy này.
- Script đo không chạy lại sau khi chuyển vào repo (nội dung lệnh y hệt; chỉ thêm chú thích, đổi dòng "Dùng").

## 10. E-D3b: chỉ vẽ lại phần thay đổi (2026-12-25)

### 10.1 Kế hoạch cũ so với mã hiện tại

| Điểm của mục 1, 8 (viết 2026-12-15) | Mã hiện tại | Xử lý |
|---|---|---|
| Lượt dựng hai pha trong `build_layer` | `add_list`/`LayerBuild` đang được PR #379 (Layer, còn mở) viết lại | **Hoãn tới sau #379**; P vẫn dựng và tải instance của cả list |
| P là một nhánh trong `draw_layer` | `draw_layer` đã tách thành dựng, kế hoạch (`FramePlan`), encode | P đổi danh sách lượt vẽ giữa dựng và encode, ở module mới `gpu/partial.rs` |
| `R` là texture riêng | `R` là ô bền của `TargetPool` (WP-RT1) | Dùng nguyên |
| Chỉ có hình, chữ, viewport | Thêm ảnh, path, bóng, gradient, clip bo góc, `Msaa::Auto` | Oracle phủ mọi loại này |
| C "chỉ chép" | Kế hoạch khung từ chối C khi có viewport (`UnusedTransient`) | Viewport không được ghép thì không có pass |
| Blit 1:1 khi đích không có `COPY_DST` | Đích offscreen luôn có `COPY_DST` | Chuyển sang E-D4 |
| Bench (b): CPU của P ≤ 50 % của F | Cần lượt dựng hai pha | Hoãn cùng nó; chưa đo thời gian |

**Chồng với PR #379.** #379 sửa `gpu/draw.rs` (khoảng +465/−120), `batch.rs`, `context.rs`. Bước này để logic ở `partial.rs`; phần
chạm `draw.rs` gồm `culled_children`, `plan_path`, `choose_path`, `keeps_samples`, `sealed_plan`, đầu `encode_plan`, và khối giữa
`msaa_attachments` và `encode_plan` trong `draw_frame`. Bên vào sau phải ghép tay các chỗ đó. Khi có Layer:

- damage của một lớp phải là khối nguyên (biên `paint` cũ ∪ mới);
- lượt ghép lớp cần nhánh trong `Quads::edges` và số thứ tự con như viewport, nếu không `culled_children` bỏ nhầm pass;
- cây con lồng đã theo nút cha.

### 10.2 Cách làm

- **P**: với mỗi vùng hỏng đã gộp, một lượt xoá rồi mọi lượt cắt vùng đó theo thứ tự list, scissor = vùng ∩ clip. Mỗi lượt bỏ các
  instance ở đầu và cuối không chạm scissor. Instance ở giữa vẫn vẽ, scissor cắt chúng.
- **Lượt xoá đúng từng bit**: ghi màu xoá vào texture 1 × 1 bằng `LoadOp::Clear`, shader chép lại giá trị đã lượng tử. Bản đầu đưa
  màu số thực qua shader và lệch 1 mức sRGB so với D ở một số màu nền; các test cũ của path và gradient bắt được, oracle mới thì
  không (hai màu nền của nó tình cờ khớp). Oracle nay dùng màu nền ngẫu nhiên, và `cleared_regions_have_the_exact_clear_color`
  quét 256 mức cho từng kênh màu.
- **Viewport**: P chỉ vẽ pass của viewport được ghép trong vùng hỏng; C không vẽ pass nào.

### 10.3 Khi nào vẫn vẽ đủ

| Ca | Đường |
|---|---|
| Damage toàn khung (đổi màu xoá, scale, atlas, primitive bị bỏ), `ProfileLevel::Off` | F, hoặc D khi kéo dài |
| Damage ≥ 25 % khung (ngưỡng tạm) | F, D sau 4 khung liền |
| Lớp chính vẽ 4 mẫu | F khi có damage, C khi không |
| Khung đổi số mẫu, hoặc khác khung đã ghi `R` về việc hạ mẫu | F |
| Số target của kế hoạch vượt trần `TargetId` | F |
| Kế hoạch bị từ chối | D, vẽ lại cả viewport ngoài vùng hỏng |
| Khung trước lỗi, bỏ primitive hay bỏ viewport | F |

Ô 3D đã kiểm với P/C (mục 10.8), chỉ trong test vì API 3D chưa mở. Lớp (`Primitive::Layer`) và backdrop chưa có khung thật nào dùng,
nên chưa kiểm; việc của lớp ở mục 10.9.

### 10.4 Kiểm chứng

- **Đỏ trước**: trên mã cũ, oracle đỏ ở hạt 0 khung 1 (P cũ vẽ lại cả list lên nội dung cũ).
- **Oracle** `partial_and_copied_frames_equal_direct_frames`: 30 chuỗi × 40 khung, scale 1 / 1,25 / 2, `Off` và `Auto`, bằng từng
  byte ảnh vẽ thẳng. Số khung: P 571, C 418, F 211.
- **Đột biến** `every_partial_mutation_is_caught`: bảy đột biến của P (bỏ vùng cuối, vùng thiếu ba cột, không xoá, bỏ instance cuối,
  bỏ clip, nhầm viewport, giữ viewport cũ) và ba của damage (`NoOldBounds`, `NoGlyphInk`, `NoTextureDamage`) đều làm oracle đỏ.
  Đột biến thứ tám, `IgnoreDegraded`, do `a_change_of_samples_outside_the_damage_redraws_everything` bắt.
- **Giới hạn của đột biến**: chưa thử vùng thiếu đúng một cột. Damage được nới quanh hình nên cột ngoài cùng có thể không đổi pixel nào.
- Test cũ giả định "luôn F" được sửa: test về đường và ảnh nay đi P/C thật; test về ngân sách, attachment và số mẫu của F tắt P/C
  bằng `PathCaps::default()`. `partial_and_copy_paths_stay_off_until_they_are_proven` bỏ, vì các điều kiện nó liệt kê đã có test.

### 10.5 Việc GPU bớt được (đếm tất định, không phải thời gian)

`small_changes_draw_a_small_part_of_the_screen`, 1280 × 800, scale 1. "Pixel phủ": tổng diện tích quad trong scissor. Chưa tính lần
chép cả khung (mọi khung qua `R`) và pass xoá 1 × 1 của P.

| Thay đổi | Đường | Damage | Lệnh vẽ | Instance | Pixel phủ |
|---|---|---|---|---|---|
| Nút sáng chuyển thẻ | P | 0,55 % | 50 → 8 | 494 → 8 | 1.753.588 → 22.056 (1,26 %) |
| Con trỏ nháy | P | 0,01 % | 50 → 4 | 494 → 4 | 1.753.588 → 476 (0,03 %) |
| Một thẻ đổi chữ | P | 6,98 % | 50 → 8 | 482 → 21 | 1.752.576 → 206.501 (11,78 %) |
| Terminal đổi một dòng | P | 1,39 % | 1 → 4 | 4.690 → 22 | 409.066 → 16.583 (4,05 %) |
| Không đổi | C | 0 % | 50 → 0 | 494 → 0 | 1.753.588 → 0 |

Số lệnh vẽ có thể TĂNG (terminal 1 → 4): mỗi vùng thêm một lượt xoá và lặp lại các lượt cắt nó.

### 10.6 Nợ và rủi ro

- CPU chưa giảm: dựng và tải instance của cả list (chờ #379). Vì vậy chưa có bằng chứng khung nhanh hơn, chỉ có bằng chứng GPU vẽ ít hơn.
- Ngưỡng 25 % và 4 khung vẫn là số tạm (#174).
- Ảnh mới kiểm trên lavapipe. Trên GPU thật và WARP, lượt xoá dựa vào việc giá trị 8 bit đọc từ texture sRGB rồi ghi lại giữ nguyên.
- Texture 1 × 1 (4 byte) không tính vào ngân sách, như pipeline.

### 10.7 Kế hoạch phần cửa sổ (E-D4)

Bước 1 đã làm, bước 2 mới khảo sát, bước 3 mới chuẩn bị bộ đo: xem mục 11.

1. **Đường `R` cho cửa sổ, cờ nội bộ**: gọi `Gpu::scene_events` trước mọi đường trả sớm của khung cửa sổ; đưa texture surface vào
   `draw_frame`; chép bằng `copy_texture_to_texture` khi surface có `COPY_DST` và cùng định dạng, không thì blit 1:1; bề mặt
   `PostMultiplied` chép vào đích trung gian của nó. Oracle ép cả hai cách chép.
2. **`present_with_damage`**: chuyển vùng đã gộp thành gợi ý lúc present. Swapchain luôn nhận đủ khung, nên gợi ý sai chỉ ảnh hưởng
   trình ghép của hệ điều hành. Lần đầu sau đổi cỡ, mất surface hay bỏ khung thì không gửi gợi ý.
3. **Đo trên RTX 5060**: ma trận D/F/P ở 1, 5, 25, 50, 100 %, hai cỡ cửa sổ; chốt `T_partial` và `N` (ADR 0017 QĐ-9.2).
4. **Mở API** `WindowConfig::with_damage_rendering` (mặc định tắt), chỉ sau bước 3.

Khôi phục khi mất surface, đổi cỡ và ẩn cửa sổ là E-D5; bước 1 chỉ cần `R` về Cũ ở các ca đó.

**Cỡ việc**: bước 1 khoảng 500–700 dòng gồm test, bước 2 khoảng 150–200, bước 3 là một example đo cộng bảng số, bước 4 khoảng 100.
ADR 0017 ước lượng E-D4 là 1,5 ngày-agent. Bước 1 nên vào sau #379. Bước 3 cần máy có RTX 5060 và lúc máy rảnh, nên là phần khó hẹn nhất.
**Rủi ro lớn nhất**: chép thêm cả khung mỗi lần present có thể nuốt phần tiết kiệm ở cảnh nhẹ; chỉ bước 3 trả lời được.

### 10.8 Gộp với ô 3D (PR #436, 2026-12-25)

Ba chỗ hỏng mà không báo lỗi biên dịch, mỗi chỗ có test riêng trong `scene3d_tests/damage_tests.rs`:

| Chỗ | Làm sai thì | Cách làm | Test |
|---|---|---|---|
| `ClearState::degraded` | Ô 3D ở 1 mẫu lẫn vào đáp án của phần 2D: mất P/C, hoặc dùng lại `R` cũ khi phần 2D hạ mẫu thật (ảnh sai) | Đọc `effects_degraded` trước `count_scene3d`. Số mẫu của ô nằm trong damage của ô | `a_degraded_cell_does_not_hide_a_change_of_the_2d_samples` |
| `lost` | Nút ngoài vùng hỏng bị coi là mất: khung sau P là F | `skipped != culled`; khung lùi về D thì `culled` rỗng | `a_partial_frame_leaves_the_cells_outside_the_damage_alone`, `a_partial_plan_that_loses_a_node_is_followed_by_a_full_frame` |
| `count_scene3d` | Ô không vẽ lại bị đếm là bị bỏ | Bỏ qua nút trong `culled` | `a_partial_frame_leaves_the_cells_outside_the_damage_alone` |

Thêm hai điều:

- `keeps_samples` đếm mọi target mà ô khai (`NodeKind::targets`: ảnh, depth, attachment), không chỉ một target mỗi nút.
- Oracle P/C có thêm hai loại phần tử: ô 3D ở lớp chính, và viewport chứa ô 3D. Chuỗi ngẫu nhiên của ô (`random_cell_frames_match_a_full_redraw`)
  nay chạy đường P thật.

**Ngân sách chật**: `partial_and_copied_frames_equal_direct_frames_on_a_tight_budget` đổi ngân sách chung của hai bộ vẽ giữa chuỗi.
1.200 khung: P 372, C 215, F 176, D 390 (388 vì `R` không có chỗ), 47 khung bộ vẽ thẳng trả lỗi ngân sách. Mọi khung có ảnh ở cả hai
bên bằng nhau từng byte, và không khung nào mà bộ vẽ có `R` lỗi trong khi bộ vẽ thẳng vẽ được. Có 1 khung ngược lại: bộ vẽ thẳng bỏ 14 hình
và glyph, bộ vẽ có `R` vẽ đủ vì đã thả `R` lúc xin ảnh đích. Đó là đường D không có `R`, không đi qua mã của P/C; chưa tìm nguyên nhân sâu hơn.

### 10.9 Việc PR #379 (lớp) phải làm khi gộp

Đã đối chiếu với `feat/wp-layer-b4-reopen` ở `79c0a75a`. Xung đột văn bản nằm ở `draw.rs`; các điểm dưới đây thì trình biên dịch không báo.

1. **Số thứ tự con.** `partial::prepare` đánh số theo lượt `BatchKind::Viewport`, `culled_children` đánh số theo nút con trực tiếp của lớp
   chính. Hai dãy phải khớp từng phần tử. Ở `79c0a75a` lớp cũng ghép bằng một lượt `Viewport` nên khớp; nếu lớp có loại lượt riêng,
   không ghép (vd. opacity 0) hay ghép nhiều lượt thì P vẽ nhầm nút. `debug_assert_eq!` trong `culled_children` bắt ca lệch số lượng,
   chỉ ở bản debug. Loại lượt mới còn cần nhánh trong `Quads::edges`, và phải được đếm ở `prepare` và `encode_plan`.
2. **`lost` và bộ đếm.** Giữ `lost = skipped != culled`. Bộ đếm lớp nào đọc `skipped` cũng phải bỏ qua nút trong `culled`, như
   `count_scene3d`. Buffer instance chung của các lớp (`layer_quads`) bỏ lớp theo `skipped` là đúng, vì `skipped` đã gồm `culled`.
3. **Lớp lùi vì ngân sách.** Lớp vẽ thẳng thay cho target riêng thì ảnh đổi mà danh sách không đổi. Kết quả đó phải vào damage của
   lớp (như số mẫu của ô 3D), hoặc làm khung thành toàn khung. Không được góp vào `effects_degraded` trước chỗ đọc `degraded`.
4. **Damage là khối nguyên**: biên `paint` cũ ∪ mới của lớp, gồm cả phần tràn của hiệu ứng.
5. **Test**: thêm lớp (có opacity, lồng ô 3D và viewport nếu được phép) vào `Extra` của `partial_tests.rs`; một ca như
   `a_partial_frame_leaves_the_cells_outside_the_damage_alone`, và một ca lớp lùi vì ngân sách ở ngoài vùng hỏng.

## 11. E-D4 bước 1: `R` cho cửa sổ, sau cờ nội bộ (2026-12-25)

Cờ là `WindowConfig::damage_rendering`, `pub(crate)`, mặc định **tắt**; chưa có API công khai. Chỉ test bật nó.

### 11.1 Cách làm

- **Mã mới ở `gpu/scene_output.rs`.** Cửa sổ gọi `draw_to_surface` thay cho `draw`; cờ tắt thì hàm này gọi thẳng `draw`.
- **Đưa `R` lên bề mặt**: có `COPY_DST` thì `copy_texture_to_texture`, không thì một pass blit 1:1 bằng `textureLoad`, không trộn.
  Canvas WebGPU luôn đi blit, vì wgpu 31 chỉ báo `RENDER_ATTACHMENT` cho nó.
- **`PostMultiplied`**: `R` vào đích trung gian của bề mặt, rồi pass chia alpha chạy như cũ. Đích trung gian cần chỗ thì `R` nhường.
- **Mất GPU**: bộ vẽ thay thế cũng bật cờ. Bề mặt tạo lại mà không còn nhận bản chép thì đổi cả bộ vẽ.
- **Sửa kèm một lỗi có sẵn** (offscreen bật `R`): texture màu xoá 1 × 1 của P tạo lười. Nếu GPU lỗi đúng lúc tạo nó, bộ vẽ giữ texture hỏng
  và **mọi khung P sau đó đều lỗi**, dù GPU đã khoẻ. Nay khung lỗi bỏ texture đó (`ClearState::distrust`). Pipeline blit của bước này cũng
  tạo lười nên có cùng luật (`SceneOutput::distrust`). Test: `a_broken_clear_color_is_not_kept`, `a_broken_clear_color_fails_only_its_own_frame`
  (offscreen), `a_broken_blit_pipeline_is_not_kept`. Test offscreen chép sang `main` (`fe7ee82e`, chỉ thêm móc tiêm lỗi `cfg(test)`) thì
  đỏ: sau khung lỗi, khung 3, 5, 7 đi P và đều lỗi "TextureView is invalid"; khung 2, 4, 6 đi F và đúng ảnh.
- **Mức đo `ProfileLevel::Off` không bao giờ đi P hay C**: ở mức đó engine không tính damage nên coi cả khung là hỏng. Bật cờ mà đo ở `Off` thì
  chỉ có F, rồi D từ khung damage lớn thứ 4 liền nhau.

### 11.2 Sự kiện của cửa sổ

| Sự kiện | `R` | Khung vẽ được kế tiếp |
|---|---|---|
| Ẩn, thu nhỏ, `Lost`, `Outdated`, chưa lấy được bề mặt | Giữ | P hoặc C; thay đổi của khung bị bỏ vẫn nằm trong damage |
| Khung lỗi | Cũ | F |
| Đổi DPI | Ghi lại trong khung đó | F |
| Đổi cỡ | Vắng, khung đó đi D | F |
| Hết ngân sách | Vắng | D |
| Mất GPU, kể cả lúc đang ẩn | Mất cùng device | F trên device mới |

Dòng "Mất GPU" và "Hết ngân sách" có test riêng; các dòng còn lại ở `window_events_move_the_scene_as_the_adr_says`.

### 11.3 Kiểm chứng (home1, llvmpipe)

Không có cửa sổ: mỗi khung vẽ lên một texture đại diện, qua đúng các hàm và thứ tự của `Renderer::render`.

- **Oracle từng byte** so với bộ vẽ cờ tắt: ba kiểu bề mặt (chép, blit, `PostMultiplied`), sáu định dạng, 12 chuỗi × 30 khung, xen đổi cỡ,
  DPI, ẩn, mất bề mặt, khung lỗi, đổi màu xoá. Mỗi kiểu: P 116, C 56, F 87, D 10, lỗi 14, bỏ 77.
- **Ngân sách chật**: blit P 49, C 24, F 72, D 136; `PostMultiplied` P 47, C 23, F 71, D 120. 23 khung `PostMultiplied` bị từ chối, bộ vẽ
  cờ tắt cũng từ chối đúng các khung đó.
- **Màu xoá** đúng từng bit ở cả sáu định dạng (`cleared_regions_have_the_exact_clear_color_in_every_format`).
- **Cờ tắt**: bề mặt không xin thêm `COPY_DST`, và một test so khung với `draw` thuần.
- **Đột biến**, đều bị bắt: `AlwaysCopy`, `NoBlit`, `NoEarlyEvents`, `IgnoreFailure`, `StagingKeepsScene`, `KeepBrokenClear`, `KeepBrokenBlit`.
- **Cửa sổ thật**: `a_lost_gpu_is_replaced_with_damage_rendering_on` mất GPU hai lần với cờ bật. Trên home1 nó **SKIPPED** (không có
  màn hình), nên chưa có kết quả tới khi CI Windows chạy.

Số khung của oracle offscreen nay là P 625, C 374, F 201, khác mục 10.4 (571, 418, 211). Mục 10.4 viết trước khi oracle có ô 3D
(10.8); số ở ngân sách chật vẫn đúng như 10.8. Chưa chạy lại oracle trên `main` để xác nhận nguyên nhân.

### 11.4 Việc PR #379 phải ghép trong `draw.rs`

Bước này sửa hai chỗ trong mã của `draw.rs`, còn lại là chú thích:

1. `sealed_plan`: `copy_dst = output.is_some()`. Giữ điều kiện cũ (đọc `usage()` của texture) thì bề mặt chỉ blit được không bao giờ có `R`.
2. `encode_plan`, nhánh `PassWork::Copy`: gọi `output_scene(&mut encoder, target, output)` thay cho `targets.copy_scene_to`.

Oracle offscreen và cửa sổ dùng chung `Script` và `Extra` của `partial_tests.rs`: thêm lớp vào `Extra` một lần là cả hai cùng kiểm.

### 11.5 Khảo sát `present_with_damage` (bước 2, chưa làm)

Đọc mã nguồn wgpu 31.0.1; chưa chạy thử.

- Có API công khai: `Queue::present_with_damage(surface_texture, &[Rect<u32>])`. Vùng tính bằng pixel; wgpu cắt theo bề mặt và bỏ vùng rỗng.
- Danh sách rỗng nghĩa là **cả bề mặt đổi**. Vì vậy đường C không báo được "không có gì đổi".

| Backend | Gợi ý |
|---|---|
| Vulkan (swapchain gốc) | Dùng, khi driver có `VK_KHR_incremental_present`; wgpu tự bật |
| GLES qua EGL | Dùng, khi EGL có swap-buffers-with-damage |
| DX12, Vulkan qua DXGI, Metal, WGL, WebGL, WebGPU | Bỏ qua, present như thường |

Vậy bước 2 không có lợi trên Windows với DX12, chỉ có thể có lợi trên Linux và Android. Nó chỉ là gợi ý cho trình ghép: texture vẫn phải
chứa đủ khung, nên lần chép cả khung không bớt được. Đề nghị để sau phép đo 11.6.

### 11.6 Phép đo trên RTX 5060 (bước 3, đã chuẩn bị, CHƯA chạy)

```sh
bash /d/maconsw/pm/tools/gpu-run.sh /d/maconsw/wt/eng-ed4a ed4a-window-scene "cargo test --release -p macon-engine --lib --locked gpu::window_scene_tests::timing_tests::window_scene_frame_times -- --ignored --exact --nocapture" 3600
```

- Đo D, F, P (chép) và P (blit) ở 1, 5, 25, 50, 100 % damage, và C, ở 1280 × 800 và 2560 × 1440.
- Luật đọc đã ghi trước lần chạy đầu, ở đầu `window_scene_tests/timing_tests.rs`. `T_partial` là mức damage lớn nhất mà `done` của P không
  lớn hơn của D ở cả hai cỡ. Không có mức nào thì không mở cờ.
- Phép đo không gồm present và trình ghép. Nó không trả lời cho `N` (số khung liền trước khi về D).
- `every_timed_case_takes_the_path_it_names` kiểm mỗi ca đi đúng đường nó ghi tên.

### 11.7 Nợ và rủi ro

- Chưa có số đo thời gian nào. Chép cả khung mỗi lần present vẫn có thể nuốt phần tiết kiệm.
- Blit đọc rồi ghi lại màu sRGB; giá trị 8 bit giữ nguyên mới kiểm trên llvmpipe, chưa kiểm trên GPU thật hay trình duyệt.
- Web và Android chỉ kiểm biên dịch. Trên Android, tạm dừng vẫn giữ `R`; chỉ áp lực bộ nhớ mới thả nó.
- Ngưỡng 25 % và 4 khung vẫn là số tạm.
