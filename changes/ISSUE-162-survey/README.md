# Mã khảo sát của ISSUE-162

Tái hiện mọi số đo trong [`../ISSUE-162.md`](../ISSUE-162.md). Mã này KHÔNG thuộc crate: `apply.py` ghép nó vào một bản
chép của cây. Đừng chạy `apply.py` trên cây sẽ commit.

## Chạy

Từ gốc repo, với `TREE` là một thư mục mới, còn trống:

```sh
git archive 23aa323 | tar -x -C "$TREE"
python3 changes/ISSUE-162-survey/apply.py "$TREE"
cd "$TREE"
cargo test -p macon-engine --lib --locked -- --nocapture --test-threads=1 survey162
D162TRACE=1 cargo test -p macon-engine --lib --locked -- --nocapture golden path_cells_match > golden.log 2>&1
python3 <repo>/changes/ISSUE-162-survey/apply.py --count golden.log
```

`s4_gpu` và các test golden cần adapter. Số trong tài liệu lấy trên Linux với llvmpipe (LLVM 15.0.7). Đầu ra đã lọc của
lần chạy đó ở [`results.txt`](results.txt).

## Tệp

- `path_survey.rs`: các biến thể lưới (không lọc, snap điểm vào, tô lại biên), thành `graphics/path/survey162.rs`.
- `ref_survey.rs`: bộ sinh, phép đo và test, thành `graphics/path_ref/tests/survey162.rs`.
- `apply.py`: chép hai tệp, khai báo mô-đun, thêm dòng in của bộ lọc (chỉ in khi có `D162TRACE`); `--count` đếm dòng đó.

## Seed và tham số

- **Ngẫu nhiên:** 10 seed `0x5eed_b100_f111 + s × 0x1_0000_0001`, `s = 0..9`, mỗi seed 2.000 lưới (bộ sinh của test
  I-P8: 6 loại hình, lưới toạ độ 50 %, dời 2 dp, NonZero/EvenOdd 50 %, scale chọn trong `SCALE_CHOICES`). Lưới số
  `s × 2000 + case`; `s = 0` là đúng tập của test.
- **UI:** seed `0x162`, 16.000 lưới, loại `i % 8`: tròn, vành khuyên, bo góc, sao, dấu tích, mũi tên, trái tim, biểu đồ;
  tâm 22..30 dp, bán kính 3..18 dp.
- Sai số làm phẳng `MESH_TOLERANCE`; mẫu `X4` theo bốn vị trí chuẩn, `Off` ở tâm pixel.
- Mẫu mất/thêm: `X4`, 5 độ dịch `DIFF_SHIFTS`.
- GPU: seed `0x162 + số ca` cho 64 độ dịch giả ngẫu nhiên.

## Test và khoá trong đầu ra (dòng `S162`)

| Test | Nội dung |
|---|---|
| `s1_known_cases` | Ba ca đã biết: cặp chồng, bội và số vòng quấn |
| `s2_random`, `s3_ui` | Tần suất và các biến thể `V0_nay`, `V1_khong_loc`, `V2_lam_tron_vao`, `A_to_lai_khi_bo`, `Ap_to_lai_khi_chong` |
| `s4_gpu` | Đối chiếu GPU với dự đoán CPU |
| `s5_every_phase_check` | Dạng kiểm "mọi pha" đề xuất cho CI |

`chong`: số lưới có nút chồng. `P`: phần pha có mẫu chồng, trung bình trên tập. `dich0`: số lưới có mẫu chồng ở dịch 0.
`nut_do_lat`: nút chồng do tam giác lật (số vòng quấn của lưới chưa lọc có trị tuyệt đối ≤ 1, lấy ở giữa mỗi hàng).
`mau`/`mat`/`them`: mẫu phủ của lưới hiện nay, mẫu mất, mẫu thêm. `CHI_LUOI_TO_LAI`: riêng các lưới bộ lọc có bỏ tam giác.
