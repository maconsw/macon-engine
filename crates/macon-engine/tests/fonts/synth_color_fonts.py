"""Generates the tiny synthetic colour test fonts (E6b.4): MaconTestColrV0, MaconTestColrV1,
MaconTestSbix, MaconTestSvg, MaconTestMulti, MaconTestColrHybrid, MaconTestColrV1Paint. Each maps U+E000 to a 900x900 em box. Authored for this repo (no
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

# COLR v1: PaintGlyph + PaintSolid (swash cannot render v1; the engine does).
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

# COLR v1 paints only (the layout of the COLRv1 build of Noto Color Emoji: no v0 records). One glyph per
# paint feature; palette: red, blue, green.
F = ot.PaintFormat


def solid(index, alpha=1.0):
    return {"Format": F.PaintSolid, "PaletteIndex": index, "Alpha": alpha}


def shape(glyph, paint):
    return {"Format": F.PaintGlyph, "Glyph": glyph, "Paint": paint}


def line(*stops, extend="pad"):
    return {"Extend": extend, "ColorStop": [{"StopOffset": o, "PaletteIndex": i, "Alpha": 1.0} for o, i in stops]}


paints = {
    # U+E000: red at the left edge, blue at the right edge.
    "box": shape("l1", {"Format": F.PaintLinearGradient, "ColorLine": line((0, 0), (1, 1)), "x0": 0, "y0": 0, "x1": 900, "y1": 0, "x2": 0, "y2": 900}),
    # U+E001: red centre, blue from radius 450 outwards.
    "radial": shape("l1", {"Format": F.PaintRadialGradient, "ColorLine": line((0, 0), (1, 1)), "x0": 450, "y0": 450, "r0": 0, "x1": 450, "y1": 450, "r1": 450}),
    # U+E002: counter-clockwise from +x: red over 0..180 degrees (the upper half), blue below.
    "sweep": shape("l1", {"Format": F.PaintSweepGradient, "ColorLine": line((0, 0), (0.5, 0), (0.5, 1), (1, 1)), "centerX": 450, "centerY": 450, "startAngle": 0, "endAngle": 360}),
    # U+E003: green box with the inner square cut out.
    "cut": {"Format": F.PaintComposite, "CompositeMode": "src_out", "SourcePaint": shape("l1", solid(2)), "BackdropPaint": shape("l2", solid(0))},
    # U+E004: red box, then the inner square in blue moved by (100, 100).
    "moved": {"Format": F.PaintColrLayers, "Layers": [shape("l1", solid(0)), {"Format": F.PaintTranslate, "dx": 100, "dy": 100, "Paint": shape("l2", solid(1))}]},
    # U+E005: the text foreground colour (palette index 0xFFFF).
    "fore": shape("l1", solid(0xFFFF)),
    # U+E006: green box cropped to its left half by a clip box.
    "crop": shape("l1", solid(2)),
    # U+E007: another colour glyph by reference.
    "ref": {"Format": F.PaintColrGlyph, "Glyph": "cut"},
    # U+E008: an unbounded paint without a clip box: not a valid colour glyph.
    "endless": solid(0),
    # U+E009: red at half alpha.
    "half": shape("l1", solid(0, 0.5)),
    # U+E00A: red and blue bands 300 units wide, repeated.
    "bands": shape("l1", {"Format": F.PaintLinearGradient, "ColorLine": line((0, 0), (0.5, 0), (0.5, 1), (1, 1), extend="repeat"), "x0": 0, "y0": 0, "x1": 600, "y1": 0, "x2": 0, "y2": 900}),
}
glyphs = dict(layers)
glyphs.update({n: sq(0, 0, 900, 900) for n in paints})
fb = base("MaconTestColrV1Paint", glyphs, {0xE000 + i: n for i, n in enumerate(paints)})
# Real left side bearings: with 0, a rasterizer moves "l2" (xMin 200) to the pen.
fb.setupHorizontalMetrics({n: (1000, 200 if n == "l2" else 0) for n in [".notdef", *glyphs]})
fb.font["COLR"] = buildCOLR(paints, version=1, clipBoxes={"crop": (0, 0, 450, 900)})
fb.font["CPAL"] = buildCPAL([[(1, 0, 0, 1), (0, 0, 1, 1), (0, 1, 0, 1)]])
fb.save("MaconTestColrV1Paint.ttf")
