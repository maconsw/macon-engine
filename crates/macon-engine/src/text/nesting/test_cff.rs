//! Dựng bảng CFF và CFF2 nhỏ cho test, với charstring, chương trình con, Font DICT và vùng biến thiên tuỳ ý.

use super::test_font::u32s;

/// Ô vuông 0..900: 0 0 rmoveto, 900 900 -900 hlineto.
pub(super) const SQUARE: [u8; 13] = [
    139, 139, 21, 28, 0x03, 0x84, 28, 0x03, 0x84, 28, 0xFC, 0x7C, 6,
];
pub(super) const CALL_LOCAL: u8 = 10;
pub(super) const CALL_GLOBAL: u8 = 29;

/// Đẩy số thứ tự của chương trình con `index` (dưới 200) khi font có ít hơn 1240 chương trình con: độ lệch là 107.
pub(super) const fn subr(index: u8) -> u8 {
    139 - 107 + index
}

/// Mười tầng chương trình con (đủ độ sâu mà `read-fonts` nhận), mỗi tầng gọi tầng dưới 16 lần; tầng cuối rỗng.
pub(super) fn nested_subrs(call: u8) -> Vec<Vec<u8>> {
    (1..=10)
        .map(|below| match below {
            10 => Vec::new(),
            _ => [subr(below), call].repeat(16),
        })
        .collect()
}

#[derive(Clone, Default)]
pub(super) struct Cff {
    pub(super) glyphs: Vec<Vec<u8>>,
    pub(super) global: Vec<Vec<u8>>,
    /// Mỗi Private DICT một danh sách chương trình con cục bộ.
    pub(super) local: Vec<Vec<Vec<u8>>>,
    /// Phần đầu của Top DICT.
    pub(super) top: Vec<u8>,
    /// Phần đầu của mọi Font DICT; có thì các Private DICT nằm ở Font DICT.
    pub(super) font: Vec<u8>,
    /// Phần đầu của mọi Private DICT.
    pub(super) private: Vec<u8>,
    /// Font DICT của từng glyph (FDSelect định dạng 0); rỗng thì không có FDSelect.
    pub(super) select: Vec<u8>,
    /// Số Font DICT thêm vào sau, đều dùng Private DICT đầu tiên.
    pub(super) extra_fonts: usize,
    /// Có thì là CFF2, với ngần này vùng biến thiên.
    pub(super) regions: Option<u16>,
    /// Các vùng không có trục nào, thay vì một trục.
    pub(super) no_axes: bool,
}

fn index(items: &[Vec<u8>], two: bool) -> Vec<u8> {
    let mut out = u32s(&[items.len()]);
    if !two {
        out.drain(..2);
    }
    if !items.is_empty() {
        out.push(4);
        let mut offsets = vec![1];
        for item in items {
            offsets.push(offsets[offsets.len() - 1] + item.len());
        }
        out.extend(u32s(&offsets));
        out.extend(items.concat());
    }
    out
}

/// Số nguyên 32 bit của DICT, nên cỡ của DICT không phụ thuộc giá trị.
fn number(v: usize) -> Vec<u8> {
    [vec![29], u32s(&[v])].concat()
}

impl Cff {
    /// `glyphs` charstring, đều là ô vuông.
    pub(super) fn squares(glyphs: usize) -> Self {
        Self {
            glyphs: vec![[&SQUARE[..], &[14]].concat(); glyphs],
            local: vec![Vec::new()],
            ..Self::default()
        }
    }

    /// Glyph 1 là ô vuông, glyph 2 là `code`.
    pub(super) fn with_glyph(code: &[u8]) -> Self {
        let mut cff = Self::squares(3);
        cff.glyphs[2] = code.to_vec();
        cff
    }

    /// Như trên ở dạng CFF2 có `regions` vùng. CFF2 không có `endchar`.
    pub(super) fn with_glyph_2(code: &[u8], regions: u16) -> Self {
        Self {
            glyphs: vec![SQUARE.to_vec(), SQUARE.to_vec(), code.to_vec()],
            regions: Some(regions),
            ..Self::squares(0)
        }
    }

    pub(super) fn tag(&self) -> &'static [u8; 4] {
        if self.regions.is_some() {
            b"CFF2"
        } else {
            b"CFF "
        }
    }

    pub(super) fn table(&self) -> Vec<u8> {
        let two = self.regions.is_some();
        let dicts =
            two || !self.select.is_empty() || !self.font.is_empty() || self.extra_fonts != 0;
        let head = |private: [usize; 2], strings, fonts, select, store| {
            let mut dict = [self.top.clone(), number(strings), vec![17]].concat();
            if dicts {
                dict.extend([number(fonts), vec![12, 36]].concat());
            } else {
                dict.extend([number(private[0]), number(private[1]), vec![18]].concat());
            }
            if !self.select.is_empty() {
                dict.extend([number(select), vec![12, 37]].concat());
            }
            let mut out = if two {
                dict.extend([number(store), vec![24]].concat());
                let mut out = vec![2, 0, 5];
                out.extend(u16::try_from(dict.len()).unwrap().to_be_bytes());
                out.extend(dict);
                out
            } else {
                let mut out = vec![1, 0, 4, 1];
                out.extend(index(&[b"T".to_vec()], false));
                out.extend(index(&[dict], false));
                out.extend(index(&[], false));
                out
            };
            out.extend(index(&self.global, two));
            out
        };
        let start = head([0; 2], 0, 0, 0, 0).len();
        let mut body = Vec::new();
        let mut fonts = Vec::new();
        let mut first = [0; 2];
        for local in &self.local {
            let mut data = self.private.clone();
            if !local.is_empty() {
                data.extend(number(data.len() + 6));
                data.push(19);
            }
            let range = [data.len(), start + body.len()];
            if fonts.is_empty() {
                first = range;
            }
            let private = [number(range[0]), number(range[1]), vec![18]].concat();
            fonts.push([&self.font[..], &private].concat());
            body.extend(data);
            if !local.is_empty() {
                body.extend(index(local, two));
            }
        }
        for _ in 0..self.extra_fonts {
            fonts.push(fonts[0].clone());
        }
        let mut place = |data: Vec<u8>| {
            let at = start + body.len();
            body.extend(data);
            at
        };
        let strings = place(index(&self.glyphs, two));
        let fonts = place(index(&fonts, two));
        let select = place([&[0], &self.select[..]].concat());
        let store = place(store(self.regions.unwrap_or(0), !self.no_axes));
        [head(first, strings, fonts, select, store), body].concat()
    }
}

/// Item variation store: một trục (hoặc không có trục nào), `regions` vùng, nhóm 0 dùng cả các vùng đó, nhóm 1 không dùng vùng nào; đứng sau độ dài
/// 16 bit.
fn store(regions: u16, axis: bool) -> Vec<u8> {
    let count = usize::from(regions);
    // Mỗi trục của một vùng là ba số 16 bit.
    let region: &[u8] = if axis { &[0, 0, 0x40, 0, 0x40, 0] } else { &[] };
    let regions_len = region.len() * count;
    let mut out = vec![0, 0, 0, 1];
    out.extend(u32s(&[16]));
    out.extend([0, 2]);
    out.extend(u32s(&[20 + regions_len, 26 + regions_len + 2 * count]));
    out.extend([0, u8::from(axis)]);
    out.extend(regions.to_be_bytes());
    out.extend(region.repeat(count));
    out.extend([0; 4]);
    out.extend(regions.to_be_bytes());
    out.extend((0..regions).flat_map(u16::to_be_bytes));
    out.extend([0; 6]);
    out
}
