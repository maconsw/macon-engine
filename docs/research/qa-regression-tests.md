# Test hồi quy QA (hardening H1–H11)

Chỉ dùng API công khai, dùng `tests/common` (watchdog, `skip_required`: thiếu adapter/font mà đặt `MACON_REQUIRE_GPU` thì FAIL).

| Tệp | Trong CI (gpu-linux) | Nội dung |
|---|---|---|
| `tests/hardening_repro.rs` | 14 test nhẹ (c1–c6, c8, c10, c11, d1–d4, e1) | kích thước/scale bất thường, chữ gốc toạ độ cực đoan, chuỗi 100 000 ký tự, viewport suy biến/lồng, 300 khung đổi cỡ viewport |
| `tests/hardening_repro.rs` | không: `c7`, `c9` (`#[ignore]`) | c7 buffer instance vượt `max_buffer_size` (~1 GB RAM); c9 cỡ chữ/độ rộng cực đoan (chậm) |
| `tests/hardening_repro2.rs` | d2, f1, f2 | emoji được đếm trong `Diagnostics`, NFC/NFD, mọi chữ cái tiếng Việt vẽ ra pixel |
| `tests/hardening_repro2.rs` | không: b1, b2, c1, c2, c3, d1, e1 (`#[ignore]`) | nhiều viewport lớn, glyph flood 100k/1M, RAM phẳng qua 4000–5000 khung, atlas tràn 8192² |
| `tests/qa_p5_budget.rs` | `qa_p5_2`, `qa_p5_3` | ngân sách nhiều lớp (cần thêm vào lệnh gpu-linux) |
| `tests/qa_p5_budget.rs` | không: `qa_p5_1a/1b` (`#[ignore]`) | RAM đỉnh 2 triệu glyph, phải chạy từng cái trong tiến trình riêng |

## Chạy tay / nightly

```
MACON_REQUIRE_GPU=1 cargo test --release -p macon-engine --test hardening_repro2 -- --include-ignored --test-threads=1 --nocapture
MACON_REQUIRE_GPU=1 cargo test -p macon-engine --test hardening_repro -- --ignored
# RAM đỉnh (mỗi lệnh một tiến trình; B phải thấp hơn A ít nhất 64 MiB):
cargo test -p macon-engine --test qa_p5_budget -- --exact qa_p5_1a_glyph_peak_big_budget --ignored --nocapture
QA_P5_PEAK_A_MIB=<đỉnh A> cargo test -p macon-engine --test qa_p5_budget -- --exact qa_p5_1b_glyph_peak_small_budget --ignored --nocapture
```

Test nặng có watchdog 3600 s; đặt `MACON_TEST_TIMEOUT_SECS` nếu máy chậm. `QA_HR2_VIEWPORTS` chỉnh số viewport của b1. Số RAM đo bằng `tasklist` (Windows) hoặc `/proc/self/status` (Linux), nhiễu ±40 MiB.

Kết quả trên `origin/main` 3949e41 (Windows, WARP + RTX 5060): hardening_repro 14 + 2 ignored đều xanh; hardening_repro2 cả 10 xanh ở `--release` (385 s); qa_p5_budget 2 + 1b xanh.
