//! Dựng font `glyf` nhỏ cho test: thay các bảng glyph của `MaconTestColrV0.ttf` bằng glyph dựng tay. Font gốc không
//! có `fpgm`/`prep`, nên hinting mặc định là bộ tự động (nó vẽ thêm glyph mẫu của hệ chữ). [`Font::cff`] đổi nét sang CFF.

const BASE: &[u8] = include_bytes!("../../../tests/fonts/MaconTestColrV0.ttf");

/// Ô vuông 0..900; glyph 0 luôn rỗng.
pub(super) const BOX: u16 = 1;

#[derive(Clone, Default)]
pub(super) struct Font {
    /// Dữ liệu `glyf` theo glyph.
    pub(super) glyphs: Vec<Vec<u8>>,
    /// Ký tự tới glyph.
    pub(super) chars: Vec<(char, u16)>,
    /// Bảng thêm vào, hoặc thay bảng cùng tên.
    pub(super) tables: Vec<([u8; 4], Vec<u8>)>,
}

fn be16(data: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([data[at], data[at + 1]])
}

fn be32(data: &[u8], at: usize) -> usize {
    u32::from_be_bytes(data[at..at + 4].try_into().unwrap()) as usize
}

fn u32s(values: &[usize]) -> Vec<u8> {
    let bytes = |v: &usize| u32::try_from(*v).unwrap().to_be_bytes();
    values.iter().flat_map(bytes).collect()
}

/// Glyph đơn: ô vuông có mã hinting `program`.
pub(super) fn square(program: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = [1_i16, 0, 0, 900, 900, 3, program.len() as i16]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect();
    out.extend(program);
    out.extend([1; 4]);
    for delta in [0_i16, 900, 0, -900, 0, 0, 900, 0] {
        out.extend(delta.to_be_bytes());
    }
    out
}

/// Glyph đơn khai `points` điểm trong một đường viền mà không có dữ liệu điểm.
pub(super) fn claims_points(points: u16) -> Vec<u8> {
    [1, 0, 0, 0, 0, points - 1, 0]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect()
}

/// Glyph ghép từ `parts`, không dời.
pub(super) fn composite(parts: &[u16]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xFF, 0, 0, 0, 0, 0x03, 0x84, 0x03, 0x84];
    for (i, part) in parts.iter().enumerate() {
        let more = if i + 1 < parts.len() { 0x20 } else { 0 };
        out.extend([0, 0x02 | more]);
        out.extend(part.to_be_bytes());
        out.extend([0, 0]);
    }
    out
}

/// Bảng COLR v0: glyph `base` gồm các lớp `layers`, đều dùng màu 0.
pub(super) fn color_table(base: u16, layers: &[u16]) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 1];
    out.extend(u32s(&[14, 20]));
    out.extend(u16::try_from(layers.len()).unwrap().to_be_bytes());
    out.extend(base.to_be_bytes());
    out.extend([0, 0]);
    out.extend(u16::try_from(layers.len()).unwrap().to_be_bytes());
    for layer in layers {
        out.extend(layer.to_be_bytes());
        out.extend([0, 0]);
    }
    out
}

/// Bảng VARC chỉ phủ glyph `id`, gồm một thành phần là [`BOX`].
pub(super) fn varc_table(id: u16) -> Vec<u8> {
    // Phần đầu, coverage định dạng 1, rồi danh sách glyph (Index2: số mục, cỡ offset, offset, dữ liệu).
    let mut out = vec![0, 1, 0, 0];
    out.extend(u32s(&[24, 0, 0, 0, 30]));
    out.extend([0, 1, 0, 1]);
    out.extend(id.to_be_bytes());
    out.extend([0, 0, 0, 1, 1, 1, 4, 0]);
    out.extend(BOX.to_be_bytes());
    out
}

/// INDEX của CFF, offset một byte.
fn cff_index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = u16::try_from(items.len()).unwrap().to_be_bytes().to_vec();
    if !items.is_empty() {
        out.extend([1, 1]);
        let mut end = 1;
        for item in items {
            end += item.len();
            out.push(u8::try_from(end).unwrap());
        }
        out.extend(items.concat());
    }
    out
}

