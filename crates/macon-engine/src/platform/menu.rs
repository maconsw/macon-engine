//! Mở menu hệ thống NGOÀI handler sự kiện của winit (issue #297).
//!
//! Trên Windows `show_window_menu` gọi `TrackPopupMenu`, hàm này chạy vòng lặp riêng và chỉ trả về khi menu đóng. Gọi nó
//! ngay trong handler thì winit xếp đệm mọi sự kiện, kể cả lời đánh thức của chuông hẹn giờ, tới khi menu đóng. Vì vậy
//! lời xin menu được giữ ở đây và mở từ móc thông điệp của vòng lặp (`with_msg_hook`), nơi handler đang rảnh.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Weak};

use winit::dpi::PhysicalSize;
#[cfg(windows)]
use winit::event_loop::EventLoopBuilder;
use winit::window::ResizeDirection;
#[cfg(windows)]
use winit::window::Window;

use super::window_frame::FrameWindow;
use crate::geometry::Point;
use crate::runtime::scheduler::Waker;

/// Lời xin mở menu đang chờ, dùng chung giữa vòng lặp và móc thông điệp.
pub(super) struct MenuQueue<W> {
    shared: Rc<Shared<W>>,
}

struct Shared<W> {
    waker: OnceCell<Box<dyn Waker>>,
    pending: RefCell<Option<(Weak<W>, Point)>>,
    open: Cell<bool>,
}

impl<W> Clone for MenuQueue<W> {
    fn clone(&self) -> Self {
        Self {
            shared: Rc::clone(&self.shared),
        }
    }
}

impl<W> Default for MenuQueue<W> {
    fn default() -> Self {
        Self {
            shared: Rc::new(Shared {
                waker: OnceCell::new(),
                pending: RefCell::new(None),
                open: Cell::new(false),
            }),
        }
    }
}

impl<W: FrameWindow> MenuQueue<W> {
    /// Từ đây lời xin được hoãn; `waker` làm vòng lặp nhận một thông điệp để móc chạy. Không nối thì menu mở ngay.
    pub(super) fn connect(&self, waker: Box<dyn Waker>) {
        let _ = self.shared.waker.set(waker);
    }

    /// `window`, với `show_menu` đi qua hàng chờ này.
    pub(super) fn window<'a>(&'a self, window: &'a Arc<W>) -> MenuWindow<'a, W> {
        MenuWindow { menu: self, window }
    }

    pub(super) fn is_pending(&self) -> bool {
        self.shared.pending.borrow().is_some()
    }

    /// Bỏ lời xin đang chờ.
    pub(super) fn cancel(&self) {
        self.shared.pending.take();
    }

    /// Bỏ lời xin mà móc thông điệp chưa mở. Gọi ở đầu mỗi `user_event`: vòng lặp ngoài luôn chạy móc trước khi chuyển
    /// thông điệp, nên lời xin còn chờ ở đây nghĩa là Windows đang chạy vòng lặp riêng (menu Alt+Space, kéo cửa sổ).
    /// Giữ lại thì menu bật ra sau khi vòng lặp ấy kết thúc (issue #330).
    pub(super) fn drop_stale(&self) {
        self.cancel();
    }

    /// Mở menu đang chờ. Chỉ gọi ở NGOÀI handler sự kiện.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(super) fn show_pending(&self) {
        self.show_with(|window, position| window.show_menu(position));
    }

    /// Lấy lời xin đang chờ và mở bằng `show`; `show` chỉ trả về khi menu đóng.
    fn show_with(&self, show: impl FnOnce(&W, Point)) {
        // Không giữ khoá `RefCell` khi gọi `show`: ứng dụng chạy trong lúc menu mở.
        let request = self.shared.pending.take();
        let Some((window, position)) = request else {
            return;
        };
        let Some(window) = window.upgrade() else {
            return;
        };
        self.shared.open.set(true);
        show(&window, position);
        self.shared.open.set(false);
    }

    fn request(&self, window: &Arc<W>, position: Point) {
        let Some(waker) = self.shared.waker.get() else {
            window.show_menu(position);
            return;
        };
        // Đang mở một menu: bỏ, nếu không thì hẹn giờ xin menu sẽ làm nó mở lại ngay khi vừa đóng.
        if self.shared.open.get() {
            return;
        }
        *self.shared.pending.borrow_mut() = Some((Arc::downgrade(window), position));
        // Vòng lặp đã đóng thì không còn gì để mở.
        waker.wake();
    }
}

