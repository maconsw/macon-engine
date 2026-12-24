# Stress GPU / bộ nhớ dài hạn (cách chạy và số đo)

Mục tiêu: tìm rò rỉ bộ nhớ và hành vi tài nguyên khi vẽ liên tục lâu. Số đo dưới đây là **một máy** (Windows 11, NVIDIA GeForce RTX 5060 8 GiB + WARP, bản debug/release ghi từng dòng), ngày 2026-12-10, không phải máy tham chiếu.

## Công cụ

1. **Example `soak`** (`crates/macon-engine/examples/soak.rs`): vẽ cảnh 200 hình + 50 dòng chữ đổi mỗi khung + 1 viewport, in RSS và bộ đếm tài nguyên theo chu kỳ, đo RSS mới ngay lúc thoát và so với RSS sau 20% thời gian đầu, thoát mã 1 nếu tăng quá `--max-growth-mib` (mặc định 32).
   ```
   cargo run --release --example soak -- --seconds 600 --report 30            # adapter mặc định (GPU thật)
   cargo run --release --example soak -- --seconds 600 --report 30 --software # WARP / lavapipe
   ```
   Đặt `MACON_REQUIRE_GPU=1` để thiếu adapter là lỗi thay vì `SKIPPED`.
2. **Test QA nặng** (đang `#[ignore]`, không chạy trong CI), dùng adapter phần mềm:
   ```
   MACON_REQUIRE_GPU=1 cargo test -p macon-engine --test hardening_repro2 --locked -- --include-ignored --test-threads=1 --nocapture qa_hr2_e1   # 5000 khung cảnh ổn định
   MACON_REQUIRE_GPU=1 cargo test -p macon-engine --test hardening_repro2 --locked -- --include-ignored --test-threads=1 --nocapture qa_hr2_c3   # 4000 khung chữ mới mỗi khung
   ```
3. **VRAM** (chỉ NVIDIA, bộ nhớ dùng chung toàn máy): lấy mẫu `nvidia-smi` song song với `soak` (bash):
   ```
   ./target/release/examples/soak.exe --seconds 600 --report 30 > soak.log &
   pid=$!; while kill -0 $pid 2>/dev/null; do
     echo "$(date +%s),$(nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits | head -1)" >> vram.csv; sleep 5; done
   ```
   Engine **không** đo được VRAM của riêng tiến trình: `gpu_bytes_held` là ước tính engine tự quản lý (atlas, texture viewport, buffer), không phải VRAM thật. Trên Windows/WDDM `nvidia-smi` không báo theo tiến trình cho tác vụ đồ hoạ, nên `memory.used` gồm cả ứng dụng khác (trình duyệt...): chỉ so sánh đầu/cuối khi máy rảnh.
