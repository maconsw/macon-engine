# ADR 0020 — API cảnh 3D: `Primitive::Scene3d`, `create_mesh`, `destroy_mesh`

- **Trạng thái: Chấp nhận hướng thiết kế — 2026-12-23. Chữ ký API: chủ dự án duyệt 2026-12-25** (nguyên văn `changes/WP-3D.md` mục 9, nhãn Experimental). Chủ dự án duyệt hướng: xem mô hình trước, dùng `glam` trong engine và `gltf` ngoài
  engine, phần vẽ nằm trong engine. Q1–Q7 và thời điểm merge do Opus quyết theo ủy quyền của chủ dự án; đây không phải lời của chủ dự án. Điều kiện "chủ dự án
  duyệt chữ ký cuối trước khi mở API (bước 8)" đã đạt ngày 2026-12-25.
- **Vào `main`:** PR #458, sau `v0.1.0-beta.1`. Tag đó đã gắn (`e64c296a`) và Beta có nhánh phát hành riêng, nên điều kiện ở "Thời điểm merge" đã đạt; bản beta.1 không biên dịch mã 3D ngoài test, và `glam` ở đó chỉ là `dev-dependency`.
- **Ngày:** 2026-12-23
- **Phạm vi:**
  - Vẽ lưới tam giác đặc, có depth, trong một ô chữ nhật của khung 2D; một đèn hướng và ánh sáng nền.
  - Lưới bền trên GPU do ứng dụng tạo và huỷ.
  - **Ngoài phạm vi:** đọc tệp mô hình (để ngoài engine), texture trên lưới, trong suốt, PBR, nhiều đèn, bóng đổ, hoạt hình xương, instancing, shader của ứng dụng, cho ứng dụng chạm `wgpu`.
- **Đã được chủ dự án duyệt 2026-12-23 (không hỏi lại):** 3D trước hết để xem mô hình, chưa làm game; dùng `glam` trong engine và `gltf` ngoài engine; phần vẽ 3D nằm trong `macon-engine`; viết trên nhánh.
- **Thời điểm merge (Opus quyết theo ủy quyền, không phải lời của chủ dự án; đổi 2026-12-24):** Không chờ tag Beta. Kho lưới và pass GPU (bước 6, 7) merge ngay khi golden và kế hoạch khung 2D không đổi byte, và chỉ khi còn sau `cfg(test)` như phần CPU. Mở API (bước 8) merge khi chủ dự án duyệt chữ ký **và** Beta đã có tag hoặc có nhánh phát hành riêng, nên bản Beta không biên dịch mã 3D ngoài test, và `glam` ở đó chỉ là `dev-dependency`.
- **Liên quan:** ADR 0013 (texture: mẫu cho tay cầm, lỗi, trạng thái), ADR 0015 (sổ ngân sách, vòng đời, kế hoạch khung), ADR 0018 (web), ADR 0019 (phương án lùi, bộ đếm hiệu ứng).
- **Mốc mã đã đọc:** `main` `4e0bd392`. Người viết chưa chạy pass 3D nào trên GPU: mọi điều về GPU ở đây là thiết kế, không phải số đo.

---

## 1. Bối cảnh

- Engine chỉ vẽ 2D. Mọi pipeline đặt `depth_stencil: None`, render pass chỉ có đính kèm màu, và không có buffer nào sống qua khung do ứng dụng sở hữu.
- `Primitive::Viewport` chứa một `DisplayList` 2D. Nó không cho ứng dụng tự vẽ bằng GPU.
- Có thể vẽ một khối lồi bằng `PathPrimitive` và phép chiếu ở CPU, nhưng vật đan vào nhau thì sai vì không có depth.
- Phần thuần CPU của ADR này đã viết trên nhánh `feat/wp-3d-core`, đều `pub(crate)`: `graphics/scene3d.rs` (lưới, camera, tia chọn) và `graphics/scene3d_ref.rs` (bộ vẽ chuẩn). Cả hai chỉ biên dịch trong test.

## 2. Quyết định đề xuất

### QĐ-1 — 3D là một primitive trong khung 2D

`Primitive::Scene3d` mang một cảnh và một ô chữ nhật (dp). Nó nằm trong thứ tự vẽ như mọi primitive: thứ vẽ trước ở dưới, thứ vẽ sau (chữ, nút) ở trên.

