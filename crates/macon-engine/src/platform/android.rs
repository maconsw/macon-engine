//! Điểm vào trên Android (**Experimental**, changes/WP-MOBILE.md M1): winit đòi `AndroidApp` để tạo vòng lặp sự kiện.
//! Chỉ biên dịch cho Android. CI chỉ kiểm biên dịch (`changes/WP-MOBILE.md`).

use winit::event_loop::EventLoop;
use winit::platform::android::EventLoopBuilderExtAndroid;

use crate::error::Error;
use crate::runtime::event::{App, WindowConfig};

/// **Experimental.** Kiểu mà `android_main` nhận, của crate `android-activity` bản winit đang dùng; đổi bản winit có thể
/// đổi kiểu này.
pub use winit::platform::android::activity::AndroidApp;

/// **Experimental.** Như [`platform::run`](super::run), cho Android: mở cửa sổ của `NativeActivity` và chạy vòng lặp tới
/// khi `App` gọi `exit` (hoặc engine dừng vì lỗi). Android không gửi `CloseRequested`, và winit 0.30 bỏ qua việc huỷ
/// `Activity`: xem `docs/SDK.md`, mục Android, về `configChanges` và cách thoát. Gọi từ `android_main`, hàm mà ứng dụng
/// (thư viện `cdylib`) xuất ra:
///
/// ```ignore
/// #[unsafe(no_mangle)]
/// fn android_main(android_app: AndroidApp) {
///     let config = WindowConfig::new("app", Size::new(360.0, 640.0));
///     if let Err(error) = macon_engine::platform::android::run(android_app, config, MyApp) {
///         // ghi `error` vào log của ứng dụng
///     }
/// }
/// ```
///
/// Lỗi trả về như `platform::run`. Clipboard là `Unavailable`; IME và nút Back chưa làm.
pub fn run(android_app: AndroidApp, config: WindowConfig, app: impl App) -> Result<(), Error> {
    let mut builder = EventLoop::builder();
    builder.with_android_app(android_app);
    super::run_on(builder, config, app)
}
