# WP-CLIP: gốc A/B của `rt1_ab` (c0)

Gốc để c1 và c2 so (V7, T08): 81 ảnh `.rgba`, 1 lỗi `.err`, 82 tệp bộ đếm `.stats`. Danh sách đầy đủ ở
`changes/WP-CLIP-baseline/baseline.txt`; dòng `.stats` ghi thêm bảy bộ đếm chính để đọc được khi lệch.

- Mã: `main` ở `61bbb0e` cộng phần c0 chưa commit, chỉ gồm mã dưới `cfg(test)` và tài liệu. Mã sản phẩm và `tests/` như `main`.
- Máy: home1, llvmpipe (LLVM 15.0.7, 256 bits), bản debug, 2026-12-22, lượt `clip-c0-ab`.
- Chạy hai lần liền nhau trong cùng cây: 164/164 tệp giống từng byte.
- `rt1_ab` trên `main` không ghi bộ đếm, nên `probe.py` vá nó trên bản sao dùng một lần. KHÔNG commit kết quả vá; WP-LAYER b4 định
  commit bản ghi `.stats`, khi đó bỏ `probe.py`.
- Chưa có: `ResourceStats::diagnostics` và số pipeline (bộ đếm nội bộ của test). T08 kiểm số pipeline riêng.

Sinh lại, ở gốc một bản sao dùng một lần của cây:

```sh
python3 changes/WP-CLIP-baseline/probe.py
MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab -- --ignored --nocapture --test-threads=1
python3 changes/WP-CLIP-baseline/probe.py --collect target/tmp/rt1-ab
```

Mỗi dòng in ra có tiền tố `AB `; bỏ tiền tố rồi so với `baseline.txt` (dòng đầu của tệp là chú thích). sha256 chỉ so được trên cùng adapter.
