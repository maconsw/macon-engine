# SOAK-RSS: RSS tăng dần khi chạy lâu trên Windows

Trạng thái: **chưa đạt** tiêu chí "bộ nhớ không tăng dần". Đo ngày 2026-12-23. Không sửa mã engine, không đổi ngưỡng 32 MiB.

Cập nhật 2026-12-25 (issue #283): phép đo của mục 5 đã chạy; mục 7 là kết quả của nó, phần rà mã engine, test đếm mới và phép
kiểm còn lại. Mục 1-6 giữ nguyên như lúc viết. Mục 8 đếm số lần submit ở từng đường và xét cách giảm.

## 1. Kết luận

- Trên Windows (RTX 5060, `soak`, HEAD `867aa8c`), RSS tăng **16,05 byte mỗi khung**, theo số khung chứ không theo thời gian.
- **Không tái hiện được trên Linux** (home1, llvmpipe, Vulkan), ở cả `867aa8c` lẫn main `f40df93`. Số cấp phát Rust còn sống
  và byte `malloc` đang dùng (gồm cả C: driver, loader) đều đứng yên theo khung.
- Vậy engine, cosmic-text và phần wgpu dùng chung cho hai hệ điều hành không giữ lại gì theo khung trên đường này. Còn lại là
  phần chỉ có trên Windows: driver Vulkan của NVIDIA, Vulkan loader/layer, hoặc mã Rust riêng cho Windows (std, `wgpu-hal`).
  **Chưa biết là phần nào**; nghi driver nhiều nhất, nhưng đó là suy luận. Mục 5 là phép đo để phân định.

## 2. Số đo Windows

Nguồn: `gpu-soak8h-1222.log` (lượt 8 giờ, còn đang chạy lúc phân tích; mẫu cuối t=26520 s, 5.847.016 khung, 204 MiB).
Hồi quy tuyến tính RSS theo số khung và theo thời gian:

| Đoạn (s) | Số mẫu | Byte/khung | Độ lệch theo khung | Độ lệch theo thời gian |
|---|---|---|---|---|
| 1200-3700 | 42 | 15,49 | 0,28 MiB | 0,29 MiB |
| 8500-14500 | 100 | 16,07 | 0,29 MiB | 0,35 MiB |
| 14500-26520 | 201 | 16,07 | 0,29 MiB | 0,59 MiB |
| 8500-26520 | 301 | 16,05 | 0,29 MiB | 1,90 MiB |

- Mức tăng mỗi giờ lớn dần (+7, +12, +15, +17 MiB) chỉ vì tốc độ khung tăng dần. Độ dốc theo khung không đổi.
- Độ lệch 0,29 MiB đúng bằng sai số làm tròn của log (in tròn 1 MiB). Phân mảnh heap khó cho một đường thẳng như vậy.
- 16 byte là cỡ khối nhỏ nhất của heap Windows 64 bit: khớp với **một cấp phát nhỏ không được trả mỗi khung**. Suy luận, chưa
  bắt được chỗ cấp phát.
- RSS ở đây là working set. Windows cắt nó một lần (252 xuống 125 MiB ở t≈3900 s) và có vài bậc 10-12 MiB trong đoạn
  4600-8400 s, nên không hồi quy qua đoạn này.
- Lượt đo đi Vulkan: wgpu 31.0.1 xét Vulkan trước DX12, và tiến trình có nạp `nvoglv64.dll`. Log không in backend, nên đây
  là suy ra từ hai bằng chứng đó.

## 3. Số đo Linux

Đầu dò tạm (không commit): allocator đếm byte và số cấp phát Rust còn sống, `mallinfo2` cho mọi `malloc` của tiến trình, RSS.
Mỗi cửa sổ lấy giá trị nhỏ nhất. Rò 16 byte/khung sẽ cộng 8.000 byte và 500 cấp phát vào mỗi cửa sổ 500 khung.

| Lượt | Khoảng khung | Cấp phát Rust còn sống | Byte Rust còn sống | Byte `malloc` | RSS (MiB) |
|---|---|---|---|---|---|
| main, cảnh của `soak` | 2000 → 3500 | 54.200 → 54.200 | 33.892.707 → 33.901.854 | 134.643.296 → 134.637.984 | 143,24 → 143,24 |
| main, cảnh đứng yên | 1000 → 3500 | 2.871 → 2.871 | 1.554.790 → 1.554.790 | 101.431.120 → 101.431.120 | 112,18 → 112,18 |
| main, danh sách rỗng | 8000 → 11000 | 773 → 773 | 258.385 → 258.385 | 98.398.752 → 98.398.752 | 102,19 → 102,19 |
| main, chỉ dàn chữ | 3000 → 10000 | 59.634 → 59.634 | 33.754.409 → 33.771.992 | 132.413.008 → 132.428.224 | 121,22 → 121,22 |
| `867aa8c`, cảnh của `soak` | 2000 → 4000 | 52.133 → 52.133 | 33.913.032 → 33.916.788 | 134.632.128 → 134.631.440 | 142,56 → 142,56 |
| `867aa8c`, cảnh đứng yên | 1000 → 7000 | 2.871 → 2.871 | 1.603.966 → 1.603.966 | 101.475.936 → 101.476.432 | 110,94 → 110,94 |
| wgpu thuần, tạo target + đọc ảnh về | 1000 → 12000 | 302 → 302 | 125.555 → 125.555 | 91.690.144 → 91.690.144 | 91,43 → 91,43 |

Ở hai lượt có chữ đổi mỗi khung, byte dao động vài KB vì cache bố cục (trần 32 MiB) thay mục dài ngắn khác nhau; số cấp phát
không đổi. Vết ngăn xếp (khung 500-1250, 20 nhóm): 19 nhóm có số cấp phát là bội của
702, tức số bố cục còn trong cache, nhóm còn lại là bảng băm của chính cache.

Lượt `soak` 15 phút trên main (`--seconds 900 --report 60 --max-growth-mib 32`): 59.524 khung, RSS 144 MiB ở 60 s, 146 MiB từ
180 s tới hết, tăng +0 MiB, `SOAK OK`. Riêng lượt này **không** đủ nhạy: 16 byte/khung ở đây chỉ là 0,9 MiB, dưới mức làm tròn
của RSS in ra. Bằng chứng chính là số đếm trong bảng.

## 4. Đã xét và bác bỏ

- `SubmitMarks::uploads` (`VecDeque<(u64, u64)>`, đúng 16 byte một phần tử): chỉ thêm khi ghi texture của ứng dụng, `soak`
  không ghi; mỗi khung `gpu_idle` cũng dọn nó.
- `LayoutCache`: bảng băm xoá khoá rỗng, ô được dùng lại, có trần mục và byte.
- `wgpu-hal` Vulkan `CommandEncoder::temp_texture_views`: `reset_all` không dọn nó, trong khi encoder được dùng lại mãi, nên
  nó lớn dần **nếu** vẽ vào view 3D. Engine không vẽ vào view 3D. Đáng nhớ nếu sau này có.
- `FencePool`, framebuffer của `wgpu-hal`: đều được dọn mỗi lần submit hoặc reset.

## 5. Phép đo Windows cần chạy

Chạy khi lượt 8 giờ đã xong (cùng khoá GPU). Bộ đo ở `<kit>/b` (cây `f40df93` + đầu dò tạm
`examples/tmp_soak_alloc.rs`). Trên Windows đầu dò in thêm `private` (`PrivateMemorySize64`), không bị cắt như working set.
Đầu dò chưa được biên dịch trên Windows.

```sh
bash <gpu-run.sh> <workspace>/pm/tmp/soak-rss-kit/b soak-rss-win "export RUSTFLAGS=--cap-lints=warn; cargo build --release --locked -p macon-engine --example tmp_soak_alloc && P=target-gpu/release/examples/tmp_soak_alloc.exe && for m in full empty; do \$P --mode \$m --seconds 240 --frames 100000000 --every 5000; done; for m in raw-s raw-t raw-tb raw-tbe; do \$P --mode \$m --backend vulkan --seconds 120 --frames 100000000 --every 5000; done; \$P --mode raw-tb --backend dx12 --seconds 120 --frames 100000000 --every 5000" 3600
```

Lấy độ dốc của `private` theo khung ở từng lượt, bỏ cửa sổ khởi động. Ở `full`, 240 s với 320 khung/s cho khoảng 1,2 MB.

| Kết quả | Nghĩa là |
|---|---|
| `full`: `rust_count_min` tăng 1 mỗi khung | rò trong mã Rust riêng cho Windows; chạy lại với `--trace-from 2000 --frames 8000` để lấy ngăn xếp |
| `full`: Rust phẳng, `private` tăng 16 byte/khung | rò ngoài Rust: driver, loader hoặc layer |
| `raw-*` cũng tăng với Vulkan | không cần engine để gây rò; chế độ nhỏ nhất còn tăng chỉ ra thao tác (`s` submit, `t` target và pass, `b` đọc về, `e` error scope) |
| `raw-tb` tăng với Vulkan, phẳng với DX12 | rò của đường Vulkan trên máy này |
| `full` tăng nhưng mọi `raw-*` phẳng | do thao tác wgpu mà `raw` chưa có (buffer instance, bind group, viewport): thêm dần vào `raw` |

Nếu là driver: thử lại với driver khác và tắt layer/overlay của bên thứ ba trước khi báo lỗi. Hướng giảm nhẹ phía engine (dùng
lại target và buffer đọc về của đường offscreen) chỉ có cơ sở khi `raw-t` hoặc `raw-tb` tăng còn `raw-s` thì không.

`soak` vẽ offscreen. Đường cửa sổ (`soak_window`) tạo tài nguyên khác nhau mỗi khung và **chưa đo**, nên chưa biết nó có tăng
như vậy hay không; đó mới là đường người dùng gặp.

## 6. Giới hạn

- llvmpipe không phải driver NVIDIA. Kết quả Linux không nói gì về rò riêng của Windows.
- Các lượt đếm byte trên Linux dài 3.500-12.000 khung (wgpu thuần: tới 20.000). Chúng loại được rò đều mỗi khung, không loại
  được sự kiện hiếm.

## 7. Cập nhật 2026-12-25: engine không giữ gì theo khung

### 7.1 Kết quả Windows đã có

RTX 5060, driver 621.47, đầu dò của mục 5. Số cấp phát Rust còn sống là giá trị nhỏ nhất của cửa sổ.

| Lượt | Khoảng | Cấp phát Rust còn sống | `private` |
|---|---|---|---|
| engine, cảnh của `soak` (Vulkan) | 10.000 → 40.000 khung | 55.550 → 55.121 | không tăng |
| engine, danh sách rỗng (Vulkan) | 5.000 → 160.000 khung | 2.090 → 2.090 | +5,5 MiB |
| wgpu thuần, submit một encoder rỗng (Vulkan) | 5.000 → 800.000 submit | 279 → 279 | +47,2 MiB |

Chương trình gọi thẳng Vulkan, không có wgpu, cũng tăng như vậy (bình luận của issue #283). Vậy phần tăng nằm dưới wgpu, nhiều khả năng
trong ngăn xếp Vulkan của NVIDIA (mới có một card, một driver, chưa đối chứng hãng khác). **Chưa chứng minh** được là DLL nào; `nvspcap64.dll` chưa tắt được để loại trừ.

### 7.2 Rà mã engine

Đọc mọi chỗ tạo đối tượng wgpu, đăng ký callback, và mọi bảng hay hàng đợi sống qua khung. Không thấy chỗ nào lớn không trần:

| Chỗ | Vì sao có trần |
|---|---|
| Encoder, target và buffer đọc về của offscreen, buffer instance | biến cục bộ của khung; một submit mỗi khung |
| `FrameTimer` | số bộ query cố định; bộ được trả về rảnh khi thu mẫu |
| `on_submitted_work_done` | chỉ đăng ký khi còn byte chờ; callback chỉ ghi một ô nguyên tử |
| `SubmitMarks::uploads`, `TextureEntry::outstanding` | bỏ khi GPU xong; có trần byte và trần số thao tác |
| `ByTexture`, `Reports` | nén khi nửa là bia mộ; mỗi texture tối đa một báo cáo |
| `ClipInterner`, `RetryBook`, `PathCache::deferrals` | xoá theo giới hạn, trần số mục, hoặc bỏ khi khung không dùng |
| `PathCache::entries` | trần 8 MiB (`PATH_CACHE_BYTES`), thu hồi LRU |

`PathCache` là chỗ duy nhất nhìn giống rò: khoá dùng `PathId` tăng dần, nên ứng dụng dựng lại `Path` mỗi khung thêm một mục mỗi
path mỗi khung (đo được 2 cấp phát mỗi path) cho tới khi chạm trần. Dùng lại `Path` thì không tăng. `soak` không vẽ path, nên
chuyện này không liên quan tới 16 byte/khung.

### 7.3 Test đếm

`gpu/growth_tests.rs` (đường cửa sổ, không có swapchain thật) và `offscreen/growth_tests.rs`: 600 khung mỗi đường, có chữ,
emoji, bóng, gradient, path, ảnh, viewport, clip bo góc, `X4`, timer GPU, ghi texture và tạo rồi huỷ texture mỗi khung. Mọi lần
đếm sau khởi động phải bằng nhau. Lệnh có đủ bộ đếm của wgpu, không đổi `Cargo.toml`:

```sh
MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked --features wgpu/counters growth_tests -- --nocapture --test-threads=1
```

CI chạy test này không có bộ đếm: khi đó chỉ so cấp phát GPU và số liệu của engine, không thấy bind group, view hay sampler bị giữ.

Kết quả trên home1 (llvmpipe) với `FRAMES = 2000`, `WINDOW = 400`, có thêm allocator đếm tạm (không commit, vì
`unsafe_code = "forbid"`). Đối tượng wgpu cũng bằng nhau ở lượt 8.000 khung:

| Lượt | Đối tượng wgpu và cấp phát GPU | Cấp phát Rust còn sống, khung 800 → 2.000 |
|---|---|---|
| cửa sổ | bằng nhau ở mọi lần đếm | 5.816 → 5.819 |
| offscreen | bằng nhau ở mọi lần đếm | 5.754 → 5.757 |
| cố ý giữ một buffer mỗi khung (lượt 8.000 khung) | test đỏ | tăng |
| cố ý giữ một sampler mỗi khung | test đỏ | tăng |
| cố ý giữ 16 byte heap mỗi khung | không thấy, như dự tính | +1 mỗi khung |

Ba cấp phát tăng thêm qua ba lần đếm là kết quả của chính phép đếm (456 byte mỗi lần).

### 7.4 Phép kiểm còn lại trên Windows

Mọi phép thử cũ dùng cùng một driver. Phép thử nhỏ nhất còn cho thông tin mới: **cập nhật driver NVIDIA (hoặc dùng máy có GPU
hãng khác)**, rồi chạy một lệnh. Biên dịch khoảng 9 phút (2 job), đo 2-6 phút, không cần người ngồi máy:

```sh
bash <workspace>/pm/tools/gpu-run.sh <workspace>/pm/tmp/soak-rss-kit/b rss-new-driver "export RUSTFLAGS=--cap-lints=warn; cargo build --release --locked -p macon-engine --example tmp_soak_alloc && target-gpu/release/examples/tmp_soak_alloc.exe --mode raw-s --backend vulkan --seconds 900 --frames 900000 --every 5000" 2400
```

Lệnh sau in phiên bản driver, số submit cuối và hiệu `private` so với n=5000. Đã thử trên `gpu-rss-timeline-probe-long.log`: ra
621.47, 900.000 submit, 15,8 MiB, khớp số đã ghi ở issue #283.

```sh
awk -F'private=' '/PROBE mode=/{a=0; match($0,/driver_info: "[^"]*"/); print substr($0,RSTART,RLENGTH)} /PROBE n=/{split($0,w," "); if(!a)a=$2; b=$2; n=w[2]} END{printf "%s %.1f MiB\n",n,(b-a)/1048576}' <workspace>/pm/macon-engine/results/gpu-rss-new-driver.log
```

Phiên bản phải khác 621.47, nếu không lượt đo không cho thông tin mới. Đọc hiệu theo bảng:

| Hiệu | Kết luận |
|---|---|
| ≤ 4 MiB | driver đó không tăng: ghi phiên bản tối thiểu vào giới hạn đã biết, rồi chạy lại lượt 8 giờ |
| ≥ 12 MiB | vẫn tăng như 621.47 (đã đo 16-47 MiB ở 800.000-900.000 submit): giữ giới hạn đã biết, báo lỗi cho NVIDIA |
| ở giữa, hoặc chưa tới n=900000 | chưa kết luận: chạy lại với `--frames 2000000 --seconds 1500` |

### 7.5 Chưa chứng minh

- Không lượt nào của mục này chạy trên Windows hay driver NVIDIA; phần Windows chỉ đọc lại log cũ.
- Đường cửa sổ chưa đo với swapchain thật (issue #284). Test thay nó bằng một texture mới mỗi khung.
- Test đếm không thấy bộ nhớ của driver, và vài nghìn khung không loại được sự kiện hiếm.

## 8. Số lần submit, và có giảm được không (2026-12-25)

**Kết luận: engine đã gửi ít nhất có thể, một lần cho mỗi khung có vẽ. Không có submit thừa để gộp, nên mã engine không đổi.**
Chỗ duy nhất còn giảm được là bỏ hẳn present của khung không đổi, nhưng chủ dự án đã chọn vẫn present (ADR 0017, Q2 (a)).

### 8.1 Đếm

Mã engine (không tính test) chỉ gọi `queue.submit` ở bốn hàm; test quét nguồn
`queue_submit_lives_only_in_submit_frame_and_wait_idle` giữ điều này:

| Chỗ | Khi nào | Có command buffer không |
|---|---|---|
| `Gpu::submit_frame` (`gpu/context.rs:467`) | mỗi khung có vẽ, đúng một lần | có |
| `wait_idle` (`gpu/textures.rs:1069`) | upload chờ vượt 64 MiB, hoặc thiếu ngân sách mà còn byte chờ trả | chỉ khi còn lệnh `write_*` chưa gửi |
| `TextureStore::submit_release` (`gpu/textures.rs:438`) | khung bị từ chối vì ngân sách | như trên |
| `MeshStore::submit_release` (`gpu/meshes.rs:271`) | như trên; hiện chỉ biên dịch trong test | như trên |

`FrameWork::submits` không thấy submit nội bộ của wgpu. Vì vậy hai test mới đọc chỉ số submit của chính wgpu:
`gpu/submit_index_tests.rs` (cửa sổ) và `an_offscreen_frame_reaches_the_queue_once` (`offscreen/submit_tests.rs`). wgpu cấp chỉ số cả cho
`on_submitted_work_done` và `map_async` dù hai lời gọi đó không gửi gì, nên cột "chỉ số" là chặn trên. Đo trên home1 (llvmpipe):

| Đường | Ca | Chỉ số | Gửi thật | Phần chỉ số không gửi |
|---|---|---|---|---|
| cửa sổ | khung đầu; glyph mới vào atlas; khung không đổi | 1 | 1 | |
| cửa sổ | tạo và ghi ảnh rồi vẽ | 2 | 1 | callback của upload |
| cửa sổ | upload vượt 64 MiB rồi vẽ | 3 | 2 | callback của upload |
| offscreen | vẽ đủ; vẽ lại một phần; khung không đổi. Đều gồm đọc ngược | 2 | 1 | `map_async` của buffer đọc về |
| offscreen | có ảnh mới | 3 | 1 | `map_async` và callback |
| cả hai | app không gọi `draw` trong `RedrawRequested` | không vẽ | 0 | đọc mã: `settle` (`runtime/loop_state.rs:461`) |

### 8.2 wgpu 31.0.1 có tự submit thêm không

Đọc nguồn `wgpu-core` 31.0.1 (`src/device/queue.rs`) và `wgpu-hal` 31.0.1:

- **`write_texture`, `write_buffer`: không.** Lệnh chép vào một encoder chờ, và đi cùng lần submit kế tiếp (`pre_submit`, dòng 617).
  Chúng thêm command buffer, không thêm submit: mọi command buffer vào một `vkQueueSubmit` (`wgpu-hal`, `src/vulkan/mod.rs:1718`).
- **`present`: không, khi khung đã vẽ vào ảnh bề mặt.** `submit` đã chuyển ảnh sang trạng thái `PRESENT`, nên
  `prepare_surface_texture_for_present` (dòng 127) trả về sớm. Nó chỉ gửi thêm nếu present một ảnh chưa vẽ; engine không làm vậy.
  Phần này chỉ đọc mã, chưa đếm trên swapchain thật.
- **`on_submitted_work_done`: có, nếu còn lệnh ghi chưa gửi** (`flush_pending_writes`, dòng 1613). Engine đăng ký ngay sau submit, lúc
  không còn lệnh nào chờ. Dời chỗ đăng ký ra sau một `write_*` là thêm một submit mỗi khung.
- **`map_async`: có, nếu chính buffer đó còn lệnh ghi chưa gửi** (`flush_writes_for_buffer`, dòng 1596). Buffer đọc về của engine
  không bao giờ được `write_buffer`.

Gộp pass cũng không giúp: mỗi render pass là hai command buffer trong cùng một submit, mà cảnh nhiều pass của `soak` (16 byte mỗi khung)
không tăng nhanh hơn submit một encoder rỗng (18-20 byte).

### 8.3 Ước lượng mỗi giờ

**Phép tính, không phải số đo:** 20 byte × số submit mỗi giờ. 20 byte là trung bình ở 3 triệu submit; mức tăng đi theo bậc nên một giờ
bất kỳ có thể lệch nhiều.

| Trường hợp | Submit mỗi giờ | Hiện nay | Nếu bỏ present khung không đổi |
|---|---|---|---|
| đứng yên, `OnDemand` | 0 | 0 | 0 |
| con trỏ nhấp nháy, 2 khung/s | 7.200 | 0,14 MiB | 0,14 MiB (khung có đổi) |
| `Continuous`, 60 khung/s, nội dung đổi | 216.000 | 4,1 MiB | 4,1 MiB |
| `Continuous`, 60 khung/s, nội dung không đổi | 216.000 | 4,1 MiB | 0 |
| `Continuous`, 144 khung/s, nội dung không đổi | 518.400 | 9,9 MiB | 0 |

Nhánh này không đổi số nào ở cột "Hiện nay".

### 8.4 Cách giảm còn lại

**Phía ứng dụng, dùng được ngay:** dùng `OnDemand`, và không gọi `draw` trong `RedrawRequested` khi không có gì đổi. Engine khi đó giữ khung
trước, không submit và không present.

**Phía engine, cần chủ dự án đổi Q2 sang (b):** bỏ vẽ và present khi khung giống hệt khung trước. `FrameAttemptOutcome::SkippedNoDamage` đã
có sẵn. Không làm ở đây vì đó là quyết định đã chốt, và có ba chỗ phải giải trước:

1. **Nhịp khung.** `Continuous` được `Fifo` giữ nhịp qua lần lấy ảnh. Bỏ present thì vòng lặp chạy hết tốc lực CPU, nên phải có hẹn giờ thay thế.
2. **Biết chắc là không đổi.** Đường cửa sổ chưa có `R` (luôn `RenderPath::Direct`), nên chưa có damage. Phải so danh sách, màu nền, cỡ, scale,
   và coi là có đổi khi: texture có thao tác mới, atlas bị xoá, path bị hoãn, khung trước lỗi hay thiếu glyph.
3. **Hệ thống xin vẽ lại.** Sau khi cửa sổ hiện lại, đổi cỡ hay dựng lại bề mặt thì phải present dù nội dung không đổi.

Phần damage nằm ở `gpu/draw.rs` (đang có việc khác sửa), nên nếu Q2 đổi thì làm sau khi đường cửa sổ có `R` (E-D4).
