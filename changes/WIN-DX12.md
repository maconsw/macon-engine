# WIN-DX12: trên Windows thử DX12 trước Vulkan

Nhánh `feat/windows-prefer-dx12`, trên `feat/wgpu-backend-env`. Chủ dự án duyệt làm (không merge) ngày 2026-12-23.

## 1. Lý do

`changes/SOAK-RSS.md` đo RSS tăng theo khung trên Windows. Chủ dự án đo thêm ngày 2026-12-23 (Windows, RTX 5060): wgpu thuần gửi encoder rỗng
trên Vulkan rò khoảng 55-66 byte/khung, tắt lớp phủ vẫn rò; DX12 phẳng. Số này do người giao việc đưa, việc này không đo lại.

## 2. Quy tắc (`src/gpu/backend.rs`)

| `WGPU_BACKEND` | Windows | Nơi khác |
|---|---|---|
| không đặt | lượt 1: chỉ DX12; lượt 2: chỉ Vulkan; lượt 3: chỉ GL | một lượt, mặc định của wgpu (như trước) |
| có tên đúng | một lượt, đúng tập đã nêu | như Windows |
| rỗng hoặc không tên nào đúng | `Error::NoAdapter` | như Windows |

- Lượt 2 chạy khi lượt 1 lỗi (tạo bề mặt hoặc xin adapter), **hoặc** khi DX12 chỉ cho adapter phần mềm mà người gọi không xin phần mềm.
  Vế sau là phần thêm so với yêu cầu "không được adapter thì rơi về": Windows thường có WARP cho DX12, nên thiếu nó thì máy có GPU chỉ
  chạy được Vulkan sẽ rơi xuống vẽ bằng CPU. Lượt 2 không có GPU thật thì vẫn dùng adapter DX12 đó.
- Đang giữ adapter phần mềm dự phòng thì lượt 3 (GL) không chạy: wgpu gán adapter GL là `Other`/`IntegratedGpu`, và GL dưới 4.3
  không có storage buffer nên `request_device` của engine lỗi. Thứ tự cũ (WARP trước GL) được giữ.
- Mỗi lượt một instance: DX12 dùng được thì instance Vulkan không được tạo.
- Chỉ lỗi tới lúc có adapter mới rơi về. Có adapter mà `request_device` lỗi, hoặc `Msaa::X4` không hỗ trợ, thì trả lỗi như trước.

## 3. DX12 khác Vulkan ở đâu, với engine

Nguồn: đọc mã wgpu 31.0.1 (`wgpu-hal`, `wgpu-types`) và engine. **Không mục nào được chạy trên Windows trong việc này.**
"swapchain.rs" là `wgpu-hal/src/auxil/dxgi/swapchain.rs`; "native.rs" là `wgpu-hal/src/vulkan/swapchain/native.rs`.

