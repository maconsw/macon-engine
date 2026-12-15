# ĐO-RAM, phần "trước": `size_of` và RAM display list

ADR 0019 mục 8.1 (ĐO-RAM), mục 6, R-2. **Chỉ báo số, không đặt trần** (không có cơ sở). WP-GRAD thêm cột "sau" cạnh cột "trước" bằng đúng phép đo này, **trước** khi bỏ `Copy` của `RectPrimitive` (mục 7 bước 2).

Đo ngày 2026-12-15 trên home1 (Linux x86_64, 64-bit, rustc 1.100.1 (20ddd0171 2026-11-25), LLVM 23.1.5, cargo 1.100.1), nhánh `docs/grad-pre-measurements` từ `main` `9625017`. `size_of` không phụ thuộc profile (đo ở `dev`).

## Kích thước kiểu (byte)
| Kiểu | Trước | Sau (WP-GRAD điền) |
|---|---|---|
| `RectPrimitive` | 60 | |
| `Primitive` | **112** | |
| `Option<Primitive>` | 112 | |
| `Option<Paint>` | 56 (`Paint` cũng 56) | |
| `Option<Box<Paint>>` | 8 | |
| `DisplayList` (một `Vec<Primitive>` cộng 2 `usize`) | 40 | |

Kiểu thành phần: `Border` 20, `Option<Border>` 24, `Rect` 16, `Color` 16, `LinearGradient` 56, `RadialGradient` 48, `TextPrimitive` 112, `ViewportPrimitive` 40, `ClipGroup` 32, `SegmentPrimitive` 24. `Paint` đã có ở `graphics::gradient` nhưng **chưa** là trường của `RectPrimitive`; `LinearGradient`/`RadialGradient` giữ stop trong hai `Arc<[..]>` (heap chung khi sao chép).

## RAM display list (`Vec<Primitive>`, toàn hình chữ nhật tô đặc)
RAM = `capacity × size_of::<Primitive>()`, đo bằng `Vec::with_capacity(n)` rồi `push` đủ `n` `Primitive::Rect` (không allocator đếm).

| Số hình | Trước (B) | Trước (MiB) | Sau (WP-GRAD điền) |
|---|---|---|---|
| 10.000 | 1.120.000 | 1,068 | |
| 100.000 | 11.200.000 | 10,681 | |

Cảnh "một nửa hình có gradient 8 stop dùng chung `Arc`" của ADR **chưa đo** vì chưa có trường `paint`: hiện chưa có hình nào mang gradient. Khi đo "sau": cộng thêm heap của bảng stop, đếm theo `Arc` duy nhất (ADR mục 8.1).

## Nhận xét (số tính từ số đo, chưa đo sau)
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
