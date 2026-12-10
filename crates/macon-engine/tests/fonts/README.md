# Test fonts

- `BeVietnamPro-Regular.ttf`: Be Vietnam Pro, SIL OFL 1.1 (see `OFL.txt`).
- `MaconTest*.ttf`: derived from Be Vietnam Pro Regular (same OFL 1.1, see `OFL.txt`), subset to a few
  Latin letters and renamed (the license names no Reserved Font Name). Used only to test font
  resolution/fallback order, where a test needs two or three fonts with different glyph coverage.
  Created with fontTools `subset` (layout feature `kern` only) and by rewriting the `name` table:
  Primary covers `a-m A-M`, Fallback One covers `n-z N-Z`, Fallback Two covers `x y z X Y Z`.

Test fonts are never packaged (`exclude = ["tests/"]`, `tests/packaging.rs`).
