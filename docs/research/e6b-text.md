# E6b: BiDi, script phức tạp: trạng thái và giới hạn

Cập nhật theo từng bước E6b (font test: `crates/macon-engine/tests/fonts/README.md`).

## Đã làm và đã kiểm
| Bước | Phạm vi | Kiểm bằng |
|---|---|---|
| E6b.1 | BiDi `Auto` cho `caret_rect` (hai vị trí theo affinity ở ranh giới đoạn khác hướng), `hit_test` (cặp offset+affinity), `selection_rects` (nhiều đoạn theo thứ tự hiển thị) | `tests/text_bidi.rs` với font Hebrew/Arabic |
| E6b.2 | Devanagari, Thai: cụm ký tự là một grapheme, không `.notdef`, số glyph và độ rộng ghim, caret/chọn/hit_test nhất quán | `tests/text_scripts.rs` với font Devanagari/Thai |

## Giới hạn đã biết (KHÔNG tuyên bố hỗ trợ)
- **Hướng đoạn tường minh `Ltr`/`Rtl`** chưa hỗ trợ: cosmic-text 0.19 gọi `BidiInfo::new(line, None)`
  nên mức đoạn luôn tự động; không dùng hack LRM/RLM. Cần vá upstream hoặc ADR (spec Q7); PM giữ
  Auto-only cho E6b tới khi người dùng quyết.
- **Chưa kiểm:** ảnh golden RTL/Devanagari/Thai (chỉ kiểm hình học caret/chọn và số glyph, không kiểm
  hình vẽ có đúng); Arabic có dấu (tashkeel) và Hebrew có niqqud; ký tự điều khiển BiDi (LRE, RLE,
  LRO, RLO, PDF, isolate LRI/RLI/FSI/PDI); số trong đoạn RTL ngoài vài mẫu; IME trong văn bản RTL.
- **Thai:** không có từ điển ngắt từ: văn bản Thai không dấu cách xuống dòng theo quyết định của
  cosmic-text (test chỉ kiểm hình học nhất quán, không kiểm chỗ ngắt đúng ngữ nghĩa).
- **Devanagari:** thứ tự vẽ của matra trước phụ âm (ि) không được kiểm bằng ảnh; chỉ kiểm cụm là một
  grapheme, không glyph thiếu, một hộp chọn liền khối.
- Test font chỉ chứa khối chữ của từng script + Basic Latin: không phủ các biến thể/ký hiệu khác.
