//! Luật xin khung khi cửa sổ chạy `RedrawMode::OnDemand`: hình đổi thì xin một khung, đứng yên thì không xin.

/// Nhớ trạng thái đã vẽ để quyết có cần khung mới không.
///
/// `S` là mọi thứ quyết hình đang thấy: camera (`View`), vật đang chọn, cỡ ô. `S` phải bằng chính nó: có NaN bên trong
/// thì cửa sổ xin khung mãi.
#[derive(Debug, Clone)]
pub struct Redraw<S> {
    drawn: Option<S>,
    requested: bool,
}

impl<S: PartialEq> Redraw<S> {
    /// Chưa vẽ khung nào.
    pub fn new() -> Self {
        Self {
            drawn: None,
            requested: false,
        }
    }

    /// Hỏi sau mỗi sự kiện, với trạng thái mới nhất. `true` thì gọi `request_redraw`. Đã xin mà khung chưa tới thì trả
    /// `false`: khung đó sẽ vẽ trạng thái mới nhất.
    #[must_use]
    pub fn wants_frame(&mut self, now: &S) -> bool {
        if self.requested || self.drawn.as_ref() == Some(now) {
            return false;
        }
        self.requested = true;
        true
    }

    /// Vừa vẽ một khung với `state`, dù khung do ứng dụng hay hệ điều hành xin.
    pub fn drawn(&mut self, state: S) {
        self.drawn = Some(state);
        self.requested = false;
    }

    /// Hình trên màn hình không còn đúng dù trạng thái không đổi (mất thiết bị, lưới tạo lại). Khung đang chờ cũng bị coi
    /// là mất, nên lần hỏi sau sẽ xin lại.
    pub fn invalidate(&mut self) {
        self.drawn = None;
        self.requested = false;
    }
}
