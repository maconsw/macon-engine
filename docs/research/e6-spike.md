# E6.S: spike cosmic-text 0.19 cho Text Engine (nhánh `spike-e6`, KHÔNG merge)

Mã tái hiện: `crates/macon-engine/examples/e6_spike.rs` (`cargo run --release --example e6_spike`).
Môi trường: Windows 11, cosmic-text 0.19.0 (harfrust 0.5.2, swash 0.2.10, unicode-bidi 0.3.18), font
Be Vietnam Pro (có trong repo) + Arial/Tahoma/Segoe UI Emoji **của máy** (chỉ spike; không commit font).
Không có code API. Mọi số dưới đây là số đo một lần trên máy này, một vài font; **không** suy ra
cho script/font khác. Dòng "(đọc mã)" là đọc nguồn, không chạy.

## Tóm tắt 6 câu

| # | Câu hỏi | Kết luận |
|---|---|---|
| 1 | Span (family/size/weight/style/color) trong MỘT lần shaping, giữ ligature/kerning qua ranh giới span? | **Có, với điều kiện**: đổi màu/cỡ giữa từ không tách shaping; đổi family/weight/style thì tách (đúng nghĩa: là font khác). |
| 2 | Điều khiển hướng đoạn Ltr/Rtl/Auto? | **Chỉ Auto.** Không có API đặt hướng; ép bằng ký tự điều khiển LRM/RLM làm lệch offset. |
| 3 | Caret có affinity, hit test, vùng chọn nhiều đoạn BiDi? | **Một phần.** Hit test và vùng chọn nhiều đoạn có; affinity **không** được `LayoutRun::cursor_position` tôn trọng; caret ở ranh giới BiDi/xuống dòng không phân biệt được. Engine phải tự tính caret. |
| 4 | Nạp font từ bộ nhớ, thứ tự fallback, biết glyph thiếu? | **Có.** Thứ tự do app điều khiển được (trait `Fallback`, cần `unicode-script` trực tiếp); glyph thiếu thấy bằng `glyph_id == 0`. |
| 5 | Glyph màu? | **Có (COLR/CPAL của Segoe UI Emoji): `SwashContent::Color`.** Cờ quốc gia không có glyph trong font này; ZWJ gia đình ra 3 glyph. COLRv1 chưa thử. |
| 6 | Layout dùng chung đo/vẽ? | **Có**, một `Buffer`; bề rộng theo dp ổn định theo scale (Δ = 0,000 dp ở 1,25/1,5/2). |

## Q1: span trong một lần shaping
- `Buffer::set_rich_text(spans, default_attrs, Shaping::Advanced, align)`; `Attrs` có `family, weight, style, stretch, color_opt, metrics_opt` (cỡ + line height theo span), `font_features`, `letter_spacing`.
- Đổi **màu** giữa từ ("AVAVAV To", "office ffi", "Việt"): cùng dãy `(start, end, glyph_id)` và cùng bề rộng với một span.
- Đổi **cỡ** giữa từ: bề rộng đổi đúng theo cỡ, số glyph không đổi.
- Ả Rập (Arial): lam+alef `لا` vẫn **một glyph ligature (1019)** khi đổi màu hoặc cỡ giữa hai chữ; dạng nối `بيت` giữ nguyên glyph id [913, 1011, 917].
- NFD `Vie\u{0302}\u{0323}t`: tách màu giữa chữ gốc và dấu tổ hợp vẫn ra cùng cụm (2..7 một glyph), cùng bề rộng.
- (đọc mã) `Attrs::compatible` chỉ so `family, stretch, style, weight`; shaping chạy trên từ và chỉ tách khi thuộc tính không tương thích. Màu và cỡ không tách shaping.
- **Chưa kiểm được:** ligature Latin (`ffi`) cho kết quả 9 glyph ở cả 4 font thử (Segoe UI, Arial, Times, Tahoma, không có liga mặc định), nên **ligature Latin qua ranh giới span chưa được chứng minh**; chỉ có ligature Ả Rập. Kerning chéo ranh giới chỉ thấy đúng khi không đổi family/weight.