4. **Example `soak_window`** (`crates/macon-engine/examples/soak_window.rs`): cùng cảnh với `soak` nhưng trên **cửa sổ thật** (`platform::run`, `RedrawMode::Continuous`, có present). In mỗi `--report` giây: số khung, khung/giây, số lần `Resized`, `unpresented`/`retry`/`exhausted`/`gpu_error` (từ `PlatformEvent::Frame`), RSS, `gpu_bytes_held`, cache glyph. RSS cuối đo khi cửa sổ và bộ vẽ còn sống.
   ```
   cargo run --release --example soak_window -- --seconds 28800 --report 60 --max-fps 75 > soak-8h.log 2>&1   # 8 giờ (tiêu chí production 2), màn 59-60 Hz
   ```
   **Lượt chạy tự trượt ngay** (in `FAIL t=..s: lý do`, thoát, không đợi hết giờ) khi cửa sổ bị thu nhỏ (`Resized` cỡ 0), hoặc quá `--max-stall` giây (mặc định 10) không present khung nào (ẩn/che mà hệ điều hành ngừng cấp khung, treo vẽ, máy ngủ); khoảng ngừng đã hết rồi vẽ lại vẫn là trượt. Ngưỡng đang dùng = `--max-stall` kẹp về nửa `--seconds` và hai lần `--report` (in ở dòng đầu log, kèm số đã yêu cầu); lúc kết thúc, khoảng trống cuối còn không được dài hơn `--report`. Nếu vòng lặp kẹt hẳn (vd. trong lời gọi GPU/driver) thì luồng canh trượt sau ngưỡng đó + 5 s. Vì vậy trong lượt 8 giờ: **không thu nhỏ cửa sổ, không để máy ngủ, giữ cửa sổ nhìn thấy được**. Giới hạn: cửa sổ bị cửa sổ khác che kín mà vẫn present được thì **không phát hiện được** (winit 0.30 không báo `Occluded` trên Windows); tắt màn hình hay khoá máy cũng chưa kiểm. Người chạy phải tự bảo đảm các điều đó.

   Thoát mã 1 còn khi RSS tăng quá `--max-growth-mib` (mặc định 32), đo được RSS mà không có mốc đầu, có khung `GpuError`, không present khung nào, cửa sổ bị đóng trước hạn, `--max-fps` không phải số dương, hoặc vòng lặp không trả về sau `--seconds` + 120 s. Lượt vẽ bị `unpresented`/`retry`/`exhausted` không được tính là khung; chỉ cần còn khung present xen kẽ thì chúng không tự làm trượt: phải đọc.

   `--max-fps N` (tuỳ chọn, mặc định tắt vì API không cho biết tần số quét) trượt khi trung bình **một chu kỳ báo cáo** quá N khung/giây; đoạn dở dang cuối chỉ được xét khi dài ít nhất nửa chu kỳ (hoặc nửa `--seconds` nếu lượt ngắn hơn chu kỳ). Màn 59-60 Hz dùng `--max-fps 75`; màn tần số khác thì đổi theo. Vẽ nhanh hơn tần số quét nghĩa là khung không bị vsync chặn, có thể do cửa sổ không còn hiển thị (**giả thuyết, chưa kiểm**). Chuyển đầu ra vào tệp như lệnh trên: bôi đen chữ trong console Windows có thể chặn `println!` và làm lượt chạy trượt.

   **Đổi cỡ và thu nhỏ/khôi phục không tự động được**: API công khai không có lệnh nào cho việc đó (`Context` chỉ có vẽ, hẹn giờ, con trỏ, tiêu đề, IME, clipboard, `exit`...). Phải lái từ ngoài: trên desktop thật thì bằng tay hoặc công cụ của hệ điều hành; trên Xvfb thì gọi Xlib `XResizeWindow`, và `XUnmapWindow`/`XMapWindow` lên cửa sổ tên `Macon soak_window`. Cột `resized` phải tăng, nếu không thì việc lái không có tác dụng. Mỗi lần ẩn phải ngắn hơn ngưỡng ngừng đang dùng (dòng đầu log). Xvfb không có trình quản lý cửa sổ nên unmap/map **không phải** thu nhỏ thật (không có iconify).
   ```
   Xvfb :99 -screen 0 1600x1000x24 &
   DISPLAY=:99 MACON_REQUIRE_GPU=1 cargo run --release --example soak_window -- --seconds 600 --report 30
   ```
5. Khác đã có: `examples/offscreen_threads` (nhiều luồng/renderer), `examples/benchmark` và `tail_spikes` (độ trễ, đuôi), `spikes/gpu-stress` (wgpu thuần).

Thời lượng gợi ý: 10 phút cho mỗi lần chạy thường; 1 giờ cho kiểm trước phát hành. Các số đo ngắn bên dưới (60-322 giây) chưa phải soak dài; lượt cửa sổ 8 giờ ghi ở mục riêng.

## Số đo (chạy lại ngày 2026-12-10, 23:33-23:42 giờ máy)

Mọi số dưới đây đến từ lần chạy mới trên máy ghi ở đầu tài liệu; các số của lần đo trước đã bỏ (không đo lại được thì không giữ). RSS cuối của `soak` là mẫu đo MỚI ngay lúc thoát vòng lặp (không dùng lại mẫu của chu kỳ báo cáo trước). Đặt `MACON_REQUIRE_GPU=1` cho cả bốn lần chạy; `soak` build `--release`, hai test chạy bản debug.

