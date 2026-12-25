//! Đếm công của một charstring CFF hoặc CFF2 trước khi giao cho swash (issue #466).
//!
//! `read-fonts` cho chương trình con gọi nhau sâu 10 tầng mà không có trần số lệnh, nên một font chưa tới một kilobyte
//! bắt nó chạy hàng nghìn tỉ lệnh. Bộ đi ở đây chạy đúng luồng điều khiển của nó mà không tính toạ độ: chỉ giữ những gì
//! quyết định lệnh kế tiếp (ngăn xếp, số nét gợi ý, cờ flex, Font DICT, số vùng biến thiên).
//!
//! Chỗ nào không đọc được thì từ chối, kể cả khi `read-fonts` cũng báo lỗi ở đó (glyph ấy đằng nào cũng không vẽ được):
//! đọc lệch một chỗ thì glyph lành bị để trống chứ font độc không lọt. Để glyph lành không bị oan, mỗi quy tắc dưới đây
//! vẫn phải theo đúng `read-fonts`, kể cả những chỗ lạ: lấy số từ ngăn xếp rỗng thì được số còn sót ở đáy, và `endchar`
//! trong chương trình con không kết thúc glyph. Hai bản đang dùng khác nhau ở vài lệnh, xem [`Reader`].

use std::ops::Range;

use cosmic_text::skrifa::GlyphId;
use cosmic_text::skrifa::raw::tables::postscript::dict::{self, Operator, Token};
use cosmic_text::skrifa::raw::tables::postscript::{Charset, Error, FdSelect, Number, StringId};
use cosmic_text::skrifa::raw::tables::variations::ItemVariationStore;
use cosmic_text::skrifa::raw::{FontData, FontRead};

use super::super::color::{u16_at, u32_at};
use super::{MAX_CHARSTRING, Refused, Work};

/// Độ sâu chương trình con mà `read-fonts` còn nhận.
const MAX_CALLS: u32 = 10;
/// Số toán hạng mà ngăn xếp của `read-fonts` chứa được.
const MAX_STACK: usize = 513;
/// Giá của một lần vào charstring hay chương trình con, so với một lệnh hay một số.
const CALL_COST: usize = 8;
/// Bộ hinting chỉ giữ ngần này nét gợi ý.
const MAX_STEMS: usize = 96;
/// Giá cố định của một mặt nạ: `skrifa` dựng lại cả `HintMap` (96 cạnh), dù không có nét gợi ý nào. Ước lượng, chưa đo.
const MASK_COST: usize = 64;
/// `read-fonts` tính sẵn hệ số của ngần này vùng biến thiên; các vùng sau tính lại ở mỗi `blend`.
const CACHED_REGIONS: usize = 16;

/// Cỡ lớn nhất của một DICT. DICT của font thật dài vài trăm byte; Top DICT của CFF2 không thể dài hơn mức này.
pub(super) const MAX_DICT: usize = 1 << 16;

/// Bản `read-fonts` sẽ chạy charstring.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Reader {
    /// 0.41, swash dùng. Hiểu thêm vài lệnh của Type 1; lệnh lạ xoá ngăn xếp; `endchar` ghép glyph không lồng nhau được.
    V41,
    /// 0.37, `skrifa` của cosmic-text dùng, nên là bản vẽ COLR v1. Bỏ qua lệnh lạ mà giữ nguyên ngăn xếp; `endchar`
    /// ghép glyph lồng nhau được.
    V37,
}

/// INDEX: dãy khối byte.
#[derive(Clone, Copy, Default)]
struct Index<'a> {
    count: usize,
    offset_size: usize,
    offsets: &'a [u8],
    data: &'a [u8],
}

