# ISSUE-411: vùng an toàn (safe-area insets)

Đã có mã (Experimental), chưa kiểm trên điện thoại: cách kiểm ở `docs/SDK.md` mục 9, "Cần kiểm tay". Đường dẫn mã engine tính từ `crates/macon-engine/src/`. Điều nói về winit và android-activity đọc từ mã
`winit-0.30.13` và `android-activity-0.6.1`; chỗ nào chưa chạy trên máy thật thì ghi rõ.

## Quyết định

**Làm API, đánh dấu Experimental:** một giá trị đọc từ `Context`, một sự kiện khi đổi. Không `unsafe`, không thêm phụ thuộc.
Không chọn "chỉ ghi giới hạn", vì dữ liệu đã có sẵn qua hàm an toàn của winit trên cả Android và iOS, còn ứng dụng không có cách nào
khác để biết (kiểu `winit` không lộ ra ngoài).

```rust
// geometry.rs (cùng kiểu dáng với Point, Size, Rect)
/// Lề ở bốn cạnh (dp).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EdgeInsets { pub left: f32, pub top: f32, pub right: f32, pub bottom: f32 }
impl EdgeInsets {
    pub const ZERO: Self;
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self;
}

// runtime/context.rs
/// **Experimental.** Phần mỗi cạnh vùng client bị hệ thống che (thanh trạng thái, thanh điều hướng, tai thỏ).
pub fn safe_area_insets(&self) -> EdgeInsets;

// runtime/event.rs, enum PlatformEvent (đã #[non_exhaustive])
/// **Experimental.** Vùng an toàn đổi. Cùng giá trị với `Context::safe_area_insets`.
SafeAreaChanged { insets: EdgeInsets },
```

Hợp đồng:

1. Đơn vị dp, cùng hệ toạ độ với `Resized::size`. Mỗi lề hữu hạn và `>= 0`. Lề tính theo **cửa sổ**, không theo màn hình.
2. Engine **không** tự thu nhỏ vùng vẽ, không dịch toạ độ: nền vẫn vẽ tràn cả cửa sổ, ứng dụng tự chừa lề.
3. `Context` có giá trị đúng ngay từ `Resized` đầu tiên (nếu hệ thống đã báo). Sự kiện chỉ phát khi giá trị khác lần báo trước (mốc đầu
   là `ZERO`), và phát **sau** `Resized` nếu cả hai cùng đổi.
4. Sự kiện không tự xin khung: ứng dụng gọi `request_redraw`, như với các sự kiện khác.
5. Bàn phím ảo: **không hứa** (xem dưới). Không được dùng giá trị này để đoán bàn phím đang mở.

## Nền tảng cho biết gì

| Nền | Nguồn | Báo khi đổi |
|---|---|---|
| Android | `WindowExtAndroid::content_rect()` (`winit/src/platform/android.rs`): hàm an toàn, trả `Rect` pixel trong cửa sổ. `inner_size` = `outer_size` = cỡ native window, không trừ gì | android-activity phát `MainEvent::ContentRectChanged`, nhưng winit chỉ ghi `warn!("TODO…")` rồi bỏ |
| Android, `InsetsChanged` | Chỉ GameActivity phát; `NativeActivity` (engine đang dùng) không có. android-activity cũng không có hàm an toàn để đọc giá trị (`GameActivity_getWindowInsets` chỉ ở FFI) | winit cũng bỏ |
| iOS | `inner_position`/`inner_size` là vùng an toàn, `outer_position`/`outer_size` là cả cửa sổ (`winit/src/platform_impl/ios/window.rs`): lề là hiệu của hai hình | winit không có sự kiện riêng |
| Desktop | Không có | Luôn `ZERO` |
| Web | `env(safe-area-inset-*)` chỉ đọc được qua CSS | Luôn `ZERO`, xem dưới |

