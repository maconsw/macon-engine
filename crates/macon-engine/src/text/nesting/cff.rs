//! Đếm công của một charstring CFF hoặc CFF2 trước khi giao cho swash (issue #466).
//!
//! `read-fonts` 0.41 (bản swash dùng) cho chương trình con gọi nhau sâu 10 tầng mà không có trần số lệnh, nên một font
//! chưa tới một kilobyte bắt nó chạy hàng nghìn tỉ lệnh. Bộ đi ở đây chạy đúng luồng điều khiển của nó mà không tính toạ
//! độ: chỉ giữ những gì quyết định lệnh kế tiếp (ngăn xếp, số nét gợi ý, cờ flex, Font DICT, số vùng biến thiên).
//!
//! Hai loại dừng, xem [`Stop`]. Chỗ nào `read-fonts` cũng báo lỗi thì nó dừng ở đúng đó, nên glyph được nhận và swash tự
//! trả lời. Chỗ nào chỉ ở đây không đọc được thì từ chối. Vì vậy mỗi quy tắc dưới đây phải theo đúng `read-fonts`, kể cả
//! những chỗ lạ: lấy số từ ngăn xếp rỗng thì được số còn sót ở đáy, và `endchar` trong chương trình con không kết thúc
//! glyph.

use cosmic_text::skrifa::GlyphId;
use cosmic_text::skrifa::raw::tables::postscript::dict::{self, Operator, Token};
use cosmic_text::skrifa::raw::tables::postscript::{Charset, Error, FdSelect, Number, StringId};
use cosmic_text::skrifa::raw::tables::variations::ItemVariationStore;
use cosmic_text::skrifa::raw::{FontData, FontRead};

use super::super::color::{u16_at, u32_at};
use super::{Refused, Work};

/// Độ sâu chương trình con mà `read-fonts` còn nhận.
const MAX_CALLS: u32 = 10;
/// Số toán hạng mà ngăn xếp của `read-fonts` chứa được.
const MAX_STACK: usize = 513;
/// Giá của một lần vào charstring hay chương trình con, so với một lệnh hay một số.
const CALL_COST: usize = 8;
/// Bộ hinting chỉ giữ ngần này nét gợi ý.
const MAX_STEMS: usize = 96;
/// `read-fonts` tính sẵn hệ số của ngần này vùng biến thiên; các vùng sau tính lại ở mỗi `blend`.
const CACHED_REGIONS: usize = 16;

enum Stop {
    /// `read-fonts` cũng dừng ở đây.
    Broken,
    /// Hết phần công, hoặc không đọc được ở đây.
    Refused,
}

