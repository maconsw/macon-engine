# E-TEXTGEN: thế hệ chữ của engine

ADR 0017 QĐ-3.4 và hàng K6 cần một số đếm từ engine để `macon-ui` đưa vào khoá cache bố cục/vẽ chữ.
WP này thêm `Context::text_generation()`.

## 1. API

```rust
impl Context<'_> {
    pub fn text_generation(&self) -> u64;
}
```

- Giá trị KHÔNG TRONG SUỐT, chỉ để so bằng/khác với giá trị đã đọc trước đó của cùng một lần chạy.
  KHÔNG hứa giá trị đầu bằng 0 hay một mốc tuyệt đối: dựng hệ thống chữ có thể đã tăng nó (Windows:
  `TextSystem::new` gán họ generic mặc định; `with_font_data`: font đầu tiên gán generic), nên giá trị
  đầu app thấy khác nhau giữa nền tảng. Không suy ra "đổi bao nhiêu/mấy lần" từ hiệu hai giá trị; đừng
  lưu xuống đĩa.
- Không bao giờ giảm, đọc O(1): một phép đọc trường `u64` qua `&self`, không cấp phát.
- Ngoại lệ bão hoà: tăng bằng `saturating_add` nên ở `u64::MAX` một lần đổi không còn làm giá trị khác
  đi. Cần 2^64 lần đổi font, không đạt được trong thực tế; chọn bão hoà thay vì quay vòng để giá trị cũ
  không bao giờ xuất hiện lại. Ghi ở doc của `Context::text_generation` và chú thích tại `saturating_add`.
- Mã: bộ đếm nằm ở `TextSystem` (`generation`, `pub(crate)`); `Context` chỉ đọc. Không thêm API công
  khai nào khác (kể cả trên `TextSystem`).

### Quyết định

| Quyết định | Chọn | Lý do |
|---|---|---|
| `u64` hay newtype `TextGeneration(u64)` | `u64` | ADR 0017 (mục chữ ký, dòng `pub fn text_generation(&self) -> u64`) đã chốt `u64`; macon-ui chỉ cần `==`/`!=` và đưa vào khoá. Newtype thêm một kiểu công khai mà không chặn được lỗi nào thật. ADR KHÔNG cần sửa (tên và chữ ký khớp). |
| Bậc ổn định | Không đánh dấu | Repo không có quy ước bậc ổn định cho hàm `Context` (đã grep `stable`/`experimental`/`unstable`/`doc(hidden)` ở `src/` và `docs/SDK.md`: không có). Hàm là `pub` thường như `frame_stats`, `frame_attempt_id`. |
| Một hàm tăng | `TextSystem::bump_generation` | Vừa xoá cache bố cục vừa tăng thế hệ. Trước đây ba chỗ gọi `self.cache.clear()` rải rác; giờ `cache.clear()` chỉ còn một chỗ (trong `bump_generation`) nên không thể xoá cache mà quên tăng. Test `only_bump_generation_clears_the_layout_cache` canh điều đó. |
| `set_font_config` thành công mà cấu hình không đổi | Vẫn tăng | Hàm dựng lại `FontSystem` và `SwashCache` nên coi như "có thể đổi". Tăng thừa an toàn, bỏ sót thì không. Hợp đồng ghi ở doc của `text_generation` và test `successful_set_font_config_always_bumps_even_when_unchanged`. |
| `set_generic` cùng font cùng họ | Vẫn tăng | Như trên (và hành vi xoá cache sẵn có không đổi). |

## 2. Bảng điểm đổi font

Đã grep mọi chỗ trong `src/text/` và `src/runtime/context.rs` chạm `db_mut`, `FontSystem::new*`,
`into_locale_and_db`, `cache.clear`, `load_font`, `set_generic`, `assign_generic`, `set_font_config`,
`SwashCache::new`, và lời gọi của chúng ở `platform/`, `headless.rs`.

