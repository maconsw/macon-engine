//! Test giới hạn của `colr.rs` trên cây paint dựng tay: bộ đi thử phải đi như `skrifa`, và công phải bị chặn. Kiểm
//! bằng số bước và số đơn vị công, không bằng thời gian.

use super::test_font::*;
use super::walk::{MAX_STEPS, Walk};
use super::*;

/// Ghi lệnh nhận từ `skrifa`, cùng ký hiệu với `Walk::calls`.
#[derive(Default)]
struct Calls(String);

impl ColorPainter for Calls {
    fn push_transform(&mut self, _: Transform) {}
    fn pop_transform(&mut self) {}
    fn push_clip_glyph(&mut self, _: GlyphId) {
        self.0.push('c');
    }
    fn push_clip_box(&mut self, _: BoundingBox<f32>) {
        self.0.push('c');
    }
    fn pop_clip(&mut self) {}
    fn fill(&mut self, _: Brush<'_>) {
        self.0.push('f');
    }
    fn push_layer(&mut self, _: CompositeMode) {
        self.0.push('l');
    }
}

/// `(cây hợp lệ, số bước, lệnh)` theo bộ đi thử.
fn walk(font: &[u8]) -> (bool, u32, String) {
    let font = FontRef::new(font).unwrap();
    let mut walk = Walk::new(font.colr().unwrap());
    let ok = walk.glyph(GlyphId::from(ROOT)).is_some();
    (ok, walk.steps, walk.calls)
}

/// `(cây hợp lệ, lệnh)` theo `skrifa`. Chỉ gọi với cây nhỏ.
fn skrifa(font: &[u8]) -> (bool, String) {
    let font = FontRef::new(font).unwrap();
    let mut calls = Calls::default();
    let glyph = font
        .color_glyphs()
        .get_with_format(GlyphId::from(ROOT), ColorGlyphFormat::ColrV1)
        .unwrap();
    let ok = glyph.paint(LocationRef::default(), &mut calls).is_ok();
    (ok, calls.0)
}

fn shape() -> Vec<u8> {
    glyph(BOX, &solid())
}

/// Cây nhỏ, kèm số bước tính tay.
fn small_trees() -> Vec<(&'static str, Table, u32)> {
    let with = |root: Vec<u8>, others: Vec<(u16, Vec<u8>)>, layers: Vec<Vec<u8>>, clips| Table {
        glyphs: [vec![(ROOT, root)], others].concat(),
        layers,
        clips,
    };
    let leaf = |root| with(root, vec![], vec![], vec![]);
    vec![
        ("hình", leaf(shape()), 2),
        ("màu biến thiên", leaf(glyph(BOX, &var_solid())), 2),
        ("lồng 2", leaf(glyph(BOX, &shape())), 1 + 2 * 2),
        (
            "lồng 3",
            leaf(glyph(BOX, &glyph(BOX, &shape()))),
            1 + 2 * (1 + 2 * 2),
        ),
        ("trộn", leaf(halves(&shape())), 1 + 2 * 2),
        ("nguồn khác nền", leaf(over(&solid(), &shape())), 1 + 1 + 2),
        (
            "trộn trong hình",
            leaf(glyph(BOX, &halves(&solid()))),
            1 + 2 * 3,
        ),
        (
            // Lần tô đầu đã tới bộ vẽ trước khi `skrifa` biết là không gộp được.
            "lớp tô rồi hình trong hình",
            with(
                glyph(BOX, &layers(0, 2)),
                vec![],
                vec![solid(), shape()],
                vec![],
            ),
            1 + 2 * (1 + 1 + 2),
        ),
        (
            "hai lần tô trong hình",
            with(
                glyph(BOX, &layers(0, 2)),
                vec![],
                vec![solid(), solid()],
                vec![],
            ),
            1 + 1 + 2,
        ),
        ("không lớp nào", leaf(layers(0, 0)), 1),
        (
            // Không tô gì thì hình trong không chặn hình ngoài gộp: chỉ một lần đi.
            "hình trong hình không tô",
            leaf(glyph(BOX, &glyph(BOX, &layers(0, 0)))),
            3,
        ),
        (
            "gradient không mốc trong hình trong hình",
            leaf(glyph(BOX, &glyph(BOX, &gradient(4, 0)))),
            3,
        ),
        (
            "glyph tham chiếu",
            with(
                glyph(BOX, &colr_glyph(OTHER)),
                vec![(OTHER, solid())],
                vec![],
                vec![],
            ),
            3,
        ),
        (
            "glyph tham chiếu có clip box",
            with(
                glyph(BOX, &colr_glyph(OTHER)),
                vec![(OTHER, solid())],
                vec![],
                vec![ROOT, OTHER],
            ),
            1 + 2 * 2,
        ),
        (
            "glyph dùng chung",
            with(
                over(&colr_glyph(THIRD), &colr_glyph(OTHER)),
                vec![(OTHER, colr_glyph(THIRD)), (THIRD, shape())],
                vec![],
                vec![THIRD],
            ),
            1 + (1 + 2) + (1 + 1 + 2),
        ),
        (
            "sâu 64",
            leaf(nest(63, solid(), |p| simple_transform(14, p))),
            64,
        ),
        ("lưới", mosaic(4), 1 + 4 + 16 * 3),
    ]
}

