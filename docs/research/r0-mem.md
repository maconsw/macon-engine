# R0-MEM: sổ cái bộ nhớ, kế toán thật cho cache chữ (số đo)

WP R0-MEM của ADR 0017 (QĐ-12, QĐ-12.1–12.4, QĐ-13; bảng 7.1). Tệp này ghi số đo thật, cách tái lập và
những gì CHƯA đo.

Máy đo: home1, Linux, Intel Xeon E5-2660 v4 @ 2,00 GHz (28 luồng), 31 GiB RAM, máy dùng chung (lệnh chạy
`nice -n 10`, `-j 8`), bản `--release`. Không phải máy tham chiếu RTX 5060: số thời gian chỉ để so trước/sau
trên cùng máy. Một lần chạy mỗi bảng (trừ khi ghi khác).

## 1. Chi phí đường nóng của sổ cái

Đo qua API công khai `MemoryLedger` (gồm khoá `Mutex` không tranh chấp), 16 cache sống, 2 000 000 lần mỗi
thao tác. Không cấp phát: test kiểm dung lượng bảng slot không đổi sau vòng đo, và mã của các thao tác này
chỉ đọc/ghi slot theo chỉ số và mảng cố định theo loại (O(1)).

```sh
cargo test -p macon-engine --release --lib memory::tests::hot_path_cost -- --ignored --nocapture
```

| thao tác | ns/lần (16 cache sống) |
|---|---:|
| `try_reserve` + `release` | 71,0 |
| `report_cache` | 33,9 |
| `cache_quota` | 23,6 |

Cache chữ chỉ gọi sổ ở đường TRƯỢT (chèn mục, dựng glyph đã dàn lần đầu, loại mục) và một lần
`report_cache` mỗi khung, nên đường trúng không chạm sổ.

A/B trong cùng tiến trình, cùng binary (bench `draw_path_cpu_bench`, tải terminal 60x200, scale 1, 40 khung,
`BENCH_LEDGER=1` gắn cache chữ vào sổ và đối chiếu mỗi khung), hai lượt xen kẽ, ms/khung trung vị:

| chế độ / kịch bản | không sổ (lượt 1 / 2) | có sổ (lượt 1 / 2) |
|---|---:|---:|
| rows / steady | 0,024 / 0,023 | 0,024 / 0,016 |
| rows / churn | 8,680 / 10,669 | 8,936 / 8,613 |
| runs / steady | 0,059 / 0,059 | 0,064 / 0,061 |
| runs / scroll | 0,233 / 0,225 | 0,247 / 0,234 |
| runs / churn | 10,088 / 10,068 | 10,574 / 10,140 |
| runs / partial | 1,067 / 1,023 | 1,050 / 1,071 |
| spans / churn | 9,627 / 9,371 | 9,262 / 11,456 |

Kết luận: khác biệt nằm trong nhiễu của máy dùng chung (lệch giữa hai lượt cùng cấu hình tới khoảng 20% ở
`churn`). Số lần shape mỗi khung giống hệt nhau. Cùng bench trên `main` (`036daef`) và trên nhánh này (không
sổ) cũng cho số cùng bậc, cùng số shape (bảng đầy đủ không chép; chạy lại bằng lệnh ở `term-grid-bench.md`).

## 2. Sai số bộ đếm cache chữ so với RSS (QĐ-13 bước 2-3)

Bộ đếm mới (`text/footprint.rs`, `entry_bytes_of` ở `text/cache.rs`) cộng dung lượng thật của các vùng nhớ mà
bố cục giữ: `Vec` dòng, span/từ/glyph đã shape, dòng và glyph đã dàn của cosmic-text, chuỗi, span, đầu
dòng, glyph đã dàn (`placed`) và điểm dừng caret (`stops`) khi đã dựng, phần đầu `Arc`, phần cố định của
cache, và 16 byte mỗi khối cấp phát. Phần lười được cộng lại: glyph đã dàn được ĐẶT TRƯỚC rồi mới dựng (đường
vẽ), điểm dừng caret (do app hỏi qua `TextLayout`) được cộng ở lần đối chiếu mỗi khung.

