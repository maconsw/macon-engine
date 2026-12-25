# WP-GAME3D: đề xuất phạm vi "Game Engine 3D"

**Trạng thái: PHẠM VI ĐÃ DUYỆT 2026-12-24 (soạn cùng ngày, trên `main` `4d8ff350`).** Chỉ có tài liệu, chưa đo gì; chưa viết thêm mã cho kế hoạch này.
Review Opus quyết, do chủ dự án giao duyệt thay; đây không phải lời của chủ dự án:

1. **Có** đưa 3D và game vào phạm vi, **không chờ tag Beta**. Mốc 1.1 và 1.2 merge ngay khi đạt cổng (golden và kế hoạch khung 2D không đổi byte,
   vẫn sau `cfg(test)`). Mốc 1.3 merge khi chữ ký API được duyệt **và** Beta đã có tag hoặc có nhánh phát hành riêng.
2. **Duyệt** mức 1 và mốc 3.1–3.3, ưu tiên mức 1. Đây chưa phải duyệt chữ ký API của mốc 1.3.
3. **Duyệt** lập repo riêng tư `macon-game` trước mốc 3.1. PM còn hỏi chủ dự án ngay trước khi tạo.
4. Tạm lấy **không** bán game 3D sớm; **chủ dự án cần xác nhận**.

Duyệt phạm vi là duyệt phạm vi và thứ tự. Mỗi API công khai mới vẫn phải xin duyệt riêng bằng ADR.
Cỡ gồm test: S dưới 300 dòng, M 300–700, L trên 700.

## 1. Tóm tắt

| Mức | Người dùng có gì | Nằm ở đâu | Cỡ |
|---|---|---|---|
| **1. Xem mô hình** | Mở `.glb`, xoay, phóng, dời, bấm chọn vật | Phần vẽ trong engine; đọc tệp ở ứng dụng mẫu | 1 L + 3 M + 1 S |
| **2. Cảnh đẹp hơn** | Texture, vài đèn, vật liệu, bóng đổ | Engine | 1 L + 3 M |
| **3. Game nhỏ** | Chơi được: phím, va chạm, rồi góc nhìn thứ nhất, âm thanh | Repo riêng `macon-game`; engine chỉ thêm khoá con trỏ | 3 M + 2 S |

**Khuyến nghị: duyệt trọn mức 1, và mức 3 tới hết mốc 3.3 (một game khối nhỏ). Mức 2 chỉ duyệt từng mốc khi game hay ứng dụng thật cần tới.**
Lý do: game khối chỉ cần thứ mức 1 làm ra, nên có bản chơi được sớm nhất; mức 2 tốn GPU và công nhất mà chưa có ai dùng.

Nếu mục tiêu là **bán** một game 3D sớm thì nên dùng Bevy cho game đó. Tự làm engine tới mức ấy là một dự án lớn riêng.

## 2. Hiện có gì

Con số 0 % đúng với phần người dùng thấy được. Phần nền đã có, đều nội bộ:

| Đã có | Còn thiếu |
|---|---|
| Lưới, camera, tia chọn, bộ đọc `.glb`, bộ vẽ chuẩn ở CPU (chỉ biên dịch trong test) | Vẽ 3D trên GPU |
| Target depth trong pool và luật K14 của kế hoạch khung (chưa khung nào dùng) | Lưới bền trên GPU, `MeshHandle` |
| Phím theo vị trí vật lý có nhấn, nhả, lặp; `RedrawMode::Continuous`; headless thời gian ảo | Khoá con trỏ, chuyển động chuột thô, tay cầm, âm thanh |
| Texture của ứng dụng (một mức, kẹp cạnh) | Mipmap, lặp texture |
| `examples/cube.rs`: khối xoay bằng path 2D, không có depth | Vật đan vào nhau hiện đúng |

Tức là bước 2, 3 và 5 của `changes/WP-3D.md` đã merge; bước 4 (ADR 0020) được chấp nhận về hướng, chữ ký API chưa duyệt.

## 3. Mức 1: xem mô hình

Theo đúng ADR 0020, không mở rộng thêm. Làm tuần tự.