**Phát hiện thay đổi: đọc lại ở `about_to_wait`.** Trên Android, `ContentRectChanged` đánh thức vòng lặp và mỗi vòng của winit kết thúc bằng
`AboutToWait` (`single_iteration`), nên không cần hẹn giờ. iOS cũng phát `AboutToWait` ở cuối lượt chạy; việc đổi vùng an toàn luôn gây một
lượt như vậy là **chưa kiểm**. Mỗi lần đọc chỉ là vài lời gọi và nằm sau `MOBILE`, nên desktop không tốn gì.

**Đường khác đã loại:**
- JNI gọi `WindowInsets`: cần `unsafe` (`JavaVM::from_raw`) và thêm `jni` làm phụ thuộc trực tiếp.
- GameActivity: cần Gradle, và vẫn thiếu hàm an toàn.
- Tự trừ lề khỏi `Resized::size`: nền không tràn được dưới thanh hệ thống, và lệch với bề mặt và toạ độ chạm.

## Các trường hợp

- **Chưa có dữ liệu.** `content_rect` ban đầu là `(0, 0, 0, 0)`. Hình rỗng, hoặc cửa sổ cỡ 0 (đang treo), nghĩa là "chưa biết": giữ giá trị
  cũ. Nếu trừ thẳng thì lề bằng cả cửa sổ.
- **Đổi hướng.** Cỡ cửa sổ và `content_rect` cập nhật riêng, nên có lúc một cái cũ, một cái mới. Hình vượt cửa sổ quá 1 px thì coi là chưa
  khớp và giữ giá trị cũ tới lượt sau. Dung sai 1 px là cho iOS, nơi vị trí và cỡ làm tròn riêng; phần âm kẹp về 0. Màn hình gần vuông có
  thể lọt một giá trị sai trong một lượt, rồi tự đúng. Xoay 180° không đổi cỡ nên không có `Resized`, nhưng vẫn có `SafeAreaChanged`.
- **Tỷ lệ.** Chia pixel cho hệ số tỉ lệ hiện tại; tỷ lệ đổi thì lề dp có thể đổi và sự kiện được phát.
- **Treo và chạy lại.** Không đọc khi đang treo; đọc lại trong `WindowHost::measure`, trước `Resized` mà `suspend::resume` phát.
- **Bàn phím ảo.** Tài liệu của `ContentRectChanged` nói vùng nội dung có thể đổi khi bàn phím hiện hoặc ẩn, nên lề dưới ở Android **có
  thể gồm** bàn phím, và `content_rect` không cho tách ra. Vùng an toàn của iOS theo tài liệu Apple không gồm bàn phím (chưa kiểm).
  Engine không đoán bằng ngưỡng. API bàn phím riêng thuộc M7 của `changes/WP-MOBILE.md`.
- **Android 15 trở lên, `targetSdk` 35.** Hệ thống ép vẽ tràn viền; khi đó `content_rect` có thể bằng cả cửa sổ và lề ra 0. **Chưa kiểm**
  (máy đã thử là Android 13; phiên này không tra được web). Nếu đúng, ghi thành giới hạn và giữ `targetSdk` 34 cho tới khi có nguồn khác.
- **Web.** Trang chứa canvas tự đặt canvas trong vùng an toàn bằng CSS `padding: env(safe-area-inset-*)`. Engine không đọc hộ: canvas có
  thể chỉ chiếm một phần trang, nên giá trị của viewport không phải lề của canvas. Cần thì thêm sau, không đổi chữ ký.

## Việc phải làm

1. `geometry.rs`: `EdgeInsets`.
2. `runtime/event.rs`, `runtime/context.rs`: biến thể và hàm đọc; `Context` thêm trường `pub(crate)`, mặc định `ZERO`.
3. `platform/safe_area.rs` (mới): hàm thuần `insets(window_px, content_px, scale) -> Option<EdgeInsets>` (`None` là "chưa biết"), trạng thái
   `{ current, announced }`, và phần đọc theo nền (`cfg` Android, iOS). Không kiểu winit nào ra khỏi `platform`.