Đo độc lập: mỗi trường hợp trong một tiến trình con riêng, đưa `count` chuỗi vào cache qua đúng đường vẽ
(`layout_spans`, dựng glyph đã dàn) và đường caret (`caret_rect`, dựng điểm dừng), giữ hết (bỏ giới hạn
cache), rồi so RSS (`VmRSS`) tăng thêm với bộ đếm tăng thêm. Font: Be Vietnam Pro, dự phòng `MaconTestCjk`
và `MaconTestEmoji` của bộ font test. Chuỗi: tiền tố số rồi lặp mẫu của từng hệ chữ, cắt ở ranh giới ký tự.

```sh
cargo test -p macon-engine --release --lib text::cache_tests::real_counter_vs_working_set -- --ignored --nocapture --test-threads=1
```

| hệ chữ | byte chuỗi | số mục | RSS/mục (B) | bộ đếm/mục (B) | RSS/bộ đếm | ước lượng #87 (B) |
|---|---:|---:|---:|---:|---:|---:|
| viet | 20 | 1500 | 9 084 | 8 373 | 1,085 | 9 984 |
| viet | 200 | 1500 | 76 887 | 79 853 | 0,963 | 44 544 |
| viet | 2000 | 300 | 659 824 | 727 433 | 0,907 | 390 144 |
| latin | 20 | 1500 | 11 474 | 10 853 | 1,057 | 9 984 |
| latin | 200 | 1500 | 87 684 | 87 421 | 1,003 | 44 544 |
| latin | 2000 | 300 | 800 085 | 803 949 | 0,995 | 390 144 |
| cjk | 20 | 1500 | 8 407 | 7 753 | 1,084 | 9 984 |
| cjk | 200 | 1500 | 54 484 | 53 921 | 1,010 | 44 544 |
| cjk | 2000 | 300 | 454 574 | 504 689 | 0,901 | 390 144 |
| emoji | 20 | 1500 | 9 489 | 8 737 | 1,086 | 9 984 |
| emoji | 200 | 1500 | 68 709 | 67 973 | 1,011 | 44 544 |
| emoji | 2000 | 300 | 549 137 | 627 969 | 0,874 | 390 144 |

Sai số đo được: RSS/bộ đếm trong khoảng 0,874–1,086, tức `ε_TextLayout` ≈ +9% (bộ đếm thấp hơn RSS, chuỗi
ngắn) đến −13% (bộ đếm cao hơn RSS, chuỗi 2000 byte). Ước lượng cũ của #87 thấp hơn thật tới 2,05 lần
(latin 2000 byte: 800 085 / 390 144) ở bố cục đã vẽ và có điểm dừng caret.

Đọc kết quả:
- Chuỗi ngắn: bộ đếm hơi thấp (phụ phí bộ cấp phát thật lớn hơn 16 B mỗi khối với khối nhỏ, và bộ nhớ đệm
  font/glyph lớn lên cùng chuỗi mới nằm ngoài cache bố cục).
- Chuỗi 2000 byte: bộ đếm hơi cao. Giả thuyết (chưa kiểm): dung lượng `Vec` dư được tính nhưng trang chưa
  chạm thì chưa vào RSS.
- Độ không chắc: một máy, một lần chạy, một bộ font; nội dung chuỗi khác (nhiều span, nhiều dòng, RTL) chưa
  đo; RSS làm tròn theo trang (không đáng kể khi chia cho 300-1500 mục).

Hệ quả cho trần: cùng con số 32 MiB nay tính bằng byte thật, nên cache chứa ít mục hơn trước khoảng bằng tỉ
lệ "thật / ước lượng #87" (khoảng 1,0–2,0 lần tuỳ độ dài và việc bố cục đã vẽ hay chưa). Trần 32 MiB KHÔNG đổi
(ADR 0017 Q11, mục 7.1 (4)). QĐ-13 bước 4 (đường cong tỉ lệ trúng ở 16/24/32 MiB, R0-BENCH) vẫn chưa làm.

### 2.1. Kế toán phần lười: ai cộng byte ở đâu, cờ nào hạ khi nào, thứ tự công bố

Phần lười (`placed`, `stops`) nằm trong `OnceLock` dùng chung giữa mọi bản sao của một `TextLayout`, nên có
thể được dựng ở luồng khác với luồng giữ `TextSystem` (bản sao gửi sang luồng khác). Bộ đếm của cache
(`ScanResistantCache`, `&mut`) chỉ đổi ở luồng giữ `TextSystem`; luồng dựng chỉ bật một cờ nguyên tử.

