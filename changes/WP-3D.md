# WP-3D: dữ liệu 3D và bộ vẽ chuẩn ở CPU

Nguồn: kế hoạch 3D của PM (2026-12-23), bước 2, 3, 4. ADR 0020: hướng đã chấp nhận, API chưa chốt; chỉ biên dịch trong test, không vào bản Beta.
Nhánh `feat/wp-3d-core`.

## 1. Có gì

- `graphics/scene3d.rs`, `pub(crate)`: `MeshData` (kiểm rồi mới nhận, có trần cỡ, hộp bao, byte GPU), `Camera` (phép chiếu depth đảo, chiếu và chiếu
  ngược, tia qua pixel), `pick` (tia chọn tam giác, kín ở cạnh chung), `OrbitCamera` (vừa khung, xoay, phóng, dời).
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

- Trần 2²² đỉnh và tam giác chưa đo.
- Test 36 cái đầu đỏ trước khi có mã, nhưng đỏ vì hàm chưa viết; khả năng bắt lỗi do mục 3 chứng minh.
- Dung sai so với GPU ghi ở bước 7, trước khi chạy.
- Bước kế: 6 (kho lưới bền trên GPU), rồi 7 (pass 3D, encode depth). Bước 8 (mở API) chờ chủ dự án duyệt chữ ký.

## 5. Bộ đọc `.glb` (issue #298)

`graphics/scene3d/gltf_load.rs`, `pub(crate)`, chỉ biên dịch trong test; `gltf` 1.4.1 ở `[dev-dependencies]`, `default-features = false`.
`load(&[u8])` trả danh sách vật: `MeshData`, ma trận, `baseColorFactor` tuyến tính. Đọc gì, không đọc gì: `//!` đầu tệp.

- **Lệch ADR 0020:** ADR ghi đọc tệp mô hình nằm ngoài engine (ứng dụng mẫu). Bản này đặt trong engine nhưng chỉ cho test, nên bản phát hành
  vẫn không có mã đọc tệp và không kéo `gltf`. Khi đưa vào dùng thật phải quyết lại: chuyển ra ứng dụng mẫu hay sửa ADR.
- `gltf` 1.4.1 panic ở hai chỗ với tệp hỏng, bộ đọc kiểm trước: độ dài `.glb` nhỏ hơn 12; `POSITION` trỏ ra ngoài `accessors`. Accessor được
  đọc bằng mã riêng có kiểm biên, không qua `Reader` của `gltf`.
- Trần (đề xuất, chưa đo): tệp 256 MiB, 4.096 vật; đỉnh và tam giác của cả mô hình bằng trần của một lưới (2²²).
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

Để bước 7 quyết: có thêm cờ `TRANSIENT` cho depth 4 mẫu khi adapter tiết kiệm bộ nhớ thật hay không (attachment màu đã làm); hiện K14 từ chối cờ này.
