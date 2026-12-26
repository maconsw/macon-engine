# WP-3D: dữ liệu 3D và bộ vẽ chuẩn ở CPU

Nguồn: kế hoạch 3D của PM (2026-12-23). ADR 0020.

**Trạng thái 2026-12-25:** API công khai đã mở, nhãn Experimental (mục 9, 18), trên nhánh `feat/3d-public-api`. Mục 1 đến 17 ghi lại từng bước lúc mã còn sau
`#[cfg(test)]`; câu nào nói "chỉ trong test" hay "chưa công khai" là đúng ở thời điểm đó. Chưa thử GPU thật; web mới biên dịch.

## 1. Có gì

- `graphics/scene3d.rs`, `pub(crate)`: `MeshData` (kiểm rồi mới nhận, có trần cỡ, hộp bao, byte GPU), `Camera` (phép chiếu depth đảo, chiếu và chiếu
  ngược, tia qua pixel), `pick` (tia chọn tam giác, kín ở cạnh chung). `OrbitCamera` đã dời ra ứng dụng mẫu (`WP-GAME3D.md` mục 3).
- `graphics/scene3d_ref.rs`, chỉ cho test: vẽ lưới có depth từng mẫu, 1 hoặc 4 mẫu, một đèn hướng và ánh sáng nền. Dùng lại raster của `path_ref`.
- `glam` 0.34.4, `default-features = false`, bật `std` và `f64`. Không kéo gói nào khác.

Không có: API công khai, mã GPU, thay đổi ở `gpu/`. Ngoài test chưa ai gọi `scene3d`, nên cả hai module nằm sau `#[cfg(test)]` và
`glam` ở `[dev-dependencies]`: bản phát hành không có mã 3D, ứng dụng dùng engine không kéo `glam`.

## 2. Kiểm bằng gì

- Giá trị tính tay: pixel và depth của điểm biết trước, cỡ và depth của tường, nửa pixel ở 4 mẫu, góc đèn, pháp tuyến khi kéo giãn không đều.
- Đường tính thứ hai: mỗi mẫu của ảnh so với vật gần nhất theo `pick`. `pick` không dùng raster. Mẫu mà tia ở bốn điểm cách nó 1/128 px không cho cùng
  kết quả thì bỏ qua (đỉnh snap về 1/256 px); số bỏ qua có trần trong test.
- Đổi thứ tự ba khối đan nhau: ảnh và depth giống từng bit ở cả sáu thứ tự.
- Hai tường trùng nhau tuyệt đối: vật đứng trước trong danh sách thắng ở mọi mẫu (ADR 0020 QĐ-3).

Dung sai 1e-6 đơn vị cảnh của phép chiếu rồi chiếu ngược được ghi trước lần chạy đầu.

## 3. Đột biến

17 đột biến, chọn lúc chạy bằng biến môi trường trên một bản chép của cây; kit không commit. Lần đầu bốn cái sống:

| Đột biến sống | Xử lý |
|---|---|
| Bỏ bù dấu của ma trận soi gương | Đoạn bù thừa: hai lần đảo dấu tự triệt tiêu. Đã bỏ khỏi mã |
| Bỏ mặt cắt gần; `t_min` của tia không theo góc nhìn | Thiếu test. Thêm `near_and_far_planes_cut_a_cube_open`, nay đỏ |
| Bỏ mặt cắt xa | Tương đương: điểm quá mặt xa có depth âm, phép so với nền 0 đã loại. Giữ mặt cắt cho giống GPU |

Sau khi sửa: 16 đỏ, 1 tương đương.

## 4. Còn lại

- Trần 2²² đỉnh và tam giác: tạo và vẽ được trên lavapipe (mục 7); chưa thử GPU thật. Phép đo thời gian đã đăng ký, chưa chạy (mục 14).
- Test 36 cái đầu đỏ trước khi có mã, nhưng đỏ vì hàm chưa viết; khả năng bắt lỗi do mục 3 chứng minh.
- Bước 6 và 7 xong (mục 7, 8), chỉ biên dịch trong test. Bước kế: 8 (mở API), chờ chủ dự án duyệt chữ ký (mục 9). Phần chọn số mẫu
  của việc 4 đã viết trước, không cần chữ ký (mục 10). Việc 2 xong (mục 13).
- Bước 8 xong ngày 2026-12-25 (mục 18).

## 5. Bộ đọc `.glb` (issue #298)

`graphics/scene3d/gltf_load.rs`, `pub(crate)`, chỉ biên dịch trong test; `gltf` 1.4.1 ở `[dev-dependencies]`, `default-features = false`.
`load(&[u8])` trả danh sách vật: `MeshData`, ma trận, `baseColorFactor` tuyến tính. Đọc gì, không đọc gì: `//!` đầu tệp.

- **Lệch ADR 0020:** ADR ghi đọc tệp mô hình nằm ngoài engine (ứng dụng mẫu). Bản này đặt trong engine nhưng chỉ cho test, nên bản phát hành
  vẫn không có mã đọc tệp và không kéo `gltf`. Đã quyết (mục 9, S5) và đã làm: nay ở `examples/model_viewer/glb.rs`.
- `gltf` 1.4.1 panic ở hai chỗ với tệp hỏng, bộ đọc kiểm trước: độ dài `.glb` nhỏ hơn 12; `POSITION` trỏ ra ngoài `accessors`. Accessor được
  đọc bằng mã riêng có kiểm biên, không qua `Reader` của `gltf`.