| Phương án | Kết luận |
|---|---|
| **(A) Biến thể mới của `Primitive`** | **Chọn.** Một device, một ngân sách, ghép thẳng với 2D. `Primitive` đã `#[non_exhaustive]` nên không phá mã đang dùng |
| (B) Bộ vẽ 3D riêng, trả ảnh | Loại: phải chép ảnh về CPU rồi nạp lại mỗi khung |
| (C) Cho ứng dụng dùng `wgpu::Device` | Loại: trói API của Macon vào phiên bản `wgpu` (ADR 0014, phương án D) |

### QĐ-2 — Hệ toạ độ

- Thuận tay phải, **Y hướng lên**, camera nhìn theo −Z của nó. Giống glTF, nên mô hình `.glb` không phải đổi trục.
- Mặt trước của tam giác có thứ tự đỉnh **ngược chiều kim đồng hồ**. Ma trận soi gương đổi chiều đỉnh và đổi dấu ma trận phụ hợp cùng lúc, nên không cần bù riêng. Shader phải dùng ma trận phụ hợp, không dùng nghịch đảo chuyển vị (khác dấu khi định thức âm).
- Mặt được lật theo chiều đỉnh. Mô hình có chiều đỉnh sai mà pháp tuyến đúng thì không thủng, nhưng mặt ngoài bị tối; bộ đọc tệp phải sửa chiều đỉnh.
- **Vẽ cả hai mặt**, không bỏ mặt quay lưng. Mặt sau dùng pháp tuyến lật về phía camera. Lý do: mô hình lấy từ ngoài hay hở hoặc sai chiều; bỏ mặt sẽ làm chúng thủng. Bỏ mặt quay lưng để tăng tốc là phần cộng thêm về sau.
- Ma trận là `[[f32; 4]; 4]` theo **cột**, giống glTF và WGSL.

### QĐ-3 — Depth

- Định dạng `Depth32Float`, depth **đảo**: mặt gần cho 1, mặt xa cho 0, xoá về 0, so `Greater`.
- Lý do: `f32` dày ở gần 0, còn phép chia phối cảnh dồn depth thường về gần 1; đảo lại thì hai độ lệch bù nhau. Cảnh có tỷ lệ far/near lớn ít bị nhấp nháy giữa hai mặt gần nhau.
- Hai mặt trùng nhau tuyệt đối: vật đứng trước trong danh sách thắng. Ngoài ca này, đổi thứ tự vật không đổi ảnh.
- `near` và `far` do ứng dụng đưa. Phần ngoài khoảng đó bị cắt, không có nắp đậy.

### QĐ-4 — Lưới: `MeshData` và `MeshHandle`

- `MeshData::new(positions, normals, indices)` kiểm **trước** khi có tay cầm: không rỗng; số pháp tuyến bằng số đỉnh; số chỉ số chia hết cho 3; chỉ số trong phạm vi; toạ độ hữu hạn, trị tuyệt đối tới 1e9; pháp tuyến hữu hạn và khác 0. Sai thì trả lỗi, không panic. Pháp tuyến được chuẩn hoá.
- Trần: 2²² đỉnh và 2²² tam giác mỗi lưới, tức 96 MiB đỉnh và 48 MiB chỉ số. Cả hai dưới `max_buffer_size` 256 MiB của `Limits::default()` (wgpu 31.0.1). Đề xuất, chưa đo.
- 24 byte mỗi đỉnh (vị trí, pháp tuyến), chỉ số `u32`.
- Mô hình không có pháp tuyến: bộ đọc tệp tính, không phải engine.
- `create_mesh` có mặt ở `Context` và `OffscreenRenderer`, theo đúng hợp đồng của `create_texture` (ADR 0013 QĐ-5): lỗi CPU trả `Err` ngay; lỗi GPU tới sau qua trạng thái. Lưới chờ xác nhận vẫn vẽ được.
- Lưới **bất biến**. Đổi hình thì tạo lưới mới; đổi vị trí thì đổi ma trận của vật.
- `destroy_mesh`: tay cầm chết ngay, byte trả khi GPU xong việc (ADR 0015 QĐ-5). Huỷ lần hai, tay cầm giả hay của bộ vẽ khác trả `Error::InvalidHandle`.
- Mất device: lưới chết, engine không giữ bản CPU, ứng dụng tạo lại (như texture).

