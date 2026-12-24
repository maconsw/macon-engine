//! Quyết định cho mỗi lớp lúc vẽ (WP-LAYER 3.4, bảng D-L): kiểu kết quả của lượt biên ([`ContentBounds`], tính ở
//! `gpu/layer_bounds.rs`), mực sau dựng ([`Ink`]), dữ kiện của một lớp ([`LayerFacts`]) và hàm thuần [`decide`].
//!
//! Thuần dữ liệu: không wgpu, không display list, không ngân sách. Bảng D-L ([`ROWS`]) là nguồn duy nhất của quyết
//! định: mười dòng L1–L10 với điều kiện trên đầu vào trừu tượng ([`Inputs`]), loại trừ nhau từng đôi và phủ mọi tổ hợp
//! (test `layer_decision_table_exhaustive` vét cạn 9.216 tổ hợp của A.7). `decide` chỉ đổi hình học sang đầu vào trừu
//! tượng, tra bảng và đổi dòng sang bước kế tiếp ([`Step`]); mã vẽ (b4) không tự quyết ngoài `decide`.
//!
//! Ba giai đoạn (3.4): A, trước khi dựng (`Ink::NotBuilt`): `Cull`, `Flatten`, `Fallback` hoặc `Build`. B, sau lần dựng
//! đầu (`Ink::Built`, `rebuilt == None`): `Cull`, `Acquire`, `Fallback` hoặc `Rebuild`. C, sau lần dựng lại
//! (`rebuilt == Some(V')`): `Acquire` hoặc `Fallback`.
//!
//! `pre_ok` và `fin_ok` là kết quả của phép kiểm ngân sách (3.8) cho hộp mà bước trả; phép kiểm có tác dụng phụ (thả
//! mục rảnh, bỏ `R`), nên người gọi chỉ kiểm khi cần: gọi `decide` với giá trị `true`, kiểm hộp của `Build { v: Some }`
//! (giai đoạn A) hoặc của `Acquire` (B, C), và gọi lại với `false` nếu kiểm thất bại (bước khi đó là `Fallback`).
//!
//! Lớp có hiệu ứng (`effects = Some(ins)`, bảng D-B của `changes/WP-BLUR.md` 3.6) dùng cùng bảng với hai thay thế ở đây:
//! không làm phẳng, và `SKD` thành `SKD_fx = S ∩ (KD ⊕ swap(ins))`. Thay thế thứ ba thuộc người gọi: target là `T`
//! (`effect_plan::effect_target`) của hộp mà bước trả, nên `pre_ok` và `fin_ok` là kết quả kiểm trên `T`.
//!
//! Bộ vẽ gọi `decide` ở `gpu/draw/layer.rs` (b4). Các cột của bảng chỉ test đọc (số lần dựng, cỡ target, giai đoạn)
//! không có người đọc ngoài test.

#![cfg_attr(not(test), allow(dead_code))]

use crate::damage::{PixelBox, union_opt};

use super::effect_bounds::Insets;

#[cfg(test)]
mod tests;

/// Kết quả của lượt biên (giai đoạn A, 3.6), toạ độ khung, đã cắt theo clip tổ tiên `K`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ContentBounds {
    /// `E_p`: biên đã chứng minh bảo thủ (mọi lá trừ chữ): mực của các lá đó nằm trong hộp này.
    pub(crate) proven: Option<PixelBox>,
    /// `E_t`: ước lượng biên chữ (hộp bố cục nới 1 em). Không bao giờ tự nó gây cull (D-L chỉ cull theo `V_p`).
    pub(crate) text_estimate: Option<PixelBox>,
    /// Có lá chữ với chuỗi không rỗng, có glyph hay không (`gpu/layer_bounds.rs`, `text_bounds`); đệ quy qua `Clip`,
    /// `Segment`, và `Layer` khi lớp lồng được vẽ; không qua `Viewport`.
    pub(crate) has_text: bool,
}

impl ContentBounds {
    /// Gộp `other` vào (hợp hộp, hoặc cờ chữ).
    pub(crate) fn merge(&mut self, other: Self) {
        self.proven = union_opt(self.proven, other.proven);
        self.text_estimate = union_opt(self.text_estimate, other.text_estimate);
        self.has_text |= other.has_text;
    }
}