impl<'a> Index<'a> {
    /// INDEX ở đầu `data`; CFF2 (`two`) ghi số mục bằng 32 bit. Danh sách vị trí cụt thì không mục nào đọc được, nhưng tự
    /// nó chưa phải lỗi: bản 0.41 chỉ báo khi có người cần tới một mục.
    fn read(data: &'a [u8], two: bool) -> Option<Self> {
        let (count, header) = if two {
            (u32_at(data, 0)?, 4)
        } else {
            (usize::from(u16_at(data, 0)?), 2)
        };
        if count == 0 {
            return Some(Self::default());
        }
        let offset_size = usize::from(*data.get(header)?);
        let start = header + 1;
        let size = count.saturating_add(1).saturating_mul(offset_size);
        let (offsets, data) = (data.get(start..)?.split_at_checked(size)).unwrap_or_default();
        Some(Self {
            count,
            offset_size,
            offsets,
            data,
        })
    }

    fn offset(&self, index: usize) -> Option<usize> {
        if index > self.count || !(1..=4).contains(&self.offset_size) {
            return None;
        }
        let at = index * self.offset_size;
        let bytes = self.offsets.get(at..at + self.offset_size)?;
        let offset = bytes.iter().fold(0, |sum, b| sum << 8 | usize::from(*b));
        offset.checked_sub(1)
    }

    fn get(&self, index: usize) -> Option<&'a [u8]> {
        self.data.get(self.offset(index)?..self.offset(index + 1)?)
    }

    /// Chương trình con mà toán hạng `number` chỉ tới.
    fn subr(&self, number: i32) -> Option<&'a [u8]> {
        let bias = match self.count {
            0..1240 => 107,
            1240..33900 => 1131,
            _ => 32768,
        };
        self.get(usize::try_from(number.checked_add(bias)?).ok()?)
    }

    /// Phần đứng sau INDEX này trong `data`, là lát mà [`Self::read`] đã đọc.
    fn rest(&self, data: &'a [u8], two: bool) -> Option<&'a [u8]> {
        if self.count == 0 {
            return data.get(if two { 4 } else { 2 }..);
        }
        self.data.get(self.offset(self.count)?..)
    }
}

/// Ngăn xếp toán hạng. `None` là số thực: `read-fonts` không nhận nó làm số thứ tự hay số đếm, nên không cần giá trị.
struct Stack {
    values: [Option<i32>; MAX_STACK],
    len: usize,
}

impl Stack {
    fn new() -> Self {
        Self {
            values: [Some(0); MAX_STACK],
            len: 0,
        }
    }

    fn push(&mut self, value: Option<i32>) -> Result<(), Refused> {
        *self.values.get_mut(self.len).ok_or(Refused)? = value;
        self.len += 1;
        Ok(())
    }

    /// Ngăn xếp rỗng thì trả số còn sót ở đáy, như `read-fonts`.
    fn pop(&mut self) -> Result<i32, Refused> {
        self.len = self.len.saturating_sub(1);
        self.values[self.len].ok_or(Refused)
    }

    fn drop(&mut self, count: usize) {
        self.len = self.len.saturating_sub(count);
    }

    fn clear(&mut self) {
        self.len = 0;
    }
}

/// Nhóm vùng biến thiên đang dùng cho `blend`.
struct Blend<'a> {
    store: ItemVariationStore<'a>,
    group: u16,
    regions: usize,
    axes: usize,
}

impl<'a> Blend<'a> {
    fn new(store: ItemVariationStore<'a>, group: u16, work: &mut Work) -> Result<Self, Refused> {
        let list = store.variation_region_list().map_err(|_| Refused)?;
        let mut blend = Self {
            axes: usize::from(list.axis_count()),
            store,
            group,
            regions: 0,
        };
        blend.load(work)?;
        Ok(blend)
    }

    fn select(&mut self, group: u16, work: &mut Work) -> Result<(), Refused> {
        if self.group != group {
            self.group = group;
            self.load(work)?;
        }
        Ok(())
    }

    fn load(&mut self, work: &mut Work) -> Result<(), Refused> {
        let groups = self.store.item_variation_data();
        let group = groups.get(usize::from(self.group)).ok_or(Refused)?;
        self.regions = group.map_err(|_| Refused)?.region_indexes().len();
        work.charge(self.regions.min(CACHED_REGIONS) * (self.axes + 1))?;
        Ok(())
    }

