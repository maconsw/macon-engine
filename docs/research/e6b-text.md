# E6b: BiDi, script phức tạp: trạng thái và giới hạn

Cập nhật theo từng bước E6b (font test: `crates/macon-engine/tests/fonts/README.md`).

## Đã làm và đã kiểm
| Bước | Phạm vi | Kiểm bằng |
|---|---|---|
| E6b.1 | BiDi `Auto` cho `caret_rect` (hai vị trí theo affinity ở ranh giới đoạn khác hướng), `hit_test` (cặp offset+affinity), `selection_rects` (nhiều đoạn theo thứ tự hiển thị) | `tests/text_bidi.rs` với font Hebrew/Arabic |
| E6b.2 | Devanagari, Thai: cụm ký tự là một grapheme, không `.notdef`, số glyph và độ rộng ghim, caret/chọn/hit_test nhất quán | `tests/text_scripts.rs` với font Devanagari/Thai |
| E6b.3 | CJK (Hán giản thể, kana, dấu câu toàn chiều rộng): không `.notdef`, một glyph mỗi ký tự, rộng đúng 1 em, xuống dòng giữa hai ký tự bất kỳ, dấu câu đóng không đứng đầu dòng (UAX #14), caret/grapheme từng ký tự, ký tự thiếu được đếm và `Strict` báo lỗi | `tests/text_cjk.rs` với `MaconTestCjk` |
| E6b.4 | Emoji màu: CBDT, sbix, COLR v0 vẽ bằng atlas RGBA8 (tạo lười, 4 MiB, tính vào `ResourceBudget`: không vừa thì bỏ glyph và đếm `glyphs_dropped` + `over_budget`); COLR v1 và SVG được nhận từ bảng font và ĐẾM vào `glyphs_unsupported`, không vẽ hình đơn sắc sai; ZWJ và cờ là một cụm = một glyph (font test); màu chữ chỉ nhân alpha lên emoji | `tests/text_color.rs` (GPU; golden `emoji_1x/2x.png`, dung sai 3/255, đo máy này: phần mềm 0, mặc định 2) + test đơn vị `text::tests::color_glyphs`, `text::color` |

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
- **CJK (E6b.3):** font test chỉ có ~150 chữ Hán giản thể, kana và dấu câu, KHÔNG có Hangul (test ghim
  rằng Hangul bị đếm là thiếu glyph); không kiểm font CJK đầy đủ (hàng MB, rủi ro kích thước ở spec
  6.1: chưa đo), không kiểm font hệ thống Windows/Linux cho CJK, không kiểm khác biệt glyph theo
  ngôn ngữ (Han unification: `LOCALE` cố định `en-US`, không chọn biến thể SC/TC/JP/KR), không có
  chữ dọc, không ruby, không kinsoku đặc thù ngoài quy tắc ngắt dòng UAX #14 của backend (chỉ kiểm
  dấu câu đóng không đứng đầu dòng trên một câu mẫu), không ảnh golden.
- **Emoji màu (E6b.4):** chưa hỗ trợ COLR v1 và SVG (đếm, không vẽ): font emoji dùng COLR v1 (ví dụ bản COLRv1 của Noto Color Emoji) sẽ KHÔNG ra màu cho tới khi có bộ vẽ
  COLR v1; chưa kiểm định dạng của Segoe UI Emoji (Windows) hay font emoji Linux.
  Không kiểm font emoji hệ thống thật (chỉ font test); cờ chỉ kiểm cặp V+N trong font test (font hệ
  thống Windows không có glyph cờ: không tuyên bố); glyph màu mới nạp khi `Raster::Color` có đủ
  4*w*h byte, nội dung khác bị đếm là không hỗ trợ; swash trả COLR v0 đã nhân alpha còn bitmap alpha
  thẳng (quy về đã nhân alpha trong `rasterize`, đúng cho swash 0.2.x; nâng swash cần kiểm lại); glyph
  màu chỉ lấy mẫu `Nearest` ở atlas 1024x1024 (một emoji lớn hơn 1024 px bị bỏ và đếm, không nén);
  màu glyph không đi qua quản lý màu (giải mã sRGB trong shader). Chưa đo chi phí/độ trễ ở nhiều
  emoji; chưa kiểm khôi phục sau mất thiết bị với atlas màu (không có đường kiểm trong E6b).
