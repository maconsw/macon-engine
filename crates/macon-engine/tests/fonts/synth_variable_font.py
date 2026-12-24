"""Sinh MaconTestVariable.ttf: font tổng hợp có trục `wght` 100..700 (mặc định 400).

Không dùng dữ liệu của font nào khác. Chữ `a` và `b` là hình chữ nhật; bề rộng tiến của chúng đổi tuyến
tính theo trục: 400/1000 em ở wght 100, 500 ở 400, 800 ở 700. Chạy lại (cần fontTools):

    python synth_variable_font.py MaconTestVariable.ttf
"""

import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables.TupleVariation import TupleVariation

FAMILY = "MaconTestVariable"
ADVANCE = 500
# (vùng của trục đã chuẩn hoá, mức đổi bề rộng ở đầu vùng)
REGIONS = [((-1.0, -1.0, 0.0), -100), ((0.0, 1.0, 1.0), 300)]


def box():
    pen = TTGlyphPen(None)
    pen.moveTo((50, 0))
    pen.lineTo((50, 700))
    pen.lineTo((ADVANCE - 50, 700))
    pen.lineTo((ADVANCE - 50, 0))
    pen.closePath()
    return pen.glyph()


def variations():
    result = []
    for region, delta in REGIONS:
        # Bốn điểm của hình (hai điểm phải dịch theo), rồi bốn điểm ảo: gốc, bề rộng tiến, trên, dưới.
        points = [(0, 0), (0, 0), (delta, 0), (delta, 0)]
        phantom = [(0, 0), (delta, 0), (0, 0), (0, 0)]
        result.append(TupleVariation({"wght": region}, points + phantom))
    return result


def main(path):
    names = [".notdef", "a", "b"]
    fb = FontBuilder(1000, isTTF=True)
    fb.setupGlyphOrder(names)
    fb.setupCharacterMap({ord("a"): "a", ord("b"): "b"})
    fb.setupGlyf({name: box() for name in names})
    fb.setupHorizontalMetrics({name: (ADVANCE, 50) for name in names})
    fb.setupHorizontalHeader(ascent=800, descent=-200)
    fb.setupNameTable(
        {
            "familyName": FAMILY,
            "styleName": "Regular",
            "uniqueFontIdentifier": FAMILY,
            "fullName": FAMILY,
            "psName": FAMILY,
            "version": "Version 1.000",
        }
    )
    fb.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200, usWeightClass=400)
    fb.setupPost()
    fb.setupFvar([("wght", 100, 400, 700, "Weight")], [])
    fb.setupGvar({name: variations() for name in names})
    # Thời điểm cố định để tệp sinh ra luôn giống nhau.
    fb.font["head"].created = fb.font["head"].modified = 0
    fb.font.recalcTimestamp = False
    fb.save(path)


if __name__ == "__main__":
    main(sys.argv[1])
