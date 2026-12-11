# Spike API texture/buffer công khai (ADR 0013): kết quả prototype

Nhánh `e4-6-texture-spike` (từ `e4-3-public-api`), KHÔNG PR. Mã: `crates/macon-engine/src/texture.rs` + 5 hàm
trên `OffscreenRenderer` (`create_texture`, `update_texture`, `update_texture_region`, `destroy_texture`,
`texture_info`). Chỉ RGBA8, chỉ texture (chưa có BufferHandle), chỉ đường offscreen (đường duy nhất test
được không cần cửa sổ). Test: 5 test GPU trên adapter phần mềm + 7 test thuần (bảng handle, byte, vùng).

## Trả lời đề xuất cho 7 câu hỏi
1. **Handle.** `TextureHandle(RawHandle{context,index,generation})`, `Copy`. Bảng generational: ô tái dùng thì
   generation tăng nên tay cầm cũ không sống lại; `context` (id duy nhất mỗi bộ vẽ) bắt tay cầm của bộ vẽ khác.
   Sai/đã huỷ/lạ/giả index → `Err`, không panic (test). Sở hữu: APP giải phóng bằng `destroy_texture` (không
   `Drop`, vì Drop không biết bộ vẽ nào và có thể chạy ở luồng khác); quên huỷ thì texture sống tới khi bộ vẽ bị
   bỏ. Mất device: các thao tác tạo/cập nhật trả `Error::Device("GPU device lost: ...")`; `destroy_texture` vẫn
   thành công (giải phóng sổ ngân sách phía engine); KHÔNG tạo lại, handle không "lành" lại (test với `device.destroy()`).
2. **Chia sẻ giữa cửa sổ/offscreen/viewport.** Handle gắn với MỘT `Gpu` (kiểm context). Chưa có Shared Device nên
   texture của offscreen không dùng được ở cửa sổ; nếu sau này có `SharedGpu` thì `context` đổi thành id của
   SharedGpu mà API không đổi. Viewport cùng `Gpu` với bộ vẽ cha nên dùng được trong cùng bộ vẽ.
3. **Upload/update.** Đồng bộ qua `Queue::write_texture` (wgpu xếp hàng nội bộ, không chờ GPU). Dữ liệu phải đúng
   `rộng×cao×4` byte, hàng liên tục, kích thước khác 0 và ≤ `max_texture_dimension_2d`; vùng cập nhật phải nằm
   trọn trong texture (kiểm bằng `checked_add`). Format: `Rgba8Srgb`/`Rgba8Linear` (enum `#[non_exhaustive]`,
   thêm R8/YUV ở E5b không phá API). Premultiply: dữ liệu vào là alpha thẳng; việc đổi do lớp vẽ ảnh (E5).
4. **Ngân sách.** Byte = `rộng×cao×4` bằng `checked_mul`, cộng vào `gpu_bytes_held` (nên vào `ResourceStats` và
   `headroom` của chính bộ vẽ). Vượt → `Err(Error::Budget)` NGAY khi tạo (đề xuất; `ResourceExhausted` chỉ dành
   cho khung vẽ). Cũng bắt OOM bằng scope → `Error::Budget`. Huỷ trả byte về (test).
5. **Luồng nền.** Đề xuất theo ADR 0011: KHÔNG gọi từ luồng nền. Handle `Copy + Send`, nhưng thao tác cần
   `&mut` bộ vẽ ở luồng sở hữu; luồng nền gửi dữ liệu qua `Proxy`/kênh rồi luồng chính upload. (Offscreen đang
   tuần tự hoá bằng khoá toàn cục; ở cửa sổ app không giữ bộ vẽ, nên cần lệnh trong `Context` — xem dưới.)
6. **Quan hệ với E5.** `ImageHandle` của E5 nên là lớp mỏng trên `TextureHandle` (cùng bảng/ngân sách); `Primitive::Image`
   tham chiếu tay cầm; render target chưa có (cần usage `RENDER_ATTACHMENT` + định dạng cho phép).
7. **Test.** Cần adapter (phần mềm đủ); `MACON_REQUIRE_GPU=1` làm test không bỏ qua im lặng. Cửa sổ thật vẫn BLOCKED.

## Việc còn mở (chưa làm trong spike)
- Đường cửa sổ: `App` không giữ `Renderer`, nên API cần là lệnh trong `Context` (`ctx.create_texture(..)` ghi
  vào `Commands`, trả handle dự trù + áp ở cuối sự kiện) hoặc `Context` giữ tham chiếu `Gpu`; chưa chọn.
- `BufferHandle`, đọc ngược texture công khai, mipmap, render target, lỗi riêng (`Error::Handle`; spike dùng
  `Error::Device` với thông điệp rõ vì E4 cấm đổi `Error`).
- Khoá toàn cục `DEVICE_CREATION` vẫn bao quanh mọi thao tác offscreen (workaround), nên số đo thông lượng
  upload chưa có ý nghĩa; chưa đo.