| Lần chạy (lệnh) | Giờ xong | Kết quả |
|---|---|---|
| `soak --seconds 100 --report 10` (RTX 5060) | 23:35:47 | 18.239 khung trong 103,8 s; RSS sau khởi động 164 -> cuối (đo lúc thoát) 164 MiB (tăng -1, đỉnh 165); `gpu_bytes_held` 4.626.304 B không đổi; cache glyph 102 -> 108 (bão hoà); `SOAK OK`. Tốc độ 198-288 khung/s trong 70 s đầu rồi tụt còn 21-83 khung/s ở ~35 s cuối (không xác định nguyên nhân; GPU dùng chung với ứng dụng khác, không đo): số khung/s ở lần này **không** đại diện cho tốc độ ổn định |
| `soak --seconds 60 --report 10 --software` (WARP) | 23:36:49 | 1.412 khung trong 60,1 s (~26 khung/s); RSS 96 -> 97 MiB (tăng +1); `gpu_bytes_held` 4.626.304 B không đổi; cache glyph 99 -> 102; `SOAK OK` |
| `cargo test -p macon-engine --test hardening_repro2 --locked -- --include-ignored --test-threads=1 --nocapture qa_hr2_e1` (WARP, debug) | 23:37:12 | 5000 khung trong 21,7 s; RSS 265 (khung 0) -> 267 (khung 1000) -> 258 MiB (khung 1500 đến 4999, phẳng); `buffers_created` 20.000, `viewport_textures` 1, `gpu_bytes_held` 4.274.304 B không đổi; `ok` |
| `... qa_hr2_c3` (WARP, debug) | 23:42:35 | 322,3 s; RSS 264 (khung 0) -> 262 MiB (đến khung 3500, mẫu cuối của test; test không in RSS ở khung 3999); cache glyph tăng 85 -> 2866, bị chặn bởi giới hạn cache; `ok` |

`nvidia-smi memory.used` **không** lấy lại lần này nên không có số VRAM toàn máy trong tài liệu (cách lấy ở mục Công cụ).

Kết luận có bằng chứng: trong các lần chạy ngắn trên (60-322 s), RSS không tăng quá 2 MiB so với mức sau khởi động và bộ đếm tài nguyên engine phẳng. Chưa chứng minh gì về chạy hàng giờ, về VRAM thật của tiến trình, hay về các GPU khác.

## Soak cửa sổ 8 giờ trên Windows (2026-12-23 đến 2026-12-24, #284)

**ĐẠT** (`SOAK OK`, mã thoát 0). Một máy, một GPU: Windows 11, NVIDIA GeForce RTX 5060, Vulkan, màn hình 59 Hz, scale 1. Mã: `main` tại `f6b504e1`, **chưa phải commit phát hành đóng băng**; mã trong `crates/` đã đổi sau commit này (gồm `gpu/` và `platform/`), lượt này không phủ các thay đổi đó. Log của chương trình không ghi commit, GPU, backend hay tần số màn hình; bốn thông tin này theo ghi chép của người chạy.

```
soak_window --seconds 28800 --report 60 --max-fps 260
```

`--max-fps 260` lỏng hơn mức 75 khuyến nghị ở mục Công cụ cho màn 59-60 Hz. 480 mẫu báo cáo đều nằm trong 58,1-60,1 khung/s, nên ngưỡng 75 cũng không bị vượt.

Lái từ ngoài bằng script PowerShell (không nằm trong repo): gọi `SetWindowPos` 2 phút một lần (240 lần), lần lượt bốn cỡ 1280x800, 1000x700, 1600x900, 800x600, đặt cửa sổ luôn trên cùng (`HWND_TOPMOST`, không giành bàn phím) và giữ máy, màn hình thức bằng `SetThreadExecutionState`.

| Số đo | Kết quả |
|---|---|
| Thời lượng | 28.800 s |
| Lượt vẽ / khung đã present | 1.722.715 / 1.722.715 |
| `Resized` | 243 (gồm cả lúc mở cửa sổ) |
| `unpresented` / `retry` / `exhausted` / `gpu_error` | 0 / 0 / 0 / 0 ở mọi mẫu |
| `Diagnostics` | toàn 0 |
| `gpu_bytes_held` | 9.472.192 đến 20.992.192 B, đổi theo cỡ cửa sổ |
| Cache glyph | 102 (phút đầu) -> 117 (cuối) |
| RSS | phút đầu 197 MiB; sau khởi động (20 % thời gian đầu) 204; cuối (đo lúc thoát) 207; đỉnh quan sát 210; tăng +3 MiB, ngưỡng 32 |

