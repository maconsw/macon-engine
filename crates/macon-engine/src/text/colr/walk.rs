//! Đi thử cây paint COLR v1 để đếm số bước mà `skrifa` 0.40 sẽ đi, TRƯỚC khi giao cây cho nó.
//!
//! `skrifa` chỉ chặn độ sâu (64) và không cho dừng giữa chừng, nên một font vài trăm byte có thể bắt nó đi 2^64 bước.
//! Bộ đi này giữ đúng thứ tự và cách đi của `skrifa::color::traversal` (test `graph_tests` so hai bên), và dừng ở
//! [`MAX_STEPS`]. Khi nâng `skrifa` lên bản có giới hạn nút sẵn (0.49 trở lên) thì bỏ được tệp này.
//!
//! Chỗ khác duy nhất: gradient suy biến mà `skrifa` bỏ qua vẫn được tính là một lần tô, nên số bước ở đây chỉ có thể
//! bằng hoặc lớn hơn.

use cosmic_text::skrifa::GlyphId;
use cosmic_text::skrifa::raw::tables::colr::{Colr, Paint};

/// Trần số bước: mỗi nút paint một bước, mỗi mốc màu một bước, cây con đi hai lần thì tính hai lần. Bằng `MAX_NODES`
/// của `skrifa` 0.50; lá cờ nhiều nút nhất của Noto Color Emoji có khoảng 6700 nút (ghi chú trong `skrifa` 0.50).
pub(super) const MAX_STEPS: u32 = 16384;
/// Độ sâu mà từ đó `skrifa` báo lỗi. Vòng lặp trong cây cũng dừng ở đây (hoặc ở [`MAX_STEPS`]), nên không cần dò riêng:
/// cả hai bên đều từ chối.
const MAX_DEPTH: usize = 64;

pub(super) struct Walk<'a> {
    colr: Colr<'a>,
    /// Số bước đã đi, không vượt [`MAX_STEPS`].
    pub(super) steps: u32,
    /// Các `PaintGlyph` đang được đi lần thứ nhất: `skrifa` thử gộp "cắt theo hình rồi tô" thành một lệnh. `true` khi
    /// còn gộp được; `false` thì cây con phải đi lần thứ hai.
    merging: Vec<bool>,
    /// Lệnh mà bộ vẽ nhận được, theo thứ tự: `c` mở vùng cắt, `f` tô, `l` mở lớp.
    #[cfg(test)]
    pub(super) calls: String,
}

impl<'a> Walk<'a> {
    pub(super) fn new(colr: Colr<'a>) -> Self {
        Self {
            colr,
            steps: 0,
            merging: Vec::new(),
            #[cfg(test)]
            calls: String::new(),
        }
    }

    /// Đi cây của `glyph`. `None`: không có paint v1, `skrifa` sẽ báo lỗi, hoặc cây quá lớn.
    pub(super) fn glyph(&mut self, glyph: GlyphId) -> Option<()> {
        self.base_glyph(glyph, 0)
    }

    fn base_glyph(&mut self, glyph: GlyphId, depth: usize) -> Option<()> {
        let (paint, _) = self.colr.v1_base_glyph(glyph).ok()??;
        if self.colr.v1_clip_box(glyph).ok().flatten().is_some() {
            self.call('c');
        }
        self.paint(&paint, depth)
    }

    fn spend(&mut self, steps: usize) -> Option<()> {
        let steps = u32::try_from(steps).ok()?;
        self.steps = self
            .steps
            .checked_add(steps)
            .filter(|total| *total <= MAX_STEPS)?;
        Some(())
    }

    /// Mở vùng cắt hoặc lớp: không gộp được vào `PaintGlyph` trong cùng.
    fn call(&mut self, call: char) {
        match self.merging.last_mut() {
            Some(merging) => *merging = false,
            None => self.record(call),
        }
    }