4. `platform/mod.rs`: đọc trước mỗi `Resized` (gồm `start` và `measure`); ở `about_to_wait` đọc lại rồi phát `SafeAreaChanged` nếu khác lần
   báo trước. Phát **trước** khi tính mốc ngủ, vì ứng dụng có thể hẹn giờ khi nhận nó.
5. `headless.rs`: `InputScript` nhận `SafeAreaChanged`, cập nhật giá trị của `Context` trước khi phát. Lề âm hoặc không hữu hạn trả
   `Error::InvalidEvent`. Không thêm trường vào `HeadlessConfig`: đặt sự kiện ở `Duration::ZERO` là đủ.
6. Tài liệu: `docs/SDK.md` (mục Android, headless, web; bỏ câu "chưa chạy trên thiết bị"), `docs/RELEASE_NOTES.md`, `docs/ARCHITECTURE.md`,
   M6 của `changes/WP-MOBILE.md`, sinh lại `docs/CODEMAP.*`. `Cargo.toml` và CI không đổi.

## Test

| Test | Bắt lỗi |
|---|---|
| Hàm thuần: máy trong issue, dọc và ngang, tỷ lệ 2,75 | sai cạnh, quên chia tỷ lệ |
| Hình rỗng, cửa sổ 0, hình vượt cửa sổ (xoay, cả hai thứ tự) trả `None`; vượt 1 px thì kẹp về 0 | lề bằng cả cửa sổ; iOS kẹt ở giá trị cũ |
| Trạng thái: không đổi thì không phát; đổi rồi `None` thì giữ; xoay 180° phát đúng một lần | phát lặp mỗi vòng |
| Thứ tự: `Resized` rồi `SafeAreaChanged`; `Context` trong `Resized` đã là giá trị mới | bố cục hai lần với số cũ |
| Headless: `Context` khớp sự kiện, giữ nguyên ở các sự kiện sau; mặc định `ZERO`; từ chối NaN và số âm | kịch bản khác đường cửa sổ |
| Desktop: `MOBILE` là `false` thì không đọc, luôn `ZERO` | đổi hành vi desktop |
| `cargo check` Android, iOS, wasm (job sẵn có) | lỗi ở nhánh `cfg` |

Kiểm tay để đóng issue: máy Android 13 của issue, dọc, ngang, xoay 180°, về màn hình chính rồi quay lại, mở bàn phím (ghi lề dưới). Ghi
thêm kết quả trên Android 15 với `targetSdk` 35. iOS kiểm ở M5 khi có máy; trước đó tài liệu ghi "iOS chưa kiểm".

## ADR

Không trái ADR nào trong ba ADR được hỏi, nên không cần sửa ADR:
- **0009** (engine không phụ thuộc UI; văn bản không có trong repo, chỉ biết qua `deny.toml` và `check_boundaries.py`): engine chỉ đưa bốn số,
  không biết bố cục hay widget.
- **0014** mục 9.6: không đụng bề mặt hay device; chỉ thêm một lần đọc khi chạy lại.
- **0018** QĐ-13: API mới phải thuộc một nhóm; đây là nhóm **đồng bộ** (đọc giá trị đã lưu), web trả `ZERO`. Mục 3: không thêm API bị cấm.

Chủ dự án nên biết: đây là API công khai mới (M6 ghi "cần duyệt"). Quyết theo uỷ quyền ngày 2026-12-24; còn Experimental nên đổi được.

## macon-ui cần gì

- Lưu lề từ `ctx.safe_area_insets()` ở `Resized` và `SafeAreaChanged`; khi đổi thì bố cục lại và `request_redraw`.
- Mặc định đặt nội dung gốc trong vùng an toàn, nền vẽ tràn; cho widget chọn tràn viền (ảnh nền, danh sách cuộn, thanh dưới).
- Lớp nổi (menu, hộp thoại) cũng tránh lề; vùng an toàn lồng nhau không cộng lề hai lần. Test bằng `InputScript` với `SafeAreaChanged`. Việc này nằm ở repo macon-ui và chờ engine có API.
