# Test fonts

- `BeVietnamPro-Regular.ttf`: Be Vietnam Pro, SIL OFL 1.1 (see `OFL.txt`).
- `MaconTestPrimary/FallbackOne/FallbackTwo.ttf`: derived from Be Vietnam Pro Regular (same OFL 1.1, see `OFL.txt`), subset to a few
  Latin letters and renamed (the license names no Reserved Font Name). Used only to test font
  resolution/fallback order, where a test needs two or three fonts with different glyph coverage.
  Created with fontTools `subset` (layout feature `kern` only) and by rewriting the `name` table:
  Primary covers `a-m A-M`, Fallback One covers `n-z N-Z`, Fallback Two covers `x y z X Y Z`.

Test fonts are never packaged (`exclude = ["tests/"]`, `tests/packaging.rs`).

## Third-party fonts (tests only)

| File | Upstream | Version | License | Modified? |
|---|---|---|---|---|
| `BeVietnamPro-Regular.ttf` | Be Vietnam Pro (The Be Vietnam Pro Project Authors, https://github.com/bettergui/BeVietnamPro) | 1.002 | SIL OFL 1.1 | No |
| `MaconTestPrimary.ttf`, `MaconTestFallbackOne.ttf`, `MaconTestFallbackTwo.ttf` | Derived from Be Vietnam Pro Regular 1.002 | 1.002 (upstream `name` ID 5 kept) | SIL OFL 1.1 | **Yes (Modified Version)**: subset to a few Latin letters, family names rewritten |
| `MaconTestArabic.ttf` | Noto Sans Arabic 2.012 (The Noto Project Authors, https://github.com/notofonts/arabic; from google/fonts `ofl/notosansarabic`) | 2.012 | SIL OFL 1.1 (`OFL-NotoSansArabic.txt`) | **Yes (Modified Version)**: variable font instanced at wght 400 / wdth 100, subset to Basic Latin + Arabic blocks + presentation forms, family renamed |
| `MaconTestHebrew.ttf` | Noto Sans Hebrew 3.001 (The Noto Project Authors, https://github.com/notofonts/hebrew) | 3.001 | SIL OFL 1.1 (`OFL-NotoSansHebrew.txt`) | **Yes (Modified Version)**: instanced at wght 400 / wdth 100, subset to Basic Latin + Hebrew block, family renamed |
| `MaconTestDevanagari.ttf` | Noto Sans Devanagari 2.007 (The Noto Project Authors, https://github.com/notofonts/devanagari) | 2.007 | SIL OFL 1.1 (`OFL-NotoSansDevanagari.txt`) | **Yes (Modified Version)**: instanced at wght 400 / wdth 100, subset to Basic Latin + Devanagari block + ZWNJ/ZWJ, family renamed |
| `MaconTestThai.ttf` | Noto Sans Thai 2.002 (The Noto Project Authors, https://github.com/notofonts/thai) | 2.002 | SIL OFL 1.1 (`OFL-NotoSansThai.txt`) | **Yes (Modified Version)**: instanced at wght 400 / wdth 100, subset to Basic Latin + Thai block, family renamed |
| `MaconTestCjk.ttf` | Noto Sans SC 2.004 (Adobe / The Noto Project Authors, https://github.com/notofonts/noto-cjk; from google/fonts `ofl/notosanssc`) | 2.004 | SIL OFL 1.1 (`OFL-NotoSansSC.txt`) | **Yes (Modified Version)**: variable font instanced at wght 400, subset to Basic Latin + ~150 Han characters, kana and CJK punctuation (no Hangul), family renamed to `MaconTestCjk`; `name` IDs 7, 16, 17, 21, 22, 25 dropped |
| `MaconTestEmoji.ttf` | Noto Color Emoji 2.057 (Google, https://github.com/googlefonts/noto-emoji) | 2.057 | SIL OFL 1.1 (`OFL-NotoColorEmoji.txt`) | **Yes (Modified Version)**: CBDT/CBLC bitmap font subset to 18 code points (😀 😂 😍 👍 👋 🔥 ⭐ ☺ ❤ people/ZWJ parts, regional indicators V and N, a few modifiers), family renamed `MaconTestEmoji`; 95 KB |
| `MaconTestMono.ttf` | Synthetic, authored for this repo by `synth_mono_font.py` (fontTools); no upstream font data | n/a | MIT OR Apache-2.0 (the repo licence) | n/a. Monospace test font (E-TXT2): Basic Latin U+0020..U+007E, every advance 600/1000 em, glyph boxes of differing widths, `post.isFixedPitch = 1` (fontdb reports `monospaced`); 4 KB |
| `MaconTestVariable.ttf` | Synthetic, authored for this repo by `synth_variable_font.py` (fontTools); no upstream font data | n/a | MIT OR Apache-2.0 (the repo licence) | n/a. Variable test font (#294): `wght` axis 100..700, default 400; `a` and `b` are boxes whose advance is 400/500/800 per 1000 em at 100/400/700; 1 KB |
| `MaconTestColrV0.ttf`, `MaconTestColrV1.ttf`, `MaconTestSbix.ttf`, `MaconTestSvg.ttf`, `MaconTestMulti.ttf`, `MaconTestColrHybrid.ttf`, `MaconTestColrV1Paint.ttf` | Synthetic, authored for this repo by `synth_color_fonts.py` (fontTools); no upstream font data | n/a | MIT OR Apache-2.0 (the repo licence) | n/a. Each maps U+E000 to a 900x900 em box drawn as COLR v0 (red + blue layers) / COLR v1 (PaintGlyph + PaintSolid) / an sbix 64x64 red PNG strike / an `SVG ` document; ~1 KB each. `MaconTestMulti` is a multi-format font: U+E000 is a COLR v0 glyph, U+E001 has no COLR entry and is only an sbix 64x64 red bitmap at 50% alpha (checks that premultiply follows the glyph's real source). `MaconTestColrHybrid` has a COLR version 1 table like Segoe UI Emoji on Windows 11: U+E000 has both a v0 record (red + blue) and a v1 paint (green), U+E001 has only the v1 paint. `MaconTestColrV1Paint` has only v1 paints, U+E000..U+E00A, one paint feature each (gradients, compositing, layers and transforms, foreground colour, clip box, glyph reference, an invalid unbounded paint); 2 KB |

The Noto fonts' copyright lines declare no Reserved Font Name (their `name` table trademark entry,
"Noto is a trademark of Google", is kept), EXCEPT Noto Sans SC: its copyright line (`name` ID 0, kept
unchanged) declares the Reserved Font Name 'Source' (Adobe). The derived font therefore does not use
that name anywhere (renamed `MaconTestCjk`; the 'Source is a trademark of Adobe' entry, ID 7, is
dropped because nothing in the file uses the name). Subsetting script: `docs/research/e6b-fonts/subset.py` on
branch `spike-e6` (fontTools 4.65). Sizes: Arabic 120 KB, Hebrew 27 KB, Devanagari 169 KB, Thai 29 KB, CJK 112 KB.

`OFL.txt` is the license text of Be Vietnam Pro; its copyright line declares no Reserved Font Name,
so renaming the derived fonts is allowed. The derived fonts keep the original copyright (`name` ID
0) and license notice (IDs 13 and 14). They are test inputs only, are not sold on their own, and
are not packaged with the crate (`exclude = ["tests/"]`).