### QĐ-5 — Ánh sáng và màu

- Mỗi vật một màu đặc (`Color`, sRGB, alpha bị ép về 1). Không trong suốt ở V1.
- `màu = màu vật × min(1, nền + đèn × max(0, n · l))`, tính trong màu tuyến tính, pháp tuyến nội suy theo phối cảnh rồi chuẩn hoá.
- Màu tính một lần mỗi pixel cho mỗi tam giác. Shader phải dùng nội suy `centroid`, để không ngoại suy ra ngoài tam giác ở mép.
- Pháp tuyến đổi bằng ma trận phụ hợp của phần 3×3, nên đúng cả khi ma trận kéo giãn không đều.
- Màu nền của ô là `Color`, được phép trong suốt để thấy nội dung 2D phía dưới.

### QĐ-6 — Bộ nhớ, MSAA và phương án lùi

- Ô 3D vẽ vào target tạm rồi ghép vào cha. Theo cấu hình `Msaa` của bộ vẽ: 4 mẫu tốn 36 byte mỗi pixel (màu 16, depth 16, ảnh kết quả 4), 1 mẫu tốn 8. Số tính: 31,6 MiB ở 1280×720 và 71,2 MiB ở 1920×1080 với 4 mẫu.
- Byte target tính vào `ResourceBudget`, nhóm Khung. Byte lưới tính vào trần cứng như texture của ứng dụng (loại mới `AppMesh`).
- Thiếu chỗ thì hạ về 1 mẫu, đếm `effects_degraded`. Vẫn thiếu thì bỏ ô 3D, đếm `scenes_skipped`; phần 2D vẫn vẽ, khung vẫn `Ok`.

### QĐ-7 — Lỗi và bộ đếm

| Tình huống | Kết quả |
|---|---|
| Dữ liệu lưới sai | `Error::InvalidScene(String)` (biến thể mới) từ `MeshData::new`; chuỗi nói rõ lỗi ở lưới |
| Tham số camera không cho phép chiếu (mắt trùng đích, `up` song song hướng nhìn, góc mở ngoài khoảng, `near`/`far` sai, số không hữu hạn) | `Error::InvalidScene(String)` từ `Camera3d::new`; chuỗi nói rõ lỗi ở camera |
| Vượt ngân sách khi tạo lưới | `Error::Budget` |
| Device đã mất | `Error::DeviceLost` |
| Vật có tay cầm chết hoặc ma trận không hữu hạn | Bỏ vật đó, đếm `Diagnostics::mesh_draws_skipped`; khung `Ok` |
| Cả ô bị bỏ vì thiếu bộ nhớ | `Diagnostics::scenes_skipped`; khung `Ok` |

Hàng cuối của ma trận vật phải là (0, 0, 0, 1). Khác thì bỏ vật đó và đếm như ma trận không hữu hạn.

### QĐ-8 — Lồng, damage và khung không có 3D

- Ô 3D được phép nằm trong clip, segment, viewport và lớp. Nó dùng cây target của WP-LAYER, không phải một đường riêng.
- Với damage (ADR 0017), ô 3D là khối nguyên: cảnh đổi thì cả ô hỏng, cũ ∪ mới. Cảnh không đổi thì không vẽ lại.
- Khung không có `Scene3d` không tạo pipeline, target hay pass nào cho 3D. Kế hoạch khung và ảnh golden 2D phải giữ nguyên từng byte. Cấu trúc này là điều kiện **chặn merge**. Trần thời gian CPU cho khung đó (chậm thêm không quá 1 % trung vị, đo bản phát hành) là số đo kèm theo: nhiễu A/A' trên 1 % thì ghi "chưa đủ dữ liệu", không ghi đạt. **Chưa đo.**

### QĐ-9 — Kiểm chứng

