//! Dựng bảng COLR v1 tuỳ ý cho test, rồi ghép vào `MaconTestColrV1Paint.ttf`. Mọi offset trong bảng paint tính từ đầu
//! paint chứa nó, nên một cây paint là một dãy byte ghép được; hai nhánh trỏ cùng một chỗ cho cây lớn theo cấp số nhân.

const BASE: &[u8] = include_bytes!("../../../tests/fonts/MaconTestColrV1Paint.ttf");
/// Glyph của U+E000, U+E001, U+E002 trong font gốc.
pub(in crate::text) const ROOT: u16 = 1;
pub(super) const OTHER: u16 = 4;
pub(super) const THIRD: u16 = 5;
/// Ô vuông 0..900 (glyph `l1`), không có paint.
pub(in crate::text) const BOX: u16 = 2;

/// Nội dung của bảng COLR.
#[derive(Default)]
pub(in crate::text) struct Table {
    /// Paint gốc theo glyph, xếp tăng dần.
    pub(in crate::text) glyphs: Vec<(u16, Vec<u8>)>,
    pub(in crate::text) layers: Vec<Vec<u8>>,
    /// Glyph có clip box 0..900.
    pub(in crate::text) clips: Vec<u16>,
}

fn off24(value: usize) -> [u8; 3] {
    let [_, bytes @ ..] = u32::try_from(value).unwrap().to_be_bytes();
    bytes
}

fn off32(value: usize) -> [u8; 4] {
    u32::try_from(value).unwrap().to_be_bytes()
}

/// `[format, offset tới con, tham số..., con]`: dạng chung của mọi paint có một con.
fn parent(format: u8, params: &[u8], child: &[u8]) -> Vec<u8> {
    [&[format][..], &off24(4 + params.len()), params, child].concat()
}

/// Màu 0 của bảng màu, alpha 1.
pub(in crate::text) fn solid() -> Vec<u8> {
    vec![2, 0, 0, 0x40, 0]
}

pub(super) fn var_solid() -> Vec<u8> {
    vec![3, 0, 0, 0x40, 0, 0xFF, 0xFF, 0xFF, 0xFF]
}

pub(in crate::text) fn glyph(id: u16, child: &[u8]) -> Vec<u8> {
    parent(10, &id.to_be_bytes(), child)
}

pub(super) fn colr_glyph(id: u16) -> Vec<u8> {
    [&[11][..], &id.to_be_bytes()].concat()
}

pub(in crate::text) fn layers(first: usize, count: u8) -> Vec<u8> {
    [&[1, count][..], &off32(first)].concat()
}

/// Mọi paint biến đổi có tham số nằm ngay trong nó (định dạng 14..=31), tham số bằng 0.
pub(super) fn simple_transform(format: u8, child: &[u8]) -> Vec<u8> {
    let own = [4, 4, 8, 2, 6, 2, 6, 4, 8][usize::from(format - 14) / 2];
    let mut params = vec![0; own];
    if format % 2 == 1 {
        params.extend([0xFF; 4]);
    }
    parent(format, &params, child)
}

/// Phóng `scale` rồi dời `(dx, dy)` đơn vị font.
pub(in crate::text) fn affine(scale: f32, (dx, dy): (i32, i32), child: &[u8]) -> Vec<u8> {
    let scale = (scale * 65536.0) as i32;
    let matrix = [scale, 0, 0, scale, dx << 16, dy << 16].map(i32::to_be_bytes);
    let params = [&off24(7)[..], matrix.as_flattened()].concat();
    parent(12, &params, child)
}

pub(super) fn var_affine(child: &[u8]) -> Vec<u8> {
    parent(13, &[&off24(7)[..], &[0; 24], &[0xFF; 4]].concat(), child)
}

/// Trộn src-over; nguồn là `source`, nền là `backdrop`.
pub(super) fn over(source: &[u8], backdrop: &[u8]) -> Vec<u8> {
    let head = [&[32][..], &off24(8), &[3], &off24(8 + source.len())].concat();
    [&head, source, backdrop].concat()
}

/// Trộn `child` với chính nó: hai nhánh trỏ cùng một chỗ.
pub(super) fn halves(child: &[u8]) -> Vec<u8> {
    [&[32][..], &off24(8), &[3], &off24(8), child].concat()
}

/// Gradient `format` (4..=9) có `stops` mốc màu, mốc cuối ở 1, các mốc khác ở 0.
pub(super) fn gradient(format: u8, stops: u16) -> Vec<u8> {
    let var = format % 2 == 1;
    let mut params = vec![0; if format >= 8 { 8 } else { 12 }];
    let mut line = vec![0];
    line.extend(stops.to_be_bytes());
    for i in 1..=stops {
        line.extend(if i == stops { [0x40, 0] } else { [0, 0] });
        line.extend([0, 0, 0x40, 0]);
        if var {
            line.extend([0xFF; 4]);
        }
    }
    if var {
        params.extend([0xFF; 4]);
    }
    parent(format, &params, &line)
}