| Mốc | Việc | Đạt khi | Cỡ |
|---|---|---|---|
| 1.1 | Kho lưới bền trên GPU (bước 6) | Tay cầm đã huỷ hoặc của bộ vẽ khác trả `InvalidHandle`; vượt ngân sách trả `Budget`; huỷ xong byte về mức cũ | M |
| 1.2 | Pass 3D, còn `pub(crate)` (bước 7) | Khớp bộ vẽ chuẩn trong dung sai ghi trước, trên lavapipe và WARP; golden 2D và kế hoạch khung 2D không đổi byte nào | L |
| 1.3 | Mở API (bước 8): `Primitive::Scene3d`, `create_mesh`, `destroy_mesh`, `mesh_status` | Chủ dự án duyệt chữ ký; hai khối đan nhau hiện đúng ở cửa sổ thật; SDK và CODEMAP cập nhật | S |
| 1.4 | Ứng dụng mẫu xem `.glb` (bước 9), đặt ở `examples/` | Tệp hỏng hoặc quá lớn báo lỗi, không panic; bấm chọn đúng vật; đứng yên thì không vẽ thêm khung | M |
| 1.5 | Đo trên RTX 5060, bản phát hành (đã đăng ký phần 3D, chưa chạy: `WP-3D.md` mục 14) | Có số cho 100, 1.000, 10.000 vật và cho lưới ở trần 2²²; khung 2D so với trước theo ADR 0020 QĐ-8 | M |

- **Phụ thuộc:** `glam` chuyển từ `[dev-dependencies]` sang `[dependencies]` ở mốc 1.3 (mốc 1.2 còn sau `cfg(test)`). `gltf` ở lại `[dev-dependencies]`.
- **Chuyển mã:** `graphics/scene3d/gltf_load.rs` dời sang ứng dụng mẫu ở mốc 1.4. Như vậy ADR 0020 (đọc tệp ở ngoài engine) đúng trở lại
  và bản phát hành không kéo `gltf`. `OrbitCamera` cũng dời nếu engine không dùng (ADR 0020 Q5).
- **Phần thuần của 1.4 đã viết (2026-12-25), không cần API:** `examples/model_viewer/` có `orbit.rs` (camera xoay, dời, phóng, vừa khung, tia qua
  pixel; thay `OrbitCamera`, đã bỏ khỏi engine), `pick.rs` (hộp bao rồi tam giác, vật gần nhất), `redraw.rs` (đứng yên thì không xin khung). Test ở
  `tests/model_viewer.rs`. `pick` của engine ở lại: nó kiểm `scene3d_ref`. Bộ đọc `.glb` còn trong engine vì cần `MeshData` công khai (1.3).
  Đột biến: 28 trên 29 đỏ; cái còn lại tương đương (bỏ phép so `area == 0` thì 0/0 cho NaN, vẫn bị loại).
- **1.4 (2026-12-25):** `main.rs`, bộ đọc `.glb` (`glb.rs`), nối chuột và golden 3D đã xong. Còn: xem ở cửa sổ thật (`docs/SDK.md` mục 9).

Đóng được issue #298 khi xong 1.4 và có golden 3D.

## 4. Mức 2: cảnh có vật liệu, ánh sáng

Mọi mốc ở đây nằm **ngoài phạm vi ADR 0020**, nên mốc nào được chọn cũng cần ADR mới trước khi viết mã. Các mốc độc lập, trừ chỗ ghi rõ.

| Mốc | Việc | Đạt khi | Cỡ |
|---|---|---|---|
| 2.1 | UV, texture trên lưới, lặp, mipmap | Khớp bộ vẽ chuẩn; sàn ca-rô nhìn xiên không nhiễu hạt | M |
| 2.2 | Vài đèn (đề xuất trần 8 mỗi cảnh): hướng, điểm | Khớp bộ vẽ chuẩn; quá trần thì trả lỗi, không bỏ âm thầm | M |
| 2.3 | Vật liệu kim loại/nhám kiểu glTF, cần 2.1 | Lưới quả cầu kim loại × nhám khớp bộ vẽ chuẩn trong dung sai ghi trước | M |
| 2.4 | Bóng đổ của một đèn hướng | Khớp bộ vẽ chuẩn; thiếu ngân sách thì tắt bóng và đếm, khung vẫn `Ok` | L |

