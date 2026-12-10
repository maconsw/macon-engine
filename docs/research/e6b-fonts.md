# E6b.0: font test cho script phức tạp và emoji (nghiên cứu, chưa commit font vào repo chính)

Nhánh `spike-e6`, không PR. Mã thử: `crates/macon-engine/examples/e6b_fonts.rs` (cosmic-text 0.19 +
swash, mỗi font nạp một mình, shaping `Advanced`, raster từng glyph bằng `SwashCache`). Script tạo
font: `e6b-fonts/subset.py` (fontTools `instancer` + `subset`), `e6b-fonts/synth_color_fonts.py`.
Công cụ subset: **fontTools 4.65 (`pyftsubset`/API `fontTools.subset`) có sẵn qua pip**, cần Python,
không cần cài gì khác. Dữ liệu đo trên Windows, fontTools 4.65.

## Bảng kết quả

| Script | Font (nguồn) | License | Sau subset | Shaping + raster (cosmic-text/swash) |
|---|---|---|---|---|
| Arabic | Noto Sans Arabic 2.012 (google/fonts `ofl/notosansarabic`), variable → instance wght 400/wdth 100 | OFL 1.1, **không RFN** | 119.7 KB | Được: 18 glyph/15 ký tự (ligature/dạng nối), 0 thiếu, rtl=true, x giảm dần |
| Hebrew | Noto Sans Hebrew 3.001 | OFL 1.1, không RFN | 27.0 KB | Được: 9 glyph, rtl=true |
| Devanagari | Noto Sans Devanagari 2.007 | OFL 1.1, không RFN | 168.8 KB | Được: conjunct/matra gộp cụm (cluster 0..6 hai glyph, `क्षत्रिय` ra cụm 12 byte), 0 thiếu |
| Thai | Noto Sans Thai 2.002 | OFL 1.1, không RFN | 29.3 KB | Được: dấu thanh/nguyên âm trên cùng x với phụ âm (x trùng), 0 thiếu |
| CJK (SC) | Noto Sans SC 2.004 (Adobe/Google), subset 266 ký tự (Hán thường dùng + kana + dấu câu + ASCII) | OFL 1.1, **RFN 'Source'** (Adobe) | 112.5 KB | Được: 13/13 glyph có ảnh, 0 thiếu |
| Emoji CBDT | Noto Color Emoji (googlefonts/noto-emoji `2D/fonts/NotoColorEmoji.ttf`), subset 19 code point (😀❤️👍 ZWJ gia đình, cờ 🇻🇳, 🏳️‍🌈) | OFL 1.1, không RFN | 94.7 KB | **Được, ra `SwashContent::Color`** 39x37 ở 32px; ZWJ/cờ/VS16 gộp đúng cụm |
| Emoji COLRv1 | `Noto-COLRv1.ttf` cùng repo | OFL 1.1 | 35.6 KB | **KHÔNG**: shaping ra glyph, nhưng swash trả ảnh `Mask` rỗng 0x0 (không vẽ gì, không lỗi) |
| COLR v0 | font tổng hợp `MaconTestColrV0` (tự viết bằng fontTools, 952 B) | tự viết, MIT OR Apache-2.0 | 0.9 KB | **Được**, `Color` 29x29 |
| sbix | font tổng hợp `MaconTestSbix` (PNG 64x64, 1.1 KB) | tự viết, MIT OR Apache-2.0 | 1.1 KB | **Được**, `Color` 32x32 |
| SVG-in-OT | `NotoColorEmoji-Regular.ttf` trong google/fonts có bảng `SVG ` + COLRv1 | OFL 1.1 | chưa subset (25 MB) | Không thử: swash không có renderer SVG (xem kết luận) |

Tổng toàn bộ bản subset đã tạo: **~592 KB** (gồm cả CBDT và COLRv1). Chọn CBDT thay COLRv1 cho
test emoji: ~480 KB cho 5 script + 1 emoji, còn dư xa ngân sách 2 MB, không cần LFS.

## Kết luận cho thiết kế E6b

1. **Emoji màu thực tế dùng được**: CBDT (Noto), COLR v0 và sbix đều ra RGBA qua swash. COLRv1 và SVG
   **không** được swash vẽ (ra ảnh rỗng, im lặng). Vì vậy `color_unsupported` trong Diagnostics là
   cần thật: phát hiện ảnh `Mask` rỗng cho glyph có bảng COLR v1/SVG, đếm và dùng placeholder/fallback
   thay vì vẽ trống.