/// Mực của lớp (giai đoạn B, C): hợp biên pixel mọi lá đã phát vào lần dựng (toạ độ khung, cắt theo clip của lá,
/// không cắt theo hộp dựng `W`), cộng quad ghép của mỗi lớp con có target. `Built(None)`: dựng xong, không mực.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ink {
    NotBuilt,
    Built(Option<PixelBox>),
}

/// Ba lớp giá trị của opacity lúc vẽ (`o == 0`, `0 < o < 1`, `o == 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpacityClass {
    Zero,
    Partial,
    One,
}

impl OpacityClass {
    /// Lớp của opacity đã kẹp vào `[0, 1]` (`LayerPrimitive::with_opacity`). NaN (không dựng được qua hàm dựng) xử như 0.
    pub(crate) fn of(opacity: f32) -> Self {
        if opacity >= 1.0 {
            Self::One
        } else if opacity > 0.0 {
            Self::Partial
        } else {
            Self::Zero
        }
    }
}

/// Lớp của hình cho điều kiện làm phẳng (3.4): không hình; "rect lưới" (bán kính đã kẹp đúng 0, bốn cạnh nhân scale là
/// số nguyên chính xác); hình khác.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShapeClass {
    None,
    GridRect,
    Other,
}

/// Hình của lớp ở pixel: lớp của hình và hộp pixel `S` của nó (làm tròn ra ngoài, toạ độ khung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayerShapeBox {
    /// Không hình: `S` là cả mặt phẳng.
    None,
    GridRect(PixelBox),
    /// Hình khác; `None`: hình không phủ pixel nào (cạnh dương mà hụt về một điểm sau khi nhân scale).
    Other(Option<PixelBox>),
}

impl LayerShapeBox {
    /// Lớp của hình.
    pub(crate) fn class(self) -> ShapeClass {
        match self {
            Self::None => ShapeClass::None,
            Self::GridRect(_) => ShapeClass::GridRect,
            Self::Other(_) => ShapeClass::Other,
        }
    }

    /// `S` (không hình: `PixelBox::EVERYTHING`); `None`: rỗng.
    pub(crate) fn pixel_box(self) -> Option<PixelBox> {
        match self {
            Self::None => Some(PixelBox::EVERYTHING),
            Self::GridRect(b) => Some(b),
            Self::Other(b) => b,
        }
    }
}

/// Mọi đầu vào của quyết định cho một lớp, ở một giai đoạn. Mọi hộp là pixel, toạ độ khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LayerFacts {
    pub(crate) bounds: ContentBounds,
    pub(crate) ink: Ink,
    pub(crate) opacity: OpacityClass,
    pub(crate) shape: LayerShapeBox,
    /// `K`: clip tổ tiên đã giao (`K` của cha ∩ `S` của cha ∩ clip trong nội dung cha; không giao `V` của cha). `None`:
    /// rỗng.
    pub(crate) clip: Option<PixelBox>,
    /// `D`: đích của target đang vẽ (gốc, viewport); `None`: cỡ 0.
    pub(crate) target: Option<PixelBox>,
    /// Kết quả kiểm ngân sách của `V` (3.6 (i)); bỏ qua khi `V = ∅`.
    pub(crate) pre_ok: bool,
    /// Kết quả kiểm ngân sách của target cuối (`V` ở L7/L8, `V'` ở L9/L10).
    pub(crate) fin_ok: bool,
    /// `Some(V')` sau lần dựng lại (giai đoạn C).
    pub(crate) rebuilt: Option<PixelBox>,
    /// Tổng lề `ins` của chuỗi hiệu dụng `E*`; `None`: `E* = ∅` (WP-BLUR 3.4).
    pub(crate) effects: Option<Insets>,
}

/// Hình học của lớp suy từ [`LayerFacts`] (3.4): `SKD = S ∩ K ∩ D`, `V_p = E_p ∩ SKD`, `V_t = E_t ∩ SKD`, `V` = hộp bao
/// của `V_p ∪ V_t` (không phải `(E_p ∪ E_t) ∩ SKD`: hộp bao của hợp phủ cả khe giữa hai phần, PL-50).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Geometry {
    pub(crate) skd: Option<PixelBox>,
    pub(crate) v_p: Option<PixelBox>,
    pub(crate) v_t: Option<PixelBox>,
    pub(crate) v: Option<PixelBox>,
}

