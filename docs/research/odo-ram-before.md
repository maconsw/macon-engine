# ĐO-RAM, phần "trước": `size_of` và RAM display list

ADR 0019 mục 8.1 (ĐO-RAM), mục 6, R-2. **Chỉ báo số, không đặt trần** (không có cơ sở). WP-GRAD thêm cột "sau" cạnh cột "trước" bằng đúng phép đo này, đo **trước** khi commit thay đổi `RectPrimitive` (thêm `paint`, bỏ `Copy`; mục 7 bước 2), chi tiết ở mục "Số "sau"".

Đo ngày 2026-12-15 trên home1 (Linux x86_64, 64-bit, rustc 1.100.1 (20ddd0171 2026-11-25), LLVM 23.1.5, cargo 1.100.1), nhánh `docs/grad-pre-measurements` từ `main` `9625017`. `size_of` không phụ thuộc profile (đo ở `dev`).

## Kích thước kiểu (byte)
| Kiểu | Trước | Sau: `paint: Option<Arc<Paint>>` (chọn) | Sau: `Option<Paint>` inline | Sau: `Option<Box<Paint>>` |
|---|---|---|---|---|
| `RectPrimitive` | 60 | 72 | 120 | 72 |
| `Primitive` | **112** | **112** | **120** | **112** |
| `Option<Primitive>` | 112 | 112 | 120 | 112 |
| `Option<Paint>` | 56 (`Paint` cũng 56) | 56 | 56 | 56 |
| `Option<Box<Paint>>` | 8 | 8 | 8 | 8 |
| `Option<Arc<Paint>>` | (chưa đo) | 8 | 8 | 8 |
| `DisplayList` (một `Vec<Primitive>` cộng 2 `usize`) | 40 | 40 | 40 | 40 |

Kiểu thành phần (**trước thay đổi**, `main` `9625017`): `Border` 20, `Option<Border>` 24, `Rect` 16, `Color` 16, `LinearGradient` 56, `RadialGradient` 48, `TextPrimitive` 112, `ViewportPrimitive` 40, `ClipGroup` 32, `SegmentPrimitive` 24. Lúc đo "trước", `Paint` đã có ở `graphics::gradient` nhưng **chưa** là trường của `RectPrimitive`; từ WP-GRAD, `RectPrimitive` có trường `pub paint: Option<Arc<Paint>>` (`display_list.rs`) và không còn `Copy`. `LinearGradient`/`RadialGradient` giữ stop trong hai `Arc<[..]>` (heap chung khi sao chép).

## RAM display list (`Vec<Primitive>`, toàn hình chữ nhật tô đặc)
RAM = `capacity × size_of::<Primitive>()`, đo bằng `Vec::with_capacity(n)` rồi `push` đủ `n` `Primitive::Rect` (không allocator đếm).

| Số hình | Trước (B) | Trước (MiB) | Sau, `Arc` (B) | Sau, inline (B) | Sau, `Box` (B) |
|---|---|---|---|---|---|
| 10.000 | 1.120.000 | 1,068 | 1.120.000 | 1.200.000 | 1.120.000 |
| 100.000 | 11.200.000 | 10,681 | 11.200.000 | 12.000.000 | 11.200.000 |

Cảnh "một nửa hình có gradient 8 stop dùng chung" (ADR mục 8.1): hình chẵn là `clone` của một hình mẫu đã `with_paint` (gradient tuyến tính 8 stop), hình lẻ tô đặc. RAM = `capacity × size_of::<Primitive>()` (đo) + heap đếm theo cấp phát duy nhất (tính từ `size_of` đo được, không allocator đếm): bảng stop là hai `Arc<[..]>` dùng chung (`ArcInner` = 2 `usize` + dữ liệu: `16 + 8 × 20` + `16 + 8 × 16` = 320 B, một lần); paint `Arc` = một `ArcInner<Paint>` (16 + 56 = 72 B, một lần); paint `Box` = mỗi hình có paint một `Box<Paint>` (56 B, `clone` cấp phát); inline = 0.

| Số hình | `Arc` (B) | inline (B) | `Box` (B) |
|---|---|---|---|
| 10.000 | 1.120.392 | 1.200.320 | 1.400.320 |
| 100.000 | 11.200.392 | 12.000.320 | 14.000.320 |