## Q2: hướng đoạn
- Hướng tự phát hiện từ chữ mạnh đầu tiên (unicode-bidi): "abc"/"123" → LTR; "אבג" → RTL; "abc אבג" → LTR, "אבג abc" → RTL (`LayoutRun::rtl`, `LayoutGlyph::level`).
- **Không có tham số hướng đoạn** trong `Buffer`/`Attrs` (tìm `Direction` chỉ thấy phần nội bộ harfrust). Prefix `U+200F` (RLM) ép RTL, `U+200E` (LRM) ép LTR, nhưng chèn ký tự vào văn bản làm **lệch offset** (3 byte) và thêm một glyph.
- Hệ quả cho D6: `Ltr`/`Rtl` tường minh cần (a) chèn mark và ánh xạ offset (hack, dễ sai với chỉ số của UI), hoặc (b) đề xuất/vá upstream. `Auto` dùng được ngay.

## Q3: caret, affinity, hit test, vùng chọn
Văn bản `"abc אבג def"`, 20 px:
- `Buffer::hit(x, y)` trả `Cursor{line, index, affinity}`; ngoài hộp: `y < 0` → đầu, `y` rất lớn → cuối, `x` rất lớn trên một dòng xuống dòng → `(4, Before)`.
- `LayoutRun::cursor_position(&Cursor) -> Option<f32>` cho x của caret. Khứ hồi caret→hit đúng index **22/24**; hai trường hợp sai ở ranh giới BiDi (i=4 đầu chữ Do Thái, i=10 cuối chữ Do Thái): cả hai cho x = 67,88 (cạnh phải của đoạn RTL); đúng ra cuối đoạn RTL (i=10) phải ở cạnh trái (≈37,8). `Before` và `After` cho **cùng x** nên affinity không dùng được để chọn.
- Xuống dòng (`"aaaa bbbb cccc"`, rộng 70): index 5 với `Before` và `After` đều ra đầu dòng 2 `(0,0; 25,0)`, run dòng 1 trả `None`; không đặt được caret cuối dòng 1 bằng affinity qua API này. (Chưa thử `Editor`/`Motion` có thể xử lý khác.)
- `LayoutRun::highlight(start, end)` trả **nhiều đoạn** khi vùng logic bị tách trực quan: chọn logic 6..13 → 2 đoạn rời `[(37,8; 18,8), (67,9; 27,8)]`. Chọn liền mạch 2..13 → 1 đoạn. (đọc mã) mỗi glyph chia đều bề rộng cho các grapheme trong cụm, nên là xấp xỉ.
- Kết luận: `hit_test` (snap) và `selection_rects` dựng được trên `LayoutRun`/`highlight`. `caret_rect` có affinity đúng ở ranh giới BiDi/xuống dòng **phải tự tính** từ `glyph.level`, `start/end`, `x/w` (không có sẵn).

## Q4: font từ bộ nhớ, fallback, glyph thiếu
- `fontdb::Database::load_font_data(Vec<u8>)` + `FontSystem::new_with_locale_and_db` (đã dùng ở `TextSystem::with_font_data`). Cùng db có thể nạp nhiều font.
- Chỉ Be Vietnam Pro, chữ Ả Rập: glyph `glyph_id == 0` (.notdef), `font_id` = Be Vietnam Pro → **phát hiện được** thiếu glyph (đếm `Diagnostics`).
- Thứ tự fallback điều khiển được: `FontSystem::new_with_locale_and_db_and_fallback(locale, db, impl Fallback)`. Với sans-serif = Be Vietnam Pro: `common_fallback = ["Tahoma","Arial"]` → Tahoma; `["Arial","Tahoma"]` → Arial; rỗng → Tahoma (thứ tự db). 
- Lưu ý: trait `Fallback::script_fallback` nhận `unicode_script::Script`, kiểu này **không được cosmic-text re-export**; cài trait cần dependency trực tiếp `unicode-script` (0.5.x; đã có trong Cargo.lock; cần xét license/DEPENDENCY_RULES nếu dùng). Spike thêm nó vào `[dev-dependencies]` chỉ để chạy.
- Họ generic mặc định của fontdb là Arial/DejaVu...: nếu không `set_sans_serif_family`, font nạp thêm có thể bị bỏ qua cho `SansSerif` (đã thấy "Arial" thay vì Be Vietnam Pro khi nạp cả hai). Cấu hình xác định phải đặt họ generic tường minh.