    /// Toán tử `blend`: mỗi giá trị đích kèm một số cho mỗi vùng, chỉ giá trị đích ở lại.
    fn apply(&self, stack: &mut Stack, work: &mut Work) -> Result<(), Refused> {
        let targets = usize::try_from(stack.pop()?).map_err(|_| Refused)?;
        if targets > stack.len {
            return Err(Refused);
        }
        let operands = targets * (self.regions + 1);
        let start = stack.len.checked_sub(operands).ok_or(Refused)?;
        // Không có giá trị đích nào thì `read-fonts` vẫn đi qua mọi vùng.
        let computed = self.regions.saturating_sub(CACHED_REGIONS) * self.axes;
        work.charge(operands + self.regions + computed)?;
        stack.values[start..stack.len].fill(None);
        stack.len = start + targets;
        Ok(())
    }
}

/// Đọc một DICT, gọi `found` ở mỗi toán tử với các toán hạng của nó.
fn read_dict(
    data: &[u8],
    mut blend: Option<Blend<'_>>,
    work: &mut Work,
    mut found: impl FnMut(Operator, &mut Stack) -> Result<(), Refused>,
) -> Result<(), Refused> {
    if data.len() > MAX_DICT {
        return Err(Refused);
    }
    work.charge(data.len())?;
    let mut stack = Stack::new();
    for token in dict::tokens(data) {
        match token {
            Ok(Token::Operand(Number::I32(value), _)) => stack.push(Some(value))?,
            Ok(Token::Operand(Number::Fixed(_), _)) => stack.push(None)?,
            Ok(Token::Operator(Operator::Blend)) => {
                let blend = blend.as_ref().ok_or(Refused)?;
                blend.apply(&mut stack, work)?;
            }
            Ok(Token::Operator(operator)) => {
                // `read-fonts` đọc lại các số của ma trận, từ sau toán tử khác gần nhất: có thể là cả DICT.
                if operator == Operator::FontMatrix {
                    work.charge(data.len())?;
                }
                if operator == Operator::VariationStoreIndex {
                    let group = stack.values[0].ok_or(Refused)?;
                    let blend = blend.as_mut().ok_or(Refused)?;
                    blend.select(group as u16, work)?;
                }
                found(operator, &mut stack)?;
                stack.clear();
            }
            Err(Error::InvalidDictOperator(_)) => stack.clear(),
            Err(_) => return Err(Refused),
        }
    }
    Ok(())
}

/// Toán hạng cuối là một vị trí trong bảng. Số âm thành vị trí ngoài mọi bảng.
fn position(stack: &mut Stack) -> Result<usize, Refused> {
    Ok(usize::try_from(stack.pop()?).unwrap_or(usize::MAX))
}

/// Chỗ của Private DICT. Số âm thành số rất lớn như ở `read-fonts`, và chưa phải lỗi: khai báo sau có thể thay nó.
fn private_range(stack: &Stack) -> Result<Range<usize>, Refused> {
    let value = |i: usize| stack.values[i].map(|v| v as usize).ok_or(Refused);
    let (len, start) = (value(0)?, value(1)?);
    Ok(start..start.checked_add(len).ok_or(Refused)?)
}

/// Phần của bảng CFF hay CFF2 mà việc lấy nét dùng tới.
pub(super) struct Cff<'a> {
    data: &'a [u8],
    two: bool,
    /// Phần công của một lần đọc Top DICT.
    top_work: usize,
    charstrings: Index<'a>,
    global: Index<'a>,
    /// Các Font DICT; rỗng thì [`Self::private`] nằm ngay ở Top DICT.
    fonts: Index<'a>,
    select: Option<FdSelect<'a>>,
    private: Range<usize>,
    charset: usize,
    store: Option<ItemVariationStore<'a>>,
}

