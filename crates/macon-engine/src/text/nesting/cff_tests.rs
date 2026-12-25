//! Test của `nesting/cff.rs`: font CFF và CFF2 bắt bộ vẽ làm quá nhiều việc phải bị từ chối, font thường thì không.

use cosmic_text::skrifa::{FontRef, GlyphId};

use super::cff::MAX_DICT;
use super::test_cff::{CALL_GLOBAL, CALL_LOCAL, Cff, SQUARE, nested_subrs, subr};
use super::test_font::{BOX, Font, color_table, varc_table};
use super::tests::{draw, painted};
use super::{MAX_CHARSTRING, MAX_POINTS, Outlines, Work};

/// Gọi chương trình con cục bộ 0.
const POISON: [u8; 2] = [subr(0), CALL_LOCAL];

/// `B` là ô vuông, `A` là glyph 2.
fn font(cff: &Cff) -> Font {
    let mut font = Font::nested(1, 1, BOX);
    font.glyphs.resize(cff.glyphs.len(), Vec::new());
    font.with_table(cff.tag(), cff.table())
}

/// `cff` có chương trình con cục bộ 0 không bao giờ chạy xong.
fn poisoned(mut cff: Cff) -> Cff {
    cff.local[0] = nested_subrs(CALL_LOCAL);
    cff
}

#[test]
fn nested_subroutines_are_refused_and_the_neighbour_is_drawn() {
    for call in [CALL_LOCAL, CALL_GLOBAL] {
        let code = [subr(0), call];
        for mut cff in [
            Cff::with_glyph(&[&code[..], &[14]].concat()),
            Cff::with_glyph_2(&code, 1),
        ] {
            let subrs = nested_subrs(call);
            if call == CALL_LOCAL {
                cff.local[0] = subrs;
            } else {
                cff.global = subrs;
            }
            assert!(cff.table().len() < 1024);
            assert_eq!(draw(&font(&cff), "AB"), ["unsupported", "mask"]);
        }
    }
}

#[test]
fn ordinary_subroutines_are_drawn() {
    let code = [subr(0), CALL_LOCAL, subr(0), CALL_GLOBAL];
    for mut cff in [Cff::with_glyph(&code), Cff::with_glyph_2(&code, 1)] {
        cff.local[0] = vec![[&SQUARE[..], &[11]].concat()];
        cff.global = cff.local[0].clone();
        assert_eq!(draw(&font(&cff), "AB"), ["mask", "mask"]);
    }
}

#[test]
fn nested_subroutines_under_color_layers_are_refused() {
    let cff = poisoned(Cff::with_glyph(&POISON));
    let mut layered = font(&cff).with_table(b"COLR", color_table(BOX, &[BOX, 2]));
    layered.chars = vec![('B', BOX)];
    assert_eq!(draw(&layered, "B"), ["unsupported"]);
    let layered = layered.with_table(b"COLR", color_table(BOX, &[BOX; 2]));
    assert_eq!(draw(&layered, "B"), ["color"]);
}

/// `endchar` kiểu cũ ghép hai glyph theo bảng mã chuẩn; bộ ký tự mặc định là ISOAdobe, nên `A` (65) là glyph 34.
#[test]
fn accented_characters_made_by_endchar_are_followed() {
    let compose = [139, 139, 139 + 66, 139 + 65];
    for end in [&[14][..], &[12, 6]] {
        let mut cff = Cff::squares(36);
        cff.glyphs[2] = [&compose[..], end].concat();
        assert_eq!(draw(&font(&cff), "AB"), ["mask", "mask"]);
        for part in [34, 35] {
            let mut cff = poisoned(cff.clone());
            // Glyph được ghép đã ở tầng một, nên chỉ còn chín tầng.
            cff.glyphs[part] = vec![subr(1), CALL_LOCAL];
            assert_eq!(draw(&font(&cff), "AB"), ["unsupported", "mask"]);
            // Tám nét gợi ý khai trước khi ghép không tính vào mặt nạ của glyph được ghép.
            cff.glyphs[2].splice(..0, [vec![139; 16], vec![18]].concat());
            cff.glyphs[part].splice(..0, [139, 139, 18, 19, 14]);
            assert_eq!(draw(&font(&cff), "AB"), ["unsupported", "mask"]);
        }
    }
}

