//! Kiểu hình học theo đơn vị logic (dp).

/// Điểm trong không gian logic (dp).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    /// Hoành độ (dp).
    pub x: f32,
    /// Tung độ (dp).
    pub y: f32,
}

/// Kích thước trong không gian logic (dp).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    /// Chiều rộng (dp).
    pub width: f32,
    /// Chiều cao (dp).
    pub height: f32,
}

/// Hình chữ nhật theo góc trên-trái và kích thước (dp).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// Góc trên-trái.
    pub origin: Point,
    /// Kích thước.
    pub size: Size,
}

/// Lề ở bốn cạnh (dp).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EdgeInsets {
    /// Lề trái (dp).
    pub left: f32,
    /// Lề trên (dp).
    pub top: f32,
    /// Lề phải (dp).
    pub right: f32,
    /// Lề dưới (dp).
    pub bottom: f32,
}

impl Point {
    /// Tạo điểm.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl Size {
    /// Tạo kích thước.
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

impl Rect {
    /// Tạo hình chữ nhật.
    pub const fn new(origin: Point, size: Size) -> Self {
        Self { origin, size }
    }

    /// Điểm có nằm trong hình chữ nhật không (cạnh trên/trái tính, cạnh dưới/phải không).
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.origin.x
            && p.y >= self.origin.y
            && p.x < self.origin.x + self.size.width
            && p.y < self.origin.y + self.size.height
    }
}

impl EdgeInsets {
    /// Không có lề nào.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    /// Tạo lề theo thứ tự trái, trên, phải, dưới.
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// Màu RGBA, mỗi kênh trong [0, 1], không gian sRGB (renderer tự chuyển sang tuyến tính).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    /// Đỏ.
    pub r: f32,
    /// Lục.
    pub g: f32,
    /// Lam.
    pub b: f32,
    /// Độ đục (1 = đục hoàn toàn).
    pub a: f32,
}

impl Color {
    /// Đen đục.
    pub const BLACK: Self = Self::rgb(0.0, 0.0, 0.0);
    /// Trắng đục.
    pub const WHITE: Self = Self::rgb(1.0, 1.0, 1.0);

    /// Tạo màu với alpha.
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Tạo màu đục (alpha = 1).
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_edges() {
        let r = Rect::new(Point::new(10.0, 10.0), Size::new(20.0, 10.0));
        assert!(r.contains(Point::new(10.0, 10.0)));
        assert!(r.contains(Point::new(29.9, 19.9)));
        assert!(!r.contains(Point::new(30.0, 15.0)));
        assert!(!r.contains(Point::new(9.9, 15.0)));
    }

    #[test]
    fn rgb_is_opaque() {
        assert_eq!(Color::rgb(0.1, 0.2, 0.3).a, 1.0);
    }
}
