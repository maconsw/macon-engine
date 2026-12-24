# WP-MOBILE: Android và iOS

Nhánh `feat/wp-mobile` (từ `feat/target-check`). Chủ dự án cho viết trước, merge sau. Đường dẫn tính từ `crates/macon-engine/src/`.

**Trạng thái (2026-12-24): Android đã chạy thử trên một điện thoại (arm64, Android 13) với bản vá font cục bộ của issue #410; bản vá trong repo chưa chạy lại trên máy thật. iOS chưa chạy.** Mọi điều nói về Android và iOS
dưới đây đọc từ mã winit 0.30.13, android-activity 0.6.1, wgpu 31.0.1; phần logic tách ra được thì có test trên host.

`cargo check -p macon-engine --locked --target <target>` trên home1 (2026-12-23; target Rust đã có sẵn ở đó):

| Target | Kết quả |
|---|---|
| `aarch64-apple-ios` | Biên dịch được, mã engine không có cảnh báo. Chưa link: cần Xcode |
| `aarch64-linux-android` | Trước M1, M2: không biên dịch được (`arboard` không có nền Android, `android-activity` thiếu feature). Sau M1, M2 (nhánh `feat/android-entry`): `check` (cả `--all-targets`), `clippy` và `doc` của crate sạch với `-D warnings`. **Chưa link**: không có NDK, SDK |
| `wasm32-unknown-unknown` | Biên dịch được với `-D warnings` |

`cargo check` không link, nên chưa biết thư viện `cdylib` có dựng được bằng NDK hay không. Chưa target nào ở trên chạy test.

## 1. Đã có