impl<'a> Cff<'a> {
    /// `None` khi bảng không đọc được ở đây.
    pub(super) fn new(data: &'a [u8], two: bool) -> Option<Self> {
        let header = usize::from(*data.get(2)?);
        let (top, rest) = if two {
            let len = usize::from(u16_at(data, 3)?);
            data.get(header.max(5)..)?.split_at_checked(len)?
        } else {
            let names = data.get(header.max(4)..)?;
            let tops = Index::read(names, two)?.rest(names, two)?;
            let index = Index::read(tops, two)?;
            let strings = index.rest(tops, two)?;
            let rest = Index::read(strings, two)?.rest(strings, two)?;
            (index.get(0)?, rest)
        };
        let mut cff = Self {
            data,
            two,
            top_work: 0,
            charstrings: Index::default(),
            global: Index::read(rest, two)?,
            fonts: Index::default(),
            select: None,
            private: 0..0,
            charset: 0,
            store: None,
        };
        // Bộ vẽ đọc lại Top DICT cho mỗi glyph; nó có phần công riêng, vừa trần của một glyph.
        let mut work = Work::new();
        let at = |stack: &mut Stack| {
            let at = position(stack)?;
            Ok::<_, Refused>(data.get(at..).unwrap_or_default())
        };
        let mut by_id = false;
        let read = read_dict(top, None, &mut work, |operator, stack| {
            match operator {
                Operator::CharstringsOffset => {
                    cff.charstrings = Index::read(at(stack)?, two).ok_or(Refused)?;
                }
                Operator::FdArrayOffset => {
                    cff.fonts = Index::read(at(stack)?, two).ok_or(Refused)?;
                }
                Operator::FdSelectOffset => {
                    let select = FdSelect::read(FontData::new(at(stack)?));
                    cff.select = Some(select.map_err(|_| Refused)?);
                }
                Operator::VariationStoreOffset if two => {
                    // Đứng trước là độ dài 16 bit.
                    let store = at(stack)?.get(2..).unwrap_or_default();
                    let store = ItemVariationStore::read(FontData::new(store));
                    cff.store = Some(store.map_err(|_| Refused)?);
                }
                Operator::PrivateDictRange => {
                    // `skrifa` giữ khoảng này bằng số 32 bit.
                    let range = private_range(stack)?;
                    cff.private = range.start as u32 as usize..range.end as u32 as usize;
                }
                Operator::Charset => cff.charset = position(stack)?,
                Operator::Ros => by_id = true,
                _ => {}
            }
            Ok(())
        });
        // Font CID không có bảng tên glyph; `read-fonts` dùng bộ ký tự mặc định.
        if by_id {
            cff.charset = 0;
        }
        cff.top_work = MAX_CHARSTRING - work.charstring;
        read.is_ok().then_some(cff)
    }

    /// Dựng hinting cho font này rẻ? swash đọc mọi Font DICT và Private DICT cho mỗi cỡ chữ mới. Một DICT không đọc được
    /// thì swash cũng không dựng được hinting.
    pub(super) fn hinting_within_limits(&self) -> bool {
        let mut work = Work::new();
        (0..self.fonts.count.max(1)).all(|index| self.font(index, &mut work).is_ok())
    }

    /// Chương trình con cục bộ và nhóm biến thiên ban đầu của Font DICT `index`.
    fn font(&self, index: usize, work: &mut Work) -> Result<(Index<'a>, u16), Refused> {
        work.charge(CALL_COST)?;
        let range = if self.fonts.count == 0 {
            self.private.clone()
        } else {
            let font = self.fonts.get(index).ok_or(Refused)?;
            let mut private = None;
            read_dict(font, None, work, |operator, stack| {
                if operator == Operator::PrivateDictRange {
                    private = Some(private_range(stack)?);
                }
                Ok(())
            })?;
            private.ok_or(Refused)?
        };
        let start = range.start;
        let private = self.data.get(range).ok_or(Refused)?;
        let mut subrs = None;
        let mut group = 0;
        read_dict(private, self.blend(0, work)?, work, |operator, stack| {
            match operator {
                Operator::SubrsOffset => subrs = Some(position(stack)?),
                Operator::VariationStoreIndex => group = stack.pop()? as u16,
                _ => {}
            }
            Ok(())
        })?;
        let local = match subrs {
            Some(offset) => {
                let at = start.checked_add(offset).ok_or(Refused)?;
                let data = self.data.get(at..).unwrap_or_default();
                Index::read(data, self.two).ok_or(Refused)?
            }
            None => Index::default(),
        };
        Ok((local, group))
    }

