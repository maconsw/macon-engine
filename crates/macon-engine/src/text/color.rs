//! Nhận biết glyph màu mà backend (swash) KHÔNG vẽ được: COLR v1 và SVG. Swash chỉ hỗ trợ COLR v0,
//! CBDT/sbix (bitmap); với COLR v1/SVG nó trả ảnh mặt nạ của glyph nền (hoặc rỗng), tức là một hình
//! đơn sắc sai, im lặng. Ta tự đọc hai bảng (chỉ đọc, kiểm biên, không `unsafe`) để biết glyph có
//! thuộc COLR v1 / SVG không, và đếm chúng là "không hỗ trợ" thay vì vẽ sai.

pub(super) fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        data.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

pub(super) fn u32_at(data: &[u8], at: usize) -> Option<usize> {
    let bytes: [u8; 4] = data.get(at..at.checked_add(4)?)?.try_into().ok()?;
    usize::try_from(u32::from_be_bytes(bytes)).ok()
}

/// Dữ liệu bảng `tag` của một mặt font trong `data` (sfnt bắt đầu tại `offset`; TTC thì `offset` là của
/// mặt đó). `None` nếu không có hoặc bảng thư mục hỏng.
pub(super) fn table<'a>(data: &'a [u8], offset: usize, tag: &[u8; 4]) -> Option<&'a [u8]> {
    let count = usize::from(u16_at(data, offset.checked_add(4)?)?);
    for i in 0..count {
        let record = offset.checked_add(12)?.checked_add(i.checked_mul(16)?)?;
        if data.get(record..record.checked_add(4)?)? == tag {
            let start = u32_at(data, record.checked_add(8)?)?;
            let len = u32_at(data, record.checked_add(12)?)?;
            return data.get(start..start.checked_add(len)?);
        }
    }
    None
}

/// `glyph` có bản vẽ COLR v1 (nằm trong `BaseGlyphList`) không. Bảng v0 hoặc hỏng thì `false`.
pub(super) fn colr_v1_has_glyph(colr: &[u8], glyph: u16) -> bool {
    colr_v1_lookup(colr, glyph).unwrap_or(false)
}

fn colr_v1_lookup(colr: &[u8], glyph: u16) -> Option<bool> {
    if u16_at(colr, 0)? < 1 {
        return Some(false);
    }
    let list = u32_at(colr, 14)?;
    if list == 0 {
        return Some(false);
    }
    let count = u32_at(colr, list)?;
    // Mỗi bản ghi: glyphID (u16) + paintOffset (u32); đã sắp theo glyphID.
    let (mut lo, mut hi) = (0, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let id = u16_at(colr, list.checked_add(4)?.checked_add(mid.checked_mul(6)?)?)?;
        match id.cmp(&glyph) {
            std::cmp::Ordering::Equal => return Some(true),
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
        }
    }
    Some(false)
}

/// `glyph` có tài liệu SVG (bảng `SVG `) không. Bảng hỏng thì `false`.
pub(super) fn svg_has_glyph(svg: &[u8], glyph: u16) -> bool {
    svg_lookup(svg, glyph).unwrap_or(false)
}

fn svg_lookup(svg: &[u8], glyph: u16) -> Option<bool> {
    let list = u32_at(svg, 2)?;
    let count = usize::from(u16_at(svg, list)?);
    for i in 0..count {
        // Mỗi bản ghi: startGlyphID, endGlyphID (u16), svgDocOffset, svgDocLength (u32).
        let at = list.checked_add(2)?.checked_add(i.checked_mul(12)?)?;
        if (u16_at(svg, at)?..=u16_at(svg, at + 2)?).contains(&glyph) {
            return Some(true);
        }
    }
    Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn be16(v: u16) -> [u8; 2] {
        v.to_be_bytes()
    }

    #[test]
    fn colr_v1_base_glyph_list_is_searched_and_bounds_checked() {
        // Bảng tối thiểu: v1, danh sách tại 34, hai glyph (3 và 9).
        let mut t = vec![0u8; 34];
        t[1] = 1;
        t[14..18].copy_from_slice(&34u32.to_be_bytes());
        t.extend(2u32.to_be_bytes());
        for g in [3u16, 9] {
            t.extend(be16(g));
            t.extend(0u32.to_be_bytes());
        }
        assert!(colr_v1_has_glyph(&t, 3) && colr_v1_has_glyph(&t, 9));
        assert!(!colr_v1_has_glyph(&t, 4));
        // Cắt cụt giữa danh sách, hoặc rỗng/v0: không panic, không có glyph.
        assert!(!colr_v1_has_glyph(&t[..40], 9));
        assert!(!colr_v1_has_glyph(&[], 3));
        let mut v0 = t.clone();
        v0[1] = 0;
        assert!(!colr_v1_has_glyph(&v0, 3));
    }

    #[test]
    fn svg_document_ranges_are_searched_and_bounds_checked() {
        let mut t = vec![0u8; 2];
        t.extend(10u32.to_be_bytes()); // danh sách tại 10 -> offset 6..10 đệm
        t.extend([0u8; 4]);
        t.extend(be16(2)); // hai bản ghi
        for (a, b) in [(1u16, 3u16), (8, 8)] {
            t.extend(be16(a));
            t.extend(be16(b));
            t.extend([0u8; 8]);
        }
        assert!(svg_has_glyph(&t, 2) && svg_has_glyph(&t, 8));
        assert!(!svg_has_glyph(&t, 5));
        assert!(!svg_has_glyph(&t[..14], 8));
        assert!(!svg_has_glyph(&[], 1));
    }
}