| Việc | Ở đâu | Kiểm bằng |
|---|---|---|
| Clipboard là stub `Unavailable` trên Android, iOS | `platform/clipboard.rs` | biên dịch |
| Treo: không xin khung, không vẽ liên tục, giữ lời xin tới lúc chạy lại, tính là ẩn (`MemoryPressure::Hidden` sau 30 giây); chịu được sự kiện báo lặp | `LoopState::set_suspended` | test host |
| Android: thả bề mặt ngay trong `suspended`, giữ device, atlas, texture | `suspend::suspend` (`platform/suspend.rs`), `Renderer::release_surface` | test host với vòng lặp giả (thứ tự các bước); điểm nối với winit bằng quét nguồn |
| Chạy lại: tạo bề mặt mới từ cùng cửa sổ, kiểm nó còn nhận định dạng và alpha mode đang dùng, cấu hình, phát `Resized` với cỡ và hệ số tỉ lệ mới, xin một khung | `suspend::resume` (`platform/suspend.rs`), `Renderer::restore_surface` | như trên |
| Treo và tự phục hồi GPU (#310): đang treo thì không thay bộ vẽ và không đặt mốc thức nào; chạy lại thì lịch thử đi tiếp, thời gian treo không tính; đã thôi thử thì thử thêm đúng một lần, kể cả khi focus tới sau. GPU mất trong lúc treo được phục hồi khi chạy lại, và không tính vào giới hạn ba lần trong 5 phút (issue #316) | `GpuRecovery::suspend`, `GpuRecovery::resume`, `serve_gpu` (`platform/gpu_slot.rs`) | test host với bộ vẽ giả và đồng hồ ảo; điểm nối bằng quét nguồn |
| Ngón chạm đầu tiên thành con trỏ và nút chính; ngón khác bị bỏ qua | `platform/touch.rs` | test host |
| Cửa sổ không xin cỡ (iOS mở cửa sổ đúng cỡ được xin, nhỏ hơn màn hình) | `initial_size` | test host |
| iOS: cỡ vẽ là cả cửa sổ, không phải vùng an toàn, để khớp với `Resized`, bề mặt và toạ độ chạm | `FrameWindow::inner_size` | đọc mã, chưa kiểm |

Desktop không đổi hành vi: winit không phát `suspended` ở đó, và cảm ứng, cỡ cửa sổ, việc thả bề mặt đều nằm sau `cfg!` di động. Từ
issue #242, chạm thành con trỏ cũng bật trên Windows (`changes/ISSUE-242.md`).

## 2. Quyết định đã chọn

- **iOS không thả bề mặt.** winit phát `suspended` khi ứng dụng chỉ mất trạng thái active (vd. kéo Trung tâm điều khiển); cửa sổ và layer
  vẫn còn. Engine chỉ ngừng vẽ.
- **Không chờ GPU riêng lúc treo.** ADR 0014 mục 9.6 đòi chờ submit cuối. Trên Vulkan, thả một bề mặt đã cấu hình đã gọi
  `vkDeviceWaitIdle` (`wgpu-hal/src/vulkan/swapchain/native.rs`).
- **Bề mặt không tạo lại được, hoặc đổi định dạng, khi chạy lại thì thay cả bộ vẽ** (đường tự phục hồi của ADR 0014 mục 9.13): ứng dụng nhận
  `Resized`, một `Frame(GpuError(Error::Surface(..)))`, rồi `GpuRestored` hoặc `GpuUnavailable`, và phải nạp lại texture. Mục 9.6 muốn chỉ dựng lại
  phần phụ thuộc định dạng để giữ texture: làm nếu gặp thiết bị cần nó.
- **Bề mặt hỏng ngay trước khi treo** (cửa sổ gốc đang bị huỷ) không thay bộ vẽ nếu bề mặt mới dùng được: texture được giữ.
- **Lần chạm bị huỷ** phát `PointerLeft` TRƯỚC lần nhả, khác một lần bấm (nhả rồi mới rời). macon-ui phải coi lần nhả tới sau
  `PointerLeft` là không bấm: chưa kiểm phía macon-ui.
- **Vuốt không thành `Scroll`.** Ứng dụng nhận kéo chuột. Cuộn quán tính, chụm và nhiều ngón cần API riêng.

## 3. Còn thiếu

| Mã | Việc | Cần gì |
|---|---|---|
| M1 | **Xong phần mã** (`feat/android-entry`): `android-native-activity` chỉ cho target Android; `platform::android::run`, re-export `AndroidApp` (Experimental). `Cargo.lock`, `deny.toml` không đổi | Chưa link, chưa chạy: M4 |
| M2 | **Xong** (`feat/android-entry`): `arboard` không còn là phụ thuộc trên Android và iOS | |
| M3 | **Xong** (`ci/mobile-targets`, issue #323): job `mobile` chạy `cargo check` (cả `--tests`) cho `aarch64-linux-android` và `aarch64-apple-ios` với `-D warnings`. Chỉ biên dịch, không link | |
| M4 | Ứng dụng mẫu Android; thử treo, chạy lại, xoay màn hình, chạm, đổi mật độ | M1, M2, công cụ A, giả lập hoặc máy |
| M5 | Ứng dụng mẫu iOS; thử như M4, và vùng an toàn | Máy Mac, công cụ B, simulator hoặc máy |
| M6 | Báo ứng dụng khi bị treo và chạy lại (để lưu dữ liệu). Vùng an toàn (tai thỏ, thanh hệ thống): **xong phần mã**, Experimental (`changes/ISSUE-411.md`), chưa kiểm trên máy | Duyệt API công khai mới; máy Android để kiểm vùng an toàn |
| M7 | Bàn phím ảo, IME, nút Back | M4, M5 |

NativeActivity (M1) không cần Java hay Kotlin, nhưng IME hạn chế. GameActivity hỗ trợ chữ tốt hơn và cần Gradle. Đề xuất: NativeActivity cho
M1 và M4, xem lại ở M7.

## 4. Công cụ cần chủ dự án cho phép

**Chưa cài gì.** Phiên bản NDK, SDK, cargo-ndk và Xcode dưới đây là đề xuất, chưa đối chiếu với trang chính thức (phiên này không có quyền tra
web): kiểm lại trước khi cài.

**A. Android** (Windows, Linux hoặc macOS):

| Công cụ | Phiên bản đề xuất | Lệnh |
|---|---|---|
| Rust target cho máy và giả lập | theo toolchain `stable` của repo | `rustup target add aarch64-linux-android x86_64-linux-android` |
| JDK, cho `sdkmanager` | 17 | `winget install EclipseAdoptium.Temurin.17.JDK` |
| Android command-line tools | bản mới nhất | tải từ developer.android.com, giải nén vào `$ANDROID_HOME/cmdline-tools/latest` |
| NDK | r27 LTS (27.2.12479018) | `sdkmanager "ndk;27.2.12479018"` |
| SDK và adb | API 35 | `sdkmanager "platform-tools" "platforms;android-35" "build-tools;35.0.0"` |
| Giả lập | API 35, x86_64 | `sdkmanager "emulator" "system-images;android-35;google_apis;x86_64"` |
| cargo-ndk | 3.5.4 | `cargo install cargo-ndk --version 3.5.4 --locked` |

`sdkmanager` đòi chấp nhận giấy phép của Google: chủ dự án tự chạy `sdkmanager --licenses`.

**B. iOS** (chỉ macOS):

| Công cụ | Phiên bản đề xuất | Lệnh |
|---|---|---|
| Xcode | 16 trở lên; nộp App Store có thể đòi bản mới hơn | App Store, rồi `sudo xcodebuild -license accept` |
| iOS Simulator | đi theo Xcode | `xcodebuild -downloadPlatform iOS` |
| Rust target cho máy và simulator | theo toolchain `stable` của repo | `rustup target add aarch64-apple-ios aarch64-apple-ios-sim` |

Chạy trên iPhone thật cần Apple ID để ký; phát hành cần tài khoản Apple Developer trả phí.

## 5. Phải thử đầu tiên khi có thiết bị

1. Android: về màn hình chính rồi quay lại nhiều lần, cả khi đang vẽ liên tục. Không crash, khung đầu đúng, chữ và texture còn nguyên.
2. Android: định dạng và alpha mode của bề mặt mới có giống bề mặt cũ không.
3. Xoay màn hình, đổi cỡ hiển thị khi ứng dụng đang nền: `Resized` sau khi quay lại mang cỡ và hệ số tỉ lệ mới.
4. iOS: chạm đúng vị trí trên máy có tai thỏ; hình không bị kéo giãn.
5. Chuyển ứng dụng khi đang giữ ngón: không nút nào bị bấm hay kẹt ở trạng thái nhấn.
6. Android, font (issue #410): ứng dụng khởi động; ba họ generic vẽ đúng tiếng Việt và `0xFF`.
7. Android, chi phí font, bản release:
   - Bộ nhớ: sau khung đầu chạy `adb shell dumpsys meminfo <tên gói>`, ghi `TOTAL PSS` và dòng `.ttf mmap`. Rồi hiện một ký tự không font nào có (U+10FFFD) để buộc thử mọi font, đo lại.
   - Thời gian: ghi giờ trước và sau `TextSystem::new()`.
   - Tổng kích thước tệp: `TextSystem::stats().system_font_bytes` (byte trên đĩa, không phải RAM).
   - Nếu lần đo sau tăng nhiều: đề xuất danh sách dự phòng theo hệ chữ cho Android (cosmic-text để trống trên Android nên phải thử lần lượt từng font), làm ở PR riêng.
8. iOS, font: engine tự nạp `/System/Library/Fonts` (vì `fontdb` 0.23 không đọc nó trên iOS) và đặt generic như Android; CHƯA CHẠY trên iOS. Kiểm: `TextSystem::new()` không lỗi, ba họ generic đúng tên (Helvetica Neue, Times New Roman, Menlo), tiếng Việt và chữ CJK hiện đúng (cosmic-text dùng danh sách dự phòng Unix trên iOS). Simulator có thể đọc font của máy Mac, nên cần máy thật.