/// Các chỗ mà đếm lệch một byte hay một số là bỏ sót lời gọi đứng sau.
#[test]
fn calls_after_awkward_operators_are_found() {
    let zeros = |count| vec![139; count];
    let codes: [(&str, Vec<u8>); 13] = [
        // Một nét gợi ý, nên mặt nạ dài một byte; byte đó trùng mã `endchar`.
        ("hintmask", vec![139, 139, 18, 19, 14]),
        ("cntrmask", vec![139, 139, 1, 20, 14]),
        // Chín nét, tám nét khai ngầm ngay trước mặt nạ: hai byte.
        (
            "implied stems",
            [zeros(2), vec![18], zeros(16), vec![19, 14, 14]].concat(),
        ),
        // Bề rộng đứng đầu không tính là nét gợi ý.
        ("width", [zeros(17), vec![18, 19, 14]].concat()),
        (
            "number",
            vec![255, 14, 14, 14, 14, 28, 14, 14, 247, 14, 251, 14, 21],
        ),
        ("unknown operator", vec![2, 9, 12, 99, 17]),
        // `endchar` trong chương trình con chỉ kết thúc chương trình con đó.
        ("endchar in a subroutine", vec![subr(0), CALL_GLOBAL]),
        // Sau `return` là một số cụt.
        ("return", vec![subr(1), CALL_GLOBAL]),
        // Mười tám số còn mười bảy, tức tám nét gợi ý.
        ("div", [zeros(18), vec![12, 12, 18, 19, 14]].concat()),
        // callothersubr: lấy số hiệu rồi số đối số. Số hiệu lạ thì chỉ bỏ các đối số.
        (
            "other subroutine",
            [zeros(18), vec![139 + 2, 139 + 4, 12, 16, 18, 19, 14]].concat(),
        ),
        // Trong flex kiểu Type 1, lệnh dời bút để lại toạ độ.
        (
            "flex begins",
            vec![139, 139 + 1, 12, 16, 139, 139, 21, 18, 19, 14],
        ),
        // Flex xong thì còn vị trí cuối, hai số.
        ("flex ends", vec![139 + 3, 139, 12, 16, 18, 19, 14]),
        (
            "flex",
            [zeros(7), vec![12, 34], zeros(13), vec![12, 35]].concat(),
        ),
    ];
    let expected = codes
        .clone()
        .map(|(name, _)| (name, vec!["unsupported", "mask"]));
    let drawn = codes.map(|(name, mut code)| {
        code.extend(POISON);
        let mut cff = poisoned(Cff::with_glyph(&code));
        cff.global = vec![vec![14], vec![11, 28]];
        (name, draw(&font(&cff), "AB"))
    });
    assert_eq!(drawn, expected);
}

/// Lấy số từ ngăn xếp rỗng thì `read-fonts` trả số còn sót ở đáy, không báo lỗi.
#[test]
fn a_call_with_an_empty_stack_uses_the_value_left_behind() {
    let cff = poisoned(Cff::with_glyph(&[subr(0), 9, CALL_LOCAL]));
    assert_eq!(draw(&font(&cff), "AB"), ["unsupported", "mask"]);
}

#[test]
fn the_font_dict_of_the_glyph_chooses_its_subroutines() {
    let mut cff = Cff::with_glyph(&POISON);
    cff.glyphs[1].splice(..0, POISON);
    cff.local = vec![vec![Vec::new()], nested_subrs(CALL_LOCAL)];
    cff.select = vec![0, 0, 1];
    assert_eq!(draw(&font(&cff), "AB"), ["unsupported", "mask"]);
}

/// `blend` để lại đúng số giá trị đích: mười sáu số thành tám nét gợi ý, nên mặt nạ dài một byte.
#[test]
fn blended_operands_are_counted() {
    let code = [
        // Hai lần `vsindex`, mỗi lần lấy một số.
        vec![139, 15, 139, 15],
        vec![139; 32],
        vec![139 + 16, 16, 18, 19, 14],
        POISON.to_vec(),
    ]
    .concat();
    let mut cff = poisoned(Cff::with_glyph_2(&code, 1));
    assert_eq!(draw(&font(&cff), "AB"), ["unsupported", "mask"]);
    // Private DICT cũng có `blend`, đứng trước chỗ khai chương trình con.
    cff.private = vec![139, 139, 140, 23, 20];
    assert_eq!(draw(&font(&cff), "AB"), ["unsupported", "mask"]);
}

