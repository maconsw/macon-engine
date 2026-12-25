# Tạo nhiều GPU device đồng thời: treo, quay 100% CPU, crash (điều tra)

Máy: AMD Ryzen 7 5700X, 64 GB, NVIDIA GeForce RTX 5060, Windows 11 (phiên RDP), `wgpu 31.0.1`. Adapter: GPU mặc định (Vulkan/DX12) và WARP (`force_fallback_adapter`). Một máy duy nhất; **chưa thử** máy/driver khác, Linux, macOS.

## Hiện tượng
Chạy 17 test GPU song song (mỗi test tạo `OffscreenRenderer` riêng = instance + adapter + device) thì chương trình **treo ngẫu nhiên**. Từng test chạy riêng đều qua.

## Cách điều tra
Example tạm (đã xoá, không giữ trong repo): N luồng, mỗi luồng lặp 3 vòng "tạo `OffscreenRenderer` → vẽ một hình → huỷ", luồng chính theo dõi trạng thái từng luồng (tạo / vẽ / huỷ / xong), quá 25 s thì ghi trạng thái ra file rồi `abort` (không dùng `exit`, vì sau treo `exit` cũng không kết thúc tiến trình).

## Số đo (mỗi dòng là số lần chạy; "treo" = quá 25 s)
Thư viện **chưa** có khoá tạo device:
| Cấu hình | Kết quả |
|---|---|
| 17 luồng, GPU mặc định | 2 qua, 1 treo (3 lần) |
| 17 luồng, chỉ WARP | 2 qua, **1 crash** (mã thoát 139), 0 treo (3 lần) |
| 17 luồng, trộn GPU + WARP | 0 qua, 3 treo (3 lần) |
| 4 luồng, GPU mặc định | 3 qua (3 lần) |
| 8 luồng, GPU mặc định | 3 qua (3 lần) |

Trạng thái luồng khi treo: phần lớn luồng đang ở "tạo" (trong `OffscreenRenderer::new`), một số ở "huỷ", một lượt có một luồng ở "vẽ".

Một tiến trình treo (17 luồng, GPU mặc định) được quan sát ~15 phút: dùng ~700 s CPU, tức **một luồng chạy 100% CPU liên tục** (1 luồng Running, ~54 luồng Wait UserRequest, ~22 Wait Unknown), ~560 MiB, đã nạp `vulkan-1`, `d3d12`, `nvoglv64`, `nvwgf2umx`, `d3d10warp`. Vậy đây là vòng quay bận (livelock), không phải khoá chết thuần.

Khoá **chỉ bước tạo** (`Mutex` quanh tạo instance/adapter/device, vẽ và huỷ vẫn đồng thời):
| Cấu hình | Kết quả |
|---|---|
| 17 luồng trộn | 4 qua / 4 |
| 17 luồng GPU mặc định | 4 qua / 4 |

Sau khi đưa khoá vào thư viện (`OffscreenRenderer::new`): 17 luồng trộn 4/4, GPU mặc định 4/4, chỉ WARP 4/4 qua; chạy đủ 20 test GPU 6/6 lần qua (~13 s).

## Kết luận
- **Trigger**: tạo nhiều device đồng thời (ngưỡng nằm giữa 8 và 17 luồng trên máy này). Serialize bước tạo là đủ để không còn treo trong các lần thử ở trên.
- **Nguyên nhân gốc: CHƯA xác định.** Không có stack của luồng đang quay (không có trình gỡ lỗi trong phiên này), nên chưa biết lỗi nằm ở `wgpu`, driver NVIDIA/D3D12/Vulkan hay WARP. Không loại trừ lỗi trong mã của repo này, nhưng thư viện không có trạng thái chung nào khác ngoài khoá mới.
- **Cách tránh đã áp dụng**: `static Mutex` trong `OffscreenRenderer::new`. Đường cửa sổ (`Renderer::new`) **không** khoá vì một ứng dụng thường chỉ tạo một cửa sổ; nếu có ứng dụng tạo nhiều cửa sổ cùng lúc từ nhiều luồng thì chưa được bảo vệ và chưa được thử.
- Mẫu thử nhỏ (17 luồng × 3 vòng × 3–4 lần) nên tỉ lệ treo/crash có sai số lớn; "0 treo với khoá" là 26 lần thử có khoá không treo (8 với khoá thử nghiệm, 12 stress + 6 lần chạy đủ test với khoá trong thư viện), không phải bằng chứng không bao giờ treo.

## Việc tiếp theo nếu cần
Bắt stack luồng quay (WinDbg/dump khi treo), thử `wgpu` bản khác, thử `WGPU_BACKEND=vulkan` / `dx12` riêng để biết backend nào liên quan, và báo upstream nếu tái hiện được trong một chương trình tối thiểu.

## Cập nhật: khoá rộng (lavapipe SIGSEGV)

qc-tools báo trên lavapipe (CI ubuntu) chạy test offscreen song song bị SIGSEGV 4/10 lần, 0/10 với
`--test-threads=1`: khoá chỉ quanh tạo device không đủ. Thử: mutex toàn cục bao cả tạo, `render()` và
huỷ (`Drop`) của `OffscreenRenderer` (commit kèm ghi chú này). Cục bộ (Windows, RTX/WARP) test offscreen
vẫn 20/20 ×3 lần. CHƯA kiểm trên lavapipe: máy dev không có Linux; cần chạy CI song song ≥20 lần.
Nếu vẫn SIGSEGV thì giữ `--test-threads=1` trong CI và coi đây là giới hạn đã biết (nguyên nhân gốc
chưa rõ: wgpu hay driver). Các GPU khác (cửa sổ thật) không bị ảnh hưởng: khoá chỉ có ở đường offscreen.

## Cập nhật 2026-12-23: đường cửa sổ (issue #312)

Cửa sổ nay giữ khoá lúc tạo bộ vẽ (`Renderer::new`) và lúc thả bộ vẽ đã mất GPU (`Renderer::close`), vì tự phục hồi tạo device giữa lúc ứng
dụng có thể đang dùng `OffscreenRenderer` ở luồng khác. Vẽ khung cửa sổ vẫn không khoá. Chưa chạy thử trên cửa sổ thật.

## Cập nhật 2026-12-25: tạo lưới 3D ngoài khoá (SIGSEGV trên lavapipe)

`cargo test --lib` trên CI ubuntu (Mesa 26.2.4, LLVM 22.1.2) SIGSEGV một lần; trước đó 20 phút, cùng nhánh đạt trên cùng bản Mesa. Bốn test
đang chạy lúc sập; thao tác GPU duy nhất của chúng không giữ khoá là `Gpu::create_mesh`, gọi thẳng từ test 3D. Đó cũng là việc kế tiếp
sau dòng cuối cùng được in. `Gpu` không tự lấy khoá, chỉ các phương thức của `OffscreenRenderer` lấy.

Sửa: test dùng `OffscreenRenderer::create_mesh`/`destroy_mesh` (lấy khoá), và bản test của `Gpu::create_mesh`/`destroy_mesh` panic khi
luồng không giữ khoá. **Chưa chứng minh** đây là nguyên nhân sập: không có core dump, và tạo lưới ngoài khoá song song với hai luồng tạo,
vẽ, huỷ bộ vẽ (50 s mỗi máy) không sập trên hai máy Linux khác: 28 800 và 97 000 lần tạo. Nếu SIGSEGV còn quay lại thì nguyên nhân nằm ở chỗ khác.