- Bộ vẽ chuẩn ở CPU (`scene3d_ref`) là ảnh mà pass GPU phải khớp. Nó được kiểm bằng giá trị tính tay và bằng tia chọn vật, một đường tính không dùng raster.
- Dung sai GPU phải ghi **trước** khi chạy bước 7, theo cách của `path_ref`: mẫu sát cạnh tam giác được đánh dấu không chắc, còn lại lệch tối đa 1/255. Mẫu sát đường giao của hai mặt cũng không chắc, vì depth của GPU là `f32`.
- **Sửa 2026-12-24** (sau lần chạy GPU đầu; Opus quyết, chủ dự án giao): ở 4 mẫu, pixel có mẫu khác nhau được lệch 2/255 (một lần làm tròn khi lưu mẫu,
  một lần khi resolve), và khoảng màu lấy trên các mẫu bị phủ ở mọi pixel, vì phần cứng tự chọn điểm `centroid`. Ở 1 mẫu giữ 1/255. Luật đầy đủ: `//!`
  của `scene3d_ref.rs`; số đo: `changes/WP-3D.md` mục 8.
- Chạy trên lavapipe và WARP trong CI. Cửa sổ thật do người xem.
- Engine nhân ma trận vật với ma trận camera bằng `f64` ở CPU rồi mới đổi sang `f32` cho từng vật, để vật đặt xa gốc không bị rung. `scene3d_ref` đổi theo ở bước 7.

### QĐ-10 — Web và phụ thuộc

- Mọi API ở đây thuộc nhóm đồng bộ của ADR 0018 QĐ-13, trừ kết quả GPU của `create_mesh`.
- `glam` 0.34.4 (MIT OR Apache-2.0) đạt `deny.toml`, không kéo gói nào khác với `default-features = false`. Kiểu của `glam` không xuất hiện ở API công khai.

## 3. API đề xuất — **chữ ký cuối đã duyệt 2026-12-25: `changes/WP-3D.md` mục 9**

```rust
// graphics/scene3d.rs
pub struct MeshData { /* riêng tư; clone rẻ */ }
impl MeshData {
    pub fn new(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, indices: Vec<u32>) -> Result<Self, Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshHandle { /* riêng tư, như TextureHandle */ }

/// `fov_y` là góc mở dọc, radian.
pub struct Camera3d { /* riêng tư */ }
impl Camera3d {
    pub fn new(eye: [f32; 3], target: [f32; 3], up: [f32; 3], fov_y: f32, near: f32, far: f32) -> Result<Self, Error>;
}

#[non_exhaustive]
pub struct Light3d { pub to_light: [f32; 3], pub diffuse: f32, pub ambient: f32 }

#[non_exhaustive]
pub struct Object3d { pub mesh: MeshHandle, pub transform: [[f32; 4]; 4], pub color: Color }

#[non_exhaustive]
pub struct Scene3dPrimitive {
    pub rect: Rect,               // dp
    pub background: Color,
    pub camera: Camera3d,
    pub light: Light3d,
    pub objects: Arc<[Object3d]>,
}

// display_list.rs: enum Primitive { …, Scene3d(Scene3dPrimitive) }

// runtime/context.rs (Context) và offscreen.rs (OffscreenRenderer)
pub fn create_mesh(&mut self, mesh: &MeshData) -> Result<MeshHandle, Error>;
pub fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), Error>;
/// Tên và kiểu trạng thái chốt ở bước 6.
pub fn mesh_status(&self, mesh: MeshHandle) -> Result<MeshStatus, Error>;
```

Các struct `#[non_exhaustive]` có `new` và `with_*` như phần còn lại của engine.

## 4. Hệ quả

- Cộng thêm, không phá biên dịch: một biến thể `Primitive`, một biến thể `Error`, hai trường `Diagnostics`, một module.
- Mọi `match` đầy đủ trên `Primitive` trong crate phải thêm nhánh.
- `gpu/draw.rs`, `gpu/plan.rs` và `gpu/targets/` phải sửa ở các bước sau, là nơi WP-IMG, WP-LAYER và clip bo góc cũng đang sửa. Các bước đó đi sau.
- Thêm `glam` vào cây phụ thuộc của mọi ứng dụng, kể cả ứng dụng không dùng 3D: chỉ từ khi pass 3D vào. Trước đó `glam` là `dev-dependency`.

## 5. Câu hỏi đã quyết (2026-12-23)