## Q5: glyph màu
- Segoe UI Emoji (Windows) có bảng `COLR`, `CPAL`, `glyf` (không có CBDT/sbix/SVG). `SwashCache::get_image` trả `SwashContent::Color` (RGBA) cho 😀 (32x32), ❤️ (32x28), 👍🏽 (25x32, một glyph cho modifier da).
- 👨‍👩‍👧 (ZWJ): 3 glyph cùng cụm 0..18 (font này không có glyph ghép gia đình): **một cụm ≠ một glyph**, nên layout phải theo cụm chứ không đếm glyph.
- 🇻🇳: 2 glyph `Mask` (chữ cái chỉ báo vùng), Windows không có glyph cờ; **không tuyên bố cờ**.
- Chưa kiểm: COLRv1, CBDT/sbix, SVG-in-OpenType (swash 0.2.10; đề xuất kiểm với font OFL khi chọn font emoji). Atlas hiện R8 chỉ nhận `Mask`; `Color` cần atlas RGBA (E6b.4, phụ thuộc E4.1).

## Q6: layout dùng chung đo/vẽ
- Một `Buffer` đã shape cho `layout_runs()` (đo: `line_w`, số dòng) và `LayoutGlyph::physical(offset, scale)` (vẽ): cùng đối tượng, `line_w == Σ glyph.w` (197,258 = 197,258 ở cỡ 14).
- Bề rộng theo dp ổn định theo scale: shape ở `cỡ×scale` rồi chia scale khác bề rộng shape ở cỡ gốc **0,000 dp** (cỡ 12/14/17 × 1,25/1,5/2; Be Vietnam Pro). Một font, một câu; chưa thử font có hinting mạnh. Điều này cho phép layout một lần ở dp, vẽ ở mọi DPI.
- `Buffer` cần `&mut FontSystem` khi shape; giữ `Buffer` trong cache bố cục là khả thi, tính vào ngân sách (kích thước chưa đo).

## Tác động lên API (đề xuất, chưa chốt)
1. `TextLayout` bọc một `Buffer`: khả thi (Q6, Q1).
2. `ParagraphStyle.direction`: `Auto` ngay; `Ltr/Rtl` cần hack LRM/RLM hoặc vá upstream: **báo PM quyết**.
3. `caret_rect` có affinity: tự tính (Q3), không dùng `cursor_position`.
4. `FontConfig` thứ tự fallback: khả thi, thêm dependency `unicode-script` trực tiếp (hoặc bọc trait nội bộ), PM duyệt dependency.
5. Counter `Diagnostics` đề xuất (chưa freeze): `glyphs_missing` (glyph_id 0), `glyphs_fallback` (font_id ≠ font yêu cầu), `color_unsupported`.
6. Glyph màu: cần atlas RGBA riêng, vào `ResourceBudget` (E6b.4).

## Đề xuất font test (chưa kiểm license/kích thước từng font, chưa tải)
Chỉ OFL 1.1, trong `tests/fonts/`, subset glyph cần thiết bằng `pyftsubset`, tổng ≤ ~2 MB, không LFS:
Arabic/Hebrew: Noto Sans Arabic, Noto Sans Hebrew; Devanagari: Noto Sans Devanagari; Thai: Noto Sans Thai; CJK: Noto Sans CJK (đầy đủ rất lớn: chỉ subset vài trăm chữ); Emoji màu: Noto Color Emoji (bản COLRv1/CBDT/SVG khác nhau; swash 0.2.10 có thể không đọc COLRv1: cần kiểm trước khi chọn). Mỗi font: tên, URL, phiên bản, `OFL.txt`, kích thước sau subset, test dùng nó. **Chưa xác minh** license từng bản, kích thước sau subset hay khả năng swash với từng định dạng.
