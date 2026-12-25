//! Đối chiếu bộ đếm CFF với bộ vẽ thật trên font ngẫu nhiên có hạt giống.
//!
//! Cùng một font vào bộ đếm, vào swash (`skrifa` 0.44) và vào `skrifa` 0.40 của COLR v1. Bộ đếm cho qua thì bộ vẽ phải xong
//! trong hạn. Bộ vẽ vẽ được mà bộ đếm từ chối khi còn nhiều phần công thì quy tắc ở đây lệch với `read-fonts`.

use cosmic_text::skrifa::instance::{LocationRef, Size};
use cosmic_text::skrifa::outline::{DrawSettings, OutlinePen};
use cosmic_text::skrifa::{FontRef, GlyphId, MetadataProvider};
use swash::scale::ScaleContext;

use super::cff::Cff as Counter;
use super::test_cff::{CALL_GLOBAL, CALL_LOCAL, Cff, SQUARE};
use super::test_font::{BOX, Font};
use super::tests::within_limit;
use super::{MAX_CHARSTRING, MAX_POINTS, Outlines, PaintWork, Work};

const CASES: u64 = 3000;

/// splitmix64.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % limit as u64) as usize
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    fn byte(&mut self) -> u8 {
        self.below(256) as u8
    }

    /// Mã số cho cả charstring lẫn DICT; phần lớn là số nhỏ.
    fn number(&mut self) -> Vec<u8> {
        match self.below(12) {
            0 => vec![28, self.byte(), self.byte()],
            1 => vec![self.pick(&[247, 251]), self.byte()],
            // Mã của các chữ cái, để ghép glyph.
            2 => vec![139 + 65 + self.below(3) as u8],
            _ => vec![(139 - 3 + self.below(12)) as u8],
        }
    }

    fn charstring(&mut self, subrs: usize) -> Vec<u8> {
        let mut code = Vec::new();
        for _ in 0..self.below(14) {
            for _ in 0..self.pick(&[0, 0, 1, 1, 2, 2, 3, 4, 4, 5, 6, 17]) {
                code.extend(self.number());
            }
            match self.below(10) {
                0..4 => {
                    // Độ lệch của dưới 1240 chương trình con là 107.
                    code.push((139 - 107 + self.below(subrs + 1)) as u8);
                    code.push(self.pick(&[CALL_LOCAL, CALL_GLOBAL]));
                }
                4 => code.extend([12, self.pick(&[0, 1, 6, 7, 12, 16, 17, 33, 34, 35, 36, 37])]),
                5 => code.extend([self.pick(&[19, 20]), self.byte()]),
                6 => code.extend(self.pick(&[[14, 14], [139, 15], [139, 16], [140, 16], [11, 9]])),
                _ => code.push(self.below(32) as u8),
            }
        }
        code
    }

    fn charstrings(&mut self) -> Vec<Vec<u8>> {
        let count = 1 + self.below(8);
        (0..count).map(|_| self.charstring(count)).collect()
    }

    /// Phần đầu của một DICT.
    fn dict(&mut self) -> Vec<u8> {
        let mut dict = Vec::new();
        for _ in 0..self.pick(&[0, 0, 0, 1, 2, 5]) {
            for _ in 0..self.pick(&[0, 1, 1, 2, 6]) {
                dict.extend(self.number());
            }
            match self.below(8) {
                0 => dict.extend([30, self.byte(), 0xFF]),
                1 => dict.extend([12, self.below(40) as u8]),
                2 => dict.extend([138, 139, 18]),
                3 => dict.extend([139, self.pick(&[15, 22, 23])]),
                4 => dict.extend([12, 7].repeat(self.below(2000))),
                _ => dict.push(self.below(28) as u8),
            }
        }
        dict
    }

    fn cff(&mut self) -> Cff {
        let mut glyphs = vec![[&SQUARE[..], &[14]].concat(); 37];
        for id in [2, 34, 35, 36] {
            glyphs[id] = self.charstring(8);
        }
        Cff {
            glyphs,
            global: self.charstrings(),
            local: vec![self.charstrings()],
            top: if self.below(2) == 0 {
                vec![139, 15]
            } else {
                self.dict()
            },
            font: self.dict(),
            private: self.dict(),
            regions: self.pick(&[None, None, Some(1), Some(3), Some(20), Some(u16::MAX)]),
            no_axes: self.below(2) == 0,
            ..Cff::default()
        }
    }
}