/// Nhóm biến thiên 1 không có vùng nào, nên mười sáu số đều là giá trị đích.
#[test]
fn the_variation_group_decides_how_many_operands_are_blended() {
    let code = [
        vec![139; 16],
        vec![139 + 16, 16, 18, 19, 14],
        POISON.to_vec(),
    ]
    .concat();
    let chosen_by_glyph = poisoned(Cff::with_glyph_2(&[&[140, 15], &code[..]].concat(), 1));
    let mut chosen_by_private = poisoned(Cff::with_glyph_2(&code, 1));
    chosen_by_private.private = vec![140, 22];
    for cff in [chosen_by_glyph, chosen_by_private] {
        assert_eq!(draw(&font(&cff), "AB"), ["unsupported", "mask"]);
    }
}

/// swash dựng hinting cho mọi Font DICT của font, dù chỉ vẽ một glyph.
#[test]
fn many_font_dicts_turn_hinting_off() {
    let mut cff = Cff::squares(3);
    // 10 defaultWidthX, lặp lại.
    cff.private = [149, 20].repeat(20_000);
    cff.extra_fonts = 60_000;
    assert_eq!(draw(&font(&cff), "B"), ["mask"]);
}

/// Bảng VARC làm bộ hinting tự động chạy cả trên nét CFF; nó tự chọn `o` làm mẫu.
#[test]
fn a_reference_glyph_with_nested_subroutines_does_not_stop_the_automatic_hinter() {
    let cff = poisoned(Cff::with_glyph(&POISON));
    let mut empty = varc_table(BOX);
    // Coverage định dạng 1 không có glyph nào.
    empty[24..28].copy_from_slice(&[0, 1, 0, 0]);
    let mut font = font(&cff).with_table(b"VARC", empty);
    font.chars = vec![('B', BOX), ('o', 2)];
    assert_eq!(draw(&font, "B"), ["mask"]);
}

/// Phần công charstring và số điểm của glyph 2.
fn cost(cff: &Cff) -> (usize, usize) {
    let data = font(cff).build();
    let mut work = Work::new();
    let outlines = Outlines::new(&FontRef::new(&data).unwrap()).unwrap();
    outlines.spend(GlyphId::new(2), &mut work).unwrap();
    (MAX_CHARSTRING - work.charstring, MAX_POINTS - work.points)
}

/// Những việc tốn hơn một bước cho mỗi byte phải được tính đúng phần đó.
#[test]
fn work_that_does_not_show_in_the_byte_count_is_charged() {
    let base = cost(&Cff::with_glyph(&[14]));
    let extra = |cff: &Cff| {
        let cost = cost(cff);
        (cost.0 - base.0, cost.1 - base.1)
    };
    assert_eq!(extra(&Cff::with_glyph(&[139, 14])), (1, 0));
    // Mặt nạ không có nét gợi ý nào vẫn làm bộ hinting dựng lại bảng cạnh.
    for mask in [19, 20] {
        assert_eq!(extra(&Cff::with_glyph(&[mask, 14])), (1 + 64, 0), "{mask}");
    }
    // Bốn mươi nét gợi ý: thêm 40 * 40 / 4 cho mỗi mặt nạ năm byte.
    let stems = [vec![139; 80], vec![18, 19, 0, 0, 0, 0, 0, 14]].concat();
    assert_eq!(extra(&Cff::with_glyph(&stems)), (80 + 2 + 64 + 400, 0));
    // Hai đường cong của flex, một điểm dời bút, bốn đường ngang dọc, một đường cong sáu số.
    let points = [&[12, 35, 21][..], &[139; 4], &[6], &[139; 6], &[8, 14]];
    assert_eq!(extra(&Cff::with_glyph(&points.concat())).1, 6 + 1 + 4 + 4);
    // Một lần vào chương trình con.
    let mut call = Cff::with_glyph(&[subr(0), CALL_GLOBAL, 14]);
    call.global = vec![Vec::new()];
    assert_eq!(extra(&call), (2 + 8, 0));

    // Số cộng vào toán hạng của lời gọi tuỳ số chương trình con: toán hạng nhỏ nhất luôn là chương trình 0.
    for (count, bias) in [(1239, 107), (1240, 1131), (33_899, 1131), (33_900, 32_768)] {
        let [.., high, low] = i32::to_be_bytes(-bias);
        let mut call = Cff::with_glyph(&[28, high, low, CALL_GLOBAL, 14]);
        call.global = vec![Vec::new(); count];
        call.global[0] = vec![9; 50];
        assert_eq!(extra(&call), (2 + 8 + 50, 0), "{count}");
    }

    // Hai mươi vùng: mỗi `blend` đi qua 21 toán hạng và 20 vùng; mười sáu vùng đầu tính một lần, bốn vùng sau tính lại.
    // Lệnh 9 không có nghĩa, chỉ xoá ngăn xếp.
    let blend = [vec![139; 21], vec![140, 16, 9]].concat();
    let one = cost(&Cff::with_glyph_2(&blend, 20)).0;
    let two = cost(&Cff::with_glyph_2(&[&blend[..], &blend].concat(), 20)).0;
    assert_eq!(two - one, 24 + 21 + 20 + 4);
}