#[test]
fn the_trial_walk_makes_the_same_calls_as_skrifa() {
    for (name, table, steps) in small_trees() {
        let font = table.font();
        let (ok, calls) = skrifa(&font);
        assert!(ok, "{name}: skrifa phải đi được");
        assert_eq!(walk(&font), (true, steps, calls), "{name}");
    }
    for format in 4..=9 {
        let font = Table::root(glyph(BOX, &gradient(format, 5))).font();
        assert_eq!(skrifa(&font), (true, "cf".into()), "gradient {format}");
        assert_eq!(walk(&font), (true, 2 + 5, "cf".into()), "gradient {format}");
    }
    let transforms = (14..=31).map(|format| simple_transform(format, &solid()));
    for paint in transforms.chain([affine(0.5, (1, 2), &solid()), var_affine(&solid())]) {
        let (format, font) = (paint[0], Table::root(glyph(BOX, &paint)).font());
        assert_eq!(skrifa(&font), (true, "cf".into()), "biến đổi {format}");
        assert_eq!(walk(&font), (true, 3, "cf".into()), "biến đổi {format}");
    }
}

#[test]
fn the_trial_walk_refuses_what_skrifa_refuses() {
    let table = |root: Vec<u8>, layers: Vec<Vec<u8>>| Table {
        layers,
        ..Table::root(root)
    };
    let mut truncated = shape();
    // Offset tới paint con chỉ ra ngoài bảng.
    truncated[1..4].copy_from_slice(&[0xFF; 3]);
    for (name, table) in [
        ("tự tham chiếu", table(colr_glyph(ROOT), vec![])),
        ("vòng lặp qua lớp", table(layers(0, 1), vec![layers(0, 1)])),
        ("glyph không có paint", table(colr_glyph(OTHER), vec![])),
        ("lớp không có", table(layers(3, 1), vec![solid()])),
        ("offset hỏng", table(truncated, vec![])),
        (
            "sâu 65",
            table(nest(64, solid(), |p| simple_transform(14, p)), vec![]),
        ),
    ] {
        let font = table.font();
        assert!(!skrifa(&font).0, "{name}: skrifa phải báo lỗi");
        assert!(!walk(&font).0, "{name}");
    }
}

/// Đi hết hai cây này cần khoảng 2^64 bước.
#[test]
fn an_exploding_tree_is_refused_within_the_step_limit() {
    for table in exploding() {
        let (ok, steps, _) = walk(&table.font());
        assert!(!ok);
        assert_eq!(steps, MAX_STEPS);
    }
}

