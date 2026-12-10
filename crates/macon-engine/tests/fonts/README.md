# Test fonts

- `BeVietnamPro-Regular.ttf`: Be Vietnam Pro, SIL OFL 1.1 (see `OFL.txt`).
- `MaconTest*.ttf`: derived from Be Vietnam Pro Regular (same OFL 1.1, see `OFL.txt`), subset to a few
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

`OFL.txt` is the license text of Be Vietnam Pro; its copyright line declares no Reserved Font Name,
so renaming the derived fonts is allowed. The derived fonts keep the original copyright (`name` ID
0) and license notice (IDs 13 and 14). They are test inputs only, are not sold on their own, and
are not packaged with the crate (`exclude = ["tests/"]`).