    fn fill(&mut self) {
        match self.merging.pop() {
            None => self.record('f'),
            Some(merging) => {
                // Gộp được: `PaintGlyph` ngoài nó nhận một vùng cắt rồi một lần tô, và vùng cắt đã chặn nó gộp tiếp.
                if merging {
                    self.call('c');
                    if self.merging.is_empty() {
                        self.record('f');
                    }
                }
                self.merging.push(merging);
            }
        }
    }

    fn record(&mut self, call: char) {
        #[cfg(test)]
        self.calls.push(call);
        #[cfg(not(test))]
        let _ = call;
    }

    fn gradient(&mut self, stops: usize) -> Option<()> {
        self.spend(stops)?;
        if stops > 0 {
            self.fill();
        }
        Some(())
    }

    fn paint(&mut self, paint: &Paint<'a>, depth: usize) -> Option<()> {
        self.spend(1)?;
        if depth >= MAX_DEPTH {
            return None;
        }
        let child = match paint {
            Paint::ColrLayers(p) => {
                let first = p.first_layer_index() as usize;
                for i in 0..usize::from(p.num_layers()) {
                    let (layer, _) = self.colr.v1_layer(first.checked_add(i)?).ok()?;
                    self.paint(&layer, depth + 1)?;
                }
                return Some(());
            }
            Paint::Solid(_) | Paint::VarSolid(_) => {
                self.fill();
                return Some(());
            }
            Paint::LinearGradient(p) => {
                return self.gradient(p.color_line().ok()?.color_stops().len());
            }
            Paint::VarLinearGradient(p) => {
                return self.gradient(p.color_line().ok()?.color_stops().len());
            }
            Paint::RadialGradient(p) => {
                return self.gradient(p.color_line().ok()?.color_stops().len());
            }
            Paint::VarRadialGradient(p) => {
                return self.gradient(p.color_line().ok()?.color_stops().len());
            }
            Paint::SweepGradient(p) => {
                return self.gradient(p.color_line().ok()?.color_stops().len());
            }
            Paint::VarSweepGradient(p) => {
                return self.gradient(p.color_line().ok()?.color_stops().len());
            }
            Paint::Glyph(p) => {
                let child = p.paint().ok()?;
                self.merging.push(true);
                self.paint(&child, depth + 1)?;
                if self.merging.pop() == Some(false) {
                    self.call('c');
                    self.paint(&child, depth + 1)?;
                }
                return Some(());
            }
            Paint::ColrGlyph(p) => return self.base_glyph(p.glyph_id().into(), depth + 1),
            Paint::Composite(p) => {
                let (source, backdrop) = (p.source_paint().ok()?, p.backdrop_paint().ok()?);
                self.call('l');
                self.paint(&backdrop, depth + 1)?;
                self.call('l');
                return self.paint(&source, depth + 1);
            }
            Paint::Transform(p) => p.transform().and_then(|_| p.paint()),
            Paint::VarTransform(p) => p.transform().and_then(|_| p.paint()),
            Paint::Translate(p) => p.paint(),
            Paint::VarTranslate(p) => p.paint(),
            Paint::Scale(p) => p.paint(),
            Paint::VarScale(p) => p.paint(),
            Paint::ScaleAroundCenter(p) => p.paint(),
            Paint::VarScaleAroundCenter(p) => p.paint(),
            Paint::ScaleUniform(p) => p.paint(),
            Paint::VarScaleUniform(p) => p.paint(),
            Paint::ScaleUniformAroundCenter(p) => p.paint(),
            Paint::VarScaleUniformAroundCenter(p) => p.paint(),
            Paint::Rotate(p) => p.paint(),
            Paint::VarRotate(p) => p.paint(),
            Paint::RotateAroundCenter(p) => p.paint(),
            Paint::VarRotateAroundCenter(p) => p.paint(),
            Paint::Skew(p) => p.paint(),
            Paint::VarSkew(p) => p.paint(),
            Paint::SkewAroundCenter(p) => p.paint(),
            Paint::VarSkewAroundCenter(p) => p.paint(),
        };
        self.paint(&child.ok()?, depth + 1)
    }
}