RSS không tăng đều: lên khoảng 210 MiB giữa lượt rồi xuống 206-207 MiB. So với phút đầu, mức cuối cao hơn 10 MiB.

Từng dòng "Done when" của #284:

| Done when | Kết quả |
|---|---|
| Lượt 8 giờ có cửa sổ trên Windows với GPU thật, cửa sổ hiện suốt, có đổi cỡ | Đạt, có giới hạn: đủ 8 giờ, có đổi cỡ. "Hiện suốt" dựa vào cửa sổ luôn trên cùng và máy được giữ thức; trên Windows chương trình **không phát hiện được** cửa sổ bị che mà vẫn present |
| Khung tiếp tục được present, không panic hay treo, không lỗi GPU, bộ nhớ trong ngưỡng soak | Đạt: bảng trên; tệp stderr rỗng |
| Lượt chạy tự kiểm và trượt khi cửa sổ bị thu nhỏ hoặc ngừng present | Đạt theo mã (`minimized_fault`, `stall_fault` và luồng canh trong `examples/soak_window.rs`, có unit test); lượt này không kích hoạt đường nào. Thu nhỏ trên Windows: đã kiểm bằng script ngày 2026-12-24 (in `FAIL`, mã 1, Vulkan và DX12); Linux **chưa kiểm** |
| Kết quả ghi ở `docs/research/stress-long-run.md` | Đạt: mục này |

Về #283: mức tăng RSS ở đây thấp hơn lượt offscreen 8 giờ (86 MiB). Hai lượt khác đường vẽ, số khung và mã, nên **không kết luận #283 đã hết**.

## Thử `soak_window` trên Xvfb (home1, 2026-12-23)

Đây là lần **chạy thử** công cụ (90 s), không phải phép đo hiệu năng và không phải soak dài. home1 (Linux, llvmpipe LLVM 15.0.7), bản `--release`, `MACON_REQUIRE_GPU=1`, Xvfb 1600x1000x24 không có trình quản lý cửa sổ. home1 không cài sẵn Xvfb: lấy gói của distro bằng `apt-get download` + `dpkg -x` vào thư mục tạm (không cần root, không cài vào hệ thống), và sửa đường dẫn `/usr/bin/xkbcomp` gắn cứng trong bản Xvfb tạm đó. Số khung bị ảnh hưởng bởi tải của máy dùng chung. Bảng dưới chạy bằng bản **trước** khi siết tiêu chí đạt/trượt (chỉ tính khung đã present); bản sau đó (thêm trượt khi thu nhỏ hoặc ngừng trình khung) không chạy lại trên Xvfb; lượt trên cửa sổ thật ở mục trên.

| Lần chạy | Kết quả |
|---|---|
| `--seconds 90 --report 5` + script lái (31 lần đổi cỡ, 7 cặp unmap/map trong 75 s đầu) | 4.218 khung, 32 lần `Resized`; `unpresented`/`retry`/`exhausted`/`gpu_error` đều 0; `Diagnostics` toàn 0; `gpu_bytes_held` đổi theo cỡ cửa sổ (7.698.304 đến 21.726.304 B), không tăng dần; RSS sau khởi động 152 -> cuối 159 MiB (tăng +7, đỉnh 165); `SOAK OK`, mã 0 |
| `--seconds 15 --max-growth-mib -100000` | in `FAIL: RSS tăng ... quá ngưỡng`, mã 1 |
| `DISPLAY` không tồn tại | `Error::EventLoop`, mã 1 |