- Trần (đề xuất, chưa đo): tệp 256 MiB, khối JSON 4 MiB (kiểm trước khi giải mã, issue #332), 4.096 vật; đỉnh và tam giác của cả mô hình
  bằng trần của một lưới (2²²).
- Texture bị bỏ qua, không báo lỗi; vật lấy `baseColorFactor`.
- Tệp mẫu của test được dựng bằng mã, không có tệp mô hình nào trong repo.
- `serde_json` (đi theo `gltf`) thêm `impl PartialEq<Value>` cho số, làm một `assert_eq!` với `[]` ở test texture không suy được kiểu; đã ghi kiểu rõ.
- Chưa chạy `cargo deny` ở máy kiểm (chưa cài); CI chạy.

## 6. Depth trong pool và kế hoạch khung (bước 5)

Chỉ `pub(crate)`, không có API công khai mới. Chưa khung nào cấp depth: `encode_plan` có `debug_assert!` chặn pass có depth tới bước 7.

- `targets/book.rs`: `TargetFormat::Depth32Float` (4 byte mỗi mẫu), `TargetKind::Depth`, `TargetDesc::depth(cỡ, số mẫu)`, usage chỉ `ATTACHMENT`.
  Byte depth đi qua đúng đường của mọi target tạm trong sổ pool, tức vào `ResourceBudget`.
- `targets.rs`: pool tạo texture theo định dạng của mô tả, không còn luôn theo định dạng đích.
- `plan.rs`: trường `PassDesc::depth`, `None` ở mọi pass 2D. Pass 3D luôn xoá depth về 0 và bỏ nó sau pass, nên không có thao tác nạp/lưu riêng.
- Luật **K14** (`DepthMismatch`), kiểm sau K13 (thao tác), trước K8: chỉ pass `Draw` có depth; target phải là `Depth32Float`, cùng cỡ và số mẫu với
  đích vẽ, usage đúng `ATTACHMENT`. Depth cũng chịu K1, K3, K11; K10 đòi có ít nhất một pass gắn nó.

Kiểm bằng: ca sai đúng một điều kiện cho từng vế của K14; byte tính tay theo bảng ADR 0020 QĐ-6; mô hình kế hoạch tuỳ ý so với bộ kiểm tham chiếu,
30 % kịch bản có depth; mô hình sổ pool thêm bốn khoá depth; tạo và gắn texture depth thật ở 1 và 4 mẫu trên adapter phần mềm.
Sáu test đỏ trên bản chỉ có kiểu dữ liệu, chưa có luật. Chưa chạy kit đột biến cho K14.

Bước 7 quyết: **chưa thêm** cờ này, vì chưa có số đo trên GPU dạng tile. Câu hỏi gốc: có thêm cờ `TRANSIENT` cho depth 4 mẫu khi adapter tiết kiệm bộ nhớ thật hay không (attachment màu đã làm); hiện K14 từ chối cờ này.

## 7. Kho lưới bền trên GPU (bước 6)

`gpu/meshes.rs`, `MeshStore`, chỉ biên dịch trong test. Buffer đỉnh (24 byte mỗi đỉnh) và buffer chỉ số `u32` sống qua khung. Hợp đồng của kho
texture (ADR 0013, ADR 0015): tay cầm có thế hệ, sổ `ResourceLedger` riêng, huỷ thì byte về khi GPU xong submit kế tiếp, mất device thì tay cầm chết
mà huỷ vẫn `Ok`. Loại mới `ResourceKind::AppMesh`: trần cứng, không bao giờ bị đuổi.

- Lỗi CPU trả `Err` và không đổi gì: vượt ngân sách, buffer lớn hơn `max_buffer_size` thật của device (cả hai là `Error::Budget`), mất device.
- Lỗi GPU thành trạng thái `Failed`; lưới đó không vẽ được và vẫn tính byte tới khi huỷ.
- Kết quả GPU biết ngay trong lời gọi tạo, nên bên trong chưa có trạng thái chờ. Web cần trạng thái này (error scope không đồng bộ).
- Dữ liệu ghi theo khối 1 MiB: byte CPU tạm không tăng theo cỡ lưới. Staging của wgpu theo trần 64 MiB như texture, đếm riêng với texture.

Kiểm: 9 test, đỏ trên bản chỉ có khung hàm. Lỗi validation là lỗi thật của một device có `max_buffer_size` 64 KiB. Test
`the_largest_mesh_can_be_created_and_drawn` (`#[ignore]`, chạy tay) tạo và vẽ lưới đúng trần, 2²² đỉnh và 2²² tam giác, 144 MiB, trên lavapipe.

## 8. Pass 3D (bước 7)

`gpu/scene3d.rs`, `gpu/scene3d.wgsl`, chỉ biên dịch trong test.

- `SceneCell::plan` khai ảnh kết quả, attachment 4 mẫu (nếu có) và depth, rồi thêm một pass có depth vào `FramePlan`. Kế hoạch qua đủ luật K1–K14. Từ mục 15 pass đó là `PassWork::Scene3d`.
- `ScenePass::encode` ghi pass: xoá depth về 0, so `Greater`, bỏ depth sau pass. Không có bind group; dữ liệu từng vật đi trong buffer theo instance.
- Vật có ma trận không dùng được, tích ma trận tràn `f32`, hoặc lưới không vẽ được: bỏ và đếm.
- Ma trận vật × camera nhân bằng `f64`; `scene3d_ref` đổi theo (ADR 0020 QĐ-9). Cảnh cách gốc 10⁶ đơn vị cho đúng ảnh như ở gốc.
- `Gpu::encode_plan` gọi pass này từ mục 15.

### Dung sai so với GPU

Luật nằm ở `//!` của `scene3d_ref.rs`, commit trước lần chạy GPU đầu tiên (`77b9a029`). **Lần chạy đầu: 6 pixel sai trên 14.533 pixel có vật** (12 lượt: 6 cảnh ×
1 và 4 mẫu), đều ở 4 mẫu. Luật được sửa hai chỗ **sau** khi thấy kết quả; ảnh hưởng chỉ ở 4 mẫu:

| Giả định sai của luật đầu | Bằng chứng, không dùng bộ vẽ chuẩn 3D | Sửa |
|---|---|---|
| Một lần làm tròn 8 bit mỗi pixel | Màu phẳng, mép phủ 1–3 mẫu: resolve của lavapipe lệch 1 mã ở 65/360 giá trị, không lệch 2. Bốn mẫu giống nhau thì không thêm sai số | Pixel có mẫu khác nhau: dung sai 1 cho lưu mẫu và 1 cho resolve |
| Pixel phủ kín thì `centroid` là tâm pixel | Shader dò: `position` luôn ở tâm, biến nội suy `centroid` lệch 0,03–0,06 px ở một số pixel phủ kín | Khoảng màu tính trên các mẫu bị phủ, cho mọi pixel |

Sau khi sửa: 0 pixel sai ở cả 12 lượt trên lavapipe (home1). Pixel không chắc tối đa 3,1 % số pixel có vật (trần 5 %).

14 đột biến của shader và pass (bỏ `centroid`, nội suy tuyến tính, bỏ lật mặt sau, đảo mặt trước, `GreaterEqual`, bỏ ghi depth, bỏ chuẩn hoá ở đỉnh hay ở pixel, pháp
tuyến bằng ma trận vật hay nghịch đảo chuyển vị, nhân ma trận bằng `f32`, bỏ chặn trên, bỏ chặn dưới, sai bản ghi): cả 14 đỏ với luật đã sửa. Kit không commit.

WARP (CI Windows của `main` `fddc2a98`, run 51501795802): cũng 0 pixel sai ở cả 12 lượt.

Hai việc bổ sung sau khi merge #362:

- Buffer bản ghi vượt `max_buffer_size`: `SceneCell::plan` trả `TooManyObjects` trước khi cấp hay khai target. Đếm theo số vật của cảnh, kể cả
  vật sẽ bị bỏ. Trước đó lỗi chỉ lộ ra ở wgpu, lúc tạo buffer trong pass.
- `tools/check_boundaries.py` báo lỗi khi kiểu `glam` lộ ở API công khai (WP-GAME3D mục 8).

Chưa kiểm: GPU thật (RTX 5060), web, di động. Pass chưa có đường nào tới cửa sổ nên chưa kiểm được ở cửa sổ thật; sau bước 8 thì mở ứng dụng mẫu,
đặt hai khối đan nhau, xoay và xem đường giao, rồi đổi cỡ cửa sổ.

## 9. Chữ ký cho bước 8 — CHỦ DỰ ÁN DUYỆT 2026-12-25

Nguyên văn, kèm ba làm rõ ở hàng S1 bên dưới; nhãn Experimental. PM chuyển lời chủ dự án: "oke duyệt API 3D". Đổi chữ ký nào thì phải hỏi lại.

Bám mục 3 của ADR 0020; chỗ khác ADR được ghi ở dưới. Mọi mục là cộng thêm.

```rust
// graphics/scene3d.rs, công khai lại ở `macon_engine::graphics`
#[derive(Debug, Clone)]
pub struct MeshData { /* riêng tư; clone rẻ */ }
impl MeshData {
    pub fn new(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, indices: Vec<u32>) -> Result<Self, Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshHandle { /* riêng tư */ }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MeshStatus { Pending, Ready, Failed(MeshFailure) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MeshFailure { OutOfMemory, Validation }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3d { /* riêng tư */ }
impl Camera3d {
    /// `fov_y`: góc mở dọc, radian.
    pub fn new(eye: [f32; 3], target: [f32; 3], up: [f32; 3], fov_y: f32, near: f32, far: f32) -> Result<Self, Error>;
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Light3d { pub to_light: [f32; 3], pub diffuse: f32, pub ambient: f32 }
impl Light3d { pub fn new(to_light: [f32; 3], diffuse: f32, ambient: f32) -> Self; }

#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Object3d { pub mesh: MeshHandle, pub transform: [[f32; 4]; 4], pub color: Color }
impl Object3d {
    pub fn new(mesh: MeshHandle, color: Color) -> Self; // ma trận đơn vị
    pub fn with_transform(self, transform: [[f32; 4]; 4]) -> Self;
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Scene3dPrimitive {
    pub rect: Rect, // dp
    pub background: Color,
    pub camera: Camera3d,
    pub light: Light3d,
    pub objects: Arc<[Object3d]>,
}
impl Scene3dPrimitive {
    pub fn new(rect: Rect, camera: Camera3d, light: Light3d, objects: impl Into<Arc<[Object3d]>>) -> Self; // nền trong suốt
    pub fn with_background(self, background: Color) -> Self;
}

// enum Primitive  { …, Scene3d(Scene3dPrimitive) }
// enum Error      { …, InvalidScene(String) }
// struct Diagnostics { …, pub mesh_draws_skipped: u64, pub scenes_skipped: u64 }

// Context và OffscreenRenderer
pub fn create_mesh(&mut self, mesh: &MeshData) -> Result<MeshHandle, Error>;
pub fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), Error>;
pub fn mesh_status(&self, mesh: MeshHandle) -> Result<MeshStatus, Error>;
```

### Quyết định sau review (2026-12-24)

S2–S6 do Opus quyết, chủ dự án giao; đây không phải lời của chủ dự án. **S1 do chính chủ dự án duyệt ngày 2026-12-25.**

| # | Câu hỏi | Quyết |
|---|---|---|
| S1 | Duyệt chữ ký ở trên? | **Có, nguyên văn: chủ dự án duyệt 2026-12-25** (PM chuyển lời), kèm ba làm rõ hợp đồng: `diffuse`/`ambient` âm hoặc không hữu hạn tính là 0; `scenes_skipped` không cộng `over_budget`; tài liệu `effects_degraded` nêu cả ô 3D |
| S2 | `MeshFailure` riêng hay dùng lại `TextureFailure`? | `MeshFailure` riêng. Không có `DeviceLost`, vì khi đó `mesh_status` trả `Error::DeviceLost` |
| S3 | Có `MeshStatus::Pending` ngay từ đầu dù native chưa bao giờ trả nó? | Có. Lưới `Pending` **vẫn vẽ được**; tài liệu của `MeshStatus` phải ghi rõ |
| S4 | Nhận luật dung sai đã sửa ở mục 8? | Nhận (review Opus). Sửa ADR 0020 QĐ-9 đi ở PR riêng, chờ chủ dự án duyệt. Ca 1 mẫu giữ 1/255 |
| S5 | Bộ đọc `.glb` ở đâu (mục 5)? | Chuyển ra ứng dụng mẫu ở bước 9. Trước đó chỉ trong test; engine không kéo `gltf` vào bản phát hành |
| S6 | Trần số vật mỗi cảnh? | Không đặt hằng. Byte bản ghi (144 mỗi vật) đi qua phép nhận chỗ như byte instance, và phải kiểm `max_buffer_size` (việc 4 của bước 8) |

### Việc của bước 8

1. **Xong (mục 18).** Chuyển `glam` sang `[dependencies]`; bỏ `#[cfg(test)]` của `scene3d`, `gpu/meshes`, `gpu/scene3d` (không phải của `gltf_load` và `scene3d_ref`).
2. **Xong, còn sau `#[cfg(test)]` (mục 13).** Thêm `MeshStore` vào `Gpu`: byte vào `held_outside_pool` và `texture_budget`, ngân sách qua `Gpu::admit`; gọi `drain_progress` đầu khung, `note_submit` và
   submit rỗng khi khung bị từ chối, như kho texture.
3. **Xong, còn sau `#[cfg(test)]` (mục 15).** Nối `SceneCell::plan` vào cây target và `ScenePass::encode` vào `encode_plan`, sau khi việc sửa đường vẽ lớp xong. Pass 3D cần một loại `PassWork` riêng, vì `Draw(LayerIndex)`
   chỉ tới lớp 2D; K14 đổi theo.
4. **Xong, còn sau `#[cfg(test)]`, trừ hai trường công khai của `Diagnostics` (mục 15).** Hạ về 1 mẫu rồi bỏ ô khi thiếu chỗ (QĐ-6), bộ đếm (QĐ-7), damage nguyên khối (QĐ-8), profiler. Buffer bản ghi (144 byte × số vật)
   vượt `max_buffer_size` của device thì `SceneCell::plan` đã trả `TooManyObjects`; bước này bỏ ô và đếm `scenes_skipped` (S6).
5. Điều kiện chặn merge của QĐ-8: khung không có 3D giữ nguyên kế hoạch và golden. Bằng chứng ở mục 15; phải kiểm lại khi bỏ `#[cfg(test)]`.

## 10. Hạ mẫu và bỏ ô khi thiếu chỗ (bước 8, một phần việc 4)

`SceneCell::hold` và `SceneCell::raise` ở `gpu/scene3d.rs` (trước 2026-12-25 là một hàm `fit`; vì sao tách: mục 15), chỉ biên dịch trong test,
không có API công khai mới. Hai hàm chỉ đọc: trả thứ phải thả trước, hoặc `None`.

- `hold`, lúc dựng: chỗ cho 1 mẫu; `None` là bỏ ô. `raise`, sau khi dựng: chỗ cho depth và attachment 4 mẫu; `None` là vẽ 1 mẫu.
- Thang của mỗi bước: giữ mọi thứ, thả ô rảnh của pool, thả cả `R`. Phép so dùng chung với phép chọn số mẫu của khung 2D
  (`samples::room_for`, tách từ `choose_samples`, hành vi 2D không đổi).
- Hệ quả của thang: `R` bị thả trước khi ô 3D hạ mẫu, giống attachment của khung 2D. Khớp ADR 0015 QĐ-4 (thả `R` ở bước 3, trước hạ mẫu ở
  bước 5). **Đã nhận** (2026-12-24, review độc lập theo ủy quyền của chủ dự án).
- Điều kiện khi nối: hỏi trước `choose_path` và trước khi pin `R`; khung có `scene_reads` thì tính `R` là phần đang giữ, không
  được thả (tham số `scene_reads`).
- Nhu cầu gồm target (36 hoặc 8 byte mỗi pixel), bản ghi 144 byte mỗi vật và một instance 64 byte để ghép ảnh. Thiếu CPU thì bỏ ô ngay.
- Phép hỏi chỗ và phép cấp lấy danh sách target từ cùng một hàm, nên số byte xin và số byte cấp không lệch nhau.

Kiểm bằng ba test: mô hình `u128` quanh mọi ngưỡng của thang ở cả hai bước; tràn số; trần đúng bằng nhu cầu so với byte pool cấp thật.

Phần còn lại của việc 4 làm cùng lúc nối vào `encode_plan`: mục 15.

## 11. Kiểu của mục 9, chưa công khai (bước 8, phần không cần S1)

`graphics/scene3d.rs`, đều `pub(crate)` và chỉ biên dịch trong test. S1 vẫn chờ chủ dự án: `Primitive`, `Error`, `Diagnostics` không đổi,
`glam` vẫn ở `[dev-dependencies]`.

- Đã có từ trước, dùng lại: `MeshData` và phép kiểm của nó, phép chiếu `Camera`, `usable_model`.
- Chuyển từ `gpu/meshes.rs` sang: `MeshHandle`, `MeshStatus`, `MeshFailure`. Thêm `MeshStatus::Pending`; kho vẽ lưới `Pending` như lưới `Ready` (S3).
- Mới: `Camera3d`, `Light3d`, `Object3d`, `Scene3dPrimitive`. Mỗi kiểu có một hàm nội bộ trả dữ liệu cho bộ vẽ; quy tắc về dữ liệu xấu nằm ở đó:

| Dữ liệu | Kết quả |
|---|---|
| `Camera3d`: tham số không cho phép chiếu | Lỗi ngay ở `new`, nêu tham số nào sai |
| `Light3d`: `diffuse`, `ambient` âm hoặc không hữu hạn | Tính là 0, từng số riêng |
| `Light3d`: `to_light` không hữu hạn hoặc dài 0 | Chỉ còn ánh sáng nền (đề xuất; mục 9 chưa nêu) |
| `Object3d`: ma trận không hữu hạn hoặc hàng cuối khác (0, 0, 0, 1) | Bỏ vật và đếm (ADR 0020 QĐ-7) |
| `Object3d`: ma trận suy biến hoặc soi gương | Hợp lệ (ADR 0020 QĐ-2) |

**Lệch chữ ký mục 9, có chủ đích:** `MeshData::new` trả `MeshError`, `Camera3d::new` trả `CameraError`, không phải `Error`, vì `Error::InvalidScene` là API
công khai còn chờ duyệt. Đề xuất khi mở: đổi kiểu trả về thành `Error` và bọc chuỗi của hai lỗi này; chuỗi đã bắt đầu bằng "mesh" hoặc "camera".

Việc 1 của bước 8 vì vậy còn: đổi `pub(crate)` thành `pub`, đổi kiểu lỗi, chuyển `glam`. `Primitive::Scene3d` của khung (mục 15) dùng đúng các kiểu này;
`Gpu::encode_scene3d` đổi `Object3d` sang đầu vào của pass và đổi `Color` sang tuyến tính bằng hàm `gpu` đang dùng cho 2D. `Scene3dPrimitive` là `pub` chỉ vì
`Primitive` là `pub`; module chứa nó vẫn không công khai.

## 12. Nội dung đề nghị cho PR ADR riêng: ngoại lệ của ADR 0015 QĐ-10

Chưa sửa ADR nào. PR này chờ chủ dự án duyệt, và phải vào trước khi nối pass 3D vào khung (việc 3 của bước 8).
Việc nối đã viết theo đề nghị này nhưng còn sau `#[cfg(test)]` (mục 15).

**Mâu thuẫn.** ADR 0015 QĐ-10, gạch "MSAA", ghi: "Ở `Off` và `X4`, mọi pass vẽ hình của một khung cùng số mẫu". ADR 0020 QĐ-6 cho ô 3D hạ về 1 mẫu khi thiếu
chỗ, và `SceneCell::raise` (mục 10) chọn số mẫu cho từng ô. Ở `X4`, một khung vì vậy có thể có ô 3D 1 mẫu cạnh pass 2D 4 mẫu. Chiều ngược lại cũng có thể: phần 2D
xin attachment trước, thiếu chỗ thì về 1 mẫu, rồi một ô 3D nhỏ hơn vẫn vừa ở 4 mẫu.

**Câu đề nghị thêm vào cuối gạch "MSAA" của ADR 0015 QĐ-10:**

> **Ngoại lệ, pass 3D (ADR 0020 QĐ-6):** ở `X4` và `Auto`, mỗi ô `Scene3d` xin 4 mẫu, thiếu chỗ thì 1, độc lập với pass 2D và với ô 3D khác. Ở `Off`, ô 3D luôn 1 mẫu.
> Luật "cùng số mẫu" vẫn áp cho mọi pass vẽ hình 2D của khung. Trong một pass 3D, attachment màu, depth và pipeline vẫn phải cùng số mẫu (K14).

**Vì sao chấp nhận được**

- Ô 3D vẽ vào target riêng và luôn trả ảnh 1 mẫu; lớp cha chỉ ghép ảnh đó. Không pass nào đọc target nhiều mẫu của pass khác, nên lệch số mẫu không
  làm sai kế hoạch khung: luật K kiểm số mẫu trong từng pass, không so giữa các pass.
- Ô 3D ở 4 mẫu tốn 36 byte mỗi pixel, ở 1 mẫu tốn 8. Bắt cả khung cùng số mẫu thì một ô 3D lớn kéo mọi path 2D về 1 mẫu, hoặc bị bỏ dù còn đủ chỗ cho 1 mẫu.
- Cái giá: mép của ô bị hạ có răng cưa cạnh nội dung 2D mịn. Ứng dụng biết qua `effects_degraded`.

**Các chỗ khác của ADR 0015 cần nói rõ trong cùng PR**

| Chỗ | Đề nghị |
|---|---|
| QĐ-10, "MSAA và vẽ một phần": "MSAA bật" xét theo pass gốc | Giữ nguyên. Số mẫu của ô 3D không tính vào phép xét này: ô 3D là khối nguyên với damage (ADR 0020 QĐ-8) và được ghép như ảnh |
| QĐ-10, câu nói `Auto` chưa có mã | Sửa: `Msaa::Auto` đã có mã; với ô 3D nó xin 4 mẫu như `X4` |
| QĐ-3, hàng `MsaaAttachment`: thiếu chỗ thì "khung đó vẽ 1 mẫu"; QĐ-4 bước 5 | Nói rõ hai câu này là của phần 2D; ô 3D hạ riêng từng ô, theo thang ở mục 10 |
| QĐ-15, chất lượng thực tế và lịch thử lại | Ô 3D bị hạ mẫu hoặc bị bỏ phải được ghi như phần tử thiếu chất lượng, để được thử lại khi ngân sách đổi. Nếu không, cảnh đứng yên giữ ảnh 1 mẫu mãi |

**Phương án khác.** (B) Hạ cả khung về 1 mẫu khi một ô 3D thiếu chỗ: giữ được luật cũ, nhưng 2D xấu đi vì 3D. (C) Bỏ ô 3D thay vì hạ mẫu: giữ được luật cũ,
nhưng trái ADR 0020 QĐ-6 và mất cả cảnh. Đề nghị chọn ngoại lệ ở trên.

Nhãn: "(B)" và "(C)" ở đây là tên hai phương án bị loại; "đường C" ở mục 15 và 16 là chuyện khác, tức `RenderPath::RetainedCopyOnly`: khung không đổi thì chỉ chép `R`.

**Dòng lịch sử đề nghị cho ADR 0015:** "sửa N: QĐ-10 thêm ngoại lệ số mẫu cho pass 3D theo ADR 0020 QĐ-6; QĐ-15 nêu ô 3D. Luật cho pass 2D không đổi."

## 13. Kho lưới trong `Gpu` (bước 8, việc 2)

`Gpu` giữ một `MeshStore`; `Gpu::create_mesh`, `destroy_mesh`, `mesh_status` là `pub(crate)`. Trường, hàm và mọi chỗ gọi đều sau `#[cfg(test)]`:
không có API mới. Khi mở API (việc 1): bỏ các `#[cfg(test)]` đó, và làm mục "Quyết ở việc 1" dưới đây.

- **Byte:** cộng ở một chỗ, `Gpu::fixed_bytes`, nên `gpu_bytes_held`, `held_outside_pool` và `texture_budget` cùng thấy. Kho lưới nhận phần còn lại
  sau atlas, pool, bề mặt và texture.
- **Tạo lưới** qua `Gpu::admit` (`Item::AppMesh`): `R` bị thả trước khi tạo, như texture.
- **Byte về:** `note_submit` sau submit của khung; `drain_progress` ở đầu lần thử vẽ, ở đầu lượt phát sự kiện, và sau lần đọc ảnh offscreen.
- **Khung bị từ chối** (bề mặt `PostMultiplied`): kho gửi submit rỗng nếu còn byte chờ. `PostMultipliedOutput::refusal` cũng phải trừ byte chờ của
  lưới; thiếu nó thì khung chỉ đang chờ GPU bị coi là lỗi cứng và vòng `Continuous` dừng (issue #281). Bản kế hoạch chưa ghi chỗ này.
- **Mất device:** kho dùng chung `GpuHealth` với kho texture. Byte chờ về 0, `mesh_status` và `create_mesh` trả `DeviceLost`, huỷ vẫn `Ok`; bộ vẽ
  thay thế trả `InvalidHandle` cho tay cầm cũ.

Kiểm: năm test (`gpu/meshes/window_tests.rs` và `retained_target_is_shed_before_an_app_mesh`), cả năm đỏ khi kho đã ở trong `Gpu` mà chưa có chỗ
nối nào.

Quyết ở việc 1:

- Hai kho không lấy lại byte chờ của nhau. Huỷ lưới rồi tạo texture ngay trong ngân sách đầy thì nhận `Budget` tới khi một khung sau đó xong
  (và ngược lại); huỷ rồi tạo cùng loại thì kho tự chờ GPU. **Chấp nhận tới việc 1, và là điều kiện chặn mở API** (2026-12-24, review độc lập theo ủy quyền của chủ dự án):
  thiếu chỗ thì rút tiến độ cả hai kho, rồi chờ GPU nhiều nhất một lần nếu tổng byte chờ đủ bù; thêm test hai chiều.
- `ResourceStats::pending_release_bytes` chỉ gồm texture; `gpu_bytes_held` đã gồm lưới.

## 14. Phép đo mốc 1.5: đã chạy 2026-12-26

`scene3d_frame_times` ở `gpu/scene3d/tests/timing_tests.rs`, `#[ignore]`: 100, 1.000, 10.000 vật và lưới ở trần 2²², ô 1920 × 1080, 4 mẫu, bản release trên
GPU thật. Tải, thứ tự A/A', luật ổn định và luật đọc nằm ở `//!` của tệp, ghi trước khi có số nào.

- Không có ngưỡng đạt; chỉ có điều kiện "đủ dữ liệu". Ngưỡng xét instancing (CPU ở 10.000 vật quá một phần tư khung 60 Hz) là **đề xuất**.
- Phần không phụ thuộc máy (mọi vật được vẽ, thứ tự cân bằng, luật đọc) có test thường. Đường chạy trên GPU thật chạy lần đầu ngày 2026-12-26 (kết quả dưới đây).
- **Kết quả, 2026-12-26**, RTX 5060, Vulkan, driver 621.47, mã `3e6c1b18`; mọi ca ổn định ngay lượt đầu. Trung vị / p95, ms:

  | Cảnh | `cpu` | `done` |
  |---|---|---|
  | 0 vật | 0,056 / 0,071 | 0,149 / 0,297 |
  | 100 vật | 0,105 / 0,142 | 0,233 / 0,282 |
  | 1.000 vật | 0,523 / 0,641 | 0,741 / 0,882 |
  | 10.000 vật | 4,678 / 5,053 | 5,129 / 5,557 |
  | Lưới ở trần 2²² | 0,075 / 0,092 | 1,238 / 1,362 |

  Tạo lưới ở trần mất 78,6 ms (72,5 tới 83,1), một lần. 10.000 vật vượt ngưỡng xét instancing (4,17 ms) nên đã mở issue #488; chưa làm.

- Ghi thêm trước lần chạy đầu: chỉ RTX 5060 mới tính là lượt đo; lượt đầu không ổn định thì chạy lại và lấy lượt hai cho **mọi** ca. GPU được chờ rảnh sau
  mỗi khung nên có thể hạ xung: `done` không đại diện cho số khung mỗi giây khi vẽ liên tục.
- Chưa có phép so thời gian khung 2D trước và sau (ADR 0020 QĐ-8). Việc 3 đã xong nên làm được khi bỏ `#[cfg(test)]`.

- **Lệnh cho lượt đo RTX 5060** (chạy ở gốc cây, máy không làm việc khác; tên test đã kiểm bằng `--list` ở bản release):

```sh
cargo test --release -p macon-engine --lib --locked gpu::scene3d::tests::timing_tests::scene3d_frame_times -- --ignored --exact --nocapture
```

## 15. Ô 3D trong khung (bước 8, việc 3 và phần còn lại của việc 4)

Mọi thứ sau `#[cfg(test)]`, không API công khai. Làm trên PR #379 (đường vẽ lớp) trước, rồi tách sang `main` ngày 2026-12-25 mà không mang mã lớp nào;
phần để lại: mục 17.

> **Số mẫu** theo sửa 20 của ADR 0015 (PR #416, chủ dự án duyệt 2026-12-25): ô 3D xin 4 mẫu ở `Msaa::X4` và `Msaa::Auto`, 1 mẫu
> ở `Off`, và tự hạ về 1 mẫu mà không kéo theo phần 2D hay ô khác. Chỗ chọn: `Gpu::scene3d_samples` (`gpu/draw/scene3d.rs`).

**Kế hoạch khung**

- `Primitive::Scene3d` là lá của danh sách vẽ. Ô thành một nút lá của cây target (`NodeKind::Scene3d`), con của lớp chính hoặc của một viewport; lớp cha ghép
  ảnh của nó như ảnh của viewport.
- Pass 3D là `PassWork::Scene3d`, nhóm timestamp `PassGroup::Scene3d`. **K14 mới:** pass có depth khi và chỉ khi nó là pass 3D.
- Pass 3D bị kế hoạch từ chối, hay hết `TargetId`: chỉ mất ô đó. Hết `TargetId` khi khung nhiều mẫu thì phần 2D về 1 mẫu trước, như viewport.
- Bộ vẽ trên `main` chưa vẽ lớp (WP-LAYER b4), nên ô trong một lớp mất cùng cả lớp và không được đếm riêng.

**Chỗ và số mẫu**

- **Quyết định 2026-12-25 (review độc lập theo uỷ quyền của chủ dự án; không phải lời của chủ dự án):** ô 3D phải về 1 mẫu trước khi hình 2D nào
  bị bỏ (ADR 0015 QĐ-4, ADR 0020 QĐ-6), và ô 4 mẫu không được đẩy phần 2D về 1 mẫu. Cách làm:
  1. Lúc dựng, ô chỉ xin chỗ cho 1 mẫu (`hold`): cấp ảnh kết quả, giữ chỗ 4 byte mỗi pixel cho depth trong sổ của pool (`PoolBook::hold_depth`), chưa tạo depth.
  2. Dựng xong, phần 2D xin attachment trước.
  3. `Gpu::settle_scene3d` trả phần giữ chỗ và nâng từng ô lên 4 mẫu nếu còn chỗ (`raise`), theo thứ tự danh sách. Không dựng lại khung.
- Cả ba bước đứng trước `choose_path` và trước khi pin `R`. Bỏ ô mà `R` góp vào phần thiếu thì `R` bị thả.
- Hệ quả: mọi ô có chỗ ở 1 mẫu trước khi ô nào lên 4 mẫu. Ô 1 mẫu vẫn nhận chỗ theo thứ tự danh sách như viewport, nên vẫn có thể lấy chỗ của
  hình đứng sau hay của attachment 2D.
- **Trần vừa đủ không làm tạo lại texture.** Bản trước tính depth giữ chỗ đủ byte dù pool còn depth rảnh của khung trước, tức tính hai lần. Khi trần dư
  chưa tới 4 byte mỗi pixel của ô, mỗi khung tạo lại 2 đến 6 texture (số mẫu thì đứng yên, không dao động giữa 1 và 4). Nay một depth rảnh cùng cỡ,
  1 hay 4 mẫu, đứng thay cho phần giữ; nó bị thả thì phần giữ thành byte. Trần của từng nấc không đổi.
- Thả ô rảnh báo đúng số byte đã thả, kể cả khi phần giữ chuyển từ một depth rảnh sang depth rảnh khác cũng bị thả (trước đó báo thiếu 4 byte mỗi pixel).
- Phần 2D về 1 mẫu mà khung còn ô 3D thì không thả attachment rảnh nữa: nó có thể là của ô, và thả thì mỗi khung lại tạo lại.
- Test đếm texture: `a_tight_ceiling_settles_without_recreating_textures`. Chưa xét: texture của chính viewport 2D ở trần sát (phép xin chỗ của viewport tính đủ byte dù có
  ô rảnh đúng khoá, có từ trước 3D) vẫn có thể thả ô rảnh của ô 3D.
- `TooManyObjects` được xét trước mọi phép thả: ô không bao giờ vẽ được thì không lấy chỗ của ai.
- Ô thiếu chỗ (hạ mẫu hay bỏ) được thử lại ở mỗi khung, vì số mẫu được chọn lại mỗi lần dựng. `scenes_skipped` không cộng `over_budget` (S1).
- Attachment mới cấp mà GPU báo lỗi: các ô chờ ở 1 mẫu theo cùng luật chờ của phần 2D.

**Damage, bộ đếm, profiler**

- Ô là khối nguyên: đổi camera, đèn hay một vật thì cả ô là damage. Lưới bị huỷ, số mẫu đổi: mục 16.
- Bộ đếm nội bộ `SceneCounters`, đếm theo kế hoạch cuối. Ô mất theo viewport bị bỏ vào `skipped`; viewport chưa dựng nội dung thì tính mọi ô trong đó,
  kể cả ô nằm ngoài vùng thấy được. Ô đã vẽ ở ít mẫu hơn số xin cộng vào `effects_degraded`; ô hạ mẫu rồi bị bỏ thì chỉ là `skipped`. Khung đi đường C
  không vẽ ô nào nên không đếm ô hạ mẫu.
- Profiler thấy pass, số lượt vẽ, byte bản ghi, buffer và thời gian tải của ô.
- Huỷ lưới giữa lúc vẽ và submit: khung đó vẫn đúng ảnh, byte về sau submit. Mất device ở chỗ đó: `DeviceLost`, không còn chỗ nào bị giữ.

**Khung không có 3D không đổi (QĐ-8)**

- So với `main` (`fcda0a45`) ngày 2026-12-25, home1, lavapipe, bản test: 315 test có ở cả hai cây, 24.842 kế hoạch. Kit và cách chạy lại:
  [`WP-3D-plans/compare.py`](WP-3D-plans/compare.py). Trên bản chép của cây sau, `copy_only` của `random_image_frames_match_a_full_redraw` được trả về
  `shown == 0` như trên `main`, để so được cùng một chuỗi khung.
  - 7 test có tổng cộng 23 cặp khác. Chạy lại riêng 7 test đó hai lượt mỗi cây và so nguyên văn (416 kế hoạch mỗi lượt): khác 7 và 5 cặp, trong khi `main` so
    với chính `main` cũng khác 8 cặp. Đổi số ô của pool thành thứ tự xuất hiện trong kế hoạch thì mọi cặp trùng hết. Số ô đổi giữa hai lượt chạy của cùng một cây;
    lý do hợp lý nhất là ô rảnh hết tuổi 1 giây, chưa kiểm riêng.
- Số lệnh `encode` của một khung không có 3D, bản phát hành (dấu vết lệnh trên home1, không đo thời gian): cảnh `s0` 532.148 → 531.340, cảnh `direct`
  738.552 → 737.376. `Gpu::draw_frame` thêm 24 và 20 lệnh mỗi khung, `Gpu::frame_plan` thêm 4; `Gpu::add_list` không tăng. Số lệnh không thay cho phép đo thời gian.
- Không sửa ảnh golden nào. `a_frame_without_3d_uses_nothing_of_3d`: không pipeline, target hay pass 3D.
- Bản phát hành chưa biên dịch phần 3D nào.

**Còn lại**

- `scenes_skipped`, `mesh_draws_skipped` là trường công khai: chờ S1.
- `Gpu` chưa có người gọi nào bật `scene_reads` (chờ backdrop), nên nhánh đó chỉ được kiểm ở mức `hold` và `raise`, không qua khung thật.
- Ô trong lớp: chờ WP-LAYER b4 (đếm) và b6 (vẽ).
- Buffer bản ghi tạo mới mỗi pass; phép đo ở mục 14 cho biết có cần dùng lại không.
- Chưa kiểm trên GPU thật, WARP, web, di động. Chưa đo thời gian khung 2D trước và sau.

## 16. Damage của ô 3D (bước 8, việc 4)

Sau `#[cfg(test)]`, không API công khai. Bản ghi ở `damage/cells.rs`, cùng khuôn với bản ghi ảnh của texture (ADR 0015 QĐ-13).

| Thay đổi | Damage |
|---|---|
| Camera, đèn, vật, nền, chỗ đặt | Hộp cũ ∪ hộp mới của ô (phép so danh sách, có từ trước) |
| Lưới bị huỷ | Hộp của mọi ô vẽ lưới đó; trước đây là toàn khung. Lưới không ô nào vẽ: không damage |
| Ô hạ mẫu, bị bỏ, hay trở lại | Hộp của ô; trước đây là toàn khung ở mọi khung còn thiếu chỗ |
| Không gì đổi | Rỗng, kể cả khi ô đang thiếu chỗ |

- Ô trong viewport: vùng là cả viewport.
- Ô bị bỏ vẫn ghi biên: nó có thể hiện ra trong một nhánh dùng lại, rồi nhánh đó bị gỡ.
- Hôm nay lưới chỉ đổi trạng thái khi bị huỷ (kết quả tạo biết ngay). Khi web thêm `Pending`, chỗ đổi trạng thái phải gọi `DamageTracker::mesh_changed`.
- Kế hoạch làm mất một nút (ô hay viewport) sau khi damage đã tính (lỗi kế hoạch, hết `TargetId`): `R` về Cũ và khung sau là toàn khung. Không có luật
  này thì C chép mãi một `R` thiếu nội dung. Đường P thật phải lùi về F trong ca này.
- Kế hoạch C bị từ chối thì khung lùi về D với đủ mọi nút, không nút nào bị đánh dấu bỏ.
- **Đường C** nay nhận khung có nút con (viewport, ô 3D): không nút nào có pass. Trước đây kế hoạch bị từ chối. Đây là thay đổi ở mã dùng chung với 2D,
  và có hiệu lực ở bản phát hành từ khi E-D3b bật P và C.

**Với đường P thật (E-D3b, `changes/E-D3.md` mục 10.8):** khung có thứ khác đổi chỉ vẽ lại ô nằm trong vùng hỏng. "P == D" được kiểm bằng bộ vẽ thật, ở
chuỗi ngẫu nhiên của ô và ở oracle P/C chung với mọi loại lệnh 2D; phép vá theo định nghĩa vẫn giữ, để kiểm riêng damage.

**Đã kiểm.** Bộ ngẫu nhiên gồm cả đổi scale, lần thử lỗi sau khi damage đã tính, mất device (bộ vẽ và lưới tạo lại), huỷ rồi tạo lại lưới giữa hai khung liền
nhau. Viewport qua đường C: `a_rejected_copy_plan_redraws_every_node` và `content_lost_by_the_plan_is_never_copied`.

**Chưa kiểm:** mọi ca có lớp 2D (mục 17). Việc PR #379 phải làm khi gộp với P và C: `changes/E-D3.md` mục 10.9.

## 17. Để lại khi tách khỏi PR #379

Nguồn: `feat/3d-cell-damage` (`b433e9e7`), xếp trên PR #379. Các phần sau cần lớp thật nên không có trên `main`; làm khi PR #379 vào:

- Test `a_cell_inside_a_layer_is_skipped_and_counted`: ô trong lớp bị bỏ và đếm `nested_skipped`.
- Ca lớp trong `content_lost_by_the_plan_is_never_copied` (lớp bị từ chối, lớp hết `TargetId`), kèm lỗi tiêm `PlanFault::FirstLayer`.
- Ca lớp trong `a_rejected_copy_plan_redraws_every_node`: một lớp có target riêng, một lớp làm phẳng, và lớp đổi opacity. Trên `main` chỗ đó là một hình chữ nhật đổi màu.
- Chỗ nối với mã lớp: nhánh `Scene3d` của `Nesting::draws`, trường `scene` của nút lớp ở `gpu/draw/layer.rs`, các trường 3D trong `gpu/context/replay.rs`,
  `debug_assert!` "ô 3D trong lớp đã bị bỏ" của `Gpu::add_scene3d`, và `LayerBuild::local` cho clip của lượt ghép ô.
- Bản sao của `main` không có `LayerBuild::finish`; nút ô 3D dùng `BuiltLayer::default()` làm nội dung rỗng. Đổi hay giữ khi gộp đều được.

## 18. Mở API (bước 8 xong, bước 9), 2026-12-25

Nhánh `feat/3d-public-api`, từ `41bf1855`. Chữ ký đúng mục 9 kèm ba làm rõ ở hàng S1.

- `glam` ở `[dependencies]`, không lộ ra API; `gltf` ở lại `[dev-dependencies]`. `MeshData::new` và `Camera3d::new` trả `Error::InvalidScene`.
- **Hai kho đòi lại byte của nhau** (mục 13, điều kiện chặn): thiếu chỗ thì rút tiến độ cả hai, rồi chờ GPU nhiều nhất một lần nếu tổng byte chờ đủ bù.
  Chỉ trong lời gọi tạo; `window_path_sources_never_wait_for_the_gpu` giữ danh sách hàm được phép chờ ở cả `textures.rs`, `context.rs`, `meshes.rs`.
- **Mất device:** lưới cũ là `InvalidHandle`, ứng dụng tạo lại ở `GpuRestored` (`a_gpu_loss_kills_meshes_until_the_app_creates_them_again`).
- `Primitive` từ 112 lên **128 byte**, vì `Scene3d` giữ `Scene3dPrimitive` theo giá trị như chữ ký đã duyệt. Bọc `Arc` thì giữ được 112 nhưng đổi chữ ký:
  chưa làm, chờ hỏi. `a_3d_cell_keeps_every_command_within_128_bytes` chặn tăng tiếp.

**Khung không có 3D so với `41bf1855`**

- Kế hoạch (`WP-3D-plans/compare.py`, lavapipe): 362 test, 29.836 kế hoạch. Sáu test có cặp khác; đổi số ô của pool thành thứ tự xuất hiện thì năm test
  2D trùng hết. Test còn lại, `random_cell_frames_match_a_full_redraw`, vẽ ô 3D dưới ngân sách hẹp: 7 trên 3.276 kế hoạch khác, tất định, và khác từ đúng
  commit cho hai kho đòi byte của nhau (khung trước đây thiếu chỗ nay đủ chỗ).
- Không sửa ảnh golden 2D nào.
- Số lệnh của mã trong tệp chạy, luồng gọi `render`, một khung, bản phát hành trên home1 (từng lệnh qua `ptrace`, không đo thời gian). A chạy hai lần
  trùng nhau:

| Cảnh | `render` trước → sau | `draw_frame` trước → sau (gồm thư viện) |
|---|---|---|
| `s0` | 365.074 → 363.885 | 486.999 → 485.532 |
| `direct` | 755.013 → 749.615 | 680.578 → 676.725 |

  Lượt đếm đầu bắt được một lỗi: mỗi hình chữ nhật khoá thêm sổ của kho lưới, `s0` lên 375.984. Đã sửa: kho chưa từng tạo lưới không khoá sổ.
- Cỡ tệp chạy phát hành đã `strip`: `runtime_headless` 10.181.088 → 10.279.872 byte (+98.784), `cube` 12.874.920 → 12.973.808 (+98.888).

**Bộ đếm và damage qua bốn đường** (sau khi gộp đường P và C của `main`): `scenes_skipped` chỉ đếm ô mà kế hoạch của khung bỏ, `mesh_draws_skipped`
chỉ đếm vật của ô được vẽ ở khung đó. Ô không vẽ lại vì `R` đã có nó thì không đếm. Test: `skipped_counters_are_right_on_every_path` (D, F, P, C),
`a_mesh_that_changes_status_redraws_its_cell` (`Pending` sang `Ready`, qua chỗ đặt trạng thái chỉ có trong test), và qua API công khai
`a_changed_3d_cell_is_redrawn_in_part` (camera, ma trận, màu, lưới đã huỷ).

**Golden 3D:** `scene3d_1.png`, `scene3d_4.png` (`tests/image.rs`), ghi từ lavapipe. Dung sai của ADR 0020 QĐ-9: 1/255 và 2/255. Pixel sát cạnh vật là
"không chắc" khi khác adapter: phải nằm trong khoảng màu của vùng 3×3 trong golden, tối đa 1% số pixel. Trên lavapipe không pixel nào cần luật này; WARP và
GPU thật chưa chạy.

**Chưa kiểm:** GPU thật, cửa sổ thật (các bước ở `docs/SDK.md` mục 9), web khi chạy, phép đo mục 14. `scene3d_headless` chưa có trong CI vì đợt này không
sửa `.github`. Số mẫu mỗi ô vẫn theo sửa 20 của ADR 0015 (PR #416), chủ dự án duyệt 2026-12-25.

## 19. Gộp đường cửa sổ có `R` (#454), 2026-12-25

- **Ô 3D qua `Gpu::draw_to_surface`:** cảnh ngẫu nhiên của oracle cửa sổ đã có ô 3D (trong lớp chính và trong viewport). Thêm
  `cells_3d_equal_direct_frames_on_every_window_path`: ba kiểu bề mặt, sáu định dạng, ba mức mẫu, hai scale. Mỗi khung bằng từng byte khung vẽ thẳng, và số ô có pass
  đúng theo đường: D và F cả hai ô, P chỉ ô nằm trong vùng hỏng, C không ô nào. Ở `X4` lớp chính nhiều mẫu nên F thay P (ADR 0015 QĐ-10). Có khung lỗi, đổi cỡ và huỷ lưới.
  `a_3d_cell_left_stale_in_a_window_is_caught`: hai đột biến của đường P bị bắt bằng so ảnh.
- **Nhiều luồng:** `meshes_are_created_drawn_and_destroyed_from_many_threads`: 6 luồng, 3 bộ vẽ chung GPU, mỗi bộ vẽ qua tay mọi luồng. Quá hạn thì watchdog
  dừng tiến trình với tên luồng.
- **Dải đỏ 2D** nằm trên ô 3D và lấn ra ngoài mép trái của ô: khẳng định trên ảnh vẽ và trên hai golden (`tests/image.rs`), và trong
  `scene3d_headless --check`. Golden không đổi.

**Số lệnh khung 2D so với `main` (`393c7378`)**, bản phát hành trên home1, một khung của `draw_frame` gồm cả thư viện (từng lệnh qua `ptrace`, không đo thời gian), bốn lượt mỗi
cây trên hai lần dựng. A là nhánh này (`42d72a24`), B là `main`. Phần thư viện hệ thống đổi giữa các lượt của cùng một tệp chạy, nên chỉ hàm của engine là tất định:

| Cảnh | Cả khung, nhỏ nhất của bốn lượt | `add_rect_shape` | `queue_text` |
|---|---|---|---|
| `s0` | 483.319 → 482.845 | 80.481 → 84.476 | 0 |
| `direct` | 660.677 → 673.399 (+1,9%) | 120.709 → 126.609 | 48.208 → 59.950 |

- Phần tăng có ở mọi lượt. Nguồn và bản sửa: mục 20. (Bản trước của dòng này đoán mỗi glyph cũng cộng byte kho lưới; đếm từng dòng cho thấy sai.)
- Mục 18 (so với `41bf1855`) thấy giảm ở cả hai cảnh; kết luận đó không còn đúng với `direct` trên `main` này. Thời gian khung 2D chưa đo.

**Chưa kiểm:** cửa sổ thật, GPU thật, phép đo mục 14.

## 20. Khung 2D không tốn thêm vì 3D, 2026-12-25

Đếm từng lệnh theo dòng mã (`ptrace` và `addr2line -i`, bản phát hành trên home1, không đo thời gian) cho thấy hai nguồn riêng:

- **`add_rect_shape`, 10 lệnh mỗi hình, 8 trong số đó là của kho lưới:** mỗi hình xin chỗ một lần, và `MeshStore::bytes` so một cờ rồi có thể khoá sổ. Bỏ hẳn phép
  cộng thì `s0` từ +3.995 còn +795. Sửa: kho giữ sẵn tổng byte trong một trường, chép lại từ sổ ở cuối mọi hàm đổi sổ, nên đúng cả khi kho đổi giữa
  khung. Bản debug so trường đó với sổ ở mỗi lần đọc.
- **`queue_text`, 117 lệnh mỗi glyph, không phải của kho lưới:** glyph so với chỗ tính một lần mỗi đoạn chữ. Phần tăng y nguyên khi bỏ phép cộng.
  `write_floats` thêm 16 số vào `Vec` từng số một; trình biên dịch trải vòng đó trên `main` nhưng không trải trên nhánh này. Sửa: glyph dùng `write_quad`
  (một lần thêm), như hình chữ nhật.

Một khung, nhỏ nhất của ba lượt; `main` là `6b87536e`. "Tệp chạy" chỉ đếm mã trong tệp chạy, chênh tối đa vài chục lệnh giữa các lượt:

| Cảnh | Phạm vi | `main` | Nhánh sau sửa | Đổi |
|---|---|---|---|---|
| `s0` | `encode` | 474.936 | 472.959 | −0,42% |
| `s0` | `draw_frame` | 483.499 | 481.594 | −0,39% |
| `s0` | `render`, tệp chạy | 365.932 | 364.017 | −0,52% |
| `direct` | `encode` | 644.320 | 624.348 | −3,10% |
| `direct` | `draw_frame` | 662.072 | 642.173 | −3,01% |
| `direct` | `render`, tệp chạy | 745.431 | 726.643 | −2,52% |

Từng bước, mã của engine trong `draw_frame` (tất định, chênh tối đa 4 lệnh):

| Cây | `s0` | `direct` | `add_rect_shape` (`direct`) | `queue_text` (`direct`) |
|---|---|---|---|---|
| `main` | 282.672 | 481.157 | 120.709 | 48.208 |
| Nhánh trước sửa | 282.029 | 491.519 | 126.609 | 59.950 |
| Thêm trường byte của kho lưới | 279.649 | 487.759 | 124.209 | 59.950 |
| Thêm `write_quad` cho glyph | 280.501 | 462.406 | 124.168 | 33.420 |

- Phần giảm của `queue_text` không đến từ 3D: `main` cũng được nếu nhận riêng thay đổi đó. Không tính `queue_text`, `direct` vẫn thấp hơn `main` 3.963 lệnh.
- `add_rect_shape` còn cao hơn `main` khoảng 6 lệnh mỗi hình; phần giảm ở `loose_eq` và `add_list` bù đủ. Hai phần này là do cách biên dịch, có thể đổi khi mã
  quanh đó đổi.
- Thời gian khung chưa đo.

## 21. Vào `main` cùng nhóm tứ giác, 2026-12-26

`v0.1.0-beta.1` đã có tag và nhánh phát hành riêng, nên điều kiện merge của ADR 0020 đã đạt. Gộp `main` `d2c46b6f` (nhóm tứ giác, COLR v1, path, bảng glyph theo
`TextSystem`). Chữ ký API không đổi.

- **Byte chờ:** `gpu/reclaim.rs` nay có ba kho (texture, nhóm tứ giác, lưới). `Gpu::reclaim_from` và `reclaim_meshes_for` đã bỏ.
- **Lỗi thấy khi gộp, có sẵn trên `main`:** `PostMultipliedOutput::refusal` không trừ byte chờ của nhóm tứ giác. Khung chỉ đang chờ GPU trả byte của nhóm vừa huỷ
  bị coi là lỗi cứng, nên vòng `Continuous` có thể dừng (như issue #281). Nay phép trừ lấy tổng của mọi kho trong `Store::ALL`, thêm kho thì không sót nữa.
  Test: `a_refused_frame_still_returns_the_bytes_of_a_destroyed_group`.
- **Khung có cả hai:** `offscreen/scene3d_tests/map_tests.rs` (thứ tự đè từng byte ở ba mức mẫu, profiler, bộ đếm, ngân sách, mất device) và
  `a_map_and_3d_cells_reach_the_window_on_every_path` (ba kiểu bề mặt; D, F, P, C; khung lỗi; huỷ lưới và nhóm).
- **Khung chỉ có 2D:** `offscreen/frame_cost_tests.rs` giữ pass, lượt vẽ, buffer, texture và byte bằng số ghi từ `main` `d2c46b6f`, ở 1 và 4 mẫu.
  `a_map_frame_costs_the_same_after_3d_was_used`: 3D đã dùng rồi huỷ cũng không để lại gì.

**Chưa kiểm:** card thật, cửa sổ thật, web khi chạy, mọi phép đo thời gian (mục 14, và khung 2D trước và sau).