2. **RTL**: `LayoutGlyph` đi theo thứ tự logic (start/end tăng) nhưng `x` giảm dần trong dòng RTL;
   `rtl` nằm ở `ShapeLine`. Caret/hit-test E6a.4 dựa trên stop theo `x` nên không cần đổi; E6b cần test
   trộn LTR/RTL (bidi) riêng.
3. Cụm grapheme dài (ZWJ 14..32 byte, cờ 8 byte, Devanagari conjunct) đã khớp `text_index`.
4. Test font nên nạp bằng `TextSystem::load_font` (E6a.1); mỗi font một family riêng đã đổi tên.

## License và NOTICE

* Noto Sans Arabic/Hebrew/Devanagari/Thai và Noto Color Emoji: OFL 1.1, dòng copyright không khai báo
  Reserved Font Name. Bản subset là "Modified Version": được phép phân phối nếu giữ copyright + giấy
  phép OFL, không bán riêng font, giữ cùng giấy phép. Không bắt buộc đổi tên, nhưng nên đổi
  (`MaconTest…`) để không trùng font hệ thống cùng tên.
* **Noto Sans SC có RFN 'Source'** (Adobe): bản subset **bắt buộc không dùng tên 'Source'**. Tên
  "Noto Sans SC" không phải RFN nên hợp lệ, nhưng vì bản gốc là dẫn xuất Source Han Sans, nên đổi tên
  thành `MaconTestCjk` và xoá nameID 7 (trademark Adobe) khỏi bản subset là cách an toàn nhất.
* Cần thư mục `tests/fonts/` có: `OFL.txt` cho từng họ font (Noto Project Authors, Adobe cho SC,
  Google LLC cho Emoji, Be Vietnam Pro Project Authors) và README ghi nguồn + phiên bản + lệnh subset.
  Font test không đóng gói (`exclude = ["tests/"]`), nên không vào crate phát hành.
* Điều chưa xác minh: chưa có ý kiến pháp lý; đây là đọc OFL FAQ chứ không phải tư vấn pháp lý.

## Kiểm lại 3 font MaconTest* dẫn xuất từ Be Vietnam Pro (PR #35)

* `OFL.txt` đi kèm là bản của Be Vietnam Pro: "Copyright 2021 The Be Vietnam Pro Project Authors",
  **không khai báo RFN** (chuỗi "Reserved Font Name" chỉ xuất hiện trong phần điều khoản chung).
  Vậy đổi tên không bắt buộc, và việc đổi tên cũng không vi phạm gì.
* Font giữ nguyên nameID 0 (copyright gốc), 13/14 (giấy phép OFL, URL). nameID 5 vẫn là "Version
  1.002; ttfautohint" của bản gốc, nameID 7 (trademark) rỗng. Đạt yêu cầu OFL: giữ copyright và
  giấy phép, cùng giấy phép, không bán riêng.
* Thiếu so với thực hành tốt: (a) `README.md` chưa nêu "Modified Version" và chưa nêu rõ phiên bản
  gốc 1.002; (b) chưa có NOTICE ở gốc repo (repo hiện không có file NOTICE nào, `LICENSE-MIT` +
  `LICENSE-APACHE` chỉ cho mã). Đề xuất: thêm đoạn "Third-party fonts (tests only)" vào
  `tests/fonts/README.md` hoặc một `NOTICE` ở gốc; vì font test không đóng gói nên NOTICE không bắt
  buộc, nhưng PM/QA nên quyết. Tôi sẽ sửa README trong PR kế tiếp nếu PM đồng ý.

## Chưa làm / hạn chế

* Chưa vẽ ra PNG để nhìn bằng mắt: chỉ xác nhận có glyph, không thiếu, ảnh không rỗng, kiểu nội dung.
* COLR v0 và sbix là font tổng hợp rất nhỏ (hình vuông), kiểm được đường dẫn mã nhưng không kiểm
  chất lượng hình ảnh thực. Chưa tìm font OFL COLR v0/sbix thực (Apple Color Emoji không OFL;
  Twemoji COLR dùng CC-BY 4.0, không OFL, cần xem xét riêng).
* Chưa thử Arabic với văn bản có dấu (tashkeel) và bidi trộn với Latin; chưa thử Hebrew có niqqud.
* Chưa đo thời gian shaping của font CJK/emoji.
