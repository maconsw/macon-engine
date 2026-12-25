# ISSUE-396: phần còn lại của chữ (hướng đoạn, emoji màu, chi phí lần đầu)

Tiếp theo #294. PR #331 chỉ làm chữ đậm và nghiêng; bốn mục dưới đây chưa có trên `main` tại `bdab9512`.
Mọi mục ghi **Đề xuất** đang chờ chủ dự án quyết, chưa có mã. Riêng canh lề (`TextAlign`) đã duyệt và đã có mã: mục 5.

## 1. Emoji màu

| Định dạng của glyph | Kết quả | Test |
|---|---|---|
| CBDT, sbix, COLR v0 | Vẽ màu | `text::tests::color_glyphs`, `tests/text_color.rs` |
| COLR v1 kèm bản ghi v0 | Vẽ bằng lớp v0 | `a_colr_v1_table_with_v0_records_is_drawn_from_the_v0_layers` |
| Chỉ COLR v1, SVG | Để trống, đếm ở `glyphs_unsupported` | `colr_v1_and_svg_are_counted_not_silently_drawn` |
| Không font nào có | `.notdef` của font, đếm ở `GlyphReport::missing` | `an_emoji_no_font_has_is_counted_and_drawn_as_the_notdef_of_the_font` |

Segoe UI Emoji trên máy dev (Windows 11, bản 1.70) có bảng COLR phiên bản 1, và cả 3487 glyph có paint v1 đều có bản ghi v0. Vì vậy
emoji của Windows không rơi vào trường hợp để trống. Không cần sửa mã cho Windows.

Còn hở: font chỉ có COLR v1 (ví dụ bản COLRv1 của Noto Color Emoji) và font SVG.

**Đề xuất:**
- COLR v1: chưa làm cho Desktop Beta. Muốn vẽ thì phải thêm `skrifa` làm phụ thuộc trực tiếp (đã có trong `Cargo.lock` qua
  cosmic-text và swash) để đọc cây paint, và tự viết phần tô gradient, biến đổi, trộn lớp. Làm khi Linux thành nền tảng được hỗ trợ.
- SVG: không làm. Cần thêm một bộ vẽ SVG cho một định dạng ít dùng.

## 2. Hướng đoạn

Hướng tự dò theo ký tự có hướng đầu tiên, riêng cho từng dòng cứng. cosmic-text 0.19 gọi `BidiInfo::new(line, None)`
(`src/shape.rs`) nên không đặt được từ ngoài.

Đã sửa hai lỗi, test đỏ trước khi sửa:

| Lỗi | Test |
|---|---|
| Không có `max_width`, dòng RTL ngắn nằm ở mép trái hộp chữ (con trỏ đầu dòng ở 44,54 thay vì 144,42) | `hard_lines_without_max_width_align_to_the_edges_of_the_text_box` |
| Có `max_width`, ước lượng biên chữ của lớp (`gpu/layer_bounds.rs`) không phủ chữ RTL ở mép phải. Chưa ai thấy vì lớp chưa được vẽ | `content_bounds_contains_right_aligned_rtl_ink` |

Con trỏ, `hit_test` và vùng chọn của đoạn Ả Rập/Do Thái lẫn Latin, có ngắt dòng cứng và mềm, đã đúng từ trước; nay có test giữ.

**Đề xuất** chữ ký, chỉ cộng thêm (`TextStyle` đã `#[non_exhaustive]`), Experimental:

```rust
#[non_exhaustive]
pub enum TextDirection { #[default] Auto, Ltr, Rtl }
impl TextStyle { pub const fn with_direction(self, direction: TextDirection) -> Self; }

#[non_exhaustive]
pub enum TextAlign { #[default] Start, Left, Center, Right, End }
impl TextStyle { pub const fn with_align(self, align: TextAlign) -> Self; }
```

- `TextAlign` làm được ngay với cosmic-text 0.19 (`BufferLine::set_align`).
- `TextDirection` cần cosmic-text nhận mức đoạn. Nên gửi bản vá lên cosmic-text; không chèn LRM/RLM vào chuỗi, vì làm lệch
  chỉ số byte của con trỏ và span.
- `TextAlign` làm trước: đã có mã (mục 5). `TextDirection` chưa: ADR 0016 QĐ-15 cấm thêm API khi cosmic-text chưa nhận mức đoạn.

## 3. Chi phí lần đầu của từng độ đậm và kiểu

Bench có sẵn, **chưa chạy, chưa có số**. Nó in bảng: lần dàn đầu tiên và lần dàn chuỗi khác cùng kiểu, cho font nhúng và font hệ thống,
có và không có ký tự dự phòng. Chạy khi máy rảnh:

```sh
cargo test -p macon-engine --release --lib text::bench_first_use -- --ignored --nocapture
```

`BENCH_SAMPLES` (mặc định 10) đặt số lần lặp. Ghi hệ điều hành và số face cùng kết quả. Nên chạy cả trên Windows, vì số face hệ thống
quyết định phần quét font.

## 4. `#[deprecated]` cho `TextStyle::family` và `wrapped`

Chưa gắn. `main` của macon-ui (2026-12-24) còn một chỗ gọi `.family(`: `crates/macon-ui/src/widgets/tabs.rs`. Gắn sau khi chỗ đó và các
ứng dụng dùng engine đã chuyển (ADR 0016 QĐ-12).

## 5. Canh lề (`TextAlign`, ADR 0016 QĐ-14, 2026-12-25)

| Phần | Cách làm |
|---|---|
| Từng dòng | `BufferLine::set_align`; `Start` không gọi gì, nên đường mặc định như cũ |
| Không có `max_width` | `align_box_width` dàn lại vị trí theo dòng dài nhất, không shaping lại; chỉ khi có dòng ngắn không nằm ở mép trái |
| Con trỏ ở dòng trống | `TextLayout::empty_line_x` |
| Bộ nhớ đệm | `align` trong khoá, trong phép so sánh và trong từ băm sẵn có của độ đậm (không thêm bước băm) |
| Biên lớp, damage | Không sửa mã: cả hai lấy vị trí từ glyph đã dàn; có test giữ |

Khoảng trắng cuối dòng (ADR ghi "chưa kiểm"): ở cuối dòng cứng thì tính vào bề rộng, như `measure`; dấu cách ở chỗ xuống dòng mềm
không tính, dấu cách thêm ở đó tính khi còn vừa khung.

## Đã quyết (2026-12-24, review độc lập theo ủy quyền của chủ dự án)

- `TextAlign` làm trước, `TextDirection` sau, khi cosmic-text nhận mức đoạn. Cả hai trái mục "Phi mục tiêu" của ADR 0016, nên cần PR ADR
  riêng do chủ dự án duyệt trước khi viết mã.
- COLR v1: để sau, khi hỗ trợ Linux; đổi đường rasterize nên cũng cần ADR. SVG: không làm.