| Điểm đổi font | Tăng? | Lý do | Test |
|---|---|---|---|
| `TextSystem::load_font` thành công (cả TTC nhiều face) | Có | Face mới vào cơ sở font: có thể thành dự phòng hoặc thắng tên | `every_font_change_point_bumps_and_clears_the_cache`, mô hình ngẫu nhiên (`Op::LoadFont`), `generation_is_only_comparable_reads_are_stable_and_loads_increase`; TTC nhiều face: `loading_a_multi_face_collection_bumps_once_and_every_face_is_usable` (TTC tối thiểu dựng trong test từ hai TTF có sẵn vì repo không có TTC: một lần nạp tăng một lần, cả hai face vào cơ sở font, glyph chỉ có ở face thứ hai dàn bằng face đó) |
| `load_font` lỗi (dữ liệu rác/rỗng, vượt ngân sách byte, vượt `MAX_FONTS`) | Không | Trạng thái không đổi: lỗi `Budget` trả trước khi chạm cơ sở font; dữ liệu rác không thêm face nào (fontdb `parse_names` trả `None` khi không có họ nên face không vào cơ sở) | dữ liệu rác và ngân sách byte: `failed_operations_do_not_bump`, mô hình (`Op::LoadGarbage`, `Op::Budget`); vượt `MAX_FONTS`: `loading_past_max_fonts_fails_without_changing_any_state` (nạp thật tới `MAX_FONTS` rồi nạp thêm: lỗi `Budget`, thế hệ, cache, cơ sở font, byte, generic, cấu hình đều không đổi) |
| Font đầu tiên của hệ thống không có font hệ thống tự thành sans/serif/mono (`assign_generic` trong `load_font`, đường `with_font_data`) | Có | Đã tăng ở `load_font`; `assign_generic` tăng thêm (thừa an toàn) | `generation_is_only_comparable_reads_are_stable_and_loads_increase` (chỉ kiểm không đổi khi đọc, tăng khi nạp: không hứa giá trị đầu) |
| `TextSystem::set_generic` thành công | Có (qua `assign_generic`) | Họ generic đổi sang font khác | `every_font_change_point_...`, mô hình (`Op::SetGenericOk`) |
| `set_generic` lỗi (`FontId` lạ, họ không phải generic) | Không | `assign_generic` không chạy | `failed_operations_do_not_bump`, mô hình (`Op::SetGenericErr`) |
| `assign_generic` ở `apply_default_generics` (`TextSystem::new` trên Windows) | Có | Họ generic mặc định theo bảng Windows; chạy lúc dựng nên giá trị đầu app thấy có thể > 0 (hợp đồng không hứa giá trị đầu) | dùng chung `assign_generic` (không test riêng: cần Windows) |
| `TextSystem::set_font_config` thành công | Có | Dựng lại `FontSystem` với danh sách dự phòng mới và `SwashCache` mới | `every_font_change_point_...`, mô hình (`Op::SetConfigOk`) |
| `set_font_config` lỗi (`FontId` lạ, tên họ không intern được, nhánh này không có test riêng) | Không | Mọi kiểm tra chạy TRƯỚC khi chạm `FontSystem`; cấu hình cũ giữ nguyên | `failed_operations_do_not_bump`, mô hình (`Op::SetConfigErr`) |
| `system_font`, `font_by_name`, `is_monospace` | Không | Chỉ cấp/tra `FontId` cho face đã có trong cơ sở font, không đổi kết quả dàn chữ và không đổi họ generic | `looking_up_system_fonts_does_not_bump` (cần font hệ thống) |
| `set_font_byte_budget` | Không | Chỉ đổi mức trần cho lần nạp sau | mô hình (`Op::Budget`) |
| Cache bố cục bị đuổi theo ngân sách (`fit_memory`, `reconcile_memory`, đầy mục/byte) | Không | Dàn lại ra đúng kết quả cũ | `budget_eviction_measure_draw_and_scale_do_not_bump` |
| `measure`, `layout`/`layout_text`/vẽ, đổi `scale` (đối số của `layout_spans`, khoá cache có scale) | Không | Không đổi bộ font; scale có đường riêng (`Resized`) | mô hình (`Op::Measure`, `Op::Draw`, `Op::ChangeScale`), `text_generation_is_observable_through_an_input_script` |

Không còn điểm nào khác: `TextSystem` chỉ có hai chỗ đổi `FontSystem`/cơ sở font (`load_font`,
`set_font_config`) và một chỗ đổi họ generic (`assign_generic`); `cache.clear()` chỉ còn trong
`bump_generation`.

## 3. Headless / InputScript