impl LayerFacts {
    /// Hình học của lớp; người gọi dùng `v` để kiểm ngân sách trước khi dựng (3.6 (i)).
    pub(crate) fn geometry(&self) -> Geometry {
        // `KD`; có hiệu ứng thì nới `swap(ins)`: nội dung ngoài clip còn góp vào pixel thấy (`SKD_fx`, WP-BLUR 3.4).
        let kd = self
            .clip
            .and_then(|k| self.target.and_then(|d| k.intersect(d)));
        let reached = match self.effects {
            Some(insets) => kd.map(|kd| insets.swapped().grow(kd)),
            None => kd,
        };
        let skd = reached.and_then(|r| self.shape.pixel_box().and_then(|s| r.intersect(s)));
        let cut = |b: Option<PixelBox>| b.and_then(|b| skd.and_then(|skd| b.intersect(skd)));
        let v_p = cut(self.bounds.proven);
        let v_t = cut(self.bounds.text_estimate);
        Geometry {
            skd,
            v_p,
            v_t,
            v: union_opt(v_p, v_t),
        }
    }

    /// Mực có hiệu lực `I = ink ∩ S ∩ K ∩ D` (3.6); `None` khi chưa dựng hoặc rỗng.
    pub(crate) fn effective_ink(&self) -> Option<PixelBox> {
        match self.ink {
            Ink::NotBuilt => None,
            Ink::Built(ink) => {
                ink.and_then(|i| self.geometry().skd.and_then(|skd| i.intersect(skd)))
            }
        }
    }
}

/// `V' = (V ∪ I) ∩ S ∩ K ∩ D` (3.6): hộp của lần dựng lại khi mực tràn `V`.
pub(crate) fn rebuild_box(g: &Geometry, ink: Option<PixelBox>) -> Option<PixelBox> {
    union_opt(g.v, ink).and_then(|b| g.skd.and_then(|skd| b.intersect(skd)))
}

/// `inner ⊆ outer` (rỗng nằm trong mọi hộp; hộp khác rỗng không nằm trong rỗng).
pub(crate) fn contains(outer: Option<PixelBox>, inner: Option<PixelBox>) -> bool {
    match (outer, inner) {
        (_, None) => true,
        (None, Some(_)) => false,
        (Some(o), Some(i)) => o.x0 <= i.x0 && o.y0 <= i.y0 && i.x1 <= o.x1 && i.y1 <= o.y1,
    }
}

/// Đầu vào trừu tượng của bảng D-L (A.7, trừ hai đầu vào chỉ đổi bộ đếm phụ: ô rảnh, tràn lần hai).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Inputs {
    pub(crate) opacity: OpacityClass,
    pub(crate) shape: ShapeClass,
    /// `SKD ≠ ∅`.
    pub(crate) skd: bool,
    /// `V_p ≠ ∅`.
    pub(crate) v_p: bool,
    /// Có chữ.
    pub(crate) text: bool,
    /// `V_t ≠ ∅`.
    pub(crate) v_t: bool,
    /// `I = ∅`.
    pub(crate) ink_empty: bool,
    /// `I ⊆ V`.
    pub(crate) ink_inside: bool,
    pub(crate) pre_ok: bool,
    pub(crate) fin_ok: bool,
    /// `E* ≠ ∅`.
    pub(crate) effects: bool,
}

/// Dòng của bảng D-L.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Row {
    L1,
    L2,
    L3,
    L4,
    L5,
    L6,
    L7,
    L8,
    L9,
    L10,
}

/// Giai đoạn mà một dòng được quyết.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    A,
    B,
    C,
}

/// Kết cục của một dòng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Cull,
    Flatten,
    Fallback,
    Acquire,
}

/// Cỡ target cuối của một dòng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetSize {
    None,
    /// `V`.
    V,
    /// `V'`.
    Rebuilt,
}