| Phần | Dựng ở đâu | Ai cộng byte, ở đâu | Đánh dấu "đã tính" |
|---|---|---|---|
| Phần đã shape, phần cố định | `shape_layout` (trượt cache) | `Entry::new` rồi đặt trước (`reserve_with`) TRƯỚC khi lưu | (không lười) |
| Phần lười đã có lúc chèn | trước khi chèn | `Entry::new`: byte và cờ "đã tính" từ CÙNG một lần đọc `OnceLock::get` | `placed_counted`/`stops_counted` = `true` |
| Glyph đã dàn, đường vẽ | `layout_spans` → `placed_glyphs` | `grow_placed`: đặt trước `placed_bytes(glyphs)` TRƯỚC khi dựng | `placed_counted` = `true` khi được cấp, trước khi dựng |
| Glyph đã dàn, ngoài đường vẽ | `placed_glyphs` trên bản sao (mọi luồng) | `reconcile` → `count_lazy` → `newly_built_lazy` | cùng lần đọc với lần cộng |
| Điểm dừng caret | API caret của `TextLayout` (mọi luồng) | `reconcile` → `count_lazy` → `newly_built_lazy` | cùng lần đọc với lần cộng |

Cờ `lazy_built` (một `AtomicBool`, `Arc` dùng chung giữa cache và mọi bố cục nó đã lưu):

| Việc | Ở đâu | Khi nào | Thứ tự bộ nhớ |
|---|---|---|---|
| Bật | `TextLayout::init_lazy` | SAU khi `get_or_init` trả về (giá trị đã công bố), chỉ ở luồng thực sự dựng | `swap(true, Release)` (đọc-sửa-ghi) |
| Đọc | `sync_lazy`, đầu `get`/`insert`/`grow_placed` | mỗi thao tác của cache; bật thì gọi `reconcile` | `load(Acquire)` |
| Hạ | `reconcile` (cả lần đối chiếu mỗi khung của runner) | TRƯỚC khi đếm `count_lazy` | `swap(false, Acquire)` |

Cờ "đã tính" của từng mục chỉ đổi dưới `&mut` của cache và không bao giờ hạ (mục bị loại thì mất cùng mục).

Vì sao không bỏ sót: gọi P là lần công bố của luồng dựng, M là lần bật cờ ngay sau P, R là lần hạ cờ của
một lần đối chiếu. (a) R đọc được M (hoặc một lần bật sau M; mọi lần bật là đọc-sửa-ghi nên nằm trong chuỗi
release của M) thì R đồng bộ với M, nên `count_lazy` ngay sau R thấy giá trị P và cộng nó. (b) R đứng trước M
trong thứ tự sửa đổi của cờ thì sau R cờ vẫn bật, nên thao tác kế tiếp (hoặc khung kế tiếp) đối chiếu lại và
cộng. Không có trường hợp thứ ba. Bản trước bật cờ BÊN TRONG closure của `get_or_init` (M trước P): R xen
giữa M và P hạ cờ mà `count_lazy` chưa thấy giá trị, phần đó bị bỏ sót tới lần dựng lười kế tiếp hoặc lần đối
chiếu mỗi khung (không có khi `TextSystem` dùng độc lập).

Test mô hình tham chiếu: `text::cache_tests::*_published_during_reconcile_are_counted_at_the_next_operation`
ép lịch (b) bằng `Barrier` và móc `lazy_hook` ngay trước khi công bố (không ngủ), rồi so bộ đếm với
`entry_bytes` tính lại từ đầu. Đột biến "bật cờ trong closure" làm hai test này hỏng.

## 3. Đỉnh `H_k` và RSS theo hồ sơ, lần chuyển Balanced → LowMemory (QĐ-12.4)

Mỗi trường hợp một tiến trình con, 120 khung tải terminal 60x200 (chế độ `runs`) qua cache chữ THẬT gắn sổ,
cộng một cache `DisplayList` MÔ PHỎNG chủ cache UI: mỗi khung đuổi về dưới hạn mức rồi đặt trước và cấp 1 MiB
thật nếu được. Dòng `switch` chạy Balanced và đổi sang LowMemory ở khung 60; cache của engine đuổi đồng bộ
trong lần đổi, cache UI mô phỏng đuổi ở đầu khung kế tiếp. "vượt lúc chuyển" là `H_k − L_k` của `DisplayList`
ngay sau lần đổi (kiểm (I2): ≤ `L_cũ − L_mới`), "khung tới H≤L" là số khung tới khi mọi loại về dưới hạn
mức. RSS đỉnh là `VmHWM` của tiến trình con (gồm font, bộ đệm shaping, khối của cache mô phỏng).

