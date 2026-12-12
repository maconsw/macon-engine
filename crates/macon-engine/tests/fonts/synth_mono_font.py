"""Generates the synthetic monospace test font MaconTestMono.ttf (E-TXT2): Basic Latin (U+0020..U+007E),
every glyph advance is 600 units, glyph shapes differ in width (so 'i' and 'M' draw differently but
advance the same), and the `post` table declares isFixedPitch. Authored for this repo (no upstream
font data), licensed MIT OR Apache-2.0 like the repo. Needs fontTools (4.x). Run in this directory:
`python synth_mono_font.py`."""
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

ADVANCE = 600


def box(x0, y0, x1, y1):
    p = TTGlyphPen(None)
    p.moveTo((x0, y0))
    p.lineTo((x0, y1))
    p.lineTo((x1, y1))
    p.lineTo((x1, y0))
    p.closePath()
    return p.glyph()


NAME = "MaconTestMono"
codes = list(range(0x20, 0x7F))
order = [".notdef"] + ["space"] + [f"u{c:04X}" for c in codes[1:]]
cmap = {c: n for c, n in zip(codes, order[1:])}

fb = FontBuilder(1000, isTTF=True)
fb.setupGlyphOrder(order)
fb.setupCharacterMap(cmap)
glyphs = {".notdef": box(50, 0, 550, 700), "space": TTGlyphPen(None).glyph()}
for c, n in zip(codes[1:], order[2:]):
    # Chiều rộng hình khác nhau theo mã ký tự, nhưng luôn nằm gọn trong advance.
    width = 100 + (c % 8) * 60
    glyphs[n] = box(50, 0, 50 + width, 700)
fb.setupGlyf(glyphs)
fb.setupHorizontalMetrics({n: (ADVANCE, 50) for n in order})
fb.setupHorizontalHeader(ascent=900, descent=-200)
fb.setupNameTable(
    {
        "familyName": NAME,
        "styleName": "Regular",
        "uniqueFontIdentifier": NAME + "-1",
        "fullName": NAME,
        "psName": NAME + "-Regular",
        "version": "Version 1.0",
        "copyright": "Macon test font, MIT OR Apache-2.0",
    },
    mac=False,
)
fb.setupOS2(sTypoAscender=900, sTypoDescender=-200, usWinAscent=900, usWinDescent=200)
fb.setupPost(isFixedPitch=1)
fb.save(NAME + ".ttf")
