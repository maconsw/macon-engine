# ISSUE-396: phần còn lại của chữ (hướng đoạn, emoji màu, chi phí lần đầu)

Tiếp theo #294. PR #331 chỉ làm chữ đậm và nghiêng; bốn mục dưới đây chưa có trên `main` tại `bdab9512`.
Mục ghi **Đề xuất** đang chờ chủ dự án quyết, chưa có mã. Canh lề (`TextAlign`) đã duyệt và đã có mã: mục 5. Trạng thái từng mục: cuối tệp.

## 1. Emoji màu

| Định dạng của glyph | Kết quả | Test |
|---|---|---|
| CBDT, sbix, COLR v0 | Vẽ màu | `text::tests::color_glyphs`, `tests/text_color.rs` |
| COLR v1 kèm bản ghi v0 | Vẽ bằng lớp v0 | `a_colr_v1_table_with_v0_records_is_drawn_from_the_v0_layers` |
| Chỉ COLR v1 | Vẽ bằng `src/text/colr.rs` | `text::colr_tests`, `colr_and_sbix_glyphs_are_drawn` |
| SVG | Để trống, đếm ở `glyphs_unsupported` | `svg_glyphs_are_counted_not_silently_drawn` |
| Không font nào có | `.notdef` của font, đếm ở `GlyphReport::missing` | `an_emoji_no_font_has_is_counted_and_drawn_as_the_notdef_of_the_font` |

Segoe UI Emoji trên máy dev (Windows 11, bản 1.70) có bảng COLR phiên bản 1, và cả 3487 glyph có paint v1 đều có bản ghi v0. Vì vậy
emoji của Windows không rơi vào trường hợp để trống. Không cần sửa mã cho Windows.

**COLR v1 (làm 2026-12-25).** Ghi chú trước đây rằng phải thêm `skrifa` làm phụ thuộc trực tiếp là sai: cosmic-text 0.19 re-export nó
(`cosmic_text::skrifa`), và swash re-export `zeno`. Không đổi `Cargo.toml` hay `Cargo.lock`. `skrifa` đi cây paint, `zeno` tô mặt nạ, engine tự viết
phần gradient (thẳng, tròn, quét), biến đổi, vùng cắt và 28 chế độ trộn. Đường vẽ của glyph khác không đổi; glyph có cả v0 và v1 vẫn dùng v0.

Giới hạn (`docs/adr/0022-colr-v1-emoji.md`):
- Test trong CI dùng font tổng hợp. Đã thử tay với hai bản Noto COLRv1 thật (để ngoài repo), 16–256 px: không emoji nào bị từ chối, hình gần như
  trùng Chrome. Số đo: ADR 0022 mục 5; test `text::colr::real_font_tests` (`#[ignore]`, đọc `MACON_COLRV1_FONT`).
- Lần thử đó tìm ra một lỗi, đã sửa: gradient có mốc trong suốt mất màu của mốc đó (`a_gradient_to_a_transparent_stop_passes_through_its_colour`).
- "Màu chữ" trong bảng màu là xám cố định, vì atlas màu không nhuộm theo màu chữ (COLR v0 cũng vậy).
- Glyph lớn hơn 1024 pixel, hỏng, không có biên, hoặc vượt trần: để trống và đếm.
- Font độc: `skrifa` 0.40 không dừng giữa chừng được, nên `text/colr/walk.rs` đi thử cây trước và từ chối ở 16384 bước (mỗi mốc màu một bước, cây con
  `skrifa` đi hai lần thì tính hai lần). Test: `an_exploding_tree_is_refused_within_the_step_limit`,
  `the_trial_walk_makes_the_same_calls_as_skrifa`.
