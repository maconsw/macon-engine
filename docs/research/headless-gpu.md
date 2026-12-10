# WS-C: adapter wgpu không-GPU (headless) cho CI (spike)

Spike: `spikes/headless-gpu` (ngoài workspace), `wgpu 31.0.1`, `pollster 0.4`. Workflow thử: `.github/workflows/headless-gpu-spike.yml` (`workflow_dispatch`, không chặn `main`).

## Trạng thái nghiệm thu
| Môi trường | Trạng thái |
|---|---|
| Windows 11 local, WARP (`Microsoft Basic Render Driver`, DX12, loại Cpu) | **Chạy được, đã đo** |
| GitHub runner Windows | **Chưa chạy** (workflow chưa dispatch) |
| GitHub runner Ubuntu + lavapipe | **Chưa chạy**; local không có Linux/WSL distro |
| So pixel giữa hai runner | **Chưa đo**; chỉ có so GPU thật vs WARP trên cùng máy |

## Lệnh
```
cd spikes/headless-gpu
cargo run -- --require-software out.rgba   # force_fallback_adapter=true
cargo run -- out.rgba                      # adapter mặc định (GPU thật nếu có)
cargo run --bin diff -- a.rgba b.rgba      # so pixel
```
Chương trình vẽ tam giác màu (1.0, 0.5, 0.0) lên texture `Rgba8Unorm` 64x64 nền đen, copy ra buffer, đọc lại; lỗi (thoát 1) nếu không có adapter hoặc không pixel nào được tô.

## Kết quả đo (Windows 11 local)
Adapter liệt kê: RTX 5060 (Vulkan, Dx12 x2), Microsoft Basic Render Driver (Dx12, Cpu), RTX 5060 (Gl).

| Cấu hình | Adapter chọn | Pixel tô | FNV-1a64 |
|---|---|---|---|
| mặc định | RTX 5060 / Vulkan | 1352/4096 | 9ff1866a909fb425 |
| `--require-software` | Microsoft Basic Render Driver / Dx12 / Cpu | 1352/4096 | 2a8bbae5d2759a25 |

- `force_fallback_adapter: true` chọn **WARP** trên Windows: đây là đường chạy CI headless.
- WARP hai lần chạy liên tiếp: **0 pixel khác** (xác định trong cùng máy).
- GPU thật vs WARP: cùng 1352 pixel được tô nhưng **cả 1352 pixel khác nhau, chênh kênh tối đa 1/255** (làm tròn 0.5 → 127 hay 128). Ảnh golden cần dung sai ≥ 1/255 mỗi kênh, không so bằng hash.
- Giấy phép: `cargo deny --config deny.toml check licenses bans sources` (deny.toml của engine) cho cả hai spike: `bans ok, licenses ok, sources ok`. Có cảnh báo trùng phiên bản (hashbrown, syn) chỉ ở mức warn.

## Chưa biết / việc tiếp
- Ubuntu: dự kiến cần `mesa-vulkan-drivers` (lavapipe); **chưa kiểm chứng**. Lavapipe vs WARP có thể lệch hơn 1/255 với anti-aliasing, hình có cạnh xiên; cần đo khi chạy workflow và chốt dung sai golden.
- Mới thử một tam giác không AA, không text. Chưa thử MSAA, blending, texture sampling.
- Spike không được dùng làm bằng chứng cho CI cho đến khi workflow chạy thật.