#[cfg(windows)]
impl MenuQueue<Window> {
    /// Gắn móc thông điệp: menu đang chờ mở trước khi thông điệp kế tiếp của vòng lặp được chuyển đi.
    pub(super) fn hook(&self, builder: &mut EventLoopBuilder<()>) {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        let menu = self.clone();
        builder.with_msg_hook(move |_message| {
            menu.show_pending();
            // Winit vẫn xử lý thông điệp như thường.
            false
        });
    }
}

/// Cửa sổ có menu hoãn; mọi việc khác chuyển thẳng cho cửa sổ.
pub(super) struct MenuWindow<'a, W> {
    menu: &'a MenuQueue<W>,
    window: &'a Arc<W>,
}

impl<W: FrameWindow> FrameWindow for MenuWindow<'_, W> {
    fn drag(&self) -> bool {
        self.window.drag()
    }

    fn drag_resize(&self, direction: ResizeDirection) {
        self.window.drag_resize(direction);
    }

    fn minimize(&self) {
        self.window.minimize();
    }

    fn set_maximized(&self, maximized: bool) {
        self.window.set_maximized(maximized);
    }

    fn is_maximized(&self) -> bool {
        self.window.is_maximized()
    }

    fn is_minimized(&self) -> bool {
        self.window.is_minimized()
    }

    fn inner_size(&self) -> PhysicalSize<u32> {
        self.window.inner_size()
    }

    fn show_menu(&self, position: Point) {
        self.menu.request(self.window, position);
    }

    fn leave_modal(&self) {
        self.window.leave_modal();
    }
}

#[cfg(test)]
// `FakeWindow` ghi lời gọi bằng `RefCell`; `Arc` chỉ để giống `Arc<Window>` của đường cửa sổ.
#[allow(clippy::arc_with_non_send_sync)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::super::window_frame::tests::{FakeWindow, windows_custom};
    use super::*;
    use crate::runtime::window::WindowCommand;

    struct Bell(Arc<AtomicU32>);

    impl Waker for Bell {
        fn wake(&self) -> bool {
            self.0.fetch_add(1, Ordering::SeqCst);
            true
        }
    }

    type Fixture = (MenuQueue<FakeWindow>, Arc<FakeWindow>, Arc<AtomicU32>);

    fn deferred() -> Fixture {
        let menu = MenuQueue::default();
        let rings = Arc::new(AtomicU32::new(0));
        menu.connect(Box::new(Bell(Arc::clone(&rings))));
        (menu, Arc::new(FakeWindow::default()), rings)
    }

    fn ask(menu: &MenuQueue<FakeWindow>, window: &Arc<FakeWindow>, x: f32) {
        let command = WindowCommand::show_menu(Point::new(x, 4.0));
        windows_custom().run(&menu.window(window), command);
    }

    #[test]
    fn the_menu_waits_until_the_event_handler_has_returned() {
        let (menu, window, rings) = deferred();
        ask(&menu, &window, 3.0);
        assert!(window.take().is_empty(), "menu mở ngay trong handler");
        assert!(menu.is_pending());
        assert_eq!(rings.load(Ordering::SeqCst), 1);

        menu.show_pending();
        assert_eq!(window.take(), ["menu 3 4"]);
        menu.show_pending();
        assert!(window.take().is_empty());
    }

    #[test]
    fn the_last_request_wins() {
        let (menu, window, _) = deferred();
        ask(&menu, &window, 3.0);
        ask(&menu, &window, 5.0);
        menu.show_pending();
        assert_eq!(window.take(), ["menu 5 4"]);
    }

    #[test]
    fn a_cancelled_request_opens_nothing() {
        let (menu, window, _) = deferred();
        ask(&menu, &window, 3.0);
        menu.cancel();
        menu.show_pending();
        assert!(window.take().is_empty());
    }

    #[test]
    fn a_request_made_while_the_menu_is_open_is_dropped() {
        let (menu, window, rings) = deferred();
        ask(&menu, &window, 3.0);
        // Ứng dụng xin menu từ một hẹn giờ trong lúc menu đang mở.
        menu.show_with(|_, _| ask(&menu, &window, 5.0));
        assert!(!menu.is_pending());
        assert_eq!(rings.load(Ordering::SeqCst), 1);
        // Menu đóng rồi thì xin lại được.
        ask(&menu, &window, 7.0);
        menu.show_pending();
        assert_eq!(window.take(), ["menu 7 4"]);
    }

    #[test]
    fn without_a_waker_the_menu_opens_at_once() {
        let menu = MenuQueue::default();
        let window = Arc::new(FakeWindow::default());
        ask(&menu, &window, 3.0);
        assert_eq!(window.take(), ["menu 3 4"]);
        assert!(!menu.is_pending());
    }
}