/// Một dòng của bảng D-L: điều kiện và các cột kết quả.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RowSpec {
    pub(crate) row: Row,
    pub(crate) phase: Phase,
    pub(crate) when: fn(&Inputs) -> bool,
    pub(crate) outcome: Outcome,
    /// Số lần dựng nội dung (vào target hoặc vào cha khi làm phẳng/lùi).
    pub(crate) builds: u8,
    pub(crate) target: TargetSize,
}

/// `F`: làm phẳng được (`o == 1`, `E* = ∅`, và không hình hoặc rect lưới).
fn flat(i: &Inputs) -> bool {
    i.opacity == OpacityClass::One
        && !i.effects
        && matches!(i.shape, ShapeClass::None | ShapeClass::GridRect)
}

/// `V ≠ ∅`.
fn has_v(i: &Inputs) -> bool {
    i.v_p || i.v_t
}

/// `G`: lớp cần target (`o > 0`, `SKD ≠ ∅`, có `V_p` hoặc có chữ, không `F`).
fn needs_target(i: &Inputs) -> bool {
    i.opacity != OpacityClass::Zero && i.skd && (i.v_p || i.text) && !flat(i)
}

/// `V = ∅` hoặc `pre_ok`.
fn pre_pass(i: &Inputs) -> bool {
    !has_v(i) || i.pre_ok
}

/// Lớp đã dựng, mực khác rỗng.
fn built_with_ink(i: &Inputs) -> bool {
    needs_target(i) && pre_pass(i) && !i.ink_empty
}

/// Bảng D-L (3.4), nguồn duy nhất của quyết định. Điều kiện các dòng loại trừ nhau từng đôi (không dựa vào thứ tự).
pub(crate) const ROWS: [RowSpec; 10] = [
    RowSpec {
        row: Row::L1,
        phase: Phase::A,
        when: |i| i.opacity == OpacityClass::Zero,
        outcome: Outcome::Cull,
        builds: 0,
        target: TargetSize::None,
    },
    RowSpec {
        row: Row::L2,
        phase: Phase::A,
        when: |i| i.opacity != OpacityClass::Zero && !i.skd,
        outcome: Outcome::Cull,
        builds: 0,
        target: TargetSize::None,
    },
    RowSpec {
        row: Row::L3,
        phase: Phase::A,
        when: |i| i.opacity != OpacityClass::Zero && i.skd && !i.v_p && !i.text,
        outcome: Outcome::Cull,
        builds: 0,
        target: TargetSize::None,
    },
    RowSpec {
        row: Row::L4,
        phase: Phase::A,
        when: |i| i.opacity != OpacityClass::Zero && i.skd && (i.v_p || i.text) && flat(i),
        outcome: Outcome::Flatten,
        builds: 1,
        target: TargetSize::None,
    },
    RowSpec {
        row: Row::L5,
        phase: Phase::A,
        when: |i| needs_target(i) && has_v(i) && !i.pre_ok,
        outcome: Outcome::Fallback,
        builds: 1,
        target: TargetSize::None,
    },
    RowSpec {
        row: Row::L6,
        phase: Phase::B,
        when: |i| needs_target(i) && pre_pass(i) && i.ink_empty,
        outcome: Outcome::Cull,
        builds: 1,
        target: TargetSize::None,
    },
    RowSpec {
        row: Row::L7,
        phase: Phase::B,
        when: |i| built_with_ink(i) && i.ink_inside && i.fin_ok,
        outcome: Outcome::Acquire,
        builds: 1,
        target: TargetSize::V,
    },
    RowSpec {
        row: Row::L8,
        phase: Phase::B,
        when: |i| built_with_ink(i) && i.ink_inside && !i.fin_ok,
        outcome: Outcome::Fallback,
        builds: 1,
        target: TargetSize::None,
    },
    RowSpec {
        row: Row::L9,
        phase: Phase::C,
        when: |i| built_with_ink(i) && !i.ink_inside && i.fin_ok,
        outcome: Outcome::Acquire,
        builds: 2,
        target: TargetSize::Rebuilt,
    },
    RowSpec {
        row: Row::L10,
        phase: Phase::C,
        when: |i| built_with_ink(i) && !i.ink_inside && !i.fin_ok,
        outcome: Outcome::Fallback,
        builds: 2,
        target: TargetSize::None,
    },
];

