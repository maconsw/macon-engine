//! Phần thuần của ứng dụng mẫu xem mô hình (`examples/model_viewer/`): đọc `.glb`, camera xoay quanh vật, bấm chọn, luật xin khung.
//! Không cần GPU. Nằm ở `tests/` vì `cargo test --workspace` chỉ biên dịch ví dụ, không chạy test trong đó.

#[path = "../examples/model_viewer/mod.rs"]
mod viewer;

#[path = "model_viewer/glb.rs"]
mod glb;
#[path = "model_viewer/orbit.rs"]
mod orbit;
#[path = "model_viewer/pick.rs"]
mod pick;
#[path = "model_viewer/redraw.rs"]
mod redraw;

/// Bộ sinh số giả ngẫu nhiên có hạt cố định (xorshift64*).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 33) as usize % n
    }

    /// Số trong `[lo, hi)`.
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * ((self.next() >> 40) as f32 / (1u64 << 24) as f32)
    }
}