impl From<Refused> for Stop {
    fn from(_: Refused) -> Self {
        Self::Refused
    }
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
    /// INDEX ở đầu `data`; CFF2 (`two`) ghi số mục bằng 32 bit.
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
        let end = start.checked_add(count.checked_add(1)?.checked_mul(offset_size)?)?;
        Some(Self {
            count,
            offset_size,
            offsets: data.get(start..end)?,
            data: data.get(end..)?,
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

    fn push(&mut self, value: Option<i32>) -> Result<(), Stop> {
        *self.values.get_mut(self.len).ok_or(Stop::Broken)? = value;
        self.len += 1;
        Ok(())
    }

    /// Ngăn xếp rỗng thì trả số còn sót ở đáy, như `read-fonts`.
    fn pop(&mut self) -> Result<i32, Stop> {
        self.len = self.len.saturating_sub(1);
        self.values[self.len].ok_or(Stop::Broken)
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
    fn new(store: ItemVariationStore<'a>, group: u16, work: &mut Work) -> Result<Self, Stop> {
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

    fn select(&mut self, group: u16, work: &mut Work) -> Result<(), Stop> {
        if self.group != group {
            self.group = group;
            self.load(work)?;
        }
        Ok(())
    }

    fn load(&mut self, work: &mut Work) -> Result<(), Stop> {
        let groups = self.store.item_variation_data();
        let group = groups.get(usize::from(self.group)).ok_or(Stop::Broken)?;
        self.regions = group.map_err(|_| Refused)?.region_indexes().len();
        work.charge(self.regions.min(CACHED_REGIONS) * self.axes)?;
        Ok(())
    }

    /// Toán tử `blend`: mỗi giá trị đích kèm một số cho mỗi vùng, chỉ giá trị đích ở lại.
    fn apply(&self, stack: &mut Stack, work: &mut Work) -> Result<(), Stop> {
        let targets = usize::try_from(stack.pop()?).map_err(|_| Stop::Broken)?;
        if targets > stack.len {
            return Err(Stop::Broken);
        }
        let operands = targets * (self.regions + 1);
        let start = stack.len.checked_sub(operands).ok_or(Stop::Broken)?;
        work.charge(targets + self.regions.saturating_sub(CACHED_REGIONS) * self.axes)?;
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
    mut found: impl FnMut(Operator, &mut Stack) -> Result<(), Stop>,
) -> Result<(), Stop> {
    work.charge(data.len())?;
    let mut stack = Stack::new();
    for token in dict::tokens(data) {
        match token {
            Ok(Token::Operand(Number::I32(value), _)) => stack.push(Some(value))?,
            Ok(Token::Operand(Number::Fixed(_), _)) => stack.push(None)?,
            Ok(Token::Operator(Operator::Blend)) => {
                let blend = blend.as_ref().ok_or(Stop::Broken)?;
                blend.apply(&mut stack, work)?;
            }
            Ok(Token::Operator(operator)) => {
                if operator == Operator::VariationStoreIndex {
                    let group = stack.values[0].ok_or(Stop::Broken)?;
                    let blend = blend.as_mut().ok_or(Stop::Broken)?;
                    blend.select(group as u16, work)?;
                }
                found(operator, &mut stack)?;
                stack.clear();
            }
            Err(Error::InvalidDictOperator(_)) => stack.clear(),
            Err(_) => return Err(Stop::Broken),
        }
    }
    Ok(())
}

/// Toán hạng cuối là một vị trí trong bảng. Số âm thành vị trí ngoài mọi bảng.
fn position(stack: &mut Stack) -> Result<usize, Stop> {
    Ok(usize::try_from(stack.pop()?).unwrap_or(usize::MAX))
}

/// Cỡ và vị trí của Private DICT.
type Private = (usize, usize);

fn private_range(stack: &Stack) -> Result<Private, Stop> {
    let value = |i: usize| {
        let value = stack.values[i].ok_or(Stop::Broken)?;
        usize::try_from(value).map_err(|_| Stop::Broken)
    };
    Ok((value(0)?, value(1)?))
}

/// Phần của bảng CFF hay CFF2 mà việc lấy nét dùng tới.
pub(super) struct Cff<'a> {
    data: &'a [u8],
    two: bool,
    top: &'a [u8],
    charstrings: Index<'a>,
    global: Index<'a>,
    /// Các Font DICT; rỗng thì [`Self::private`] nằm ngay ở Top DICT.
    fonts: Index<'a>,
    select: Option<FdSelect<'a>>,
    private: Private,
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
            top,
            charstrings: Index::default(),
            global: Index::read(rest, two)?,
            fonts: Index::default(),
            select: None,
            private: (0, 0),
            charset: 0,
            store: None,
        };
        // Phần công của Top DICT không phụ thuộc glyph; chỉ tính theo cỡ bảng.
        let mut work = Work::new();
        work.charstring = usize::MAX;
        let at = |stack: &mut Stack| {
            let at = position(stack)?;
            Ok::<_, Stop>(data.get(at..).unwrap_or_default())
        };
        let mut by_id = false;
        let read = read_dict(top, None, &mut work, |operator, stack| {
            match operator {
                Operator::CharstringsOffset => {
                    cff.charstrings = Index::read(at(stack)?, two).ok_or(Stop::Refused)?;
                }
                Operator::FdArrayOffset => {
                    cff.fonts = Index::read(at(stack)?, two).ok_or(Stop::Refused)?;
                }
                Operator::FdSelectOffset => {
                    let select = FdSelect::read(FontData::new(at(stack)?));
                    cff.select = Some(select.map_err(|_| Stop::Refused)?);
                }
                Operator::VariationStoreOffset if two => {
                    // Đứng trước là độ dài 16 bit.
                    let store = at(stack)?.get(2..).unwrap_or_default();
                    let store = ItemVariationStore::read(FontData::new(store));
                    cff.store = Some(store.map_err(|_| Stop::Refused)?);
                }
                Operator::PrivateDictRange => cff.private = private_range(stack)?,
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
        read.is_ok().then_some(cff)
    }

    /// Trừ vào `work` phần công của việc lấy nét glyph `id`.
    pub(super) fn spend(&self, id: GlyphId, work: &mut Work) -> Result<(), Refused> {
        match self.glyph(id, work) {
            Err(Stop::Refused) => Err(Refused),
            Ok(()) | Err(Stop::Broken) => Ok(()),
        }
    }

    /// Dựng hinting cho font này rẻ? swash đọc mọi Font DICT và Private DICT cho mỗi cỡ chữ mới.
    pub(super) fn hinting_within_limits(&self) -> bool {
        let mut work = Work::new();
        for index in 0..self.fonts.count.max(1) {
            match self.font(index, &mut work) {
                Ok(_) => {}
                // Bộ dựng của swash cũng dừng ở Font DICT hỏng đầu tiên.
                Err(Stop::Broken) => return true,
                Err(Stop::Refused) => return false,
            }
        }
        true
    }

    /// Chương trình con cục bộ và nhóm biến thiên ban đầu của Font DICT `index`.
    fn font(&self, index: usize, work: &mut Work) -> Result<(Index<'a>, u16), Stop> {
        work.charge(CALL_COST)?;
        let (len, start) = if self.fonts.count == 0 {
            self.private
        } else {
            let font = self.fonts.get(index).ok_or(Stop::Broken)?;
            let mut private = None;
            read_dict(font, None, work, |operator, stack| {
                if operator == Operator::PrivateDictRange {
                    private = Some(private_range(stack)?);
                }
                Ok(())
            })?;
            private.ok_or(Stop::Broken)?
        };
        let end = start.checked_add(len).ok_or(Stop::Broken)?;
        let private = self.data.get(start..end).ok_or(Stop::Broken)?;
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
                let at = start.checked_add(offset).ok_or(Stop::Broken)?;
                let data = self.data.get(at..).unwrap_or_default();
                Index::read(data, self.two).ok_or(Stop::Refused)?
            }
            None => Index::default(),
        };
        Ok((local, group))
    }

    fn blend(&self, group: u16, work: &mut Work) -> Result<Option<Blend<'a>>, Stop> {
        let store = self.store.clone();
        store
            .map(|store| Blend::new(store, group, work))
            .transpose()
    }

    fn glyph(&self, id: GlyphId, work: &mut Work) -> Result<(), Stop> {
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
        };
        // Thiếu `endchar` ở tầng ngoài cùng (CFF2 không có lệnh này) thì `read-fonts` tự thêm.
        if !walker.run(code.ok_or(Stop::Broken)?, 0)? {
            walker.end_char(0)?;
        }
        Ok(())
    }

    /// Charstring của ký tự `code` trong bảng mã chuẩn.
    fn standard_glyph(&self, code: i32) -> Result<&'a [u8], Stop> {
        let code = u8::try_from(code).map_err(|_| Stop::Broken)?;
        let count = u32::try_from(self.charstrings.count).map_err(|_| Stop::Refused)?;
        let charset = Charset::new(FontData::new(self.data), self.charset, count);
        let charset = charset.map_err(|_| Stop::Refused)?;
        let id = charset.glyph_id(StringId::new(standard_name(code)));
        let id = id.map_err(|_| Stop::Broken)?;
        self.charstrings
            .get(id.to_u32() as usize)
            .ok_or(Stop::Broken)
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
    /// Đang ở trong một glyph ghép bằng `endchar`; `read-fonts` không cho lồng nhau.
    composing: bool,
}

impl<'a> Walker<'_, 'a> {
    /// Chạy `code`; trả `true` khi gặp `endchar` ở chính tầng này.
    fn run(&mut self, mut code: &'a [u8], depth: u32) -> Result<bool, Stop> {
        if depth > MAX_CALLS {
            return Err(Stop::Broken);
        }
        self.work.charge(CALL_COST)?;
        while let Some(&op) = code.split_off_first() {
            self.work.charge(1)?;
            let mut take = |count| code.split_off(..count).ok_or(Stop::Broken);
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
                    let subr = subrs.subr(number).ok_or(Stop::Broken)?;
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
                    let blend = self.blend.as_mut().ok_or(Stop::Broken)?;
                    blend.select(self.stack.pop()? as u16, self.work)?;
                }
                16 => {
                    let blend = self.blend.as_ref().ok_or(Stop::Broken)?;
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
                    self.work.charge(stems * stems / 4)?;
                }
                // rmoveto
                21 => {
                    if !self.flexing {
                        self.draw(1)?;
                    }
                }
                // vmoveto, hmoveto
                4 | 22 => self.move_along_axis(op == 4)?,
                // Đường thẳng và đường cong mà mỗi điểm dùng hai số, có thể thêm một đường thẳng thiếu số.
                5 | 8 | 24 | 25 => self.draw(self.stack.len.div_ceil(2) + 1)?,
                // hlineto, vlineto: mỗi điểm một số.
                6 | 7 => self.draw(self.stack.len)?,
                // Các đường cong ngang và dọc: ba điểm dùng ít nhất bốn số.
                26 | 27 | 30 | 31 => self.draw(3 * self.stack.len.div_ceil(4))?,
                12 => match code.split_off_first() {
                    Some(&op) => self.escaped(op, depth)?,
                    None => self.stack.clear(),
                },
                // hsbw: chỉ có nghĩa ở Type 1.
                13 => {}
                0 | 2 | 9 | 17 => self.stack.clear(),
            }
        }
        Ok(false)
    }

    /// Toán tử hai byte.
    fn escaped(&mut self, op: u8, depth: u32) -> Result<(), Stop> {
        match op {
            // dotsection, sbw, pop, setcurrentpoint: chỉ có nghĩa ở Type 1.
            0 | 7 | 17 | 33 => {}
            // seac
            6 => self.compose(true, depth)?,
            // div
            12 => {
                self.stack.len = self.stack.len.saturating_sub(2);
                self.stack.push(None)?;
            }
            16 => self.call_other()?,
            // hflex, flex, hflex1, flex1
            34..=37 => self.draw(6)?,
            _ => self.stack.clear(),
        }
        Ok(())
    }

    /// Một lệnh vẽ sinh nhiều nhất `points` điểm rồi xoá ngăn xếp.
    fn draw(&mut self, points: usize) -> Result<(), Stop> {
        self.work.points(points)?;
        self.stack.clear();
        Ok(())
    }

    fn declare_stems(&mut self) {
        self.stems += self.stack.len / 2;
        self.stack.clear();
    }

    fn move_along_axis(&mut self, vertical: bool) -> Result<(), Stop> {
        if !self.flexing {
            return self.draw(1);
        }
        self.stack.push(Some(0))?;
        if vertical {
            let below = self.stack.len.checked_sub(2).ok_or(Stop::Broken)?;
            self.stack.values.swap(below, below + 1);
        }
        Ok(())
    }

    /// `callothersubr` của Type 1, mà `read-fonts` vẫn chạy trong charstring Type 2.
    fn call_other(&mut self) -> Result<(), Stop> {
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
                self.stack.len = self.stack.len.saturating_sub(count);
            }
        }
        Ok(())
    }

    fn end_char(&mut self, depth: u32) -> Result<(), Stop> {
        if self.stack.len > 1 {
            self.compose(false, depth)?;
        }
        Ok(())
    }

    /// Ghép hai glyph của bảng mã chuẩn: `seac` (`explicit`), hoặc `endchar` còn toán hạng.
    fn compose(&mut self, explicit: bool, depth: u32) -> Result<(), Stop> {
        if self.composing {
            return Err(Stop::Broken);
        }
        let accent = self.stack.pop()?;
        let base = self.stack.pop()?;
        if self.cff.two {
            // CFF2 không có glyph ghép; `read-fonts` đọc bảng như CFF ở đây, không đoán theo.
            return Err(Stop::Refused);
        }
        self.composing = true;
        // Mỗi lần ghép, `read-fonts` đọc lại Top DICT và dò bộ ký tự.
        let charset = self.cff.top.len() + self.cff.charstrings.count;
        self.work.charge(charset)?;
        let accent = self.cff.standard_glyph(accent)?;
        let base = self.cff.standard_glyph(base)?;
        let parts = if explicit {
            [base, accent]
        } else {
            [accent, base]
        };
        for part in parts {
            self.stack.clear();
            self.stems = 0;
            self.run(part, depth + 1)?;
        }
        self.composing = false;
        Ok(())
    }
}