- Glyph ghép lồng nhau trong hình cắt: đếm trước khi `skrifa` đọc nét, bằng phép đếm của #460 với trần riêng cho emoji (ADR 0022 mục 2). Font có nét CFF
  chưa đếm được (#466).
- Công tô tính theo diện tích vùng cắt của từng lệnh, không theo cả khung, nên lá cờ nhiều hình nhỏ vẽ được
  (`thousands_of_small_shapes_are_drawn_at_200_px`).

**Atlas màu đầy (sửa 2026-12-25).** Atlas màu là 1024×1024. Khi các glyph màu của một khung không vừa (khoảng 25 emoji cỡ 200 px), đầu khung sau cả
atlas chữ lẫn atlas màu bị xoá và mọi glyph phải nạp lại. Nay ảnh COLR v1 được giữ ở CPU trong lúc đó (`gpu/glyph_images.rs`, ADR 0022 mục 2), nên từ
khung 3 không còn lần vẽ COLR v1 nào (`a_full_colour_atlas_does_not_render_colr_v1_glyphs_every_frame`). Emoji bị từ chối cũng được nhớ qua lần xoá atlas, không bị đọc lại mỗi khung
(`a_full_colour_atlas_does_not_read_unsupported_glyphs_every_frame`). Còn lại, có từ trước: glyph bitmap vẫn
rasterize lại mỗi khung, và các emoji không vừa atlas vẫn thiếu. Muốn hết hẳn thì atlas màu phải lớn dần.

Trường hợp khác, đã sửa: atlas màu không vừa ngân sách GPU. Trước đây mỗi khung rasterize lại glyph rồi mới bị từ chối; nay khoá được nhớ và ngân
sách được hỏi trước. Lần đầu gặp một glyph vẫn phải rasterize một lần, vì chỉ khi đó mới biết nó có màu (`offscreen::glyph_budget_tests`).

**SVG:** không làm. Cần thêm một bộ vẽ SVG cho một định dạng ít dùng.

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
- `TextDirection` cần cosmic-text nhận mức đoạn. `main` của họ đã có (`Buffer::set_direction`), chưa phát hành. Khảo sát và bản thử:
  `changes/TEXT-DIRECTION.md`.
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

Chưa gắn. Kiểm lại ngày 2026-12-25:

| Repo | `main` | Chỗ còn gọi |
|---|---|---|
| macon-ui | `56ef2fc` | `crates/macon-ui/src/widgets/tabs.rs:983`, trong `paint_glyph` (mã chạy thật): `TextStyle::new(size).family(..)` |
| macon-sdk | `b2c637c` | Không có |

CI của macon-ui có `-D warnings`, nên gắn bây giờ thì lần nâng `rev` kế tiếp của họ đỏ. Cần đổi chỗ đó sang `.with_family(..)` trước, rồi gắn ở đây
và sửa các chỗ gọi trong repo này (test, bench, ví dụ `clipboard_probe`, `frame_report`, `term_grid_bench`) (ADR 0016 QĐ-12).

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
  **Thay ngày 2026-12-25:** COLR v1 được làm theo yêu cầu mới, với điều kiện không thêm crate (mục 1). ADR 0022 đã chấp nhận.

## Trạng thái (2026-12-25): issue chưa đóng được

| Phần | Còn lại | Chờ ai |
|---|---|---|
| Canh lề (`TextAlign`) | Xong, trên `main` (#450) | — |
| Hướng đoạn (`TextDirection`) | Nối vào `Buffer::set_direction` | cosmic-text phát hành bản sau 0.19.0, rồi duyệt nâng phụ thuộc |
| COLR v1 | Merge #437 sau khi đóng băng Beta. ADR 0022 đã chấp nhận; màu gradient theo Chrome (đã quyết) | PM |
| Emoji không vừa atlas màu vẫn thiếu | Atlas màu lớn dần (mục 1) | PM xếp việc riêng |
| Glyph ghép lồng nhau trong COLR v1 | Xong (nhánh của #437, đã gộp `fix/nested-glyph-limit`) | — |
| Chi phí lần đầu | Bench có sẵn, chưa chạy (mục 3) | PM chạy khi máy rảnh (#290) |
| `#[deprecated]` cho `family`, `wrapped` | Gắn và sửa chỗ gọi trong repo (mục 4) | macon-ui đổi `tabs.rs:983` |
| Emoji SVG | Không làm (đã quyết) | — |