/// Đếm điểm.
#[derive(Default)]
struct Points(usize);

impl OutlinePen for Points {
    fn move_to(&mut self, _: f32, _: f32) {
        self.0 += 1;
    }
    fn line_to(&mut self, _: f32, _: f32) {
        self.0 += 1;
    }
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {
        self.0 += 2;
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
        self.0 += 3;
    }
    fn close(&mut self) {}
}

/// swash vẽ được glyph 2?
fn swash_draws(data: &[u8], hint: bool) -> bool {
    let font = swash::FontRef::from_index(data, 0).unwrap();
    let mut context = ScaleContext::new();
    let mut scaler = context.builder(font).size(32.0).hint(hint).build();
    scaler.scale_outline(2).is_some()
}

/// Số điểm mà `skrifa` 0.40 vẽ cho glyph 2.
fn skrifa_points(data: &[u8]) -> Option<usize> {
    let outline = FontRef::new(data)
        .ok()?
        .outline_glyphs()
        .get(GlyphId::new(2))?;
    let mut points = Points::default();
    let settings = DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
    outline.draw(settings, &mut points).ok()?;
    Some(points.0)
}

/// Kết quả một font: `(swash được vẽ, skrifa 0.40 được vẽ)`; `Err` khi bộ đếm và bộ vẽ không khớp.
///
/// `intact`: bảng CFF không bị sửa byte nào. Bảng hỏng thì hai bản `read-fonts` kiểm chặt lỏng khác nhau, nên chỉ xét hạn.
fn compare(data: &[u8], intact: bool) -> Result<(bool, bool), &'static str> {
    let face = FontRef::new(data).unwrap();
    let outlines = Outlines::new(&face).unwrap();
    let id = GlyphId::new(2);
    let mut work = Work::new();
    let admitted = outlines.spend(id, &mut work).is_ok();
    let plenty = work.charstring > MAX_CHARSTRING / 2 && work.points > MAX_POINTS / 2;
    if admitted {
        let hint = outlines
            .cff
            .iter()
            .flatten()
            .all(Counter::hinting_within_limits);
        // Bộ đếm rộng hơn bộ vẽ là an toàn, nên chỉ cần việc vẽ xong trong hạn.
        swash_draws(data, hint);
    } else if intact && plenty && outlines.cff.iter().all(Option::is_some) {
        // Bị từ chối vì hỏng chứ không vì đắt, nên việc vẽ phải dừng ở đúng chỗ đó.
        if swash_draws(data, false) {
            return Err("swash vẽ được glyph mà bộ đếm coi là hỏng");
        }
    }
    let mut paint = PaintWork::new();
    let painted = paint.spend(&outlines, id).is_ok();
    if painted && skrifa_points(data).is_some_and(|points| points > paint.used().1) {
        return Err("skrifa 0.40 vẽ nhiều điểm hơn số đếm được");
    }
    Ok((admitted, painted))
}

#[test]
fn random_fonts_that_are_admitted_are_drawn_in_time() {
    let mut admitted = [0, 0];
    let mut wrong = Vec::new();
    for seed in 0..CASES {
        let cff = Random(seed).cff();
        let mut font = Font::nested(1, 1, BOX);
        font.glyphs.resize(cff.glyphs.len(), Vec::new());
        let mut table = cff.table();
        let mut random = Random(!seed);
        let broken = random.pick(&[0, 0, 0, 1, 4]);
        for _ in 0..broken {
            let at = random.below(table.len().min(400));
            table[at] = random.byte();
        }
        let data = font.with_table(cff.tag(), table).build();
        match within_limit(move || compare(&data, broken == 0)) {
            None => panic!("hạt giống {seed}: không xong trong hạn"),
            Some(Err(why)) => wrong.push((seed, why)),
            Some(Ok((swash, skrifa))) => {
                admitted[0] += u64::from(swash);
                admitted[1] += u64::from(skrifa);
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} lệch: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(20)]
    );
    // Đa số bị từ chối thì phép thử không nói gì.
    assert!(
        admitted.iter().all(|count| *count > CASES / 20),
        "{admitted:?}"
    );
}