/// Bảng CFF có `count` glyph, đều là ô vuông 0..900.
fn cff_table(count: usize) -> Vec<u8> {
    // 0 0 rmoveto, 900 900 -900 hlineto, endchar.
    let square = vec![
        139, 139, 21, 28, 0x03, 0x84, 28, 0x03, 0x84, 28, 0xFC, 0x7C, 6, 14,
    ];
    // Số nguyên 32 bit của DICT, nên cỡ của DICT không phụ thuộc giá trị.
    let number = |v: usize| [vec![29], u32s(&[v])].concat();
    let table = |private: usize, strings: usize| {
        // Private: cỡ, offset; CharStrings: offset.
        let dict = [
            number(2),
            number(private),
            vec![18],
            number(strings),
            vec![17],
        ]
        .concat();
        let mut out = vec![1, 0, 4, 1];
        out.extend(cff_index(&[b"T".to_vec()]));
        out.extend(cff_index(&[dict]));
        // Không có chuỗi, không có chương trình con chung.
        out.extend([0; 4]);
        out
    };
    let private = table(0, 0).len();
    let mut out = table(private, private + 2);
    // defaultWidthX = 0.
    out.extend([139, 20]);
    out.extend(cff_index(&vec![square; count]));
    out
}

impl Font {
    /// Ô vuông ở `B`, và ở `A` một glyph lồng `depth` tầng, mỗi tầng `width` lần tầng dưới, tầng cuối là `leaf`.
    pub(super) fn nested(depth: u16, width: usize, leaf: u16) -> Self {
        let mut glyphs = vec![Vec::new(), square(&[])];
        for level in 0..depth {
            let below = if level == 0 { leaf } else { BOX + level };
            glyphs.push(composite(&vec![below; width]));
        }
        Self {
            glyphs,
            chars: vec![('A', BOX + depth), ('B', BOX)],
            tables: Vec::new(),
        }
    }

    pub(super) fn with_table(mut self, tag: &[u8; 4], data: Vec<u8>) -> Self {
        self.tables.push((*tag, data));
        self
    }

    /// Có `prep`, nên hinting chạy mã trong font thay vì bộ tự động.
    pub(super) fn interpreted(self) -> Self {
        // PUSHB[1] 0, POP.
        self.with_table(b"prep", vec![0xB0, 0, 0x21])
    }

    /// Nét nằm ở bảng CFF thay cho `glyf`; mọi glyph là ô vuông.
    pub(super) fn cff(self) -> Self {
        let table = cff_table(self.glyphs.len());
        self.with_table(b"CFF ", table)
    }

    pub(super) fn build(&self) -> Vec<u8> {
        let mut tables: std::collections::BTreeMap<[u8; 4], Vec<u8>> =
            (0..usize::from(be16(BASE, 4)))
                .map(|i| {
                    let record = 12 + 16 * i;
                    let (start, len) = (be32(BASE, record + 8), be32(BASE, record + 12));
                    let tag = BASE[record..record + 4].try_into().unwrap();
                    (tag, BASE[start..start + len].to_vec())
                })
                .collect();
        let mut offsets = vec![0];
        for glyph in &self.glyphs {
            offsets.push(offsets[offsets.len() - 1] + glyph.len());
        }
        tables.insert(*b"loca", u32s(&offsets));
        tables.insert(*b"glyf", self.glyphs.concat());
        let count = u16::try_from(self.glyphs.len()).unwrap();
        tables.get_mut(b"maxp").unwrap()[4..6].copy_from_slice(&count.to_be_bytes());
        // indexToLocFormat: offset 32 bit.
        tables.get_mut(b"head").unwrap()[50..52].copy_from_slice(&[0, 1]);
        // cmap định dạng 12, mỗi ký tự một nhóm.
        let mut chars = self.chars.clone();
        chars.sort_unstable();
        let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 10, 0, 0, 0, 12, 0, 12, 0, 0];
        cmap.extend(u32s(&[16 + 12 * chars.len(), 0, chars.len()]));
        for (c, glyph) in chars {
            cmap.extend(u32s(&[c as usize, c as usize, usize::from(glyph)]));
        }
        tables.insert(*b"cmap", cmap);
        tables.remove(b"COLR");
        tables.extend(self.tables.iter().cloned());
        if tables.contains_key(b"CFF ") {
            tables.remove(b"glyf");
            tables.remove(b"loca");
        }

        let mut out = BASE[..4].to_vec();
        out.extend(u16::try_from(tables.len()).unwrap().to_be_bytes());
        out.extend([0; 6]);
        let mut body = Vec::new();
        let start = 12 + 16 * tables.len();
        for (tag, data) in &tables {
            out.extend(tag);
            out.extend(u32s(&[0, start + body.len(), data.len()]));
            body.extend(data);
            body.resize(body.len().next_multiple_of(4), 0);
        }
        out.extend(body);
        out
    }
}
