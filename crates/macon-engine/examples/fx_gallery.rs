//! Ảnh mốc M-V1 của bóng (WP-SHADOW): lưới thẻ gradient có bóng ngoài/bóng trong ở nhiều σ, bo góc, spread,
//! offset, màu, trên nền sáng và nền tối, vẽ không cần cửa sổ ra PNG ở 1×, 1,25×, 1,5× và 2×.
//!
//! `cargo run --release --example fx_gallery -- [--software] [--out DIR]` (mặc định thư mục hiện tại; tạo `DIR`
//! nếu chưa có) ghi `fx_gallery_{light,dark}_{1x,1_25x,1_5x,2x}.png` và in cỡ ảnh, cỡ tệp, adapter.
//!
//! Mọi thẻ tô gradient tuyến tính (kế hoạch M-V1: "lưới thẻ gradient"): thẻ thường dùng gradient dịu của nền
//! (sáng: trắng → xanh xám nhạt; tối: xám sáng → xám đậm, chéo từ góc trên trái) để bóng vẫn dễ nhìn; thẻ cuối
//! hàng 3 dùng gradient cam → tím đậm màu.
//!
//! Bố cục (mỗi nền một ảnh, 5 cột × 4 hàng thẻ 64 × 40 dp):
//! - hàng 1, bóng ngoài, bo góc 10 dp: σ 0 (offset 3, 3 dp: bóng sắc), 1, 3, 6, 12 dp (offset 0, 3 dp);
//! - hàng 2, bóng trong, cùng σ (σ 0: offset 2, 2 dp);
//! - hàng 3, bo góc với bóng ngoài σ 6 dp: bán kính 0, 4, 10, 20 dp (nửa cạnh ngắn) và thẻ gradient đậm màu;
//! - hàng 4: spread +6 dp (σ 4), spread −6 dp (σ 8), offset 8, 8 dp (σ 2), bóng màu (quầng xanh σ 10,
//!   spread 2), bóng ngoài + bóng trong trên cùng thẻ.
//!
//! Ảnh chỉ để chủ dự án xem bằng mắt; không phải golden (golden có tham chiếu CPU ở test).

use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::effect::BoxShadow;
use macon_engine::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};

const CARD: Size = Size::new(64.0, 40.0);
const GAP: f32 = 36.0;
const COLS: usize = 5;
const ROWS: usize = 4;
const SCALES: [(f32, &str); 4] = [(1.0, "1x"), (1.25, "1_25x"), (1.5, "1_5x"), (2.0, "2x")];

struct Theme {
    name: &'static str,
    background: Color,
    /// Màu đầu và cuối của gradient thẻ (màu đầu cũng là `fill` dự phòng).
    card: Color,
    card_end: Color,
    shade: Color,
}

const THEMES: [Theme; 2] = [
    Theme {
        name: "light",
        background: Color::rgb(0.94, 0.95, 0.96),
        card: Color::rgb(1.0, 1.0, 1.0),
        card_end: Color::rgb(0.86, 0.9, 0.97),
        shade: Color::new(0.0, 0.0, 0.0, 0.35),
    },
    Theme {
        name: "dark",
        background: Color::rgb(0.11, 0.12, 0.14),
        card: Color::rgb(0.27, 0.29, 0.34),
        card_end: Color::rgb(0.17, 0.18, 0.21),
        shade: Color::new(0.0, 0.0, 0.0, 0.7),
    },
];

fn canvas() -> Size {
    Size::new(
        COLS as f32 * CARD.width + (COLS + 1) as f32 * GAP,
        ROWS as f32 * CARD.height + (ROWS + 1) as f32 * GAP,
    )
}