    fn blend(&self, group: u16, work: &mut Work) -> Result<Option<Blend<'a>>, Refused> {
        let store = self.store.clone();
        store
            .map(|store| Blend::new(store, group, work))
            .transpose()
    }

    /// Trừ vào `work` phần công của việc lấy nét glyph `id`.
    pub(super) fn spend(&self, id: GlyphId, work: &mut Work) -> Result<(), Refused> {
        let font = self
            .select
            .as_ref()
            .and_then(|select| select.font_index(id));
        let (local, group) = self.font(font.unwrap_or(0).into(), work)?;
        let code = self.charstrings.get(id.to_u32() as usize);
        let mut walker = Walker {
            cff: self,
            local,
            blend: self.blend(group, work)?,
            work,
            stack: Stack::new(),
            stems: 0,
            flexing: false,
            composing: false,
            width: false,
        };
        // Thiếu `endchar` ở tầng ngoài cùng (CFF2 không có lệnh này) thì bản 0.41 tự thêm.
        let ended = walker.run(code.ok_or(Refused)?, 0)?;
        if !ended && walker.work.reader == Reader::V41 {
            walker.end_char(0)?;
        }
        Ok(())
    }

    /// Charstring của ký tự `code` trong bảng mã chuẩn.
    fn standard_glyph(&self, code: i32) -> Result<&'a [u8], Refused> {
        let code = u8::try_from(code).map_err(|_| Refused)?;
        let count = u32::try_from(self.charstrings.count).map_err(|_| Refused)?;
        let charset = Charset::new(FontData::new(self.data), self.charset, count);
        let charset = charset.map_err(|_| Refused)?;
        let id = charset.glyph_id(StringId::new(standard_name(code)));
        let id = id.map_err(|_| Refused)?;
        self.charstrings.get(id.to_u32() as usize).ok_or(Refused)
    }
}

/// Số hiệu tên glyph (SID) của `code` trong bảng mã chuẩn của Adobe; 0 là `.notdef`.
fn standard_name(code: u8) -> u16 {
    let first = match code {
        32..=126 => 31,
        161..=175 => 65,
        177..=180 => 66,
        182..=189 => 67,
        191 => 68,
        193..=200 => 69,
        202..=203 => 70,
        205..=208 => 71,
        225 => 87,
        227 => 88,
        232..=235 => 92,
        241 => 97,
        245 => 100,
        248..=251 => 102,
        _ => return 0,
    };
    u16::from(code - first)
}

/// Bộ đi một charstring.
struct Walker<'w, 'a> {
    cff: &'w Cff<'a>,
    local: Index<'a>,
    blend: Option<Blend<'a>>,
    work: &'w mut Work,
    stack: Stack,
    /// Số nét gợi ý đã khai; quyết định độ dài của mặt nạ.
    stems: usize,
    /// Đang gom điểm cho flex kiểu Type 1: lệnh dời bút không xoá ngăn xếp.
    flexing: bool,
    /// Đang ở trong một glyph ghép bằng `endchar`; ở đây không cho lồng nhau.
    composing: bool,
    /// Đã gặp bề rộng của glyph; chỉ bản 0.37 cần, để biết `endchar` có ghép glyph hay không.
    width: bool,
}

