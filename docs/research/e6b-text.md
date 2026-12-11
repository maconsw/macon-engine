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
  hồi quy chứ không chứng minh đúng chính tả); Arabic có dấu (tashkeel) và Hebrew có niqqud; ký tự điều khiển BiDi (LRE, RLE,
  LRO, RLO, PDF, isolate LRI/RLI/FSI/PDI); số trong đoạn RTL ngoài vài mẫu; IME trong văn bản RTL.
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