```sh
cargo test -p macon-engine --release --lib text::bench_draw::memory_profile_bench -- --ignored --nocapture --test-threads=1
```

| chạy | kịch bản | H_TextLayout đỉnh (MiB) | L_TextLayout (MiB) | H_DisplayList đỉnh (MiB) | L_DisplayList cuối (MiB) | vượt lúc chuyển (MiB) | khung tới H≤L | RSS đỉnh (MiB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| low | steady | 5,0 | 32 | 4,0 | 4 | - | - | 14 |
| low | scroll | 15,1 | 32 | 4,0 | 4 | - | - | 24 |
| low | churn | 32,0 | 32 | 4,0 | 4 | - | - | 43 |
| low | partial | 32,0 | 32 | 4,0 | 4 | - | - | 42 |
| balanced | steady | 5,0 | 32 | 16,0 | 16 | - | - | 26 |
| balanced | scroll | 15,1 | 32 | 16,0 | 16 | - | - | 36 |
| balanced | churn | 32,0 | 32 | 16,0 | 16 | - | - | 55 |
| balanced | partial | 32,0 | 32 | 16,0 | 16 | - | - | 54 |
| performance | steady | 5,0 | 32 | 32,0 | 32 | - | - | 42 |
| performance | scroll | 15,1 | 32 | 32,0 | 32 | - | - | 52 |
| performance | churn | 32,0 | 32 | 32,0 | 32 | - | - | 71 |
| performance | partial | 32,0 | 32 | 32,0 | 32 | - | - | 70 |
| switch | steady | 5,0 | 32 | 16,0 | 4 | 12 | 1 | 26 |
| switch | scroll | 15,1 | 32 | 16,0 | 4 | 12 | 1 | 31 |
| switch | churn | 32,0 | 32 | 16,0 | 4 | 12 | 1 | 55 |
| switch | partial | 32,0 | 32 | 16,0 | 4 | 12 | 1 | 53 |

Đọc kết quả:
- `H_TextLayout` không vượt 32 MiB ở mọi kịch bản; vì `L_TextLayout` = 32 MiB ở mọi hồ sơ (QĐ-13 chưa xong),
  hồ sơ không đổi cache chữ.
- Lúc chuyển: phần vượt 12 MiB = 16 − 4 MiB, đúng cận (I2); về `H ≤ L` sau 1 khung (cache mô phỏng đuổi ở đầu
  khung kế tiếp, đúng hợp đồng "chậm nhất cuối `RedrawRequested` kế tiếp").
- ms/khung của bench này (không chép) KHÔNG so được với `draw_path_cpu_bench`: tiến trình con mới và 1 MiB cấp
  mỗi khung của cache mô phỏng. Chi phí sổ cái đo bằng A/B ở mục 1.

## 4. Chưa đo / chưa làm

- `GpuLayer`: chưa có `R` (E-D3). Pool viewport đã đặt trước/đuổi trước theo sổ; test headless GPU (lavapipe)
  kiểm `Hidden` ⇒ pool về 0 byte trước khi app nhận sự kiện, khung khi ẩn không giữ texture, `Normal` giữ lại.
  Chưa có bench đỉnh VRAM, chưa đo trên RTX 5060 (Q12), chưa có cách đo VRAM thật trên Windows.
- RSS trên Windows: các bench ở đây chỉ chạy trên Linux (`/proc/self/status`).
- Kịch bản R0 của UI (Settings 1 000 widget, danh sách lớn): thuộc R0-BENCH ở macon-ui; bảng mục 3 chỉ có
  cache chữ thật và một cache UI mô phỏng.
- `ε` của cache UI (U-P1/U-L1): chưa có cache UI thật.
- Q8 "ẩn lâu": ngưỡng `HIDDEN_LONG` = 30 giây ẩn liên tục (`runtime/loop_state.rs`) là đề xuất của PM, CHƯA đo
  (chưa có số về tần suất/thời lượng che thoáng qua, chưa đo chi phí dựng lại `R` khi hiện lại).