impl<'a> Walker<'_, 'a> {
    /// Chạy `code`; trả `true` khi gặp `endchar` ở chính tầng này.
    fn run(&mut self, mut code: &'a [u8], depth: u32) -> Result<bool, Refused> {
        if depth > MAX_CALLS {
            return Err(Refused);
        }
        self.work.charge(CALL_COST)?;
        while let Some(&op) = code.split_off_first() {
            self.work.charge(1)?;
            let mut take = |count| code.split_off(..count).ok_or(Refused);
            match op {
                28 => {
                    let bytes = take(2)?;
                    let value = i16::from_be_bytes([bytes[0], bytes[1]]);
                    self.stack.push(Some(value.into()))?;
                }
                32..=246 => self.stack.push(Some(i32::from(op) - 139))?,
                247..=250 => {
                    let low = i32::from(take(1)?[0]);
                    self.stack
                        .push(Some((i32::from(op) - 247) * 256 + low + 108))?;
                }
                251..=254 => {
                    let low = i32::from(take(1)?[0]);
                    self.stack
                        .push(Some((251 - i32::from(op)) * 256 - low - 108))?;
                }
                255 => {
                    take(4)?;
                    self.stack.push(None)?;
                }
                // callsubr, callgsubr
                10 | 29 => {
                    let number = self.stack.pop()?;
                    let subrs = if op == 10 {
                        &self.local
                    } else {
                        &self.cff.global
                    };
                    let subr = subrs.subr(number).ok_or(Refused)?;
                    self.run(subr, depth + 1)?;
                }
                // return
                11 => return Ok(false),
                14 => {
                    self.end_char(depth)?;
                    return Ok(true);
                }
                // vsindex
                15 => {
                    let blend = self.blend.as_mut().ok_or(Refused)?;
                    blend.select(self.stack.pop()? as u16, self.work)?;
                }
                16 => {
                    let blend = self.blend.as_ref().ok_or(Refused)?;
                    blend.apply(&mut self.stack, self.work)?;
                }
                // hstem, vstem, hstemhm, vstemhm
                1 | 3 | 18 | 23 => self.declare_stems(),
                // hintmask, cntrmask: số còn trên ngăn xếp là nét gợi ý khai ngầm.
                19 | 20 => {
                    self.declare_stems();
                    take(self.stems.div_ceil(8))?;
                    // Bộ hinting xếp lại các nét đang bật, chèn từng nét vào một dãy có thứ tự.
                    let stems = self.stems.min(MAX_STEMS);
                    self.work.charge(MASK_COST + stems * stems / 4)?;
                }
                // rmoveto
                21 => {
                    self.width |= self.stack.len == 3;
                    if !self.flexing {
                        self.draw(1)?;
                    }
                }
                // vmoveto, hmoveto
                4 | 22 => {
                    self.width |= self.stack.len == 2;
                    self.move_along_axis(op == 4)?;
                }
                // Đường thẳng và đường cong mà mỗi điểm dùng hai số, có thể thêm một đường thẳng thiếu số.
                5 | 8 | 24 => self.draw(self.stack.len.div_ceil(2) + 1)?,
                // rlinecurve: bản 0.37 luôn thêm một đường cong, dù thiếu số.
                25 => self.draw(self.stack.len.div_ceil(2) + 3)?,
                // hlineto, vlineto: mỗi điểm một số.
                6 | 7 => self.draw(self.stack.len)?,
                // Các đường cong ngang và dọc: ba điểm dùng ít nhất bốn số.
                26 | 27 | 30 | 31 => self.draw(3 * self.stack.len.div_ceil(4))?,
                12 => match code.split_off_first() {
                    Some(&op) => self.escaped(op, depth)?,
                    None => self.unknown(),
                },
                // hsbw: chỉ có nghĩa ở Type 1.
                13 => {}
                0 | 2 | 9 | 17 => self.unknown(),
            }
        }
        Ok(false)
    }

    /// Toán tử lạ.
    fn unknown(&mut self) {
        if self.work.reader == Reader::V41 {
            self.stack.clear();
        }
    }

    /// Toán tử hai byte.
    fn escaped(&mut self, op: u8, depth: u32) -> Result<(), Refused> {
        // Bản 0.37 chỉ biết các lệnh flex.
        if self.work.reader == Reader::V37 && !(34..=37).contains(&op) {
            return Ok(());
        }
        match op {
            // dotsection, sbw, pop, setcurrentpoint: chỉ có nghĩa ở Type 1.
            0 | 7 | 17 | 33 => {}
            // seac
            6 => self.compose(true, depth)?,
            // div
            12 => {
                self.stack.drop(2);
                self.stack.push(None)?;
            }
            16 => self.call_other()?,
            // hflex, flex, hflex1, flex1
            34..=37 => self.draw(6)?,
            _ => self.unknown(),
        }
        Ok(())
    }

    /// Một lệnh vẽ sinh nhiều nhất `points` điểm rồi xoá ngăn xếp.
    fn draw(&mut self, points: usize) -> Result<(), Refused> {
        self.work.points(points)?;
        self.stack.clear();
        Ok(())
    }

    fn declare_stems(&mut self) {
        self.width |= self.stack.len % 2 == 1;
        self.stems += self.stack.len / 2;
        self.stack.clear();
    }

    fn move_along_axis(&mut self, vertical: bool) -> Result<(), Refused> {
        if !self.flexing {
            return self.draw(1);
        }
        self.stack.push(Some(0))?;
        if vertical {
            let below = self.stack.len.checked_sub(2).ok_or(Refused)?;
            self.stack.values.swap(below, below + 1);
        }
        Ok(())
    }

    /// `callothersubr` của Type 1, mà `read-fonts` vẫn chạy trong charstring Type 2.
    fn call_other(&mut self) -> Result<(), Refused> {
        let index = self.stack.pop()?;
        let count = self.stack.pop()?;
        match (index, count) {
            (0, 3) => {
                self.flexing = false;
                self.work.points(6)?;
                // Sáu toạ độ của mỗi đường cong đi qua đáy ngăn xếp, rồi còn lại vị trí cuối.
                self.stack.values[..6].fill(None);
                self.stack.len = 2;
            }
            (1, 0) => self.flexing = true,
            (12 | 13, _) => self.stack.clear(),
            _ => {
                let count = usize::try_from(count).unwrap_or(usize::MAX);
                self.stack.drop(count);
            }
        }
        Ok(())
    }

    fn end_char(&mut self, depth: u32) -> Result<(), Refused> {
        let len = self.stack.len;
        match self.work.reader {
            Reader::V41 if len > 1 => self.compose(false, depth),
            Reader::V37 if len == 4 || (len == 5 && !self.width) => self.compose(false, depth),
            Reader::V37 if len > 0 && !self.width => {
                self.width = true;
                self.stack.clear();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Ghép hai glyph của bảng mã chuẩn: `seac` (`explicit`), hoặc `endchar` còn toán hạng.
    fn compose(&mut self, explicit: bool, depth: u32) -> Result<(), Refused> {
        // Ghép lồng nhau: bản 0.41 báo lỗi, bản 0.37 chạy tiếp. Font thật không làm vậy, nên từ chối ở cả hai.
        if self.composing {
            return Err(Refused);
        }
        let keeps_stack = self.work.reader == Reader::V37;
        let accent = self.stack.pop()?;
        let base = self.stack.pop()?;
        if self.cff.two {
            // CFF2 không có glyph ghép; `read-fonts` đọc bảng như CFF ở đây, không đoán theo.
            return Err(Refused);
        }
        self.composing = true;
        // Mỗi lần ghép, `read-fonts` đọc lại Top DICT và dò bộ ký tự hai lần.
        self.work.charge(
            (self.cff.charstrings.count.saturating_mul(2)).saturating_add(self.cff.top_work),
        )?;
        let accent = self.cff.standard_glyph(accent)?;
        let base = self.cff.standard_glyph(base)?;
        if keeps_stack {
            // Hai số của độ dời, rồi bề rộng nếu còn.
            self.stack.drop(2);
            if self.stack.len > 0 && !self.width {
                self.stack.pop()?;
                self.width = true;
            }
        }
        let parts = if explicit {
            [base, accent]
        } else {
            [accent, base]
        };
        for part in parts {
            if !keeps_stack {
                self.stack.clear();
            }
            self.stems = 0;
            self.run(part, depth + 1)?;
        }
        self.composing = false;
        Ok(())
    }
}