#[test]
fn colour_stops_count_towards_the_step_limit() {
    let largest = MAX_STEPS as u16 - 2;
    for (stops, want) in [(largest, true), (largest + 1, false)] {
        let font = Table::root(glyph(BOX, &gradient(4, stops))).font();
        let (ok, steps, _) = walk(&font);
        assert_eq!(ok, want, "{stops} mốc");
        assert!(steps <= MAX_STEPS);
    }
}

fn recorded<R>(table: &Table, size: f32, read: impl FnOnce(&Recorder<'_>) -> R) -> R {
    let font = table.font();
    let font = FontRef::new(&font).unwrap();
    let location = Location::default();
    let placement = Placement {
        size,
        weight: 400,
        offset: (0.0, 0.0),
        skew: 0.0,
    };
    read(&record(&font, &location, ROOT, &placement).unwrap())
}

#[test]
fn outlines_are_not_read_after_a_failure() {
    let mut table = Table::root(layers(0, 9));
    // Lớp đầu tô không có biên: glyph hỏng ngay.
    table.layers = [vec![solid()], vec![shape(); 8]].concat();
    recorded(&table, 100.0, |recorder| {
        assert!(recorder.failed);
        assert_eq!((recorder.commands, recorder.ops.len()), (0, 0));
    });
}

fn total_work(table: &Table, size: f32) -> u64 {
    recorded(table, size, |r| {
        r.ops.iter().map(|op| work(op, r.ink)).sum()
    })
}

/// Một hình phủ hết khung 90×90 pixel: mặt nạ, nét (chu vi 360 px, mỗi pixel nét 1 + 90/8 = 12 đơn vị), rồi tô.
const FULL_BOX: u64 = 8100 + 360 * 12 + FILL_WORK * 8100;

#[test]
fn work_is_counted_on_the_clipped_area_only() {
    // Ma trận 16.16 không biểu diễn đúng 0,1, nên độ dài nét có thể lệch chưa tới 1 pixel.
    let near = |table: &Table, want: u64| {
        let got = total_work(table, 100.0);
        assert!(got.abs_diff(want) <= 24, "{got}, cần {want}");
    };
    near(&Table::root(shape()), FULL_BOX);
    // Thêm một ô 9×9 ở góc: chỉ thêm công của ô đó, không phải của cả khung.
    let mut table = Table::root(layers(0, 2));
    table.layers = vec![shape(), affine(0.1, (0, 0), &shape())];
    near(&table, FULL_BOX + 81 + 36 * 2 + FILL_WORK * 81);
    // Lớp trộn mở trong vùng cắt 9×9 chỉ tốn công của vùng đó. Hình bên trong lớn hơn vùng cắt.
    let inside = affine(10.0, (0, 0), &halves(&shape()));
    table.layers = vec![shape(), affine(0.1, (0, 0), &glyph(BOX, &inside))];
    let clipped = 81 + 360 * 2 + FILL_WORK * 81;
    near(
        &table,
        FULL_BOX + (81 + 36 * 2) + 2 * LAYER_WORK * 81 + 2 * clipped,
    );
}

#[test]
fn too_much_work_is_refused() {
    // Khung 900×900: mỗi hình khoảng 4,5 triệu đơn vị.
    let one = total_work(&Table::root(shape()), 1000.0);
    let shapes = u8::try_from(MAX_WORK / one + 1).unwrap();
    let mut table = Table::root(layers(0, shapes));
    table.layers = vec![shape(); usize::from(shapes)];
    recorded(&table, 1000.0, |r| assert!(draw(&r.ops, r.ink).is_none()));
    // Nét dài trên diện tích nhỏ cũng là công: 64×64 pixel, 9 đơn vị mỗi pixel nét.
    let area = Area {
        x0: 0,
        y0: 0,
        x1: 64,
        y1: 64,
    };
    let scribble = |units: u64| Op::Clip {
        path: Vec::new(),
        length: (units / 9) as f32,
        area,
    };
    assert!(draw(&[scribble(MAX_WORK / 100 * 99)], area).is_some());
    assert!(draw(&[scribble(MAX_WORK / 100 * 101)], area).is_none());
}