- **Phụ thuộc mới:** không cần gói nào. Texture JPEG trong `.glb` chưa đọc được (engine chỉ có bộ giải PNG); cần thì xét riêng ở ứng dụng mẫu.
- **Không gồm:** trong suốt, HDR, hoạt hình xương, instancing, shader của ứng dụng. Instancing chỉ xét khi số đo 1.5 cho thấy cần.

## 5. Mức 3: vòng game

Mốc 3.1 thuần CPU nên viết được song song với mức 1. Mốc 3.2 trở đi chờ mốc 1.3.

| Mốc | Việc | Nơi đặt | Đạt khi | Cỡ |
|---|---|---|---|---|
| 3.1 | Lõi game: nhịp cập nhật cố định, trạng thái phím, va chạm hộp, camera bám | `macon-game` | Cùng chuỗi phím cho cùng kết quả ở 30, 60, 144 khung/giây; khựng 5 giây không làm vòng lặp chạy bù vô hạn; vật nhanh không xuyên tường trong giới hạn ghi trước | M |
| 3.2 | Game mẫu: lăn khối né vật cản, vẽ bằng `Scene3d` | `macon-game` | Chơi được bằng phím ở cửa sổ thật; kịch bản phím chạy headless ra kết quả cố định | M |
| 3.3 | Đo cảnh 1.000 khối | `macon-game` | Đạt 60 khung/giây trên RTX 5060, hoặc ghi số thật và nguyên nhân | S |
| 3.4 | Khoá con trỏ và chuyển động chuột thô, rồi góc nhìn thứ nhất | API ở engine, luật chơi ở `macon-game` | Quay liên tục không kẹt ở mép; mất focus hoặc bấm Esc thì trả con trỏ | M |
| 3.5 | Âm thanh: phát hiệu ứng ngắn, một nhạc nền | `macon-game` | Không có thiết bị âm thanh thì game vẫn chạy; nghe thử trên máy thật | S |

- **Phụ thuộc:** 3.1–3.4 không thêm gói vào engine. 3.5 thêm `cpal` 0.18.2 (Apache-2.0) vào `macon-game`, gói con chưa kiểm bằng `cargo deny`.
  Không chọn `kira`: nó kéo `triple_buffer` (MPL-2.0), ngoài danh sách giấy phép của `deny.toml`. Nếu `cpal` buộc tự viết bộ giải mã và trộn
  nhiều hơn dự kiến thì cỡ của 3.5 tăng.
- **Không gồm:** ECS, vật lý xoay, mạng, script, trình soạn cảnh. Tay cầm (`gilrs`, Apache-2.0/MIT) chỉ thêm khi game mẫu cần.

## 6. Vì sao game ở repo riêng

- `tools/check_boundaries.py` báo lỗi với mọi crate `macon-*` khác trong repo engine, và `SCOPE.md` (hồ sơ PM) mục 6 hoãn việc tách crate.
- Ứng dụng thường không phải gánh mã game và âm thanh.
- Game dùng đúng API công khai như người ngoài, nên thiếu gì ở API sẽ lộ ra.

Phần vẽ 3D thì phải ở trong engine: một device, một ngân sách, ghép thẳng với 2D (ADR 0020 QĐ-1).

## 7. Thứ tự đề nghị

1. Chủ dự án xác nhận câu 4 của mục 9; PM hỏi lại ngay trước khi tạo `macon-game`.
2. Song song: 1.1 → 1.2 (một người, vì cùng sửa `gpu/`) và 3.1 (người khác, không cần GPU).
3. 1.3: dừng, xin duyệt chữ ký API.
4. 1.4, 1.5; đồng thời 3.2 → 3.3.
5. **Điểm dừng:** xem ứng dụng mẫu, game và số đo, rồi mới quyết 3.4, 3.5 và từng mốc của mức 2.

## 8. Rủi ro với ranh giới hiện có

