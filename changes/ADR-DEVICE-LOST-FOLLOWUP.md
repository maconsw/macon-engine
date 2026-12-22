# ADR-DEVICE-LOST-FOLLOWUP: sửa nốt ADR 0015 và ADR 0019

PR này chỉ sửa tài liệu. Nó làm tiếp việc ghi ở `changes/ADR-TEXTURE-DEVICE-LOST.md` mục 4, gạch đầu.

- **Ai quyết:** theo ủy quyền của chủ dự án cho Opus, 2026-12-22. Đây không phải lời của chủ dự án.
- **Quyết định gốc:** ADR 0013 QĐ-9 (sửa 4) và ADR 0014 4.3 (PR #225): mất device báo bằng `Error::DeviceLost`.

## Từng chỗ sửa

| # | Tệp | Chỗ | Chữ cũ | Chữ mới |
|---|---|---|---|---|
| 1 | `docs/adr/0015-gpu-resource-contract.md` | QĐ-5, gạch "Mất device" (sửa 12) | Thao tác ⇒ `Error::Device` | Thao tác ⇒ `Error::DeviceLost` (sửa 18) |
| 2 | `docs/adr/0015-gpu-resource-contract.md` | QĐ-6, hàng "Mất device", cột headless/offscreen | `Error::Device` | `Error::DeviceLost` (sửa 18) |
| 3 | `docs/adr/0019-effects-api.md` | QĐ-9, bảng 2 (f), cột "Khung k" | Offscreen: `Error::Device` | Offscreen: `Error::DeviceLost` (sửa 14) |

Mỗi ADR thêm một dòng ở mục "Lịch sử" (0015 sửa 18, 0019 sửa 14).

## Giữ nguyên

- ADR 0019 bảng 2 (e) và kiểm chứng (e) ở mục 8: `Error::Device` là lỗi validation, không phải mất device.
- ADR 0015 QĐ-6, cột cửa sổ của hàng "Mất device": "Như nay (`runtime/frame.rs`)". Ô này không nêu loại lỗi. Loại lỗi của cửa sổ do ADR 0014 4.3 định.
- Lỗi khi tạo device không đổi.
- ADR 0014 còn chữ `Error::Device` ở 5.2 và 9.5 (e). Không sửa: 4.3 đã ghi các chỗ đó đọc là `Error::DeviceLost`, và việc này ngoài phạm vi.

## Mã hiện hành

Trên nhánh này, `Error` (`crates/macon-engine/src/error.rs`) chưa có biến thể `DeviceLost`. Mã vẫn trả `Error::Device` khi mất device. ADR ghi hợp đồng đích. Việc đổi mã thuộc PR `Error::DeviceLost` (`changes/ADR-TEXTURE-DEVICE-LOST.md` mục 4).