| Điểm | DX12 | Vulkan | Ảnh hưởng tới engine | Mức kiểm |
|---|---|---|---|---|
| Alpha mode | bề mặt tạo từ HWND (mặc định `DxgiFromHwnd`) chỉ báo `Opaque` (`surface_capabilities`, swapchain.rs) | theo driver | `choose_alpha_mode` ưu tiên `Opaque`: DX12 luôn đục, không đi đường `PostMultiplied` | đọc mã |
| Cửa sổ trong suốt | không được với `DxgiFromHwnd`; cần `DxgiFromVisual` | tuỳ driver | engine không có API cửa sổ trong suốt và không gọi `with_transparent`: hôm nay không mất gì. Sau này làm cửa sổ trong suốt thì phải đổi kiểu swapchain DX12 | đọc mã |
| Khung tự vẽ (`WindowFrame::Custom`) | swapchain flip-model trên HWND không viền | swapchain của driver | engine chỉ đặt thuộc tính winit (bỏ viền, xin bóng, bo góc), không theo backend. Bóng, góc bo, vạch 1 px mép trên do DWM ghép | **chưa kiểm** trên cửa sổ thật |
| Định dạng, sRGB | danh sách cố định, đầu là `Bgra8UnormSrgb`; bộ đệm không sRGB, view sRGB | thứ tự của driver | `surface_format` lấy định dạng sRGB đầu tiên: DX12 luôn `Bgra8UnormSrgb`, 4 byte/pixel; Vulkan có thể chọn định dạng khác | đọc mã; màu trên màn hình **chưa kiểm** |
| Không gian màu | `Auto`, engine không đổi | như bên | không có đường HDR trong engine | HDR **chưa kiểm** |
| Present mode | `Fifo` luôn có: `Present(1, 0)` | `Fifo` luôn có | engine chỉ dùng `Fifo` | đọc mã; nhịp khung **chưa kiểm** |
| Độ trễ khung | 2 → 3 bộ đệm; `acquire` chờ waitable object | số ảnh do driver, tối thiểu theo độ trễ | ước tính swapchain (`độ trễ + 1` ảnh) khớp DX12. Chỗ chờ trong một khung có thể đổi | độ trễ nhập **chưa đo** |
| Đổi cỡ | `ResizeBuffers`, `DXGI_SCALING_STRETCH`, bỏ khung cũ ở lần present đầu | `vkDeviceWaitIdle` rồi tạo swapchain mới | bảng đầy đủ ở `changes/WIN-RESIZE-DIAG.md` mục 2.2; hiện tượng mờ và giật khi kéo có thể khác | **chưa kiểm** |
| `Lost`/`Outdated` | đường lấy ảnh của DX12 không trả `Outdated`; `Lost` khi chờ waitable lỗi | `OUT_OF_DATE` → `Outdated` | nhánh `Outdated` của engine có thể không chạy trên DX12; engine đã tự cấu hình lại theo cỡ mới | **chưa kiểm** |
| Bề mặt thứ hai trên một HWND | lượt 1 thất bại hoặc chỉ có WARP thì lượt sau tạo bề mặt khác trên cùng cửa sổ | | chưa lượt nào `configure` lúc đó, nên theo mã chưa có swapchain nào (ADR 0014, bằng chứng mã vòng 2) | **chưa kiểm** |
| MSAA | cờ 4 mẫu lấy từ truy vấn định dạng của driver (`set_sample_count(4, ..)`) | như bên | `require_msaa` vẫn hỏi đúng adapter đã chọn. Vị trí mẫu và phép resolve có thể lệch pixel | GPU thật DX12 **chưa kiểm** |
| Kích thước texture | 16384, hằng số | theo driver, có thể lớn hơn | cửa sổ rộng hoặc cao hơn 16384 pixel báo `GpuError` trên DX12; offscreen và viewport vẫn 8192 | đọc mã |
| Giới hạn khác | wgpu không đưa ra adapter binding tier 1 (`wgpu-hal/src/dx12/adapter.rs`); từ tier 2 số storage buffer mỗi stage từ 16 | theo driver | engine xin `Limits::default()` (8): đủ. Máy chỉ có tier 1 không có adapter DX12 nên rơi về lượt sau | đọc mã; **chưa kiểm**, không có phần cứng |
| Trình dịch shader | `Dx12Compiler::Auto`: DXC nếu có, không thì FXC | driver nhận SPIR-V | thời gian tạo pipeline lúc mở có thể khác; phép tính và làm tròn có thể lệch pixel | thời gian khởi động **chưa đo** |
| Chọn GPU trên máy nhiều GPU | thứ tự của `IDXGIFactory1::EnumAdapters1` | thứ tự của driver Vulkan | engine lấy adapter đầu tiên (`PowerPreference::None`), nên có thể ra GPU khác | **chưa kiểm** |

Bằng chứng có sẵn cho đường offscreen: job GPU `windows-latest` của CI chạy trên WARP, tức DX12 phần mềm. Nó không nói gì về
driver DX12 của hãng, hay về cửa sổ.

## 4. Hệ quả cần biết

- `prefer_software` trên Windows: nay hỏi DX12 trước nên là WARP. Máy có cài driver Vulkan phần mềm trước đây có thể ra driver đó.
- Test và ví dụ tự tạo instance wgpu (`examples/frame_report.rs` lệnh `copy`, `examples/present_probe.rs`, các test trong crate) không qua
  `backend.rs`: vẫn theo mặc định của wgpu và không đọc `WGPU_BACKEND`. Trên Windows số đo của hai ví dụ đó có thể là Vulkan trong khi engine
  chạy DX12.

## 5. Kiểm tay trước khi merge (Windows, GPU thật)

1. `soak` và `soak_window`, mỗi thứ một lượt mặc định và một lượt `WGPU_BACKEND=vulkan`: bộ nhớ private theo khung. Đường cửa sổ chưa từng được
   đo.
2. `msaa_window`: kéo giãn, thu nhỏ, khôi phục, đổi màn hình; so với `WGPU_BACKEND=vulkan`.
3. `custom_frame`: bóng, góc bo, mép trên.
4. Test GPU với `MACON_REQUIRE_GPU=1` trên DX12 phần cứng, gồm golden.
5. Thời gian từ lúc chạy tới khung đầu, DX12 so với Vulkan.