#[test]
fn charstring_work_is_shared_by_the_color_layers() {
    // Bỏ các tầng trên: glyph gọi tầng giữa, mỗi lần vẽ vừa trong trần.
    let mut cff = Cff::with_glyph(&[subr(5), CALL_LOCAL]);
    cff.local[0] = nested_subrs(CALL_LOCAL);
    let layers = MAX_CHARSTRING / cost(&cff).0 + 1;
    assert!((2..100).contains(&layers));
    let layered = |count| {
        let mut font = font(&cff).with_table(b"COLR", color_table(BOX, &vec![2; count]));
        font.chars = vec![('B', BOX)];
        font
    };
    assert_eq!(draw(&layered(layers), "B"), ["unsupported"]);
    assert_ne!(draw(&layered(layers - 1), "B"), ["unsupported"]);
}

/// `read-fonts` không kiểm Private DICT của khai báo bị thay thế, nên số âm ở đó không làm hỏng font.
#[test]
fn only_the_last_private_dict_counts() {
    // Cỡ -1 ở vị trí 0.
    let replaced = vec![138, 139, 18];
    let good = Cff::with_glyph(&[&[subr(0), CALL_GLOBAL][..], &SQUARE].concat());
    for in_top in [false, true] {
        let with = |mut cff: Cff| {
            let place = if in_top { &mut cff.top } else { &mut cff.font };
            place.clone_from(&replaced);
            cff.global = vec![Vec::new()];
            cff
        };
        assert_eq!(draw(&font(&with(good.clone())), "AB"), ["mask", "mask"]);
        let hostile = with(poisoned(Cff::with_glyph(&POISON)));
        assert_eq!(draw(&font(&hostile), "AB"), ["unsupported", "mask"]);
    }
}

#[test]
fn a_replaced_private_dict_does_not_keep_hinting_on() {
    let mut cff = Cff::squares(3);
    cff.font = vec![138, 139, 18];
    cff.private = [149, 20].repeat(20_000);
    cff.extra_fonts = 60_000;
    assert_eq!(draw(&font(&cff), "B"), ["mask"]);
}

/// Vùng không có trục thì hệ số tính rất nhanh, nhưng mỗi `blend` vẫn đi qua mọi vùng, kể cả khi không có giá trị đích.
#[test]
fn a_blend_without_targets_pays_for_every_region() {
    let blends = [139, 16].repeat(300_000);
    let mut cff = Cff::with_glyph_2(&blends, u16::MAX);
    cff.no_axes = true;
    assert_eq!(draw(&font(&cff), "AB"), ["unsupported", "mask"]);
    // Trong Private DICT: mã `blend` là 23.
    let mut cff = Cff::with_glyph_2(&[], u16::MAX);
    cff.no_axes = true;
    cff.private = [139, 23].repeat(300_000);
    assert_eq!(draw(&font(&cff), "B"), ["unsupported"]);
}

/// Mỗi `FontMatrix` làm `read-fonts` đọc lại DICT từ sau toán tử khác gần nhất.
#[test]
fn font_matrices_do_not_make_dicts_quadratic() {
    let matrices = |number: usize, count| {
        // Một số thực dài, rồi các `FontMatrix` thiếu số.
        [
            vec![30],
            vec![0x11; number],
            vec![0xFF],
            [12, 7].repeat(count),
        ]
        .concat()
    };
    for (long, count) in [(400_000, 200_000), (30_000, 15_000)] {
        let long = matrices(long, count);
        for place in 0..3 {
            let mut cff = Cff::squares(3);
            match place {
                0 => cff.top.clone_from(&long),
                1 => cff.font.clone_from(&long),
                _ => cff.private.clone_from(&long),
            }
            assert_eq!(draw(&font(&cff), "B"), ["unsupported"], "{place}");
        }
    }
    // DICT dài hơn trần thì bị từ chối dù phần công còn vừa. 10 defaultWidthX, lặp lại.
    let mut cff = Cff::squares(3);
    cff.private = [149, 20].repeat(MAX_DICT / 2);
    assert_eq!(draw(&font(&cff), "B"), ["mask"]);
    cff.private.extend([149, 20]);
    assert_eq!(draw(&font(&cff), "B"), ["unsupported"]);
    // Font thường có một ma trận: 0.001 0 0 0.001 0 0.
    let matrix = [
        30, 0xA0, 0x01, 0xFF, 139, 139, 30, 0xA0, 0x01, 0xFF, 139, 139, 12, 7,
    ];
    let mut cff = Cff::squares(3);
    cff.top = matrix.to_vec();
    assert_eq!(draw(&font(&cff), "B"), ["mask"]);
}