| # | Câu hỏi | Quyết | Ai quyết |
|---|---|---|---|
| Q1 | Hình dạng API ở mục 3 | Đồng ý hướng, chưa chốt chữ ký. Giữ `MeshData`, `MeshHandle`, `Camera3d`, `Light3d`, `Object3d`, `Scene3dPrimitive`, `create_mesh`, `destroy_mesh`, `mesh_status`. Không có `create_mesh_blocking` ở V1. Một lỗi mới `Error::InvalidScene(String)`. Mở công khai ở bước 8 phải xin chủ dự án duyệt chữ ký cuối | Opus, theo ủy quyền |
| Q2 | Vẽ cả hai mặt ở V1 (QĐ-2) | Có; tuỳ chọn bỏ mặt quay lưng chỉ thêm khi có số đo | Opus, theo ủy quyền |
| Q3 | Depth đảo (QĐ-3) | Có. Không thấy từ API; đổi được tới khi có golden 3D | Opus, theo ủy quyền |
| Q4 | Trần 2²² đỉnh và 2²² tam giác mỗi lưới | Có. Không đưa thành hằng công khai. Khi tạo buffer vẫn phải kiểm `max_buffer_size` thật của device và ngân sách | Opus, theo ủy quyền |
| Q5 | Công khai camera xoay quanh vật và tia chọn vật? | Không. Ứng dụng mẫu ở bước 9 tự viết; nếu nó chứng tỏ cần thì xin mở riêng `Camera3d::ray`. Nếu bước 9 không dùng `OrbitCamera` trong engine thì chuyển nó ra ứng dụng mẫu | Opus, theo ủy quyền |
| Q6 | Sự kiện trạng thái của lưới hay chỉ hàm đọc? | Chỉ hàm đọc `mesh_status`, không thêm sự kiện ở V1. Lưới chờ xác nhận vẫn vẽ được, lưới hỏng đã có bộ đếm; thêm sự kiện về sau không phá mã | Opus, theo ủy quyền |
| Q7 | Trần chậm 1 % cho khung không có 3D (QĐ-8) | Có, nhưng đổi cách chặn: chặn merge bằng cấu trúc, 1 % là số đo kèm theo (QĐ-8) | Opus, theo ủy quyền |

## Chưa kiểm chứng

- Pass 3D đã khớp `scene3d_ref` trên lavapipe (`changes/WP-3D.md` mục 8); WARP cũng khớp (CI của #362, 12 lượt, 0 pixel sai); RTX 5060 chưa biết.
- Thời gian khung 2D trước và sau (QĐ-8): chưa đo. Thời gian tạo lưới ở trần và thời gian vẽ mới đo trên một card (RTX 5060, Vulkan, 2026-12-26): `changes/WP-3D.md` mục 14.
- Cửa sổ thật có ô 3D, và khung có cả ô 3D lẫn nhóm tứ giác (ADR 0023) trên card thật: chưa chạy.

## Lịch sử

- 2026-12-23: Đề xuất, soạn trên `main` `4e0bd392`.
- 2026-12-23: Chấp nhận hướng thiết kế sau review PR #301; Q1–Q7 và thời điểm merge do Opus quyết theo ủy quyền.
- 2026-12-24: Phạm vi "chưa làm game" (dòng "Đã được chủ dự án duyệt 2026-12-23") đã đổi: 3D và game vào phạm vi, theo `changes/WP-GAME3D.md` mục 9. Review Opus duyệt theo ủy quyền của chủ dự án; đây không phải lời của chủ dự án. Đổi cả thời điểm merge. Chữ ký API vẫn chưa duyệt.
- 2026-12-24: QĐ-9 nhận luật dung sai 4 mẫu (WP-3D mục 9, S4); Opus quyết, chủ dự án giao. Chữ ký API vẫn chờ chủ dự án.
- 2026-12-25: Chủ dự án duyệt chữ ký API (S1, PM chuyển lời: "oke duyệt API 3D"): nguyên văn `changes/WP-3D.md` mục 9, kèm ba làm rõ ở đó. Không quyết định nào khác đổi.
- 2026-12-26: `v0.1.0-beta.1` đã có tag và nhánh phát hành riêng; API vào `main` qua PR #458 với nhãn Experimental. Chữ ký không đổi. Việc gộp với nhóm tứ giác: `changes/WP-3D.md` mục 21.
