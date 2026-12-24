//! Quyết định của `web.rs` về `<canvas>` của trang, tách ra để test được trên native (`web.rs` chỉ biên dịch cho `wasm32`).

/// Giá trị `touch-action` phải đặt lên canvas, biết giá trị đang khai trong thuộc tính `style` của nó (rỗng: chưa khai).
/// `None`: trang đã tự chọn.
pub(super) fn touch_action(inline: &str) -> Option<&'static str> {
    inline.is_empty().then_some("none")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_canvas_without_its_own_touch_action_takes_the_gestures() {
        assert_eq!(touch_action(""), Some("none"));
        assert_eq!(touch_action("pan-y"), None, "trang đã chọn");
    }
}