/// Gradient thẳng từ x = 0 tới x = 900: màu 0 đặc sang màu 1 trong suốt hẳn.
pub(in crate::text) fn fade() -> Vec<u8> {
    // p0 = (0, 0), p1 = (900, 0), p2 = (0, 900).
    let points = [0_i16, 0, 900, 0, 0, 900].map(i16::to_be_bytes);
    // Mỗi mốc: vị trí (F2DOT14), màu, alpha (F2DOT14).
    let line = [0, 0, 2, 0, 0, 0, 0, 0x40, 0, 0x40, 0, 0, 1, 0, 0];
    parent(4, points.as_flattened(), &line)
}

/// Lặp `wrap` quanh `paint` `depth` lần.
pub(super) fn nest(depth: usize, paint: Vec<u8>, wrap: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
    (0..depth).fold(paint, |inner, _| wrap(&inner))
}

impl Table {
    /// Bảng chỉ có một glyph màu là [`ROOT`].
    pub(in crate::text) fn root(paint: Vec<u8>) -> Self {
        Self {
            glyphs: vec![(ROOT, paint)],
            ..Self::default()
        }
    }

    /// Bảng COLR đã đóng gói.
    pub(in crate::text) fn bytes(&self) -> Vec<u8> {
        let mut base = off32(self.glyphs.len()).to_vec();
        let mut paints: Vec<u8> = Vec::new();
        for (id, paint) in &self.glyphs {
            base.extend(id.to_be_bytes());
            base.extend(off32(4 + 6 * self.glyphs.len() + paints.len()));
            paints.extend(paint);
        }
        base.extend(paints);

        let mut list = off32(self.layers.len()).to_vec();
        let mut paints: Vec<u8> = Vec::new();
        for paint in &self.layers {
            list.extend(off32(4 + 4 * self.layers.len() + paints.len()));
            paints.extend(paint);
        }
        list.extend(paints);

        let mut clips = vec![1];
        clips.extend(off32(self.clips.len()));
        for id in &self.clips {
            clips.extend([id.to_be_bytes(), id.to_be_bytes()].as_flattened());
            clips.extend(off24(5 + 7 * self.clips.len()));
        }
        clips.push(1);
        clips.extend([0_i16, 0, 900, 900].map(i16::to_be_bytes).as_flattened());

        const HEADER: usize = 34;
        let mut colr = vec![0, 1];
        colr.extend([0; 12]);
        colr.extend(off32(HEADER));
        colr.extend(off32(HEADER + base.len()));
        colr.extend(off32(HEADER + base.len() + list.len()));
        colr.extend([0; 8]);
        [colr, base, list, clips].concat()
    }

    /// Font gốc với bảng COLR này.
    pub(in crate::text) fn font(&self) -> Vec<u8> {
        let mut font = BASE.to_vec();
        font.resize(font.len().next_multiple_of(4), 0);
        let (offset, colr) = (font.len(), self.bytes());
        let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
        let record = (0..tables)
            .map(|i| 12 + 16 * i)
            .find(|at| font[*at..].starts_with(b"COLR"))
            .unwrap();
        font[record + 8..record + 12].copy_from_slice(&off32(offset));
        font[record + 12..record + 16].copy_from_slice(&off32(colr.len()));
        font.extend(colr);
        font
    }
}

/// Lưới `side`×`side` ô nhỏ rời nhau phủ ô 0..900, mỗi ô một hình (3 nút): dáng của lá cờ nhiều chi tiết.
pub(in crate::text) fn mosaic(side: u8) -> Table {
    let cell = 900 / i32::from(side);
    let shape = glyph(BOX, &solid());
    let mut table = Table::default();
    for y in 0..i32::from(side) {
        for x in 0..i32::from(side) {
            table
                .layers
                .push(affine(0.01, (x * cell, y * cell), &shape));
        }
    }
    let shapes = table.layers.len();
    for row in 0..side {
        table
            .layers
            .push(layers(usize::from(row) * usize::from(side), side));
    }
    table.glyphs = vec![(ROOT, layers(shapes, side))];
    table
}

/// Hai cây hợp lệ sâu 64 mức mà số bước đi là khoảng 2^64: lớp trộn chia đôi, và `PaintGlyph` lồng nhau (skrifa đi
/// cây con của mỗi `PaintGlyph` lồng hai lần).
pub(in crate::text) fn exploding() -> [Table; 2] {
    let shape = glyph(BOX, &solid());
    [
        Table::root(nest(62, shape, halves)),
        Table::root(nest(63, solid(), |p| glyph(BOX, p))),
    ]
}
