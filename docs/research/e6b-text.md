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
  Auto-only cho E6b tới khi người dùng quyết. Chữ ký đề xuất: `changes/ISSUE-396.md`.
- **Canh lề RTL (issue #396):** hướng dò riêng cho từng dòng cứng. Không có `max_width`, cosmic-text canh mỗi
  dòng RTL theo bề rộng của chính nó; engine dàn lại vị trí theo dòng dài nhất (`align_box_width`, dùng chung cho mọi giá trị `TextAlign`,
  `tests/text_align.rs`).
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
- **Emoji màu (E6b.4), trạng thái từng điểm (review #71):**
  - (Cập nhật 2026-12-25, #396: glyph chỉ có COLR v1 nay vẽ được, `src/text/colr.rs`; phần dưới về COLR v1 là lịch sử.) COLR v1 và SVG: KHÔNG hỗ trợ (không vẽ), trừ glyph COLR v1 có kèm bản ghi v0: vẽ bằng lớp v0. Segoe UI Emoji 1.70 (Windows 11, đọc bảng font 2026-12-24) thuộc loại này, đủ 3487/3487 glyph. Không thêm trường `color_unsupported` mới: dùng bộ đếm sẵn có `Diagnostics::glyphs_unsupported` (đã ghi trong doc của `resource.rs` và `display_list.rs`).
  - Ngân sách GPU khi atlas màu tạo lười (review #71 P1, đã sửa): room instance tính TRƯỚC khi atlas 4 MiB được cấp, nên tổng có thể vượt ngân sách. Tái hiện ĐỎ (`tests/text_color.rs::budget_total`, 1 primitive = emoji + 70.000 chữ W, ngân sách = 32 KiB + 8 MiB + 1 MiB): held 8.388.608, tổng 12.901.440 > ngân sách 9.469.952, trả `Ok`. Sửa trong `text_render.rs::slot`: tạo atlas chỉ khi instance đã dựng + 1 quad + 4 MiB <= room, rồi trừ 4 MiB khỏi room. Sau sửa tổng <= ngân sách ở mọi biến thể (emoji đứng đầu/cuối, slack 0/1 KiB/1 MiB/3 MiB); emoji đứng cuối mà không còn chỗ cho atlas thì emoji bị bỏ và đếm `over_budget`. Số liệu là kế toán engine, không đo VRAM thật.
  - Thứ tự lớp trong MỘT primitive (review #71 P2): glyph mặt nạ luôn vẽ TRƯỚC glyph màu (hai batch). Giới hạn thiết kế, chưa sửa: nếu một glyph mặt nạ và một glyph màu chồng mực trong cùng primitive thì glyph màu luôn nằm trên, bất kể thứ tự trong chuỗi. Không dựng được trường hợp chồng mực tự nhiên với font test (QA độc lập: 14 chuỗi x 3 cỡ, 0 pixel chồng); giữa các primitive thứ tự đúng (`order::` và QA `interleaved_primitives_follow_display_list_order`). Chưa kiểm font/ligature khác.
  - Ngân sách CPU/GPU tách riêng (review #71): room CPU và room GPU tính riêng; atlas màu 4 MiB chỉ trừ vào room GPU. Test `budget_total::colour_atlas_cost_is_not_charged_to_a_small_cpu_budget` (CPU 1 MiB < 4 MiB, GPU đủ: emoji vẫn vẽ; ĐỎ trên mã trước khi tách) và `colour_atlas_is_refused_when_only_the_gpu_budget_lacks_room` (GPU thiếu: bỏ emoji, `over_budget` = 1).
  - **Technical debt (từng dòng):** (1) thứ tự mặt nạ/màu trong một primitive (P2 ở trên; issue theo dõi chưa tạo, chờ người dùng cho phép); (2) COLR v1 và SVG chưa vẽ (chỉ đếm `glyphs_unsupported`); (3) atlas màu tĩnh 1024x1024, không tự lớn (atlas động chưa có); (4) font emoji hệ thống Linux/macOS/mobile chưa kiểm; (5) chưa phục hồi device-lost cho mọi tài nguyên GPU.
  - Nhân alpha theo NGUỒN thực tế (review #71 P1, đã sửa): trước đây quyết định dựa vào việc font có bảng COLR; font đa định dạng (COLR v0 + bitmap sbix/CBDT) có glyph bitmap bị bỏ nhân alpha. Nay theo `Image::source` của swash (`ColorOutline` = COLR v0, đã nhân alpha; còn lại = bitmap, alpha thẳng, phải nhân). Test ĐỎ rồi XANH: `text::tests::color_glyphs::premultiply_follows_the_glyph_source_not_the_presence_of_a_colr_table` (font `MaconTestMulti.ttf`: đỏ 255 alpha 128 ra [255,0,0,128] trước sửa). Nhận biết nguồn bằng tên biến thể `Debug` vì `swash` không phải dependency trực tiếp; đổi tên ở swash sẽ làm test trên đỏ. Buffer ảnh được chuyển quyền sở hữu, không clone.
  - **Technical debt:** vòng đời atlas màu 4 MiB: không thu hồi khi không còn dùng emoji hay khi ngân sách giảm (chỉ giải phóng khi huỷ renderer); cần quản lý tài nguyên dài hạn, không thuộc PR này.
  - Atlas màu đầy: xác định, có test `tests/text_color.rs::atlas_limits` (`Err(Error::Device("glyph atlas too small…"))`, `glyphs_dropped` cộng dồn, `gpu_bytes_held` giữ 8 MiB, không treo; cảnh vừa atlas vẽ đúng ngay sau đó). Atlas màu KHÔNG tự lớn lên. Glyph lớn hơn atlas (sửa 2026-12-26): trước đây bị coi là atlas đầy, nên offscreen trả lỗi đó và cửa sổ xoá atlas ở mọi khung; nay để trống, đếm `glyphs_unsupported`, `render` trả `Ok`.
  - Ngân sách khi tạo atlas: `colour_atlas_over_budget_drops_and_counts_then_recovers` và `atlas_limits::colour_atlas_creation_always_passes_the_budget_check_and_bytes_stay_consistent`. Engine không tạo lại atlas sau khi tạo (không resize), nên chưa có đường "tái tạo" nào khác để kiểm.
  - Device lost / phục hồi GPU: **BLOCKED, KHÔNG phải riêng atlas màu.** Engine chưa có phục hồi device-lost cho BẤT KỲ tài nguyên nào (chỉ reconfigure surface và thử lại một lần khi atlas tràn). Đo thực tế: sau `device.destroy()`, `OffscreenRenderer::render` PANIC trong wgpu (uncaptured error) ở cả hai lần vẽ tiếp theo. Cần quyết định/ADR riêng cho phục hồi device-lost (tạo lại toàn bộ `Gpu`, atlas và cache glyph); chưa có test vì chưa có hành vi để kiểm.
  - Font emoji thật: mới chạy trên Windows (và font test CBDT trên lavapipe CI). Linux (Noto Color Emoji hệ thống, bản COLRv1), macOS (Apple Color Emoji, sbix), Android/iOS: **BLOCKED, chưa kiểm, không báo PASS.**
  Không kiểm font emoji hệ thống thật (chỉ font test); cờ chỉ kiểm cặp V+N trong font test (font hệ
  thống Windows không có glyph cờ: không tuyên bố); glyph màu mới nạp khi `Raster::Color` có đủ
  4*w*h byte, nội dung khác bị đếm là không hỗ trợ; swash trả COLR v0 đã nhân alpha còn bitmap alpha
  thẳng (quy về đã nhân alpha trong `rasterize`, đúng cho swash 0.2.x; nâng swash cần kiểm lại); glyph
  màu chỉ lấy mẫu `Nearest` ở atlas 1024x1024 (một emoji lớn hơn 1024 px để trống và đếm `glyphs_unsupported`, không nén);
  màu glyph không đi qua quản lý màu (giải mã sRGB trong shader). Chưa đo chi phí/độ trễ ở nhiều
  emoji; chưa kiểm khôi phục sau mất thiết bị với atlas màu (không có đường kiểm trong E6b).
