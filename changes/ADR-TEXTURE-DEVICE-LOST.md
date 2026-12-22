# ADR-TEXTURE-DEVICE-LOST: sửa ADR 0013 và ADR 0014 mục 4.3

Bản tóm tắt để chủ dự án review. PR này chỉ sửa tài liệu, chưa có mã.

- **Ai quyết:** quyết theo ủy quyền của chủ dự án (2026-12-22, giao Opus review và duyệt). Đây không phải lời của chủ dự án. Chữ ADR có hiệu lực khi chủ dự án merge PR.
- **Nguồn:** `macon-engine/results/opus-owner-delegated-2026-12-22.md` trong thư mục PM (ngoài repo), gọi tắt là **QĐ-UQ**. "WP-T3 Q1"… là câu hỏi trong `changes/WP-T3.md` mục 12 (PR #209, chưa merge). `changes/WINDOW-ERRORS.md` mục 7 là câu hỏi về đường cửa sổ.
- **Mã đối chiếu:** `9eae74a`. Đường dẫn mã tính từ `crates/macon-engine/src/`.

## 1. Từng thay đổi

| # | Chỗ sửa | Chữ cũ | Chữ mới | Trái chữ cũ? | Nguồn |
|---|---|---|---|---|---|
| 1 | 0013 mục 9; QĐ-5 mục 4 | Merge WP-T3 cần kết luận G2 | Không chờ G2. SDK phải ghi: chạy `OffscreenRenderer` ở luồng khác cùng lúc với cửa sổ là chưa kiểm. G2 sau này phải bao cả `ResourceService` | **Có** | QĐ-UQ 2, WP-T3 Q1 |
| 2 | 0013 QĐ-5; V16 (a) | Trạng thái phân giải khi scope của khung trả về; headless ở lần `render` kế tiếp | Cửa sổ native và headless: sau `App::event`, hoặc ở đầu lần thử vẽ nếu lần thử vẽ tới trước (sự kiện vẫn phát ở lượt phát); không cần khung. `OffscreenRenderer` dùng trực tiếp và web không đổi | **Có** | QĐ-UQ 2, WP-T3 Q2 |
| 3 | 0013 QĐ-5, 4.1 | Một sự kiện mỗi lần chuyển trạng thái | Tối đa một sự kiện mỗi texture mỗi lượt, mang trạng thái lúc phát | **Có** | QĐ-UQ 2, WP-T3 Q4 |
| 4 | 0013 QĐ-9 | Kết quả GPU báo qua `texture_status`, không nói gì riêng cho mất device | Sau khi mất device, `texture_info` và `texture_status` trả `Err`. `Failed(DeviceLost)` tới qua sự kiện hoặc `flush_resources` | **Có**, với `texture_status` | QĐ-UQ 2, WP-T3 Q3 |
| 5 | 0013 QĐ-9 | Không nêu thứ tự | Thao tác đã có lỗi rồi mới mất device: giữ lỗi đã ghi | Không, bổ sung | QĐ-UQ 2, WP-T3 Q8 |
| 6 | 0013 K7, QĐ-2, QĐ-9, 4.1, mục 5, V6 | Không thêm biến thể `Error` ở Beta; mất device là `Error::Device` | Thêm `Error::DeviceLost(String)`, dùng ở mọi chỗ báo mất device. `Error::Device` giữ cho validation, tạo device thất bại, `Context` không có bộ vẽ | **Có** | QĐ-UQ 3.4 |
| 7 | 0014 4.3; X-J (4.10) | `Error::Device("device lost: …")` | `Error::DeviceLost(…)` ở cửa sổ, offscreen, headless, texture, khởi tạo | **Có** | QĐ-UQ 3.4 |

**Ảnh hưởng tới ứng dụng (dòng 6, 7):** mã bắt `Error::Device(_)` để nhận biết mất device vẫn biên dịch nhưng không còn khớp. QĐ-UQ nói macon-ui không có chỗ nào như vậy; tôi chưa kiểm lại điều này.

## 2. Đối chiếu với mã hiện hành

| Điều ADR nói | Mã | Kết quả |
|---|---|---|
| Đường cửa sổ không lấy khoá GPU | `lock_gpu` có trong `offscreen.rs`, không có trong `gpu/surface.rs` hay `platform/` | Khớp |
| Kết quả scope có ngay khi lời gọi trả về | `with_frame_scopes` ở `gpu/textures.rs:280`, `:334`, rồi `classify` | Khớp |
| Hàm đọc trả `Err` sau khi mất device | `TextureStore::info`, `gpu/textures.rs:374` | Khớp; hôm nay loại lỗi là `Error::Device` |
| Giữ lỗi đã ghi | `publish`, `gpu/textures.rs:391`; thứ tự lúc scope đóng ở `classify`, `:177` | Khớp |
| Ba nơi tự ghép thông báo mất device | `gpu/frame.rs:109`, `gpu/context.rs:642`, `gpu/textures.rs:471` | Đúng ba nơi |
| Đầu lần thử vẽ phân giải trước khi lấy damage | Offscreen: `offscreen.rs:477`; cửa sổ: chưa gọi | Cửa sổ là việc của WP-IMG (S1) |
| Phân giải sau `App::event`, sự kiện `TextureStatus`, `texture_status`, `flush_resources`, `Error::DeviceLost` | Chưa có | Là việc của WP-T3 và PR `Error::DeviceLost` |

Không thấy chỗ nào mã đã merge mâu thuẫn với quyết định, ngoài phần chưa cài ở hàng cuối.

## 3. Điểm cần chủ dự án để ý khi review

**Phần người soạn thêm, không có trong QĐ-UQ** (đã gắn nhãn trong ADR):

- 0013 QĐ-5: mốc đầu lần thử vẽ và nguyên tắc "phân giải trước khi lấy damage" ở mọi máy chủ; `OffscreenRenderer` dùng trực tiếp và web không đổi; ứng dụng không được đếm sự kiện.
- 0013 QĐ-9: mất device lúc scope đóng thắng lỗi scope; lỗi của thao tác hỏng đầu tiên; chỉ texture còn thao tác chờ mới có sự kiện `Failed`.
- 0014 4.3: ba ca tạo device giữ `Error::Device` (điểm 3 dưới đây).

1. **Quy ước ADR.** `docs/adr/README.md` ghi "ADR đã chấp nhận không sửa lại ý nghĩa", đổi quyết định thì viết ADR mới. PR này sửa tại chỗ như QĐ-UQ mục 6 yêu cầu, và như ADR 0013 "sửa 2" đã làm. Nếu muốn giữ đúng quy ước thì cần một ADR mới.
2. **G2.5.** ADR 0015 1.6 bước 5 còn xếp WP-T2/T3 sau G2.5, là một gói của G2. Tôi hiểu "bỏ G2" gồm cả G2.5 và ghi rõ trong ADR 0013 rằng đó là cách đọc của người soạn. Nếu không đúng ý, chỉ cần bỏ gạch cuối của đoạn "Bỏ điều kiện G2".
3. **Lỗi khi tạo device không đổi.** Registry `Poisoned`, hết hạn `acquire` và vượt hồ sơ device ở ADR 0014 vẫn là `Error::Device`, vì đó là không tạo được device. QĐ-UQ không nhắc riêng ba ca này; tôi suy từ câu "`Error::Device` giữ cho tạo device thất bại".

## 4. Chưa sửa, cần làm tiếp

- **ADR khác còn chữ `Error::Device` cho mất device:** ADR 0015 QĐ-5 (gạch "Mất device") và bảng lỗi QĐ-6; ADR 0019 QĐ-9 bảng 2 (f). Tôi không sửa vì #207 và #208 (còn mở) đang sửa hai tệp đó.
- **PR `Error::DeviceLost`:** đổi mã, test đang so `Error::Device` hoặc chuỗi "thiết bị GPU đã mất", `docs/SDK.md` (mục texture, mục 8), `docs/RELEASE_NOTES.md`, rustdoc của `Error::Device`.
- **Hai chỗ PR đó phải xem kỹ:** lỗi `poll` hay map ở `offscreen.rs:928-939` và `gpu/textures.rs:624` đang thành `Error::Device`. Ở `offscreen.rs`, lần kiểm cuối thay nó bằng lỗi mất device nếu callback đã chạy; nếu chưa chạy thì vẫn là `Error::Device`.
- **`docs/SDK.md`:** ghi giới hạn ở dòng 1 của bảng trên, cùng PR mở texture cho cửa sổ.
- **`contract.py` của #209:** tách "không có bộ vẽ" khỏi "mất device".