/// Dòng của bảng D-L khớp `inputs`. Bảng phủ mọi tổ hợp và các dòng loại trừ nhau (test vét cạn), nên luôn có đúng một
/// dòng; nhánh không khớp (không xảy ra) trả L1 (cull), không panic trong mã sản phẩm.
pub(crate) fn row(inputs: &Inputs) -> &'static RowSpec {
    ROWS.iter()
        .find(|spec| (spec.when)(inputs))
        .unwrap_or(&ROWS[0])
}

/// Bước kế tiếp của một lớp (3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Không vẽ gì (L1–L3 ở giai đoạn A; L6 ở giai đoạn B: bỏ byte instance đã dựng).
    Cull,
    /// Nội dung vẽ thẳng vào cha như `ClipGroup` (scissor = hộp hình nếu có), L4.
    Flatten,
    /// Phương án lùi (3.10): lá phát vào cha với `alpha_scale` (L5 trước dựng; L8, L10 phát lại sau dựng).
    Fallback,
    /// Dựng nội dung với hộp dựng `W = V` (khi `V ≠ ∅`) hoặc `W = SKD` (khi `V = ∅`, chỉ khi có chữ).
    Build { v: Option<PixelBox> },
    /// Cấp target cỡ `rect` (`V` ở L7, `V'` ở L9).
    Acquire { rect: PixelBox },
    /// Mực tràn `V`: dựng lại một lần với `W = V'`.
    Rebuild { v2: PixelBox },
}

/// Bước kế tiếp của lớp theo bảng D-L, ở giai đoạn mà `facts` mô tả (xem đầu module).
pub(crate) fn decide(facts: &LayerFacts) -> Step {
    let g = facts.geometry();
    let mut inputs = Inputs {
        opacity: facts.opacity,
        shape: facts.shape.class(),
        skd: g.skd.is_some(),
        v_p: g.v_p.is_some(),
        text: facts.bounds.has_text,
        v_t: g.v_t.is_some(),
        // Giai đoạn A chưa có mực: dòng L1–L5 không đọc ba trường này, mọi dòng còn lại cùng nghĩa "dựng".
        ink_empty: false,
        ink_inside: true,
        pre_ok: facts.pre_ok,
        fin_ok: facts.fin_ok,
        effects: facts.effects.is_some(),
    };
    let ink = match facts.ink {
        Ink::NotBuilt => {
            return match row(&inputs).row {
                Row::L1 | Row::L2 | Row::L3 => Step::Cull,
                Row::L4 => Step::Flatten,
                Row::L5 => Step::Fallback,
                Row::L6 | Row::L7 | Row::L8 | Row::L9 | Row::L10 => Step::Build { v: g.v },
            };
        }
        Ink::Built(_) => facts.effective_ink(),
    };
    match facts.rebuilt {
        // Giai đoạn C: tràn đã biết từ lần dựng đầu (`I ⊄ V`); chỉ còn kết quả kiểm của `V'`.
        Some(_) => {
            inputs.ink_empty = false;
            inputs.ink_inside = false;
        }
        None => {
            inputs.ink_empty = ink.is_none();
            inputs.ink_inside = contains(g.v, ink);
        }
    }
    match (row(&inputs).row, facts.rebuilt) {
        (Row::L1 | Row::L2 | Row::L3 | Row::L6, _) => Step::Cull,
        (Row::L4, _) => Step::Flatten,
        (Row::L5 | Row::L8, _) => Step::Fallback,
        // L7: `I ≠ ∅` và `I ⊆ V` nên `V ≠ ∅`; nhánh `None` không xảy ra.
        (Row::L7, _) => g.v.map_or(Step::Fallback, |rect| Step::Acquire { rect }),
        // L9, L10 ở giai đoạn B: dựng lại trước, kiểm `V'` sau (3.6 (iv)), nên `fin_ok` chưa có nghĩa. `I ≠ ∅` và
        // `I ⊆ SKD` nên `V' ⊇ I` khác rỗng; nhánh `None` không xảy ra.
        (Row::L9 | Row::L10, None) => {
            rebuild_box(&g, ink).map_or(Step::Fallback, |v2| Step::Rebuild { v2 })
        }
        (Row::L9, Some(rect)) => Step::Acquire { rect },
        (Row::L10, Some(_)) => Step::Fallback,
    }
}
