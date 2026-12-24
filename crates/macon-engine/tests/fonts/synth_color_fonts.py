"""Generates the tiny synthetic colour test fonts (E6b.4): MaconTestColrV0, MaconTestColrV1,
MaconTestSbix, MaconTestSvg, MaconTestMulti, MaconTestColrHybrid. Each maps U+E000 to a 900x900 em box. Authored for this repo (no
upstream font data), licensed MIT OR Apache-2.0 like the repo. Needs fontTools (4.x)."""
import struct
import zlib

from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables import otTables as ot
from fontTools.ttLib.tables._s_b_i_x import Strike
from fontTools.ttLib.tables.sbixGlyph import Glyph


def sq(x0, y0, x1, y1):
    p = TTGlyphPen(None)
    p.moveTo((x0, y0))
    p.lineTo((x0, y1))
    p.lineTo((x1, y1))
    p.lineTo((x1, y0))
    p.closePath()
    return p.glyph()


def base(name, glyphs, extra_cmap=None):
    fb = FontBuilder(1000, isTTF=True)
    fb.setupGlyphOrder([".notdef"] + list(glyphs))
    fb.setupCharacterMap({0xE000: "box", **(extra_cmap or {})})
    g = {".notdef": sq(0, 0, 500, 700)}
    g.update(glyphs)
    fb.setupGlyf(g)
    fb.setupHorizontalMetrics({n: (1000, 0) for n in g})
    fb.setupHorizontalHeader(ascent=900, descent=-200)
    fb.setupNameTable(
        {
            "familyName": name,
            "styleName": "Regular",
            "uniqueFontIdentifier": name + "-1",
            "fullName": name,
            "psName": name + "-Regular",
            "version": "Version 1.0",
            "copyright": "Macon test font, MIT OR Apache-2.0",
        },
        mac=False,
    )
    fb.setupOS2(sTypoAscender=900, sTypoDescender=-200, usWinAscent=900, usWinDescent=200)
    fb.setupPost()
    return fb


def png(w, h, rgba):
    raw = b"".join(b"\x00" + bytes(rgba) * w for _ in range(h))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw))
        + chunk(b"IEND", b"")
    )


layers = {"box": sq(0, 0, 900, 900), "l1": sq(0, 0, 900, 900), "l2": sq(200, 200, 700, 700)}

# COLR v0: two layers (red, blue).
fb = base("MaconTestColrV0", layers)
fb.font["COLR"] = buildCOLR({"box": [("l1", 0), ("l2", 1)]}, version=0)
fb.font["CPAL"] = buildCPAL([[(1, 0, 0, 1), (0, 0, 1, 1)]])
fb.save("MaconTestColrV0.ttf")

# COLR v1: PaintGlyph + PaintSolid (swash cannot render v1).
fb = base("MaconTestColrV1", layers)
paint = {
    "Format": ot.PaintFormat.PaintGlyph,
    "Paint": {"Format": ot.PaintFormat.PaintSolid, "PaletteIndex": 0, "Alpha": 1.0},
    "Glyph": "l1",
}
fb.font["COLR"] = buildCOLR({"box": paint}, version=1)
fb.font["CPAL"] = buildCPAL([[(1, 0, 0, 1)]])
fb.save("MaconTestColrV1.ttf")

# sbix: a 64x64 red PNG strike.
fb = base("MaconTestSbix", {"box": sq(0, 0, 900, 900)})
t = newTable("sbix")
t.version = 1
t.flags = 1
s = Strike(ppem=64, resolution=72)
s.glyphs["box"] = Glyph(glyphName="box", graphicType="png ", originOffsetX=0, originOffsetY=0, imageData=png(64, 64, (255, 0, 0, 255)))
s.glyphs[".notdef"] = Glyph(glyphName=".notdef", graphicType="png ", imageData=png(8, 8, (0, 255, 0, 255)))
t.strikes[64] = s
fb.font["sbix"] = t
fb.save("MaconTestSbix.ttf")

# SVG table (swash cannot render it).
fb = base("MaconTestSvg", {"box": sq(0, 0, 900, 900)})
svg = newTable("SVG ")
doc = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -900 1000 1000"><rect id="glyph1" x="0" y="-900" width="900" height="900" fill="red"/></svg>'
svg.docList = [(doc, 1, 1)]
fb.font["SVG "] = svg
fb.save("MaconTestSvg.ttf")

# Multi-format: U+E000 is a COLR v0 glyph (opaque red box); U+E001 has NO COLR entry and is only an
# sbix bitmap with 50% alpha straight red. Swash renders the first via ColorOutline (premultiplied)
# and the second via ColorBitmap (straight alpha), although the font has a COLR table.
glyphs = dict(layers)
glyphs["bmp"] = sq(0, 0, 900, 900)
fb = base("MaconTestMulti", glyphs, {0xE001: "bmp"})
fb.font["COLR"] = buildCOLR({"box": [("l1", 0), ("l2", 1)]}, version=0)
fb.font["CPAL"] = buildCPAL([[(1, 0, 0, 1), (0, 0, 1, 1)]])
t = newTable("sbix")
t.version = 1
t.flags = 1
s = Strike(ppem=64, resolution=72)
s.glyphs["bmp"] = Glyph(glyphName="bmp", graphicType="png ", originOffsetX=0, originOffsetY=0, imageData=png(64, 64, (255, 0, 0, 128)))
s.glyphs[".notdef"] = Glyph(glyphName=".notdef", graphicType="png ", imageData=png(8, 8, (0, 255, 0, 255)))
t.strikes[64] = s
fb.font["sbix"] = t
fb.save("MaconTestMulti.ttf")

# Hybrid COLR, the layout of Segoe UI Emoji on Windows 11: a version 1 table whose base glyph list and
# version 0 records both cover U+E000 (v0: red + blue layers; v1: solid green, so a test can tell which
# one was drawn). U+E001 has only the v1 paint.
glyphs = dict(layers)
glyphs["only"] = sq(0, 0, 900, 900)
fb = base("MaconTestColrHybrid", glyphs, {0xE001: "only"})
green = {
    "Format": ot.PaintFormat.PaintGlyph,
    "Paint": {"Format": ot.PaintFormat.PaintSolid, "PaletteIndex": 2, "Alpha": 1.0},
    "Glyph": "l1",
}
# fontTools puts a glyph in one list only: build the v0 record for "l1", then point it at "box".
colr = buildCOLR({"box": green, "only": green, "l1": [("l1", 0), ("l2", 1)]})
colr.table.BaseGlyphRecordArray.BaseGlyphRecord[0].BaseGlyph = "box"
fb.font["COLR"] = colr
fb.font["CPAL"] = buildCPAL([[(1, 0, 0, 1), (0, 0, 1, 1), (0, 1, 0, 1)]])
fb.save("MaconTestColrHybrid.ttf")