/// Thẻ ở ô `(col, row)` (cỡ `CARD`) tô gradient chéo `from` → `to` từ góc trên trái tới góc dưới phải.
fn card(col: usize, row: usize, from: Color, to: Color) -> Result<RectPrimitive, String> {
    let o = Point::new(
        GAP + col as f32 * (CARD.width + GAP),
        GAP + row as f32 * (CARD.height + GAP),
    );
    let stops = vec![GradientStop::new(0.0, from), GradientStop::new(1.0, to)];
    let paint = LinearGradient::new(
        o,
        Point::new(o.x + CARD.width, o.y + CARD.height),
        stops,
        Spread::Clamp,
    )
    .map(Paint::Linear)
    .map_err(|e| e.to_string())?;
    Ok(RectPrimitive::new(Rect::new(o, CARD), from).with_paint(paint))
}

fn scene(theme: &Theme) -> Result<DisplayList, String> {
    let mut list = DisplayList::new();
    let shade = |offset: (f32, f32), sigma: f32| {
        BoxShadow::new(Point::new(offset.0, offset.1), sigma, theme.shade)
    };
    let themed = |col: usize, row: usize| card(col, row, theme.card, theme.card_end);
    for (col, sigma) in [0.0, 1.0, 3.0, 6.0, 12.0].into_iter().enumerate() {
        let offset = if sigma == 0.0 { (3.0, 3.0) } else { (0.0, 3.0) };
        list.push_rect(
            themed(col, 0)?
                .rounded(10.0)
                .with_shadow(shade(offset, sigma)),
        );
        let offset = if sigma == 0.0 { (2.0, 2.0) } else { (0.0, 2.0) };
        list.push_rect(
            themed(col, 1)?
                .rounded(10.0)
                .with_inner_shadow(shade(offset, sigma)),
        );
    }
    for (col, radius) in [0.0, 4.0, 10.0, 20.0].into_iter().enumerate() {
        list.push_rect(
            themed(col, 2)?
                .rounded(radius)
                .with_shadow(shade((0.0, 3.0), 6.0)),
        );
    }
    let vivid = card(
        4,
        2,
        Color::rgb(0.98, 0.55, 0.25),
        Color::rgb(0.35, 0.3, 0.95),
    )?;
    list.push_rect(vivid.rounded(10.0).with_shadow(shade((0.0, 3.0), 6.0)));
    let variants = [
        shade((0.0, 0.0), 4.0).with_spread(6.0),
        shade((0.0, 6.0), 8.0).with_spread(-6.0),
        shade((8.0, 8.0), 2.0),
        BoxShadow::new(Point::new(0.0, 0.0), 10.0, Color::new(0.2, 0.55, 1.0, 0.8))
            .with_spread(2.0),
    ];
    for (col, s) in variants.into_iter().enumerate() {
        list.push_rect(themed(col, 3)?.rounded(10.0).with_shadow(s));
    }
    list.push_rect(
        themed(4, 3)?
            .rounded(10.0)
            .with_shadow(shade((0.0, 4.0), 8.0))
            .with_inner_shadow(BoxShadow::new(
                Point::new(0.0, 1.5),
                1.5,
                Color::new(1.0, 1.0, 1.0, 0.5),
            )),
    );
    Ok(list)
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut out = String::from(".");
    let mut software = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--software" => software = true,
            "--out" => out = args.next().ok_or("--out cần một thư mục")?,
            other => return Err(format!("đối số lạ: {other}")),
        }
    }
    std::fs::create_dir_all(&out).map_err(|e| format!("không tạo được thư mục {out}: {e}"))?;
    let mut renderer =
        OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(software))
            .map_err(|e| e.to_string())?;
    for theme in &THEMES {
        let list = scene(theme)?;
        for (scale, label) in SCALES {
            let image = renderer
                .render(&list, canvas(), scale, theme.background, None)
                .map_err(|e| e.to_string())?;
            let path =
                std::path::Path::new(&out).join(format!("fx_gallery_{}_{label}.png", theme.name));
            image.write_png(&path).map_err(|e| e.to_string())?;
            let bytes = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
            let stats = renderer.last_frame_stats();
            println!(
                "{} {}x{} {bytes} B, bóng {}, lùi {}, adapter {}",
                path.display(),
                image.width,
                image.height,
                stats.shadows,
                stats.effects_skipped,
                renderer.adapter_name()
            );
        }
    }
    Ok(())
}