## Số "sau" (WP-GRAD)
Đo ngày 2026-12-15 trên home1, cùng toolchain như trên (rustc 1.100.1 (20ddd0171 2026-11-25), LLVM 23.1.5), nhánh `feat/wp-grad` với thay đổi `RectPrimitive` (thêm `paint`, bỏ `Copy`) chưa commit; ba biến thể đo bằng cách đổi đúng dòng khai báo trường `paint` giữa ba lần chạy cùng snippet (thêm `Option<Arc<Paint>>` vào `sz!` và cảnh nửa gradient). Quy tắc chọn của kế hoạch WP-GRAD (mục 2.1): `size_of::<Primitive>()` với `Option<Arc<Paint>>` = 112 ⇒ làm `Arc`. Đo được **112**: thoả, chọn `Arc`. Inline làm `Primitive` phình lên 120 B (mọi lệnh trong list, kể cả chữ, clip, segment, tốn thêm 8 B); `Box` giữ 112 B nhưng `clone` của hình có paint cấp phát (cảnh nửa gradient thêm 56 B mỗi hình có paint).

## Nhận xét (viết trước khi đo "sau", giữ nguyên)
- `Primitive` rộng 112 B do **`TextPrimitive`** (112 B), không phải `RectPrimitive` (60 B). Còn dư 52 B (trừ nhãn biến thể) trước khi hình chữ nhật làm `Primitive` phình thêm.
- Thêm `Option<Paint>` inline (56 B) cho `RectPrimitive` tạo `60 + 56 = 116 B` > 112: `Primitive` sẽ phình, và mọi lệnh chữ, clip, segment trong list cũng tốn như vậy. Chưa tính hai `Option<BoxShadow>` của WP-SHADOW. Đây là phép cộng thô, bỏ qua padding và ô ngách; phải đo lại.
- `Option<Box<Paint>>` (8 B) cho `RectPrimitive` khoảng 68 B ≤ 112. **Giả thuyết** (chưa đo): `Primitive` vẫn 112 B, đổi lại thêm một cấp phát heap cho mỗi hình có paint. Phép so sánh 68 ≤ 112 chưa đủ để kết luận vì kích thước enum còn phụ thuộc alignment, padding và cách mã hoá discriminant; phải xác nhận bằng `size_of::<Primitive>()` SAU thay đổi. Đề xuất có/không `Box` do chủ dự án quyết trên số "sau".

## Cách đo lại (cho WP-GRAD)
Phép đo chỉ in số bằng `--nocapture`; repo không có kiểu test khoá `size_of` nên không thêm test vào repo (một test khoá sẽ phải sửa chính ở WP-GRAD, và ADR đã nói không đặt trần). Dùng tệp tạm `crates/macon-engine/tests/<tên>.rs` (xoá trước khi commit) với nội dung dưới đây (in đủ mọi kiểu trong hai bảng và các kiểu thành phần; chạy đúng snippet này trên home1 ra đúng các số trong tài liệu). Khi đo "sau", thêm kiểu mới (vd. trường `paint` hay kiểu bọc) vào `sz!`:

```rust
use macon_engine::display_list::*;
use macon_engine::geometry::*;
use macon_engine::graphics::gradient::{LinearGradient, Paint, RadialGradient};
use std::mem::size_of;

macro_rules! sz {
    ($($t:ty),+ $(,)?) => {
        $(eprintln!("{} = {}", stringify!($t), size_of::<$t>());)+
    };
}

#[test]
fn print_sizes() {
    sz!(
        RectPrimitive, Primitive, Option<Primitive>, Paint, Option<Paint>, Option<Box<Paint>>,
        DisplayList, Border, Option<Border>, Rect, Color, LinearGradient, RadialGradient,
        TextPrimitive, ViewportPrimitive, ClipGroup, SegmentPrimitive,
    );
    for n in [10_000usize, 100_000] {
        let mut v: Vec<Primitive> = Vec::with_capacity(n);
        for i in 0..n {
            let r = Rect::new(Point::new(i as f32, 0.0), Size::new(10.0, 10.0));
            v.push(Primitive::Rect(RectPrimitive::new(r, Color::BLACK)));
        }
        eprintln!("n={n} bytes={}", v.capacity() * size_of::<Primitive>());
    }
}
```