| Rủi ro | Cách giữ |
|---|---|
| `SCOPE.md` mục 6 đang để 3D và game ngoài giai đoạn này; merge không chờ tag Beta có thể đưa 3D vào bản Beta | Đổi phạm vi đã duyệt (mục 9, câu 1); `SCOPE.md` cần ghi theo. Mốc 1.1, 1.2 ở sau `cfg(test)`; mốc 1.3 chờ tag Beta hoặc nhánh phát hành riêng |
| Engine dần biết luật chơi hoặc widget | Engine chỉ nhận lưới, ma trận, camera, đèn. Không có `Entity`, `Player`, va chạm hay nút điều khiển camera trong engine. Đặt ô 3D vào giao diện là việc của `macon-ui` |
| Kiểu `glam`, `wgpu`, `winit` lộ ra API | Ma trận là `[[f32; 4]; 4]`; khoá con trỏ dùng kiểu của Macon. Cổng ranh giới bắt `wgpu`, `winit`; **`glam` chưa có cổng**, nên thêm luật ở mốc 1.2 |
| Đụng việc đang chạy ở `gpu/draw.rs`, `gpu/plan.rs` (lớp, blur, clip) | 1.2 không chạy cùng lúc với WP khác sửa hai tệp đó |
| Khung 2D bị chậm hoặc đổi ảnh | Chặn merge bằng golden và kế hoạch khung giữ nguyên (ADR 0020 QĐ-8) |
| Bộ nhớ: ô 3D 1920×1080 ở 4 mẫu tốn 71,2 MiB (số tính), chưa kể lưới, texture, bóng | Tính hết vào `ResourceBudget` (mặc định 1 GiB GPU); thiếu thì hạ mẫu, rồi bỏ ô và đếm |
| Nhiều vật thì nhiều lệnh vẽ, danh sách vật dựng lại mỗi khung | Chưa biết trần; mốc 1.5 đo trước khi hứa số vật |
| Khoá con trỏ khác nhau theo hệ điều hành, trình duyệt | Khảo sát winit trước ADR; nền không hỗ trợ thì trả lỗi rõ |
| Tệp mô hình lạ gây tràn bộ nhớ | Trần byte, đỉnh, tam giác kiểm trước khi cấp phát, đã có trong bộ đọc |
| Chỉ có một GPU thật để đo (RTX 5060) | Ghi rõ giới hạn; so ảnh thêm trên lavapipe và WARP |

## 9. Quyết định (2026-12-24)

Câu 1–3 do review Opus quyết theo ủy quyền của chủ dự án. Câu 4 mới là tạm lấy.

| # | Câu hỏi | Quyết |
|---|---|---|
| 1 | Đưa 3D và game vào phạm vi? Merge phần GPU lúc nào? | **Có, không chờ tag Beta.** Mốc 1.1, 1.2 merge ngay khi golden và kế hoạch khung 2D không đổi byte, vẫn sau `cfg(test)`. Mốc 1.3 merge khi chữ ký API được duyệt và Beta đã có tag hoặc nhánh phát hành riêng |
| 2 | Duyệt tới đâu? | **Mức 1 và mốc 3.1–3.3, ưu tiên mức 1.** Chưa duyệt chữ ký API 1.3. Phần còn lại quyết ở điểm dừng (mục 7) |
| 3 | Lập repo `macon-game`, để riêng tư? | **Có**, lập trước mốc 3.1 để có PR và CI; PM hỏi chủ dự án ngay trước khi tạo. Kiểm tên và nhãn hiệu trước khi công khai |
| 4 | Có định bán một game 3D sớm không? | Tạm lấy **không**, **chờ chủ dự án xác nhận**. Nếu **có**, dùng Bevy cho game đó và chỉ giữ mức 1 ở đây |

Câu 4 chủ dự án trả lời ngày 2026-12-24: không nhắm bán game, chỉ cần demo ("có để demo thì oke"). Giữ engine tự làm, không dùng Bevy.

## 10. Chưa kiểm

- Chưa chạy pass 3D nào trên GPU, nên mọi cỡ và thứ tự là ước lượng, không phải lời hứa ngày.
- Giấy phép và phiên bản của `cpal`, `kira`, `gilrs`, `triple_buffer` tra ở crates.io ngày 2026-12-24. Việc `kira` kéo `triple_buffer` lấy từ hồ sơ PM
  (2026-12-23), chưa kiểm lại cây phụ thuộc.
- Theo `docs/RELEASE_ALPHA_BETA.md`, Beta chưa có tag và còn mục CHƯA ĐẠT.
