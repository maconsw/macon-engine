//! Hai chỗ backend WebGPU của wgpu 31 khác native mà các kho tài nguyên phải biết (issue #490, #491): không chờ GPU được, và
//! thả một đối tượng không trả bộ nhớ của nó.
//!
//! Test native giả lập được cả hai bằng [`Emulated`]: `poll_checked` khi đó trả `CantWait` cho mọi lần chờ, như trình duyệt.

/// Luồng này đứng chờ GPU được không. Trên web thì không: `Device::poll(Wait)` luôn trả `CantWait`, và báo xong của GPU chỉ tới sau khi
/// mã của ứng dụng trả luồng cho trình duyệt.
pub(super) fn can_wait() -> bool {
    !is_web()
}

/// Trả bộ nhớ của `texture` ngay khi GPU xong các submit đã gửi. Gọi khi chủ của nó thả nó, và không lệnh nào **chưa gửi** còn dùng nó.
/// Tài nguyên của ứng dụng luôn đạt điều kiện đó trên web: cửa sổ vẽ và gửi khung trong một lời gọi (`Renderer::prepare_and_draw`), mã của
/// ứng dụng không chạy xen giữa. Ô pool: xem `Drop` của `GpuTarget`.
///
/// Chỉ làm trên web: `Drop` của đối tượng wgpu ở đó là hàm rỗng, không gọi `destroy` thì bộ nhớ nằm lại tới khi trình duyệt dọn rác.
/// Native: wgpu tự trả khi tay cầm cuối cùng mất.
pub(super) fn free_texture(texture: &wgpu::Texture) {
    if is_web() {
        texture.destroy();
    }
}

/// Như [`free_texture`], cho `buffer`.
pub(super) fn free_buffer(buffer: &wgpu::Buffer) {
    if is_web() {
        buffer.destroy();
    }
}

fn is_web() -> bool {
    #[cfg(test)]
    if EMULATED.get() {
        return true;
    }
    cfg!(target_arch = "wasm32")
}

#[cfg(test)]
std::thread_local! {
    static EMULATED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Còn sống thì luồng này theo luật của web (chỉ test).
#[cfg(all(test, not(target_arch = "wasm32")))]
struct Emulated;

#[cfg(all(test, not(target_arch = "wasm32")))]
impl Emulated {
    fn start() -> Self {
        EMULATED.set(true);
        Self
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
impl Drop for Emulated {
    fn drop(&mut self) {
        EMULATED.set(false);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