Chạy: `cargo test -p macon-engine --locked --test <tên> -- --nocapture` (trên home1, qua `remote-check.sh`).

## Số "sau" (WP-SHADOW)
Đo ngày 2026-12-15 trên home1 (rustc 1.100.1 (20ddd0171 2026-11-25), LLVM 23.1.5, cargo 1.100.1 (3acc79c0c
2026-11-05)), nhánh `feat/wp-shadow` từ `main` `64be8e5`, `BoxShadow` đã có ở `graphics::effect` (chưa commit),
`RectPrimitive` chưa có trường bóng. Snippet ở mục "Cách đo lại", thêm vào `sz!`: `Option<Arc<Paint>>`,
`BoxShadow`, `Option<BoxShadow>`, `Option<Arc<BoxShadow>>`, kiểu tạm `RectShadows { outer, inner: Option<BoxShadow> }`
và `Option<Arc<RectShadows>>`. Bốn biến thể đo trong cùng một lượt bằng cách đổi đúng dòng khai báo trường (và dòng
khởi tạo trong `new`) giữa các lần chạy; tệp test tạm và kiểu tạm đã xoá. V-D (`effects: Option<Arc<RectEffects>>`
gộp `paint` và hai bóng) có đúng danh sách kiểu trường của `main` (một `Option<Arc<_>>` thay `paint`), nên số của nó
là cột "không bóng" (đo); không đề xuất (phá lần hai trường `paint`).

| Kiểu | Không bóng (`main`, = V-D) | V-A: hai `Option<BoxShadow>` inline | V-B: `shadows: Option<Arc<RectShadows>>` | V-C: hai `Option<Arc<BoxShadow>>` (chọn) |
|---|---|---|---|---|
| `RectPrimitive` | 72 | 144 | 80 | 88 |
| `Primitive` | **112** | **144** | **112** | **112** |
| `Option<Primitive>` | 112 | 144 | 112 | 112 |

Kiểu thành phần (đo, giống ở mọi biến thể): `BoxShadow` 32, `Option<BoxShadow>` 36, `Option<Arc<BoxShadow>>` 8,
`RectShadows` (tạm) 72, `Option<Arc<RectShadows>>` 8, `Option<Arc<Paint>>` 8; các kiểu khác như bảng đầu tệp
(`TextPrimitive` 112, `Paint` 56, `DisplayList` 40…).

**Chọn** (quy tắc 2.2 của `changes/WP-SHADOW.md`, PM duyệt P-1): V-A có `size_of::<Primitive>()` = 144 > 112 ⇒ không;
V-C có 112 ⇒ làm V-C (tên trường như ADR, kiểu bọc như `paint`). V-A làm mọi lệnh trong list (kể cả chữ, clip, segment)
tốn thêm 32 B.

RAM display list (toàn hình tô đặc, không bóng; `capacity × size_of::<Primitive>()`, đo):

| Số hình | Không bóng / V-B / V-C (B) | V-A (B) |
|---|---|---|
| 10.000 | 1.120.000 | 1.440.000 |
| 100.000 | 11.200.000 | 14.400.000 |

Cảnh "một nửa hình có bóng" (hình chẵn là `clone` của một hình mẫu có bóng, hình lẻ không bóng): RAM = phần `Vec` (đo)
cộng heap đếm theo cấp phát duy nhất (tính từ `size_of` đo được, `ArcInner` = 16 B + dữ liệu, không allocator đếm).
V-A: 0 heap. V-B: một `ArcInner<RectShadows>` = 88 B. V-C: `ArcInner<BoxShadow>` = 48 B mỗi bóng (một bóng ngoài: 48 B;
cả bóng ngoài và bóng trong: 96 B). `clone` của hình có bóng không cấp phát ở V-B, V-C (chỉ tăng bộ đếm tham chiếu).

| Số hình | V-A (B) | V-B (B) | V-C, một bóng (B) | V-C, hai bóng (B) |
|---|---|---|---|---|
| 10.000 | 1.440.000 | 1.120.088 | 1.120.048 | 1.120.096 |
| 100.000 | 14.400.000 | 11.200.088 | 11.200.048 | 11.200.096 |

Dựng mỗi hình có bóng (không `clone`): V-C cấp phát một `Arc` (48 B) mỗi bóng, V-B một `Arc` (88 B) mỗi hình có bóng.