/// INDEX chương trình con cụt chỉ hỏng khi có lời gọi tới nó.
#[test]
fn a_truncated_subroutine_index_matters_only_when_called() {
    let mut cff = Cff::with_glyph(&POISON);
    // Khai INDEX ở ngay đầu Private DICT: 35603 mục, mỗi vị trí 140 byte.
    cff.private = vec![139, 19, 140];
    assert_eq!(draw(&font(&cff), "AB"), ["unsupported", "mask"]);
}

/// Các nét cắt của một emoji COLR v1 chung một trần, dù nét nào cũng vừa trần của riêng nó.
#[test]
fn the_cff_clip_glyphs_of_one_emoji_share_a_limit() {
    let mut cff = Cff::with_glyph(&[&[subr(5), CALL_LOCAL], &SQUARE[..], &[14]].concat());
    cff.local[0] = nested_subrs(CALL_LOCAL);
    assert!((MAX_CHARSTRING / 4..MAX_CHARSTRING).contains(&cost(&cff).0));
    assert_eq!(draw(&painted(font(&cff), 2, 2), "B"), ["color"]);
    assert_eq!(draw(&painted(font(&cff), 2, 250), "B"), ["unsupported"]);
}

/// Nét của COLR v1 do `read-fonts` 0.37 đọc: lệnh lạ không xoá ngăn xếp.
#[test]
fn unknown_operators_keep_the_stack_under_a_colr_v1_paint() {
    // Bản 0.41 xoá ngăn xếp nên gọi số còn sót ở đáy: chương trình 9, rỗng.
    let mut codes = [&[9][..], &[13], &[12, 0], &[12, 12], &[12, 99]]
        .map(|unknown| [&[subr(9), subr(0)], unknown, &[CALL_LOCAL, 14]].concat())
        .to_vec();
    // callothersubr: bản 0.41 lấy đi hai số ở đỉnh, bản 0.37 thì không.
    codes.push(vec![subr(9), 139, subr(0), 12, 16, CALL_LOCAL, 14]);
    for code in codes {
        let cff = poisoned(Cff::with_glyph(&code));
        assert_eq!(draw(&painted(font(&cff), 2, 1), "B"), ["unsupported"]);
    }
}

/// Bản 0.37 cho `endchar` ghép glyph lồng nhau; bản 0.41 dừng ở lần ghép thứ hai.
#[test]
fn nested_accented_characters_under_a_colr_v1_paint_are_refused() {
    // Mã 65, 66, 67 là glyph 34, 35, 36.
    let compose = |base: u8, accent: u8| vec![139, 139, 139 + base, 139 + accent, 14];
    let mut cff = Cff::squares(37);
    // Có khai bộ ký tự (0 là ISOAdobe) thì bản 0.37 mới ghép.
    cff.top = vec![139, 15];
    cff.glyphs[2] = compose(66, 65);
    assert_eq!(draw(&painted(font(&cff), 2, 1), "B"), ["color"]);
    let mut cff = poisoned(cff);
    cff.glyphs[34] = compose(66, 67);
    cff.glyphs[36] = vec![subr(2), CALL_LOCAL];
    assert_eq!(draw(&painted(font(&cff), 2, 1), "B"), ["unsupported"]);
}

/// Có nét `glyf` thì `skrifa` không đọc bảng CFF, dù nó hỏng hay độc.
#[test]
fn a_cff_table_beside_good_glyf_outlines_is_ignored() {
    let hostile = poisoned(Cff::with_glyph(&POISON)).table();
    for (tag, table) in [
        (b"CFF ", vec![1, 0]),
        (b"CFF ", hostile),
        (b"CFF2", vec![2]),
    ] {
        let mut font = Font::nested(1, 1, BOX).with_table(tag, table);
        font.keeps_glyf = true;
        assert_eq!(draw(&font, "AB"), ["mask", "mask"]);
    }
}

/// Bảng CFF không đọc được ở đây thì không biết glyph tốn bao nhiêu.
#[test]
fn an_unreadable_table_is_refused() {
    let broken = font(&Cff::squares(3)).with_table(b"CFF ", vec![1, 0]);
    assert_eq!(draw(&broken, "B"), ["unsupported"]);
}
