import struct,zlib
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.ttLib import newTable
def sq(x0,y0,x1,y1):
    p=TTGlyphPen(None); p.moveTo((x0,y0));p.lineTo((x0,y1));p.lineTo((x1,y1));p.lineTo((x1,y0));p.closePath(); return p.glyph()
def base(name,glyphs,cmap):
    fb=FontBuilder(1000,isTTF=True); fb.setupGlyphOrder(['.notdef']+list(glyphs)); fb.setupCharacterMap(cmap)
    g={'.notdef':sq(0,0,500,700)}; g.update(glyphs); fb.setupGlyf(g)
    fb.setupHorizontalMetrics({n:(1000,0) for n in g}); fb.setupHorizontalHeader(ascent=900,descent=-200)
    fb.setupNameTable({'familyName':name,'styleName':'Regular','uniqueFontIdentifier':name+'-1','fullName':name,'psName':name+'-Regular','version':'Version 1.0','copyright':'Macon test font, MIT OR Apache-2.0'},mac=False)
    fb.setupOS2(sTypoAscender=900,sTypoDescender=-200,usWinAscent=900,usWinDescent=200); fb.setupPost(); return fb
# COLR v0: ký tự U+E000 = 2 lớp (đỏ, xanh)
fb=base('MaconTestColrV0',{'box':sq(0,0,900,900),'l1':sq(0,0,900,900),'l2':sq(200,200,700,700)},{0xE000:'box'})
fb.font['COLR']=buildCOLR({'box':[('l1',0),('l2',1)]},version=0)
fb.font['CPAL']=buildCPAL([[(1,0,0,1),(0,0,1,1)]])
fb.save('out/colr-v0.ttf')
# sbix: PNG 8x8 đỏ
def png(w,h,rgba):
    raw=b''.join(b'\x00'+bytes(rgba)*w for _ in range(h))
    def ch(t,d): return struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d)&0xffffffff)
    return b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',w,h,8,6,0,0,0))+ch(b'IDAT',zlib.compress(raw))+ch(b'IEND',b'')
fb=base('MaconTestSbix',{'box':sq(0,0,900,900)},{0xE000:'box'})
from fontTools.ttLib.tables._s_b_i_x import Strike
from fontTools.ttLib.tables.sbixGlyph import Glyph
t=newTable('sbix'); t.version=1; t.flags=1; s=Strike(ppem=64,resolution=72); s.glyphs['box']=Glyph(glyphName='box',graphicType='png ',originOffsetX=0,originOffsetY=0,imageData=png(64,64,(255,0,0,255)))
s.glyphs['.notdef']=Glyph(glyphName='.notdef',graphicType='png ',imageData=png(8,8,(0,255,0,255)))
t.strikes[64]=s; fb.font['sbix']=t; fb.save('out/sbix.ttf')
