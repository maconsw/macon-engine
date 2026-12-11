# E6b: BiDi, script phức tạp: trạng thái và giới hạn

Cập nhật theo từng bước E6b (font test: `crates/macon-engine/tests/fonts/README.md`).

## Đã làm và đã kiểm
| Bước | Phạm vi | Kiểm bằng |
|---|---|---|
| E6b.1 | BiDi `Auto` cho `caret_rect` (hai vị trí theo affinity ở ranh giới đoạn khác hướng), `hit_test` (cặp offset+affinity), `selection_rects` (nhiều đoạn theo thứ tự hiển thị) | `tests/text_bidi.rs` với font Hebrew/Arabic |
| E6b.2 | Devanagari, Thai: cụm ký tự là một grapheme, không `.notdef`, số glyph và độ rộng ghim, caret/chọn/hit_test nhất quán | `tests/text_scripts.rs` với font Devanagari/Thai |
| E6b.3 | CJK (Hán giản thể, kana, dấu câu toàn chiều rộng): không `.notdef`, một glyph mỗi ký tự, rộng đúng 1 em, xuống dòng giữa hai ký tự bất kỳ, dấu câu đóng không đứng đầu dòng (UAX #14), caret/grapheme từng ký tự, ký tự thiếu được đếm và `Strict` báo lỗi | `tests/text_cjk.rs` với `MaconTestCjk` |

## Giới hạn đã biết (KHÔNG tuyên bố hỗ trợ)
- **Hướng đoạn tường minh `Ltr`/`Rtl`** chưa hỗ trợ: cosmic-text 0.19 gọi `BidiInfo::new(line, None)`
  nên mức đoạn luôn tự động; không dùng hack LRM/RLM. Cần vá upstream hoặc ADR (spec Q7); PM giữ
  Auto-only cho E6b tới khi người dùng quyết.
- **Chưa kiểm:** ảnh golden Devanagari/Thai (chỉ kiểm hình học caret/chọn và số glyph, không kiểm
  hình vẽ có đúng; golden RTL Hebrew/Arabic có từ F2, `tests/text_rtl_golden.rs`, duyệt bằng mắt, chống
  hồi quy chứ không chứng minh đúng chính tả); số trong đoạn RTL ngoài vài mẫu; IME trong văn bản RTL.
- **Dấu phụ và ký tự điều khiển BiDi (F3, `tests/text_bidi_marks.rs`):** hành vi thật của cosmic-text
  0.19 được ghim: tashkeel (Arabic) và niqqud (Hebrew) thuộc cụm của phụ âm (13 và 9 grapheme), không
  `.notdef`, một hộp chọn mỗi cụm, offset giữa cụm bị từ chối; LRE/RLE/LRO/RLO/PDF, LRI/RLI/FSI/PDI,
  LRM/RLM/ALM đều không rộng, không panic, đảo thứ tự hiển thị đúng theo Unicode Bidi Algorithm (RLO đảo
  `abc` thành `cba`, LRO ép Hebrew chạy LTR, RLE/RLI giữ `abc` LTR, 200 tầng RLE lồng không panic); caret,
  `hit_test` và `selection_rects` hữu hạn và nằm trên ranh giới grapheme. Còn lại KHÔNG kiểm: hình vẽ
  của các cụm có dấu (không golden: vị trí dấu so với chữ nền chỉ đo qua hộp), dấu chồng nhiều lớp,
  cặp PDF/PDI không khớp ngoài một mẫu, văn bản dài nhiều dòng có điều khiển BiDi, và ký tự điều khiển
  mà font KHÔNG có glyph (font test có; font hệ thống chưa thử).
- **Thai:** không có từ điển ngắt từ: văn bản Thai không dấu cách xuống dòng theo quyết định của
  cosmic-text (test chỉ kiểm hình học nhất quán, không kiểm chỗ ngắt đúng ngữ nghĩa).
- **Devanagari:** thứ tự vẽ của matra trước phụ âm (ि) không được kiểm bằng ảnh; chỉ kiểm cụm là một
  grapheme, không glyph thiếu, một hộp chọn liền khối.
- Test font chỉ chứa khối chữ của từng script + Basic Latin: không phủ các biến thể/ký hiệu khác.
- **CJK (E6b.3):** font test chỉ có ~150 chữ Hán giản thể, kana và dấu câu, KHÔNG có Hangul (test ghim
  rằng Hangul bị đếm là thiếu glyph); không kiểm font CJK đầy đủ (hàng MB, rủi ro kích thước ở spec
  6.1: chưa đo), không kiểm font hệ thống Windows/Linux cho CJK, không kiểm khác biệt glyph theo
  ngôn ngữ (Han unification: `LOCALE` cố định `en-US`, không chọn biến thể SC/TC/JP/KR), không có
  chữ dọc, không ruby, không kinsoku đặc thù ngoài quy tắc ngắt dòng UAX #14 của backend (chỉ kiểm
  dấu câu đóng không đứng đầu dòng trên một câu mẫu), không ảnh golden.