- 32 `Resized` = 1 lúc mở cửa sổ + 31 lần lái: đổi cỡ có tác dụng.
- Unmap/map **không** để lại dấu hiệu nào ở ứng dụng (`unpresented` = 0, khung vẫn chạy), nên đường thu nhỏ/che rồi khôi phục **chưa được kiểm**.
- RSS phụ thuộc cỡ cửa sổ: nên để việc lái kết thúc ở cùng cỡ với lúc lấy mốc, hoặc đọc cả chuỗi mẫu thay vì chỉ hiệu đầu/cuối.

Script lái đã dùng (chạy cùng `DISPLAY`, tham số là số giây lái):

```python
# Lái cửa sổ "Macon soak_window" trên X11 không có trình quản lý cửa sổ: đổi cỡ, unmap/map (giả lập thu nhỏ/khôi phục).
import ctypes as C
import ctypes.util
import sys
import time

x = C.CDLL(ctypes.util.find_library("X11") or "libX11.so.6")
P, W = C.c_void_p, C.c_ulong
x.XOpenDisplay.restype = P
x.XOpenDisplay.argtypes = [C.c_char_p]
x.XDefaultRootWindow.restype = W
x.XDefaultRootWindow.argtypes = [P]
x.XQueryTree.argtypes = [P, W, C.POINTER(W), C.POINTER(W), C.POINTER(C.POINTER(W)), C.POINTER(C.c_uint)]
x.XFetchName.argtypes = [P, W, C.POINTER(C.c_char_p)]
x.XResizeWindow.argtypes = [P, W, C.c_uint, C.c_uint]
x.XUnmapWindow.argtypes = [P, W]
x.XMapWindow.argtypes = [P, W]
x.XSync.argtypes = [P, C.c_int]
d = x.XOpenDisplay(None)
if not d:
    sys.exit("drive: khong mo duoc DISPLAY")


def find():
    root, parent, kids, n = W(), W(), C.POINTER(W)(), C.c_uint()
    x.XQueryTree(d, x.XDefaultRootWindow(d), C.byref(root), C.byref(parent), C.byref(kids), C.byref(n))
    for i in range(n.value):
        name = C.c_char_p()
        if x.XFetchName(d, kids[i], C.byref(name)) and name.value == b"Macon soak_window":
            return kids[i]
    return None


win = None
for _ in range(600):
    win = find()
    if win:
        break
    time.sleep(0.1)
if not win:
    sys.exit("drive: khong thay cua so")
sizes = [(900, 600), (1500, 950), (640, 400), (1280, 800)]
resizes = hides = 0
end = time.time() + float(sys.argv[1])
while time.time() < end:
    time.sleep(2)
    x.XResizeWindow(d, win, *sizes[resizes % len(sizes)])
    x.XSync(d, 0)
    resizes += 1
    if resizes % 4 == 0:
        x.XUnmapWindow(d, win)
        x.XSync(d, 0)
        time.sleep(2)
        x.XMapWindow(d, win)
        x.XSync(d, 0)
        hides += 1
print(f"drive: resize={resizes} unmap_map={hides}", flush=True)
```

Còn phải nghiệm thu (tiêu chí production 2):

- Lượt 8 giờ trên commit phát hành đóng băng chưa chạy (lượt đã đạt dùng `f6b504e1`, mục trên).
- Trên desktop Linux thật: kiểm rằng thu nhỏ làm `soak_window` in `FAIL` ngay (Windows đã kiểm ngày 2026-12-24).
- Thu nhỏ rồi khôi phục, kể cả ẩn quá 30 s (mức `MemoryPressure::Hidden`): phải kiểm riêng, không dùng `soak_window` (nó trượt khi thu nhỏ).
- Sleep/resume, đổi màn hình/DPI, mất surface hay device.

## Giới hạn

- Chỉ **một máy**: GPU NVIDIA RTX 5060 + WARP (Windows); lavapipe chạy ở CI nhưng không có số đo soak dài. **GPU Intel/AMD: BLOCKED** (không có phần cứng); macOS và Linux desktop thật: chưa chạy.
- RSS chỉ đo được trên Windows (`tasklist`) và Linux (`/proc/self/status`).
- `soak` chạy đường offscreen; đường cửa sổ có `soak_window`, mới có một lượt 8 giờ trên một máy Windows (mục trên).
- Không có VRAM theo tiến trình (xem trên); số `nvidia-smi` là toàn máy.