Thế hệ quan sát được trong headless không cần GPU: app đọc `ctx.text_generation()` ở bất kỳ sự kiện
nào (kể cả sự kiện từ `InputScript`) rồi ghi vào log của mình. Test
`headless::tests::text_generation_is_observable_through_an_input_script` chạy kịch bản (nạp font, đo,
đổi scale bằng `Resized`, đặt generic, nạp rác, cấu hình lỗi, cấu hình đúng, tra font hệ thống, đo)
bằng `TextSystem::deterministic` và đồng hồ ảo, kiểm từng sự kiện có tăng đúng như bảng trên và
thế hệ liền mạch giữa các sự kiện, không giảm.

## 4. Test mô hình và đột biến

`text/generation_tests.rs`, mô hình tham chiếu:

- PRNG tự viết (splitmix64), 6 hạt cố định × 250 thao tác ngẫu nhiên:
  `{nạp font, nạp rác, set_font_config ok/lỗi, set_generic ok/lỗi, ngân sách font, đo, vẽ, đổi scale}`.
- "Kết quả chữ" = bề rộng/cao đo được và glyph đã dàn (id, vị trí) của 4 chuỗi mẫu trên mọi họ (ba
  generic và mọi font đã nạp). Oracle chính: nếu kết quả đổi qua một thao tác thì thế hệ PHẢI đã tăng
  (không bắt buộc chiều ngược lại). Oracle phụ theo loại thao tác: đổi font thành công thì tăng, thao
  tác thuần hoặc lỗi thì KHÔNG đổi. Cả hai cùng kiểm tính không giảm. Test đòi kết quả đổi ít nhất 20
  lần để mô hình không rỗng.
- Đột biến trong test (`mutating_away_a_bump_turns_the_model_red`): cờ `SUPPRESS_BUMP` (chỉ `cfg(test)`,
  theo luồng) làm `bump_generation` vẫn xoá cache nhưng không tăng, bật riêng cho từng loại thao tác
  (`LoadFont`, `SetConfigOk`, `SetGenericOk`). Mô hình phải đỏ cho cả ba; với `SetConfigOk` và
  `SetGenericOk` ngay cả oracle "kết quả đổi thì tăng" (không dựa vào phân loại thao tác) cũng phải đỏ.
- Đột biến thật (xoá từng dòng `self.bump_generation();` ở `load_font`, `assign_generic`,
  `set_font_config` trên bản sao ở home1, chạy `generation_is_monotonic_and_covers_every_result_change`):
  cả ba đều đỏ ngay ở hạt 1, báo kiểu "seed 1 bước 1 LoadFont: đổi font mà thế hệ 3 -> 3". Khi đột biến thật bỏ luôn lệnh xoá cache, cache cũ còn trả kết quả cũ nên kết quả đo có thể không đổi và
  oracle "kết quả đổi" mù ở hạt 1 (chỉ oracle theo loại thao tác báo); đó là lý do có cả hai oracle.

## 5. Ngân sách

- O(1): `Context::text_generation` → `TextSystem::generation` → đọc một `u64`. Không vòng lặp, không
  khoá, không `Vec`/`String`/`Box`.
- 0 cấp phát: repo KHÔNG có tiện ích đếm cấp phát (cần `GlobalAlloc` tuỳ biến là mã `unsafe`, bị
  `unsafe_code = "forbid"` cấm; `docs/research/benchmark.md` ghi rõ "không đo"), nên không có test
  tự động. Cách đo nếu cần bằng chứng: crate tạm NGOÀI workspace (được dùng `unsafe`) đặt
  `#[global_allocator]` đếm lời gọi `alloc`, dựng `TextSystem` + `Context` như headless rồi gọi
  `text_generation()` một triệu lần và so bộ đếm trước/sau (kỳ vọng hiệu = 0);.

## 6. Báo PM

- ADR 0017: không đổi gì (tên, chữ ký, ngữ nghĩa khớp; hàng K6 và QĐ-3.4 giữ nguyên).
- macon-ui: giá trị là không trong suốt, chỉ so bằng/khác với giá trị lần trước của cùng một lần chạy; không dựa vào giá trị đầu hay mốc nào, đừng lưu xuống đĩa. Tăng
  thừa là có chủ ý (xem bảng quyết định): khoá cache sẽ vô hiệu thêm vài lần không cần thiết khi app
  gọi `set_font_config` với cấu hình cũ, không bao giờ để sót.
- Golden không đổi; không đổi Cargo.toml, Cargo.lock, deny.toml, `.github`.
